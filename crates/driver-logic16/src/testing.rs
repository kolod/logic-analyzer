//! A scripted USB double for tests (feature `test-support`).
//!
//! [`RecordedUsb`] stands for the whole USB bus with some boards on it. It implements
//! [`UsbBackend`], so the driver cannot tell it from the real thing, and it logs every request the
//! driver makes ([`Request`]) so that tests can assert exactly what was sent and in which order.
//!
//! The commands on endpoint 1 are logged in **plain** bytes: the double decrypts what the driver
//! sends and encrypts what the board answers, as the firmware does, so scripts and assertions read
//! like the protocol contract.
//!
//! What a test can script:
//!
//! - boards that are plugged and unplugged, blank or running a firmware, with a bound driver name,
//!   that refuse to open in a given way;
//! - what the firmware download does: after the CPUCS release the board leaves the bus and returns
//!   (running `la16fw`, at another address) after a delay of the virtual clock, or never;
//! - the answer to the handshake and the values register 0 reads;
//! - for every capture, the stream that follows the start command, step by step (data, an empty
//!   transfer, a timeout, an error);
//! - faults at chosen points: a panic, a hang until [`RecordedUsb::release`], or an error (a
//!   stalled command is `Fail::Stall` at [`Point::Command`]).
//!
//! Time is virtual ([`ManualTimer`]): sleeping and waiting advance it, so the tests of the
//! renumeration limit and of the silence limits take no real time.

#![allow(
    clippy::panic,
    reason = "the double injects panics on purpose to test containment"
)]

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use la_core::Error;
use la_devices::error as device_error;
use la_diagnostics::lock_recover;

use crate::error;
use crate::protocol::{
    BufferPlan, CMD_READ_REGISTERS, CMD_START, COMMAND_PACKET, CPUCS, HANDSHAKE, HANDSHAKE_REPLY,
    PRODUCT_ID, REG_ID, REQUEST_LOADER, VENDOR_ID, decrypt, encrypt,
};
use crate::usb::{BoardKey, BulkStream, StreamEvent, Timer, UsbBackend, UsbInfo, UsbLink};

/// The virtual clock: it moves only when the driver waits, or when a test advances it.
///
/// A **free-running** clock (`new`) lets `sleep` return at once with the time moved on, so a test of
/// the 5-second limit takes no real time. A **stepped** clock (`stepped`) makes `sleep` block until
/// a test has moved the time on far enough, so a test can look at the state of a board in the middle
/// of its preparation.
#[derive(Debug, Default)]
pub struct ManualTimer {
    now: Mutex<Duration>,
    moved: Condvar,
    stepped: bool,
}

impl ManualTimer {
    /// A free-running clock at zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A stepped clock at zero: `sleep` waits for [`advance`](Self::advance).
    #[must_use]
    pub fn stepped() -> Self {
        Self {
            stepped: true,
            ..Self::default()
        }
    }

    /// Moves the clock forward and wakes the sleepers.
    pub fn advance(&self, by: Duration) {
        let mut now = lock_recover(&self.now);
        *now = now.saturating_add(by);
        drop(now);
        self.moved.notify_all();
    }
}

impl Timer for ManualTimer {
    fn now(&self) -> Duration {
        *lock_recover(&self.now)
    }

    fn sleep(&self, duration: Duration) {
        if !self.stepped {
            self.advance(duration);
            return;
        }
        let mut now = lock_recover(&self.now);
        let target = now.saturating_add(duration);
        // A test that forgets to move the time on must fail, not hang for ever.
        let give_up = std::time::Instant::now().checked_add(Duration::from_secs(30));
        while *now < target && give_up.is_none_or(|limit| std::time::Instant::now() < limit) {
            now = match self.moved.wait_timeout(now, Duration::from_millis(50)) {
                Ok((guard, _)) => guard,
                Err(poisoned) => poisoned.into_inner().0,
            };
        }
    }
}

/// How a request or a transfer fails, in the terms of the driver's errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    /// The board was unplugged (`device.disconnected`).
    Disconnected,
    /// A transfer failed (`device.transport`).
    Transport,
    /// The endpoint stalled (`device.transport`; the real backend clears the halt).
    Stall,
    /// The system refuses access (`logic16.access_denied`).
    AccessDenied,
    /// The board is not on WinUSB (`logic16.driver_missing`, naming the driver if given).
    DriverMissing(Option<String>),
    /// Another program holds the board (`logic16.in_use`).
    InUse,
}

impl Fail {
    /// The typed error this stands for.
    #[must_use]
    pub fn build(&self) -> Error {
        match self {
            Fail::Disconnected => device_error::disconnected("scripted: the board is gone"),
            Fail::Transport => device_error::transport("scripted: a transfer failed"),
            Fail::Stall => device_error::transport("scripted: the endpoint stalled"),
            Fail::AccessDenied => error::access_denied("scripted: access denied"),
            Fail::DriverMissing(driver) => error::driver_missing(driver.as_deref()),
            Fail::InUse => error::in_use("scripted: the board is in use"),
        }
    }
}

/// One step of the bulk stream of a capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamStep {
    /// A completed transfer with these bytes.
    Data(Vec<u8>),
    /// A completed transfer with no bytes.
    Empty,
    /// Nothing completes: the wait times out (the virtual clock moves by the wait).
    Timeout,
    /// A transfer fails.
    Fail(Fail),
}

/// Packs sample words (bit `c` = channel `c`) into the stream the board sends for the channels of
/// `mask`: per 16 samples one word per enabled channel, ascending, bit 15 first. A last group of
/// fewer than 16 samples is padded with zero samples, as the board always sends whole rounds.
#[must_use]
pub fn stream_from_samples(samples: &[u16], mask: u16) -> Vec<u8> {
    let channels: Vec<u32> = (0..16_u32)
        .filter(|c| mask.checked_shr(*c).unwrap_or(0) & 1 == 1)
        .collect();
    let mut bytes = Vec::new();
    for group in samples.chunks(16) {
        for channel in &channels {
            let mut word = 0_u16;
            for (k, sample) in (0_u32..).zip(group) {
                if sample.checked_shr(*channel).unwrap_or(0) & 1 == 1 {
                    word |= 1_u16.checked_shl(15_u32.saturating_sub(k)).unwrap_or(0);
                }
            }
            bytes.extend_from_slice(&word.to_le_bytes());
        }
    }
    bytes
}

/// Splits stream bytes into `Data` steps of at most `chunk` bytes (rounded down to whole words).
#[must_use]
pub fn steps_from_bytes(bytes: &[u8], chunk: usize) -> Vec<StreamStep> {
    let chunk = (chunk & !1).max(2);
    bytes
        .chunks(chunk)
        .map(|part| StreamStep::Data(part.to_vec()))
        .collect()
}

/// What the board delivers in one capture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capture {
    /// The stream after the start command. When it runs out the board is silent (timeouts),
    /// unless `endless` is set.
    pub stream: Vec<StreamStep>,
    /// After the stream has run out, deliver this chunk again and again (a board that never
    /// stops, for open-ended captures and the conformance suite).
    pub endless: Option<Vec<u8>>,
}

impl Capture {
    /// A capture with only a stream.
    #[must_use]
    pub fn stream(stream: Vec<StreamStep>) -> Self {
        Self {
            stream,
            endless: None,
        }
    }

    /// A capture that delivers `chunk` forever.
    #[must_use]
    pub fn endless(chunk: Vec<u8>) -> Self {
        Self {
            stream: Vec::new(),
            endless: Some(chunk),
        }
    }
}

/// What runs in the FX2 of a scripted board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Firmware {
    /// Nothing: a board just powered up. It answers no command.
    None,
    /// `la16fw`, as loaded by this driver.
    La16fw,
    /// Another firmware that speaks the same protocol (loaded by another program earlier).
    Other,
}

impl Firmware {
    fn strings(self) -> (Option<String>, Option<String>) {
        match self {
            Firmware::None => (None, None),
            Firmware::La16fw => (
                Some("Gregor Anich (c) 2014-2015".to_owned()),
                Some("Logic 16".to_owned()),
            ),
            Firmware::Other => (
                Some("someone else".to_owned()),
                Some("another firmware".to_owned()),
            ),
        }
    }
}

/// How a board is plugged in.
#[derive(Debug, Clone)]
pub struct BoardSpec {
    /// Where it is.
    pub key: BoardKey,
    /// What runs in it.
    pub firmware: Firmware,
    /// The bound driver name, as `nusb` would report it.
    pub driver: Option<String>,
    /// The vendor ID (the board's by default; another value makes a foreign device).
    pub vendor_id: u16,
    /// The product ID.
    pub product_id: u16,
}

impl BoardSpec {
    /// A board just powered up (no firmware), on WinUSB.
    #[must_use]
    pub fn blank(bus: &str, ports: &[u8]) -> Self {
        Self {
            key: BoardKey::new(bus, ports),
            firmware: Firmware::None,
            driver: Some("WinUSB".to_owned()),
            vendor_id: VENDOR_ID,
            product_id: PRODUCT_ID,
        }
    }

    /// A board that already runs some firmware, on WinUSB.
    #[must_use]
    pub fn running(bus: &str, ports: &[u8], firmware: Firmware) -> Self {
        Self {
            firmware,
            ..Self::blank(bus, ports)
        }
    }
}

/// The places where a fault can be injected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Point {
    /// `UsbBackend::list`.
    List,
    /// `UsbBackend::open`.
    Open,
    /// `UsbLink::control_out`.
    ControlOut,
    /// `UsbLink::command`.
    Command,
    /// `UsbLink::discard_replies`.
    Discard,
    /// `UsbLink::open_stream`.
    OpenStream,
    /// `BulkStream::submit_all`.
    Submit,
    /// `BulkStream::wait`.
    Wait,
    /// `BulkStream::close`.
    Close,
}

/// What an injected fault does, once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Panics.
    Panic,
    /// Blocks until [`RecordedUsb::release`].
    Hang,
    /// Fails with this error (not for `wait`, whose failures are stream steps).
    Fail(Fail),
}

/// What the driver asked of the bus, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// The bus was listed.
    List,
    /// A board was opened.
    Open(BoardKey),
    /// A control write: request, value, index, data.
    ControlOut(u8, u16, u16, Vec<u8>),
    /// A command on endpoint 1, in plain bytes, and the reply length asked for.
    Command(Vec<u8>, usize),
    /// The replies waiting on endpoint `0x81` were read and dropped.
    DiscardReplies,
    /// The stream was opened with this plan.
    OpenStream(BufferPlan),
    /// All buffers were submitted.
    SubmitAll,
    /// The stream was closed.
    Close,
}

#[derive(Debug)]
struct Board {
    key: BoardKey,
    address: u8,
    firmware: Firmware,
    present: bool,
    driver: Option<String>,
    vendor_id: u16,
    product_id: u16,
    open_fail: Option<Fail>,
    renumerate_after: Option<Duration>,
    returns_at: Option<Duration>,
    image: Vec<u8>,
    /// Strings the system reports whatever runs in the board (Windows may keep the strings of an
    /// earlier enumeration); `None`: the strings of the firmware.
    strings: Option<(Option<String>, Option<String>)>,
    handshake_reply: Vec<u8>,
    register0: VecDeque<u8>,
    register0_last: u8,
    /// Plain replies that replace the firmware's answer to these plain commands.
    replies_for: Vec<(Vec<u8>, Vec<u8>)>,
    /// The replies the firmware wrote and the host has not read, oldest first: the firmware
    /// writes a reply only once the host took the one before, so they come out in order.
    replies: VecDeque<Vec<u8>>,
    /// How many of the next reads of a reply run out of time before the reply arrives (the reply
    /// still arrives and waits).
    late_replies: usize,
    captures: VecDeque<Capture>,
    default_capture: Option<Capture>,
}

impl Board {
    /// The plain reply of the firmware to a plain command.
    fn answer(&mut self, plain: &[u8]) -> Vec<u8> {
        if let Some((_, reply)) = self
            .replies_for
            .iter()
            .find(|(command, _)| command == plain)
        {
            return reply.clone();
        }
        if plain == HANDSHAKE {
            return self.handshake_reply.clone();
        }
        match plain {
            [CMD_READ_REGISTERS, 1, REG_ID] => {
                let value = self.register0.pop_front().unwrap_or(self.register0_last);
                self.register0_last = value;
                vec![value]
            }
            [CMD_READ_REGISTERS, n, ..] => vec![0; usize::from(*n)],
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Default)]
struct World {
    boards: Vec<Board>,
    log: Vec<Request>,
    /// The point, how many requests of that kind to let through first, and the fault.
    faults: Vec<(Point, usize, Fault)>,
    list_fail: Option<Fail>,
    next_address: u8,
}

#[derive(Debug)]
struct Shared {
    world: Mutex<World>,
    released: Mutex<bool>,
    gate: Condvar,
    timer: Arc<ManualTimer>,
}

/// The scripted USB bus. Cloning shares the same bus.
#[derive(Debug, Clone)]
pub struct RecordedUsb {
    shared: Arc<Shared>,
}

impl Default for RecordedUsb {
    fn default() -> Self {
        Self::new()
    }
}

impl RecordedUsb {
    /// An empty bus with a free-running virtual clock at zero.
    #[must_use]
    pub fn new() -> Self {
        Self::with_timer(Arc::new(ManualTimer::new()))
    }

    /// An empty bus with a stepped clock: the driver's sleeps wait for the test to move the time.
    #[must_use]
    pub fn stepped() -> Self {
        Self::with_timer(Arc::new(ManualTimer::stepped()))
    }

    fn with_timer(timer: Arc<ManualTimer>) -> Self {
        Self {
            shared: Arc::new(Shared {
                world: Mutex::new(World {
                    next_address: 2,
                    ..World::default()
                }),
                released: Mutex::new(false),
                gate: Condvar::new(),
                timer,
            }),
        }
    }

    /// The virtual clock; give it to the code under test as its `Timer`.
    #[must_use]
    pub fn timer(&self) -> Arc<ManualTimer> {
        Arc::clone(&self.shared.timer)
    }

    fn with_world<T>(&self, f: impl FnOnce(&mut World) -> T) -> T {
        f(&mut lock_recover(&self.shared.world))
    }

    fn with_board<T>(&self, key: &BoardKey, f: impl FnOnce(&mut Board) -> T) -> Option<T> {
        self.with_world(|world| world.boards.iter_mut().find(|b| b.key == *key).map(f))
    }

    /// Plugs a board in (or plugs it in again after [`unplug`](Self::unplug)). A board plugged in
    /// again keeps its scripts.
    pub fn plug(&self, spec: BoardSpec) {
        self.with_world(|world| {
            let address = world.next_address;
            world.next_address = world.next_address.wrapping_add(1).max(2);
            if let Some(board) = world.boards.iter_mut().find(|b| b.key == spec.key) {
                board.present = true;
                board.firmware = spec.firmware;
                board.driver = spec.driver;
                board.address = address;
                board.returns_at = None;
                board.replies.clear();
                return;
            }
            world.boards.push(Board {
                key: spec.key,
                address,
                firmware: spec.firmware,
                present: true,
                driver: spec.driver,
                vendor_id: spec.vendor_id,
                product_id: spec.product_id,
                open_fail: None,
                renumerate_after: Some(Duration::from_millis(510)),
                returns_at: None,
                image: Vec::new(),
                strings: None,
                handshake_reply: vec![HANDSHAKE_REPLY],
                register0: VecDeque::new(),
                register0_last: 0x40,
                replies_for: Vec::new(),
                replies: VecDeque::new(),
                late_replies: 0,
                captures: VecDeque::new(),
                default_capture: None,
            });
        });
    }

    /// Unplugs a board.
    pub fn unplug(&self, key: &BoardKey) {
        self.with_board(key, |board| {
            board.present = false;
            board.returns_at = None;
        });
    }

    /// Changes the bound driver name.
    pub fn set_driver(&self, key: &BoardKey, driver: Option<&str>) {
        self.with_board(key, |board| board.driver = driver.map(str::to_owned));
    }

    /// Makes the system report these strings for the board whatever runs in it, as Windows may
    /// after an earlier enumeration.
    pub fn set_strings(&self, key: &BoardKey, manufacturer: Option<&str>, product: Option<&str>) {
        self.with_board(key, |board| {
            board.strings = Some((manufacturer.map(str::to_owned), product.map(str::to_owned)));
        });
    }

    /// Makes opening the board fail (or work again with `None`).
    pub fn fail_open(&self, key: &BoardKey, fail: Option<Fail>) {
        self.with_board(key, |board| board.open_fail = fail);
    }

    /// Makes listing the bus fail (or work again with `None`).
    pub fn fail_list(&self, fail: Option<Fail>) {
        self.with_world(|world| world.list_fail = fail);
    }

    /// Sets the plain bytes the firmware answers to the handshake (`AA` by default; another
    /// length makes a reply of the wrong length).
    pub fn set_handshake_reply(&self, key: &BoardKey, plain: &[u8]) {
        self.with_board(key, |board| board.handshake_reply = plain.to_vec());
    }

    /// Sets the values the next reads of register 0 give, in order; afterwards the last one
    /// repeats (`0x40` by default).
    pub fn set_register0(&self, key: &BoardKey, values: &[u8]) {
        self.with_board(key, |board| {
            board.register0 = values.iter().copied().collect()
        });
    }

    /// Makes the next `count` reads of a reply run out of time before the reply arrives; the
    /// reply arrives afterwards and waits on endpoint `0x81` until it is read or dropped, as with
    /// the real firmware (research R14).
    pub fn late_replies(&self, key: &BoardKey, count: usize) {
        self.with_board(key, |board| board.late_replies = count);
    }

    /// Puts a plain reply on endpoint `0x81` as if an earlier command had left it there.
    pub fn leave_reply(&self, key: &BoardKey, plain: &[u8]) {
        self.with_board(key, |board| board.replies.push_back(plain.to_vec()));
    }

    /// How many replies wait on endpoint `0x81` of the board.
    #[must_use]
    pub fn waiting_replies(&self, key: &BoardKey) -> usize {
        self.with_board(key, |board| board.replies.len())
            .unwrap_or(0)
    }

    /// Sets how long after the firmware download the board returns; `None`: it never does.
    pub fn renumerate_after(&self, key: &BoardKey, delay: Option<Duration>) {
        self.with_board(key, |board| board.renumerate_after = delay);
    }

    /// Queues the data of the next capture the board will deliver.
    pub fn script_capture(&self, key: &BoardKey, capture: Capture) {
        self.with_board(key, |board| board.captures.push_back(capture));
    }

    /// The capture the board delivers when none is queued (for tests that open it many times).
    pub fn set_default_capture(&self, key: &BoardKey, capture: Capture) {
        self.with_board(key, |board| board.default_capture = Some(capture));
    }

    /// Injects a fault at a point; it fires once, at the next request of that kind.
    pub fn inject(&self, point: Point, fault: Fault) {
        self.inject_after(point, 0, fault);
    }

    /// Injects a fault that fires once, at the request of that kind after `skip` more of them
    /// went through (`skip` 1 lets the next one pass and hits the one after it).
    pub fn inject_after(&self, point: Point, skip: usize, fault: Fault) {
        self.with_world(|world| world.faults.push((point, skip, fault)));
    }

    /// Forgets the injected faults that have not fired.
    pub fn clear_faults(&self) {
        self.with_world(|world| world.faults.clear());
    }

    /// Makes the firmware answer the plain command `command` with the plain bytes `reply`
    /// (another length than the driver reads makes a reply of the wrong length; empty: no reply).
    pub fn set_reply(&self, key: &BoardKey, command: &[u8], reply: &[u8]) {
        self.with_board(key, |board| {
            board.replies_for.retain(|(c, _)| c != command);
            board.replies_for.push((command.to_vec(), reply.to_vec()));
        });
    }

    /// Releases every hang.
    pub fn release(&self) {
        *lock_recover(&self.shared.released) = true;
        self.shared.gate.notify_all();
    }

    /// Everything the driver asked of the bus so far.
    #[must_use]
    pub fn log(&self) -> Vec<Request> {
        self.with_world(|world| world.log.clone())
    }

    /// Forgets the log.
    pub fn clear_log(&self) {
        self.with_world(|world| world.log.clear());
    }

    /// The commands the driver sent so far, in plain bytes, in order.
    #[must_use]
    pub fn written(&self) -> Vec<Vec<u8>> {
        self.with_world(|world| {
            world
                .log
                .iter()
                .filter_map(|request| match request {
                    Request::Command(plain, _) => Some(plain.clone()),
                    _ => None,
                })
                .collect()
        })
    }

    /// How many firmware downloads were finished (CPUCS released) on any board.
    #[must_use]
    pub fn downloads(&self) -> usize {
        self.with_world(|world| {
            world
                .log
                .iter()
                .filter(|request| {
                    matches!(request, Request::ControlOut(REQUEST_LOADER, CPUCS, _, data) if data == &CPUCS_RELEASE)
                })
                .count()
        })
    }

    /// The firmware image the board received: the chunks of the download in the order written.
    #[must_use]
    pub fn downloaded_image(&self, key: &BoardKey) -> Vec<u8> {
        self.with_board(key, |board| board.image.clone())
            .unwrap_or_default()
    }

    /// What runs in the board now (`None` also when it is not on the bus).
    #[must_use]
    pub fn firmware(&self, key: &BoardKey) -> Firmware {
        self.settle();
        self.with_board(key, |board| {
            if board.present {
                board.firmware
            } else {
                Firmware::None
            }
        })
        .unwrap_or(Firmware::None)
    }

    /// Brings boards that are due back onto the bus (the virtual time has passed their return).
    fn settle(&self) {
        let now = self.shared.timer.now();
        self.with_world(|world| {
            for board in &mut world.boards {
                if board.returns_at.is_some_and(|at| now >= at) {
                    board.returns_at = None;
                    board.present = true;
                    board.firmware = Firmware::La16fw;
                    board.address = world.next_address;
                    world.next_address = world.next_address.wrapping_add(1).max(2);
                }
            }
        });
    }

    fn record(&self, request: Request) {
        self.with_world(|world| world.log.push(request));
    }

    /// Applies an injected fault for `point`, if there is one. A hang waits for the release.
    fn fault(&self, point: Point) -> Result<(), Error> {
        let fault = self.with_world(|world| {
            let at = world.faults.iter().position(|(p, _, _)| *p == point)?;
            let entry = world.faults.get_mut(at)?;
            if entry.1 > 0 {
                entry.1 = entry.1.saturating_sub(1);
                return None;
            }
            Some(world.faults.remove(at).2)
        });
        match fault {
            None => Ok(()),
            Some(Fault::Panic) => panic!("scripted panic at {point:?}"),
            Some(Fault::Fail(fail)) => Err(fail.build()),
            Some(Fault::Hang) => {
                let mut released = lock_recover(&self.shared.released);
                while !*released {
                    released = match self.shared.gate.wait(released) {
                        Ok(guard) => guard,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                }
                Ok(())
            }
        }
    }
}

impl UsbBackend for RecordedUsb {
    fn list(&self) -> Result<Vec<UsbInfo>, Error> {
        self.record(Request::List);
        self.fault(Point::List)?;
        self.settle();
        self.with_world(|world| {
            if let Some(fail) = &world.list_fail {
                return Err(fail.build());
            }
            Ok(world
                .boards
                .iter()
                .filter(|board| board.present)
                .map(|board| {
                    let (manufacturer, product) = board
                        .strings
                        .clone()
                        .unwrap_or_else(|| board.firmware.strings());
                    UsbInfo {
                        key: board.key.clone(),
                        vendor_id: board.vendor_id,
                        product_id: board.product_id,
                        manufacturer,
                        product,
                        address: board.address,
                        driver: board.driver.clone(),
                    }
                })
                .collect())
        })
    }

    fn open(&self, key: &BoardKey) -> Result<Box<dyn UsbLink>, Error> {
        self.record(Request::Open(key.clone()));
        self.fault(Point::Open)?;
        self.settle();
        let outcome = self.with_board(key, |board| {
            if !board.present {
                return Err(device_error::disconnected(
                    "scripted: the board is not on the bus",
                ));
            }
            match &board.open_fail {
                Some(fail) => Err(fail.build()),
                None => Ok(()),
            }
        });
        match outcome {
            None => Err(device_error::disconnected("scripted: no such board")),
            Some(Err(error)) => Err(error),
            Some(Ok(())) => Ok(Box::new(RecordedLink {
                usb: self.clone(),
                key: key.clone(),
            })),
        }
    }
}

struct RecordedLink {
    usb: RecordedUsb,
    key: BoardKey,
}

impl RecordedLink {
    fn gone(&self) -> bool {
        self.usb.settle();
        !self
            .usb
            .with_board(&self.key, |board| board.present)
            .unwrap_or(false)
    }
}

impl UsbLink for RecordedLink {
    fn control_out(
        &mut self,
        request: u8,
        value: u16,
        index: u16,
        data: &[u8],
        _timeout: Duration,
    ) -> Result<(), Error> {
        self.usb
            .record(Request::ControlOut(request, value, index, data.to_vec()));
        self.usb.fault(Point::ControlOut)?;
        if self.gone() {
            return Err(Fail::Disconnected.build());
        }
        let now = self.usb.shared.timer.now();
        self.usb.with_board(&self.key, |board| {
            if request == REQUEST_LOADER && value != CPUCS {
                // A chunk of the firmware: written at its address (the image starts at 0).
                let at = usize::from(value);
                if board.image.len() < at {
                    board.image.resize(at, 0);
                }
                board.image.truncate(at);
                board.image.extend_from_slice(data);
            } else if request == REQUEST_LOADER && value == CPUCS && data == CPUCS_RELEASE {
                // The reset is released: the board leaves the bus and comes back with the firmware.
                board.present = false;
                board.firmware = Firmware::None;
                board.replies.clear();
                board.returns_at = board
                    .renumerate_after
                    .map(|delay| now.saturating_add(delay));
            }
        });
        Ok(())
    }

    fn command(
        &mut self,
        wire: &[u8],
        reply_len: usize,
        _timeout: Duration,
    ) -> Result<Vec<u8>, Error> {
        let plain = decrypt(wire);
        self.usb.record(Request::Command(plain.clone(), reply_len));
        self.usb.fault(Point::Command)?;
        if self.gone() {
            return Err(Fail::Disconnected.build());
        }
        if wire.len() > COMMAND_PACKET {
            return Err(device_error::transport(format!(
                "scripted: a command of {} bytes does not fit one packet",
                wire.len()
            )));
        }
        // The firmware writes its reply behind any reply nobody read; the host reads the oldest.
        let read = self
            .usb
            .with_board(&self.key, |board| match board.firmware {
                Firmware::None => None,
                Firmware::La16fw | Firmware::Other => {
                    let answer = board.answer(&plain);
                    if !answer.is_empty() {
                        board.replies.push_back(answer);
                    }
                    if reply_len == 0 {
                        Some(Ok(Vec::new()))
                    } else if board.late_replies > 0 {
                        board.late_replies = board.late_replies.saturating_sub(1);
                        Some(Err(()))
                    } else {
                        Some(Ok(board.replies.pop_front().unwrap_or_default()))
                    }
                }
            })
            .flatten();
        let reply = match read {
            None => {
                return Err(device_error::transport(
                    "scripted: no firmware answers on endpoint 1",
                ));
            }
            Some(Err(())) => {
                return Err(device_error::transport(
                    "scripted: the reply to a command got no answer in time",
                ));
            }
            Some(Ok(reply)) => reply,
        };
        if reply_len == 0 {
            return Ok(Vec::new());
        }
        if reply.len() != reply_len {
            return Err(device_error::transport(format!(
                "scripted: the reply has {} bytes, expected {reply_len}",
                reply.len()
            )));
        }
        Ok(encrypt(&reply))
    }

    fn discard_replies(&mut self) -> Result<usize, Error> {
        self.usb.record(Request::DiscardReplies);
        self.usb.fault(Point::Discard)?;
        if self.gone() {
            return Err(Fail::Disconnected.build());
        }
        Ok(self
            .usb
            .with_board(&self.key, |board| {
                let dropped = board.replies.len();
                board.replies.clear();
                dropped
            })
            .unwrap_or(0))
    }

    fn open_stream(&mut self, plan: BufferPlan) -> Result<Box<dyn BulkStream>, Error> {
        self.usb.record(Request::OpenStream(plan));
        self.usb.fault(Point::OpenStream)?;
        if self.gone() {
            return Err(Fail::Disconnected.build());
        }
        let capture = self
            .usb
            .with_board(&self.key, |board| {
                board
                    .captures
                    .pop_front()
                    .or_else(|| board.default_capture.clone())
            })
            .flatten()
            .unwrap_or_default();
        Ok(Box::new(RecordedStream {
            usb: self.usb.clone(),
            stream: capture.stream.into(),
            endless: capture.endless,
            started: false,
            closed: false,
        }))
    }
}

struct RecordedStream {
    usb: RecordedUsb,
    stream: VecDeque<StreamStep>,
    endless: Option<Vec<u8>>,
    started: bool,
    closed: bool,
}

impl RecordedStream {
    /// Whether the start command has been sent since this stream was opened: the log has a
    /// plain `01` after the last `OpenStream`.
    fn start_seen(&self) -> bool {
        self.usb.with_world(|world| {
            let opened = world
                .log
                .iter()
                .rposition(|r| matches!(r, Request::OpenStream(_)));
            opened.is_some_and(|at| {
                world.log.iter().skip(at).any(
                    |r| matches!(r, Request::Command(plain, _) if plain.as_slice() == [CMD_START]),
                )
            })
        })
    }
}

impl BulkStream for RecordedStream {
    fn submit_all(&mut self) -> Result<(), Error> {
        self.usb.record(Request::SubmitAll);
        self.usb.fault(Point::Submit)?;
        Ok(())
    }

    fn wait(&mut self, timeout: Duration) -> StreamEvent {
        if let Err(error) = self.usb.fault(Point::Wait) {
            return StreamEvent::Error(error);
        }
        self.started = self.started || self.start_seen();
        let step = if self.started {
            self.stream
                .pop_front()
                .or_else(|| self.endless.clone().map(StreamStep::Data))
        } else {
            None
        };
        match step {
            Some(StreamStep::Data(bytes)) => StreamEvent::Data(bytes),
            Some(StreamStep::Empty) => StreamEvent::Empty,
            Some(StreamStep::Fail(fail)) => StreamEvent::Error(fail.build()),
            Some(StreamStep::Timeout) | None => {
                self.usb.shared.timer.advance(timeout);
                StreamEvent::Timeout
            }
        }
    }

    fn close(&mut self, _within: Duration) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.usb.record(Request::Close);
        // A fault at `Close` cannot fail the call: a panic or a hang is what is tested.
        let _ = self.usb.fault(Point::Close);
    }
}

/// The CPUCS value that holds the 8051 in reset, for scripts and assertions.
pub const CPUCS_HOLD: [u8; 1] = [0x01];
/// The CPUCS value that releases the reset.
pub const CPUCS_RELEASE: [u8; 1] = [0x00];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::write_register;

    const T: Duration = Duration::from_millis(100);
    const PLAN: BufferPlan = BufferPlan {
        size: 512,
        count: 4,
    };

    fn bus_with(spec: BoardSpec) -> (RecordedUsb, BoardKey) {
        let usb = RecordedUsb::new();
        let key = spec.key.clone();
        usb.plug(spec);
        (usb, key)
    }

    /// Sends a plain command the way the driver does and decrypts the reply.
    fn send(link: &mut dyn UsbLink, plain: &[u8], reply_len: usize) -> Result<Vec<u8>, Error> {
        link.command(&encrypt(plain), reply_len, T)
            .map(|wire| decrypt(&wire))
    }

    #[test]
    fn a_listed_board_shows_the_strings_of_what_runs_in_it() {
        let (usb, _) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        usb.plug(BoardSpec::blank("001", &[2]));
        let list = usb.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].product.as_deref(), Some("Logic 16"));
        assert_eq!(list[1].product, None);
        assert!(list.iter().all(UsbInfo::is_logic16));
        assert_eq!(usb.log(), vec![Request::List]);
    }

    #[test]
    fn the_download_makes_the_board_leave_and_return_with_la16fw() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::Other));
        let mut link = usb.open(&key).unwrap();
        link.control_out(REQUEST_LOADER, CPUCS, 0, &CPUCS_HOLD, T)
            .unwrap();
        link.control_out(REQUEST_LOADER, 0, 0, &[1, 2, 3], T)
            .unwrap();
        link.control_out(REQUEST_LOADER, 3, 0, &[4, 5], T).unwrap();
        link.control_out(REQUEST_LOADER, CPUCS, 0, &CPUCS_RELEASE, T)
            .unwrap();
        assert_eq!(usb.downloaded_image(&key), vec![1, 2, 3, 4, 5]);
        assert_eq!(usb.downloads(), 1);
        assert!(usb.list().unwrap().is_empty(), "the board left the bus");
        usb.timer().advance(Duration::from_millis(509));
        assert!(usb.list().unwrap().is_empty());
        usb.timer().advance(Duration::from_millis(1));
        let back = usb.list().unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].key, key, "the same place");
        assert_eq!(usb.firmware(&key), Firmware::La16fw);
    }

    #[test]
    fn a_board_can_be_scripted_never_to_return() {
        let (usb, key) = bus_with(BoardSpec::blank("001", &[1]));
        usb.renumerate_after(&key, None);
        let mut link = usb.open(&key).unwrap();
        link.control_out(REQUEST_LOADER, CPUCS, 0, &CPUCS_RELEASE, T)
            .unwrap();
        usb.timer().advance(Duration::from_secs(3_600));
        assert!(usb.list().unwrap().is_empty());
    }

    #[test]
    fn opening_can_be_refused_in_every_way_the_driver_distinguishes() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        for (fail, code) in [
            (Fail::AccessDenied, "logic16.access_denied"),
            (
                Fail::DriverMissing(Some("libusb0".to_owned())),
                "logic16.driver_missing",
            ),
            (Fail::InUse, "logic16.in_use"),
            (Fail::Disconnected, "device.disconnected"),
            (Fail::Transport, "device.transport"),
        ] {
            usb.fail_open(&key, Some(fail));
            assert_eq!(usb.open(&key).err().unwrap().code(), code);
        }
        usb.fail_open(&key, None);
        assert!(usb.open(&key).is_ok());
        let other = BoardKey::new("001", [9]);
        assert_eq!(
            usb.open(&other).err().unwrap().code(),
            "device.disconnected"
        );
    }

    #[test]
    fn commands_are_logged_in_plain_bytes_and_answered_as_the_firmware_does() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        usb.set_register0(&key, &[0x41, 0x00]);
        let mut link = usb.open(&key).unwrap();
        assert_eq!(send(&mut *link, &HANDSHAKE, 1).unwrap(), [HANDSHAKE_REPLY]);
        assert_eq!(send(&mut *link, &[0x81, 1, 0], 1).unwrap(), [0x41]);
        assert_eq!(send(&mut *link, &[0x81, 1, 0], 1).unwrap(), [0x00]);
        assert_eq!(
            send(&mut *link, &[0x81, 1, 0], 1).unwrap(),
            [0x00],
            "the last value repeats"
        );
        assert!(
            send(&mut *link, &write_register(15, 4), 0)
                .unwrap()
                .is_empty()
        );
        // A command the script does not know is still logged with its plain bytes.
        assert!(send(&mut *link, &[0x42, 0x13], 0).unwrap().is_empty());
        let written = usb.written();
        assert_eq!(written[0], HANDSHAKE);
        assert_eq!(written[4], [0x80, 1, 15, 4]);
        assert_eq!(written[5], [0x42, 0x13]);
        assert_eq!(usb.log()[1], Request::Command(HANDSHAKE.to_vec(), 1));
    }

    #[test]
    fn a_late_reply_shifts_every_later_reply_until_it_is_dropped() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        usb.set_register0(&key, &[0x41]);
        let mut link = usb.open(&key).unwrap();
        usb.late_replies(&key, 1);
        assert_eq!(
            send(&mut *link, &HANDSHAKE, 1).unwrap_err().code(),
            "device.transport"
        );
        assert_eq!(usb.waiting_replies(&key), 1, "the reply came after all");
        // Without the drain the register read gets the answer to the handshake, as the firmware
        // does.
        assert_eq!(
            send(&mut *link, &[0x81, 1, 0], 1).unwrap(),
            [HANDSHAKE_REPLY]
        );
        assert_eq!(usb.waiting_replies(&key), 1);
        // Dropping what waits puts the replies back in step.
        assert_eq!(link.discard_replies().unwrap(), 1);
        assert_eq!(usb.waiting_replies(&key), 0);
        assert_eq!(send(&mut *link, &[0x81, 1, 0], 1).unwrap(), [0x41]);
        assert_eq!(link.discard_replies().unwrap(), 0);
        // A command without a reply leaves nothing behind; a reply left by hand waits.
        send(&mut *link, &write_register(15, 4), 0).unwrap();
        assert_eq!(usb.waiting_replies(&key), 0);
        usb.leave_reply(&key, &[0x13]);
        assert_eq!(send(&mut *link, &HANDSHAKE, 1).unwrap(), [0x13]);
        assert_eq!(
            usb.log().last(),
            Some(&Request::Command(HANDSHAKE.to_vec(), 1))
        );
        // A reset of the board empties the endpoint.
        link.control_out(REQUEST_LOADER, CPUCS, 0, &CPUCS_RELEASE, T)
            .unwrap();
        assert_eq!(usb.waiting_replies(&key), 0);
    }

    #[test]
    fn a_wrong_reply_a_stall_and_a_blank_board_are_transport_errors() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        usb.set_handshake_reply(&key, &[0xAA, 0x00]);
        let mut link = usb.open(&key).unwrap();
        let error = send(&mut *link, &HANDSHAKE, 1).unwrap_err();
        assert_eq!(error.code(), "device.transport");
        assert!(error.detail().contains("2 bytes, expected 1"));
        usb.set_handshake_reply(&key, &[0x55]);
        assert_eq!(send(&mut *link, &HANDSHAKE, 1).unwrap(), [0x55]);
        usb.inject(Point::Command, Fault::Fail(Fail::Stall));
        assert_eq!(
            send(&mut *link, &[0x02], 0).unwrap_err().code(),
            "device.transport"
        );
        assert!(send(&mut *link, &[0x02], 0).is_ok(), "the stall fires once");
        assert!(
            send(&mut *link, &[0; 65], 0).is_err(),
            "too long for a packet"
        );

        let (usb, key) = bus_with(BoardSpec::blank("001", &[1]));
        let mut link = usb.open(&key).unwrap();
        assert_eq!(
            send(&mut *link, &HANDSHAKE, 1).unwrap_err().code(),
            "device.transport"
        );
    }

    #[test]
    fn the_stream_follows_the_start_command_step_by_step() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        usb.script_capture(
            &key,
            Capture::stream(vec![
                StreamStep::Data(vec![1, 2]),
                StreamStep::Empty,
                StreamStep::Timeout,
                StreamStep::Fail(Fail::Transport),
            ]),
        );
        let mut link = usb.open(&key).unwrap();
        let mut stream = link.open_stream(PLAN).unwrap();
        stream.submit_all().unwrap();
        assert!(
            matches!(stream.wait(T), StreamEvent::Timeout),
            "nothing before the start"
        );
        send(&mut *link, &[CMD_START], 0).unwrap();
        assert!(matches!(stream.wait(T), StreamEvent::Data(d) if d == [1, 2]));
        assert!(matches!(stream.wait(T), StreamEvent::Empty));
        assert!(matches!(stream.wait(T), StreamEvent::Timeout));
        assert!(matches!(stream.wait(T), StreamEvent::Error(e) if e.code() == "device.transport"));
        assert!(
            matches!(stream.wait(T), StreamEvent::Timeout),
            "silent when the script ends"
        );
        stream.close(T);
        stream.close(T);
        let log = usb.log();
        assert_eq!(log.iter().filter(|r| **r == Request::Close).count(), 1);
        let submit = log.iter().position(|r| *r == Request::SubmitAll).unwrap();
        let start = log
            .iter()
            .position(|r| matches!(r, Request::Command(p, _) if p.as_slice() == [CMD_START]))
            .unwrap();
        assert!(submit < start);
    }

    #[test]
    fn waiting_without_data_moves_the_virtual_clock_by_the_wait() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        let mut link = usb.open(&key).unwrap();
        let mut stream = link.open_stream(PLAN).unwrap();
        let before = usb.timer().now();
        let _ = stream.wait(Duration::from_millis(40));
        assert_eq!(usb.timer().now() - before, Duration::from_millis(40));
    }

    #[test]
    fn an_unplugged_board_gives_disconnected() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        let mut link = usb.open(&key).unwrap();
        usb.unplug(&key);
        assert_eq!(
            send(&mut *link, &HANDSHAKE, 1).unwrap_err().code(),
            "device.disconnected"
        );
        assert_eq!(
            link.open_stream(PLAN).err().unwrap().code(),
            "device.disconnected"
        );
    }

    #[test]
    fn faults_fire_once_at_the_chosen_point() {
        let (usb, key) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        usb.inject(Point::List, Fault::Fail(Fail::Transport));
        assert_eq!(usb.list().err().unwrap().code(), "device.transport");
        assert!(usb.list().is_ok(), "once");
        usb.inject(Point::Open, Fault::Panic);
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| usb.open(&key)));
        assert!(caught.is_err());
        assert!(usb.open(&key).is_ok());
    }

    #[test]
    fn a_hang_lasts_until_it_is_released() {
        let (usb, _) = bus_with(BoardSpec::running("001", &[1], Firmware::La16fw));
        usb.inject(Point::List, Fault::Hang);
        let handle = {
            let usb = usb.clone();
            std::thread::spawn(move || usb.list().map(|l| l.len()))
        };
        std::thread::sleep(Duration::from_millis(50));
        assert!(!handle.is_finished(), "still hanging");
        usb.release();
        assert_eq!(handle.join().unwrap().unwrap(), 1);
    }

    #[test]
    fn a_stepped_clock_makes_sleep_wait_until_the_test_moves_the_time() {
        let timer = Arc::new(ManualTimer::stepped());
        let sleeper = {
            let timer = Arc::clone(&timer);
            std::thread::spawn(move || {
                timer.sleep(Duration::from_millis(300));
                timer.now()
            })
        };
        std::thread::sleep(Duration::from_millis(60));
        assert!(!sleeper.is_finished(), "still asleep: no time has passed");
        timer.advance(Duration::from_millis(299));
        std::thread::sleep(Duration::from_millis(60));
        assert!(!sleeper.is_finished(), "one millisecond short");
        timer.advance(Duration::from_millis(1));
        assert_eq!(sleeper.join().unwrap(), Duration::from_millis(300));
        let free = ManualTimer::new();
        free.sleep(Duration::from_secs(5));
        assert_eq!(free.now(), Duration::from_secs(5));
    }

    #[test]
    fn samples_pack_into_the_stream_the_unpacker_reads_back() {
        let samples: Vec<u16> = (0..40_u16).map(|i| i.wrapping_mul(0x9E37)).collect();
        for mask in [0xFFFF_u16, 0x0001, 0x8421, 0x0007] {
            let bytes = stream_from_samples(&samples, mask);
            let enabled = mask.count_ones() as usize;
            assert_eq!(
                bytes.len(),
                3 * enabled * 2,
                "three rounds, the last padded"
            );
            let mut unpacker = crate::unpack::Unpacker::new(mask);
            let mut out = Vec::new();
            for step in steps_from_bytes(&bytes, 7) {
                let StreamStep::Data(part) = step else {
                    panic!("only data steps")
                };
                assert_eq!(part.len() % 2, 0);
                unpacker.push(&part, &mut out).unwrap();
            }
            assert_eq!(out.len(), 48);
            for (got, want) in out.iter().zip(&samples) {
                assert_eq!(*got, u32::from(want & mask));
            }
            assert!(out[40..].iter().all(|s| *s == 0), "the padding");
        }
    }
}
