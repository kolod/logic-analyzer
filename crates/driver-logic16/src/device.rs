//! One open board used by one acquisition: start, read and stop.
//!
//! The device follows the behaviour contract
//! (`specs/012-driver-logic16-clone/contracts/driver-behaviour.md`): `start` checks the channel
//! limit, sends the setup commands, submits the transfers and only then starts the board; `read`
//! waits at most 40 ms, unpacks the stream into sample words and honours the set length; `stop`
//! aborts the board and cancels the transfers.

use std::sync::Arc;
use std::time::Duration;

use la_core::Error;
use la_devices::error as device_error;
use la_devices::{AppliedConfig, Device, DeviceDescriptor, ReadOutcome, ResolvedConfig};

use crate::error;
use crate::protocol::{
    COMMAND_TIMEOUT, FIRST_DATA_TIMEOUT, HANDSHAKE, HANDSHAKE_REPLY, MAX_RATES, READ_WAIT, REG_ID,
    REGISTER0_READS, SILENCE_FLOOR, STOP_WAIT, buffer_plan, channel_limit_ok, decrypt, encrypt,
    read_register, register0_supported, setup_commands, start_commands, stop_commands,
};
use crate::unpack::Unpacker;
use crate::usb::{BulkStream, StreamEvent, Timer, UsbLink};

/// Sends one plain command (encrypted on the way) and returns the plain reply of `reply_len`
/// bytes (decrypted). Before a command with a reply, a reply left over from an earlier command
/// is dropped, so that it is never taken for this one (research R14).
///
/// # Errors
///
/// The typed error of the link.
pub(crate) fn send(
    link: &mut dyn UsbLink,
    plain: &[u8],
    reply_len: usize,
) -> Result<Vec<u8>, Error> {
    if reply_len > 0 {
        match link.discard_replies() {
            Ok(0) => {}
            Ok(dropped) => tracing::warn!(
                target: "la_driver_logic16",
                dropped,
                "replies of earlier commands were waiting and were dropped"
            ),
            Err(error) if error.code() == device_error::DISCONNECTED => return Err(error),
            // The command itself says what is wrong with the endpoint.
            Err(error) => tracing::debug!(
                target: "la_driver_logic16",
                error = %error,
                "the reply endpoint could not be emptied"
            ),
        }
    }
    link.command(&encrypt(plain), reply_len, COMMAND_TIMEOUT)
        .map(|wire| decrypt(&wire))
}

/// The handshake: the firmware must answer `0xAA`.
///
/// # Errors
///
/// `logic16.no_answer` for another answer or a failed exchange (with what happened in the
/// detail); `device.disconnected` when the board is gone.
pub(crate) fn handshake(link: &mut dyn UsbLink) -> Result<(), Error> {
    match send(link, &HANDSHAKE, 1) {
        Ok(reply) if reply.as_slice() == [HANDSHAKE_REPLY] => Ok(()),
        Ok(reply) => Err(error::no_answer(format!(
            "the handshake 7d 55 was answered with {reply:02x?}, expected [aa]"
        ))),
        Err(error) if error.code() == device_error::DISCONNECTED => Err(error),
        Err(error) => Err(error::no_answer(format!(
            "the handshake 7d 55 got no valid answer: {}",
            error.detail()
        ))),
    }
}

/// The check after preparation: the handshake, then register 0 up to three times; one value of
/// `0x40` or `0x41` passes (research R1).
///
/// # Errors
///
/// The error of [`handshake`]; `logic16.unsupported_board` when no read gives a supported value;
/// `logic16.no_answer` when no read gives an answer at all.
pub(crate) fn check_board(link: &mut dyn UsbLink) -> Result<(), Error> {
    handshake(link)?;
    let mut last = None;
    let mut failure = None;
    for _ in 0..REGISTER0_READS {
        match send(link, &read_register(REG_ID), 1) {
            Ok(reply) => match reply.first() {
                Some(&value) if register0_supported(value) => {
                    tracing::info!(
                        target: "la_driver_logic16",
                        register0 = value,
                        "the board answered as the supported variant"
                    );
                    return Ok(());
                }
                Some(&value) => last = Some(value),
                None => {}
            },
            Err(error) if error.code() == device_error::DISCONNECTED => return Err(error),
            Err(error) => failure = Some(error),
        }
    }
    match (last, failure) {
        (Some(value), _) => Err(error::unsupported_board(value)),
        (None, Some(error)) => Err(error::no_answer(format!(
            "register 0 could not be read: {}",
            error.detail()
        ))),
        (None, None) => Err(error::no_answer("register 0 gave no value".to_owned())),
    }
}

/// The state of one capture.
struct Run {
    stream: Box<dyn BulkStream>,
    unpacker: Unpacker,
    /// The set length, if any.
    requested: Option<u64>,
    /// Samples handed to the engine so far.
    received: u64,
    /// Samples of the last transfer not yet handed out.
    pending: Vec<u32>,
    /// How many of `pending` have been handed out.
    taken: usize,
    /// The set length was reached: the next `read` says `Finished`.
    complete: bool,
    /// When the start command was sent (the provider's timer).
    started_at: Duration,
    /// When bytes last arrived; `None` until the first transfer with data.
    last_data: Option<Duration>,
    /// How long the stream may be silent after data came before it counts as stopped.
    silence_limit: Duration,
    /// The loss at the end of a set-length capture was reported; the next `read` fails.
    lost_reported: bool,
}

/// An open board.
pub(crate) struct Logic16Device {
    descriptor: DeviceDescriptor,
    link: Box<dyn UsbLink>,
    timer: Arc<dyn Timer>,
    run: Option<Run>,
}

impl Logic16Device {
    pub(crate) fn new(
        descriptor: DeviceDescriptor,
        link: Box<dyn UsbLink>,
        timer: Arc<dyn Timer>,
    ) -> Self {
        Self {
            descriptor,
            link,
            timer,
            run: None,
        }
    }

    /// Ends the capture in progress: aborts the board and cancels the transfers. Safe to call
    /// with no capture.
    fn end_run(&mut self) {
        let Some(mut run) = self.run.take() else {
            return;
        };
        self.stop_board();
        run.stream.close(STOP_WAIT);
    }

    /// The stop commands; a failure is only logged (the next capture aborts first anyway).
    fn stop_board(&mut self) {
        for command in stop_commands() {
            if let Err(error) = send(&mut *self.link, &command, 0) {
                tracing::warn!(
                    target: "la_driver_logic16",
                    code = error.code(),
                    detail = error.detail(),
                    "the stop command did not reach the board"
                );
                return;
            }
        }
    }

    fn send_all(&mut self, commands: &[Vec<u8>]) -> Result<(), Error> {
        for command in commands {
            send(&mut *self.link, command, 0)?;
        }
        Ok(())
    }
}

/// The configuration error for `enabled` channels at `rate` over the board's limit, saying what
/// makes it valid.
fn over_the_limit(enabled: usize, rate: u64) -> Error {
    let highest = MAX_RATES
        .iter()
        .find(|(up_to, _)| usize::from(*up_to) >= enabled)
        .map(|(_, rate)| *rate);
    device_error::unsupported_sample_rate(
        rate,
        &format!(
            "at most 300 MHz in all (enabled channels times the rate); with {enabled} channels \
             choose a lower rate, or enable fewer channels"
        ),
        highest,
    )
}

impl Device for Logic16Device {
    fn descriptor(&self) -> &DeviceDescriptor {
        &self.descriptor
    }

    fn start(&mut self, config: &ResolvedConfig) -> Result<AppliedConfig, Error> {
        if self.run.is_some() {
            return Err(device_error::invalid_state(
                "the board is already capturing".to_owned(),
            ));
        }
        let rate = config.sample_rate_hz();
        let channels = config.enabled_channels();
        let enabled = channels.count();
        if enabled > 0 && !channel_limit_ok(enabled, rate) {
            return Err(over_the_limit(enabled, rate));
        }
        let mask = u16::try_from(channels.to_u32()).map_err(|_| {
            device_error::invalid_channel("a channel above 15 is enabled".to_owned())
        })?;
        let plan = buffer_plan(enabled, rate)?;
        let setup = setup_commands(rate, mask)?;
        self.send_all(&setup)?;
        let mut stream = self.link.open_stream(plan)?;
        // Every failure from here on stops the board and closes the stream.
        let begun = stream
            .submit_all()
            .and_then(|()| self.send_all(&start_commands()));
        if let Err(error) = begun {
            self.stop_board();
            stream.close(STOP_WAIT);
            return Err(error);
        }
        tracing::info!(
            target: "la_driver_logic16",
            rate,
            enabled,
            buffer = plan.size,
            buffers = plan.count,
            "the capture started"
        );
        self.run = Some(Run {
            stream,
            unpacker: Unpacker::new(mask),
            requested: config.capture_length(),
            received: 0,
            pending: Vec::new(),
            taken: 0,
            complete: false,
            started_at: self.timer.now(),
            last_data: None,
            silence_limit: silence_limit(plan.size, enabled, rate),
            lost_reported: false,
        });
        Ok(AppliedConfig::new(rate))
    }

    fn read(&mut self, max_samples: usize, out: &mut Vec<u32>) -> Result<ReadOutcome, Error> {
        let Some(run) = self.run.as_mut() else {
            return Err(device_error::invalid_state(
                "the board is not capturing".to_owned(),
            ));
        };
        if run.complete {
            return Ok(ReadOutcome::Finished);
        }
        if run.lost_reported {
            return Err(stream_error(run, self.timer.now()));
        }
        if max_samples == 0 {
            return Ok(ReadOutcome::Idle);
        }
        if run.taken >= run.pending.len() {
            match run.stream.wait(READ_WAIT) {
                StreamEvent::Data(bytes) => {
                    run.pending.clear();
                    run.taken = 0;
                    run.unpacker.push(&bytes, &mut run.pending)?;
                    run.last_data = Some(self.timer.now());
                }
                StreamEvent::Empty | StreamEvent::Timeout => {
                    return silence(run, self.timer.now());
                }
                StreamEvent::Error(error) => return Err(error),
            }
        }
        let available = run.pending.len().saturating_sub(run.taken);
        let allowed = run
            .requested
            .map_or(u64::MAX, |length| length.saturating_sub(run.received));
        let take = available
            .min(max_samples)
            .min(usize::try_from(allowed).unwrap_or(usize::MAX));
        let end = run.taken.saturating_add(take);
        if let Some(samples) = run.pending.get(run.taken..end) {
            out.extend_from_slice(samples);
        }
        run.taken = end;
        run.received = run
            .received
            .saturating_add(u64::try_from(take).unwrap_or(u64::MAX));
        if run.requested.is_some_and(|length| run.received >= length) {
            run.complete = true;
        }
        if take == 0 {
            return Ok(ReadOutcome::Idle);
        }
        Ok(ReadOutcome::Samples)
    }

    fn stop(&mut self) -> Result<(), Error> {
        self.end_run();
        Ok(())
    }
}

impl Drop for Logic16Device {
    fn drop(&mut self) {
        // A panic here, while another one unwinds, would abort the whole process: contain it.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.end_run()));
    }
}

/// How long a stream that has delivered data may be silent: the larger of 2 s and four transfer
/// periods (a period is the time the board needs to fill one buffer at `enabled × rate / 8`
/// bytes a second).
fn silence_limit(buffer_size: usize, enabled: usize, rate: u64) -> Duration {
    let size = u64::try_from(buffer_size).unwrap_or(u64::MAX);
    let bits_per_second = u64::try_from(enabled)
        .unwrap_or(1)
        .saturating_mul(rate)
        .max(1);
    let period_ns = u128::from(size)
        .saturating_mul(8_000_000_000)
        .checked_div(u128::from(bits_per_second))
        .and_then(|ns| u64::try_from(ns).ok())
        .unwrap_or(0);
    SILENCE_FLOOR.max(Duration::from_nanos(period_ns.saturating_mul(4)))
}

/// Nothing came in this wait: `Idle` while the silence is within the limit, otherwise the end of
/// the stream. For a capture of a set length the missing samples are reported as lost first.
fn silence(run: &mut Run, now: Duration) -> Result<ReadOutcome, Error> {
    let since = run.last_data.unwrap_or(run.started_at);
    let limit = if run.last_data.is_some() {
        run.silence_limit
    } else {
        FIRST_DATA_TIMEOUT
    };
    if now.saturating_sub(since) < limit {
        return Ok(ReadOutcome::Idle);
    }
    if run.last_data.is_none() {
        return Err(stream_error(run, now));
    }
    match run.requested {
        Some(length) if length > run.received => {
            run.lost_reported = true;
            Ok(ReadOutcome::Lost(length.saturating_sub(run.received)))
        }
        _ => Err(stream_error(run, now)),
    }
}

/// The error of a stream that ended without the board being unplugged.
fn stream_error(run: &Run, now: Duration) -> Error {
    if run.last_data.is_none() {
        let waited = now.saturating_sub(run.started_at);
        error::no_data(u64::try_from(waited.as_millis()).unwrap_or(u64::MAX))
    } else {
        error::stream_stopped(run.received, run.requested)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_silence_limit_is_at_least_2_s_and_four_periods() {
        // 3 x 100 MHz: 37.5 MB/s, a buffer of 375,296 bytes fills in about 10 ms.
        assert_eq!(silence_limit(375_296, 3, 100_000_000), SILENCE_FLOOR);
        // 1 x 500 kHz: 62,500 B/s, 1,024 bytes fill in 16.384 ms.
        assert_eq!(silence_limit(1_024, 1, 500_000), SILENCE_FLOOR);
        // A buffer far larger than the rate: four periods win.
        assert_eq!(
            silence_limit(62_500, 1, 500_000),
            Duration::from_secs(4),
            "62,500 bytes at 62,500 B/s is 1 s"
        );
        assert_eq!(silence_limit(0, 0, 0), SILENCE_FLOOR);
    }

    #[test]
    fn the_limit_error_says_how_to_make_the_configuration_valid() {
        let error = over_the_limit(4, 100_000_000);
        assert_eq!(error.code(), "device.unsupported_sample_rate");
        assert!(
            error.detail().contains("fewer channels"),
            "{}",
            error.detail()
        );
        assert!(error.detail().contains("lower rate"), "{}", error.detail());
    }
}
