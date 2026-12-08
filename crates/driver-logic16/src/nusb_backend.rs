//! The only module that uses the `nusb` crate: the real implementation of the USB seam.
//!
//! It maps what the system says onto the typed errors of the driver (`map_failure`, tested as a
//! table), carries the commands on endpoint 1 and keeps the bulk stream running by resubmitting
//! each buffer that completes. It has no `unsafe`: `nusb` is the safe wrapper. What needs hardware
//! (a real board) is checked by the rig tests and the manual procedure, not here.

use std::time::{Duration, Instant};

use la_core::Error;
use la_devices::error as device_error;
use nusb::transfer::{Buffer, Bulk, ControlOut, ControlType, In, Out, Recipient, TransferError};
use nusb::{DeviceInfo, Endpoint, ErrorKind, Interface, MaybeFuture};

use crate::error;
use crate::protocol::{
    BufferPlan, COMMAND_PACKET, DISCARD_MAX, DISCARD_WAIT, ENDPOINT_COMMAND, ENDPOINT_REPLY,
    ENDPOINT_SAMPLES, INTERFACE,
};
use crate::usb::{BoardKey, BulkStream, StreamEvent, UsbBackend, UsbInfo, UsbLink};

/// The length asked of a reply transfer: a multiple of the packet size, as the system requires
/// for an IN transfer; the planning probe read the replies of the real board this way.
const REPLY_REQUEST: usize = 512;

/// How the system said that something failed, in the terms the driver cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The device is gone.
    Disconnected,
    /// The user may not do this.
    PermissionDenied,
    /// Another program or driver holds it.
    Busy,
    /// The platform or the bound driver does not support the operation.
    Unsupported,
    /// The thing asked for was not found.
    NotFound,
    /// Anything else.
    Other,
}

impl From<ErrorKind> for Failure {
    fn from(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::Disconnected => Failure::Disconnected,
            ErrorKind::PermissionDenied => Failure::PermissionDenied,
            ErrorKind::Busy => Failure::Busy,
            ErrorKind::Unsupported => Failure::Unsupported,
            ErrorKind::NotFound => Failure::NotFound,
            _ => Failure::Other,
        }
    }
}

/// Whether `driver` is the driver the application needs (WinUSB, compared without case).
fn is_winusb(driver: &str) -> bool {
    driver.eq_ignore_ascii_case("winusb")
}

/// The typed error for a failure while opening or claiming. `driver` is the bound driver name
/// where the platform gives it: a refusal of the system on a board that is bound to something
/// other than WinUSB is a missing driver, not a missing permission.
pub(crate) fn map_failure(failure: Failure, detail: &str, driver: Option<&str>) -> Error {
    let foreign_driver = driver.filter(|name| !is_winusb(name));
    match failure {
        Failure::Disconnected => device_error::disconnected(detail),
        Failure::Busy => error::in_use(detail),
        Failure::PermissionDenied => match foreign_driver {
            Some(name) if cfg!(windows) => error::driver_missing(Some(name)),
            _ => error::access_denied(detail),
        },
        Failure::Unsupported | Failure::NotFound => match foreign_driver {
            Some(name) => error::driver_missing(Some(name)),
            None if cfg!(windows) => error::driver_missing(driver),
            None => device_error::transport(detail),
        },
        Failure::Other => device_error::transport(detail),
    }
}

fn transfer_error(error: TransferError, what: &str) -> Error {
    match error {
        TransferError::Disconnected => {
            device_error::disconnected(format!("{what}: the board was unplugged"))
        }
        TransferError::Cancelled => {
            device_error::transport(format!("{what} got no answer in time"))
        }
        other => device_error::transport(format!("{what} failed: {other:?}")),
    }
}

/// The real USB bus.
#[derive(Debug, Default, Clone, Copy)]
pub struct NusbBackend;

fn info_of(device: &DeviceInfo) -> UsbInfo {
    UsbInfo {
        key: BoardKey::new(device.bus_id(), device.port_chain().to_vec()),
        vendor_id: device.vendor_id(),
        product_id: device.product_id(),
        manufacturer: device.manufacturer_string().map(str::to_owned),
        product: device.product_string().map(str::to_owned),
        address: device.device_address(),
        driver: bound_driver(device),
    }
}

impl UsbBackend for NusbBackend {
    fn list(&self) -> Result<Vec<UsbInfo>, Error> {
        let devices = nusb::list_devices().wait().map_err(|e| {
            device_error::transport(format!("the USB bus could not be listed: {e}"))
        })?;
        Ok(devices.map(|device| info_of(&device)).collect())
    }

    fn open(&self, key: &BoardKey) -> Result<Box<dyn UsbLink>, Error> {
        let devices = nusb::list_devices().wait().map_err(|e| {
            device_error::transport(format!("the USB bus could not be listed: {e}"))
        })?;
        let Some(found) = devices
            .into_iter()
            .find(|device| device.bus_id() == key.bus() && device.port_chain() == key.ports())
        else {
            return Err(device_error::disconnected(format!(
                "the board at {key} is not on the bus"
            )));
        };
        let driver = bound_driver(&found);
        // A board that is not on WinUSB cannot be opened on Windows; say so before trying.
        if let Some(name) = driver.as_deref().filter(|name| !is_winusb(name)) {
            if cfg!(windows) {
                return Err(error::driver_missing(Some(name)));
            }
        }
        let failed = |what: &str, e: nusb::Error| {
            map_failure(
                e.kind().into(),
                &format!("{what} the board at {key}: {e}"),
                driver.as_deref(),
            )
        };
        let device = found.open().wait().map_err(|e| failed("opening", e))?;
        // Control transfers go through the interface on every platform (on Windows the device
        // handle has none), so the interface is claimed here.
        let interface = device
            .claim_interface(INTERFACE)
            .wait()
            .map_err(|e| failed("claiming the interface of", e))?;
        Ok(Box::new(NusbLink {
            interface,
            driver,
            command_out: None,
            reply_in: None,
        }))
    }
}

struct NusbLink {
    interface: Interface,
    driver: Option<String>,
    command_out: Option<Endpoint<Bulk, Out>>,
    reply_in: Option<Endpoint<Bulk, In>>,
}

impl NusbLink {
    fn endpoint_error(&self, e: &nusb::Error, address: u8) -> Error {
        map_failure(
            e.kind().into(),
            &format!("opening the endpoint {address:#04x}: {e}"),
            self.driver.as_deref(),
        )
    }

    /// The endpoint of the replies, opened at its first use.
    fn reply_endpoint(&mut self) -> Result<&mut Endpoint<Bulk, In>, Error> {
        if self.reply_in.is_none() {
            let endpoint = self
                .interface
                .endpoint::<Bulk, In>(ENDPOINT_REPLY)
                .map_err(|e| self.endpoint_error(&e, ENDPOINT_REPLY))?;
            self.reply_in = Some(endpoint);
        }
        self.reply_in
            .as_mut()
            .ok_or_else(|| device_error::transport("the reply endpoint is not open"))
    }
}

impl UsbLink for NusbLink {
    fn control_out(
        &mut self,
        request: u8,
        value: u16,
        index: u16,
        data: &[u8],
        timeout: Duration,
    ) -> Result<(), Error> {
        self.interface
            .control_out(
                ControlOut {
                    control_type: ControlType::Vendor,
                    recipient: Recipient::Device,
                    request,
                    value,
                    index,
                    data,
                },
                timeout,
            )
            .wait()
            .map_err(|e| transfer_error(e, "a control write"))
    }

    fn command(
        &mut self,
        wire: &[u8],
        reply_len: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, Error> {
        if wire.len() > COMMAND_PACKET {
            return Err(device_error::transport(format!(
                "a command of {} bytes does not fit one packet of {COMMAND_PACKET}",
                wire.len()
            )));
        }
        if self.command_out.is_none() {
            let endpoint = self
                .interface
                .endpoint::<Bulk, Out>(ENDPOINT_COMMAND)
                .map_err(|e| self.endpoint_error(&e, ENDPOINT_COMMAND))?;
            self.command_out = Some(endpoint);
        }
        let Some(out) = self.command_out.as_mut() else {
            return Err(device_error::transport("the command endpoint is not open"));
        };
        let sent = out.transfer_blocking(Buffer::from(wire.to_vec()), timeout);
        if let Err(e) = sent.status {
            if e == TransferError::Stall {
                // The firmware refused the command; the endpoint works again once the halt is
                // cleared. A failure to clear it shows at the next command.
                let _ = out.clear_halt().wait();
            }
            return Err(transfer_error(e, "a command"));
        }
        if reply_len == 0 {
            return Ok(Vec::new());
        }
        let reply_in = self.reply_endpoint()?;
        let mut buffer = Buffer::new(REPLY_REQUEST);
        buffer.set_requested_len(REPLY_REQUEST);
        let received = reply_in.transfer_blocking(buffer, timeout);
        if let Err(e) = received.status {
            if e == TransferError::Stall {
                let _ = reply_in.clear_halt().wait();
            }
            return Err(transfer_error(e, "the reply to a command"));
        }
        let length = received.actual_len;
        if length != reply_len {
            return Err(device_error::transport(format!(
                "the reply to a command has {length} bytes, expected {reply_len}"
            )));
        }
        received
            .buffer
            .get(..length)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| {
                device_error::transport(format!(
                    "a reply reported {length} bytes but holds {}",
                    received.buffer.len()
                ))
            })
    }

    fn discard_replies(&mut self) -> Result<usize, Error> {
        let reply_in = self.reply_endpoint()?;
        let mut dropped = 0_usize;
        for _ in 0..DISCARD_MAX {
            let mut buffer = Buffer::new(REPLY_REQUEST);
            buffer.set_requested_len(REPLY_REQUEST);
            let received = reply_in.transfer_blocking(buffer, DISCARD_WAIT);
            let got_bytes = received.actual_len > 0;
            match received.status {
                Ok(()) if got_bytes => dropped = dropped.saturating_add(1),
                // A zero-length packet: nothing waits.
                Ok(()) => return Ok(dropped),
                // The wait ran out: nothing more waits. A reply that arrived just as the read
                // was cancelled is dropped all the same.
                Err(TransferError::Cancelled) => {
                    return Ok(dropped.saturating_add(usize::from(got_bytes)));
                }
                Err(TransferError::Stall) => {
                    let _ = reply_in.clear_halt().wait();
                    return Ok(dropped);
                }
                Err(e) => return Err(transfer_error(e, "emptying the reply endpoint")),
            }
        }
        Ok(dropped)
    }

    fn open_stream(&mut self, plan: BufferPlan) -> Result<Box<dyn BulkStream>, Error> {
        let endpoint = self
            .interface
            .endpoint::<Bulk, In>(ENDPOINT_SAMPLES)
            .map_err(|e| self.endpoint_error(&e, ENDPOINT_SAMPLES))?;
        let buffers = (0..plan.count)
            .map(|_| endpoint.allocate(plan.size))
            .collect();
        Ok(Box::new(NusbStream {
            endpoint: Some(endpoint),
            idle: buffers,
        }))
    }
}

struct NusbStream {
    endpoint: Option<Endpoint<Bulk, In>>,
    /// Buffers not yet submitted (before `submit_all`).
    idle: Vec<Buffer>,
}

impl BulkStream for NusbStream {
    fn submit_all(&mut self) -> Result<(), Error> {
        let Some(endpoint) = self.endpoint.as_mut() else {
            return Err(device_error::invalid_state(
                "the stream is closed".to_owned(),
            ));
        };
        for buffer in self.idle.drain(..) {
            endpoint.submit(buffer);
        }
        Ok(())
    }

    fn wait(&mut self, timeout: Duration) -> StreamEvent {
        let Some(endpoint) = self.endpoint.as_mut() else {
            return StreamEvent::Error(device_error::invalid_state(
                "the stream is closed".to_owned(),
            ));
        };
        if endpoint.pending() == 0 {
            return StreamEvent::Error(device_error::transport(
                "no transfer is pending on the bulk endpoint",
            ));
        }
        let Some(completion) = endpoint.wait_next_complete(timeout) else {
            return StreamEvent::Timeout;
        };
        let length = completion.actual_len;
        let status = completion.status;
        let buffer = completion.buffer;
        let event = match status {
            Ok(()) if length == 0 => StreamEvent::Empty,
            Ok(()) => match buffer.get(..length) {
                Some(bytes) => StreamEvent::Data(bytes.to_vec()),
                None => StreamEvent::Error(device_error::transport(format!(
                    "a transfer reported {length} bytes but holds {}",
                    buffer.len()
                ))),
            },
            // The buffers are cancelled on close; nothing arrived.
            Err(TransferError::Cancelled) => StreamEvent::Empty,
            Err(other) => {
                return StreamEvent::Error(transfer_error(other, "a bulk transfer"));
            }
        };
        endpoint.submit(buffer);
        event
    }

    fn close(&mut self, within: Duration) {
        if let Some(mut endpoint) = self.endpoint.take() {
            endpoint.cancel_all();
            let deadline = Instant::now()
                .checked_add(within)
                .unwrap_or_else(Instant::now);
            while endpoint.pending() > 0 {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                let _ = endpoint.wait_next_complete(left);
            }
        }
        self.idle.clear();
    }
}

/// The name of the driver the system bound to the device, where the platform tells (Windows).
#[cfg(windows)]
fn bound_driver(info: &nusb::DeviceInfo) -> Option<String> {
    info.driver().map(str::to_owned)
}

/// The name of the driver the system bound to the device, where the platform tells (Windows).
#[cfg(not(windows))]
fn bound_driver(_info: &nusb::DeviceInfo) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_failures_map_to_their_codes() {
        let windows = cfg!(windows);
        let table: [(Failure, Option<&str>, &str); 12] = [
            (Failure::Disconnected, None, "device.disconnected"),
            (Failure::Busy, Some("WinUSB"), "logic16.in_use"),
            (
                Failure::PermissionDenied,
                Some("WinUSB"),
                "logic16.access_denied",
            ),
            (Failure::PermissionDenied, None, "logic16.access_denied"),
            (
                Failure::PermissionDenied,
                Some("libusb0"),
                if windows {
                    "logic16.driver_missing"
                } else {
                    "logic16.access_denied"
                },
            ),
            (
                Failure::Unsupported,
                Some("libusb0"),
                "logic16.driver_missing",
            ),
            (Failure::NotFound, Some("usbccgp"), "logic16.driver_missing"),
            (
                Failure::Unsupported,
                None,
                if windows {
                    "logic16.driver_missing"
                } else {
                    "device.transport"
                },
            ),
            (
                Failure::NotFound,
                Some("WinUSB"),
                if windows {
                    "logic16.driver_missing"
                } else {
                    "device.transport"
                },
            ),
            (Failure::Other, None, "device.transport"),
            (Failure::Other, Some("libusb0"), "device.transport"),
            (Failure::Busy, None, "logic16.in_use"),
        ];
        for (failure, driver, code) in table {
            let error = map_failure(failure, "x", driver);
            assert_eq!(error.code(), code, "{failure:?} with {driver:?}");
        }
    }

    #[test]
    fn a_missing_driver_names_the_driver_found() {
        let error = map_failure(Failure::Unsupported, "x", Some("libusb0"));
        assert!(error.detail().contains("libusb0"));
    }

    #[test]
    fn winusb_is_recognised_without_regard_to_case() {
        assert!(is_winusb("WinUSB"));
        assert!(is_winusb("winusb"));
        assert!(!is_winusb("libusb0"));
        assert!(!is_winusb("libusbK"));
        assert!(!is_winusb(""));
    }

    #[test]
    fn transfer_errors_are_typed() {
        assert_eq!(
            transfer_error(TransferError::Disconnected, "x").code(),
            "device.disconnected"
        );
        for other in [
            TransferError::Cancelled,
            TransferError::Stall,
            TransferError::Fault,
            TransferError::InvalidArgument,
            TransferError::Unknown(7),
        ] {
            assert_eq!(transfer_error(other, "x").code(), "device.transport");
        }
    }

    #[test]
    fn the_error_kinds_of_the_crate_map_onto_the_failures() {
        assert_eq!(
            Failure::from(ErrorKind::Disconnected),
            Failure::Disconnected
        );
        assert_eq!(Failure::from(ErrorKind::Busy), Failure::Busy);
        assert_eq!(
            Failure::from(ErrorKind::PermissionDenied),
            Failure::PermissionDenied
        );
        assert_eq!(Failure::from(ErrorKind::Other), Failure::Other);
    }
}
