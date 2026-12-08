//! The wire protocol of the board: constants, the command cipher, rates and commands.
//!
//! Everything here is pure (no I/O) and written from
//! `specs/012-driver-logic16-clone/contracts/usb-protocol.md`. The functions are total: they return
//! typed errors for any input and never panic.

use std::time::Duration;

use la_core::Error;
use la_devices::error as device_error;

/// USB vendor ID of the board (before and after the firmware is loaded).
pub const VENDOR_ID: u16 = 0x21a9;
/// USB product ID of the board.
pub const PRODUCT_ID: u16 = 0x1001;

/// The interface that carries the commands and the stream.
pub const INTERFACE: u8 = 0;
/// The bulk OUT endpoint of the commands.
pub const ENDPOINT_COMMAND: u8 = 0x01;
/// The bulk IN endpoint of the replies to commands.
pub const ENDPOINT_REPLY: u8 = 0x81;
/// The bulk IN endpoint of the samples.
pub const ENDPOINT_SAMPLES: u8 = 0x82;
/// The size of one packet of the reply endpoint, and the most bytes of one command.
pub const COMMAND_PACKET: usize = 64;

/// Vendor request of the chip's own loader: writes memory (the firmware) and the CPUCS register.
pub const REQUEST_LOADER: u8 = 0xA0;
/// The CPUCS register: bit 0 holds the 8051 in reset.
pub const CPUCS: u16 = 0xE600;
/// The most bytes of the firmware image: the program memory the image is linked for.
pub const MAX_IMAGE: usize = 16_384;

/// Command: start the acquisition.
pub const CMD_START: u8 = 0x01;
/// Command: abort the acquisition.
pub const CMD_ABORT: u8 = 0x02;
/// Command: write FPGA registers (`80 <n> <reg> <val> …`).
pub const CMD_WRITE_REGISTERS: u8 = 0x80;
/// Command: read FPGA registers (`81 <n> <reg> …`, `n` bytes back).
pub const CMD_READ_REGISTERS: u8 = 0x81;
/// The handshake after preparation: abort, and answer `0x55 ^ 0xFF`.
pub const HANDSHAKE: [u8; 2] = [0x7D, 0x55];
/// The answer to [`HANDSHAKE`].
pub const HANDSHAKE_REPLY: u8 = 0xAA;

/// FPGA register 0: read only, tells the supported board.
pub const REG_ID: u8 = 0;
/// FPGA register: enabled channels 0 to 7.
pub const REG_CHANNELS_LOW: u8 = 1;
/// FPGA register: the base clock.
pub const REG_MODE: u8 = 4;
/// FPGA register: enabled channels 8 to 15.
pub const REG_CHANNELS_HIGH: u8 = 6;
/// FPGA register: base clock / rate − 1.
pub const REG_DIVISOR: u8 = 11;
/// FPGA register: state of the acquisition.
pub const REG_STATUS_CONTROL: u8 = 15;

/// STATUS_CONTROL: idle.
pub const STATUS_IDLE: u8 = 0x00;
/// STATUS_CONTROL: armed.
pub const STATUS_ARMED: u8 = 0x04;
/// STATUS_CONTROL bit: latch the settings.
pub const STATUS_UPDATE: u8 = 0x08;
/// STATUS_CONTROL bit: running.
pub const STATUS_RUNNING: u8 = 0x20;
/// MODE: the 100 MHz base clock.
pub const MODE_100_MHZ: u8 = 0x00;
/// MODE: the 160 MHz base clock.
pub const MODE_160_MHZ: u8 = 0x04;

/// The channels of the board.
pub const CHANNELS: u8 = 16;
/// The most of enabled channels × rate the board streams, in hertz.
pub const CHANNEL_RATE_LIMIT: u64 = 300_000_000;
/// How many times register 0 is read before the board is refused.
pub const REGISTER0_READS: usize = 3;

/// Timeout of a command and of its reply.
pub const COMMAND_TIMEOUT: Duration = Duration::from_millis(500);
/// How long each read waits that drops a reply left over from an earlier command (research R14).
pub const DISCARD_WAIT: Duration = Duration::from_millis(5);
/// At most this many left-over replies are dropped before a command; the firmware keeps at most
/// one in the endpoint and one waiting behind it, so more means the endpoint is not the problem.
pub const DISCARD_MAX: usize = 8;
/// Timeout of each chunk of the firmware download.
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_millis(500);
/// The most bytes of one firmware download request.
pub const DOWNLOAD_CHUNK: usize = 4096;
/// How long one `read` waits for a completed transfer (the contract allows 50 ms).
pub const READ_WAIT: Duration = Duration::from_millis(40);
/// How long `stop` waits for the cancelled transfers.
pub const STOP_WAIT: Duration = Duration::from_millis(500);
/// No data at all within this time of the start: `logic16.no_data`.
pub const FIRST_DATA_TIMEOUT: Duration = Duration::from_secs(2);
/// The least silence that ends a stream that had started: `logic16.stream_stopped`.
pub const SILENCE_FLOOR: Duration = Duration::from_secs(2);
/// After the download the board needs at least this long to leave the bus.
pub const RENUMERATION_HEAD_START: Duration = Duration::from_millis(300);
/// How often the bus is polled for the board to come back.
pub const RENUMERATION_POLL: Duration = Duration::from_millis(100);
/// How long the board may take to come back before `logic16.not_renumerated`.
pub const RENUMERATION_LIMIT: Duration = Duration::from_secs(5);
/// A failed board stays listed this long after it left the bus during its preparation.
pub const FAILED_LISTING: Duration = Duration::from_secs(30);

/// The sample rates the board runs, in hertz, exactly.
pub const SAMPLE_RATES: [u64; 16] = [
    500_000,
    1_000_000,
    2_000_000,
    4_000_000,
    5_000_000,
    8_000_000,
    10_000_000,
    12_500_000,
    16_000_000,
    20_000_000,
    25_000_000,
    32_000_000,
    40_000_000,
    50_000_000,
    80_000_000,
    100_000_000,
];

/// The highest listed rate by enabled channel count: `(up to this many channels, rate)`, from
/// enabled × rate ≤ [`CHANNEL_RATE_LIMIT`].
pub const MAX_RATES: [(u8, u64); 7] = [
    (3, 100_000_000),
    (6, 50_000_000),
    (7, 40_000_000),
    (9, 32_000_000),
    (12, 25_000_000),
    (15, 20_000_000),
    (16, 16_000_000),
];

const BASE_100_MHZ: u64 = 100_000_000;
const BASE_160_MHZ: u64 = 160_000_000;
const MAX_DIVISOR: u64 = 256;
const CIPHER_START: (u8, u8) = (0x9B, 0x54);

/// Encrypts one command for the wire; the state restarts for each message.
#[must_use]
pub fn encrypt(plain: &[u8]) -> Vec<u8> {
    let (mut s1, mut s2) = CIPHER_START;
    plain
        .iter()
        .map(|&v| {
            let t = ((v ^ s2 ^ 0x2B).wrapping_sub(0x05) ^ 0x35).wrapping_sub(0x39);
            let t = ((t ^ s1 ^ 0x5A).wrapping_sub(0xB0) ^ 0x38).wrapping_sub(0x45);
            s1 = v;
            s2 = t;
            t
        })
        .collect()
}

/// Decrypts one reply from the wire; the state restarts for each message.
#[must_use]
pub fn decrypt(wire: &[u8]) -> Vec<u8> {
    let (mut s1, mut s2) = CIPHER_START;
    wire.iter()
        .map(|&v| {
            let t = ((v.wrapping_add(0x45) ^ 0x38).wrapping_add(0xB0)) ^ 0x5A ^ s1;
            let t = ((t.wrapping_add(0x39) ^ 0x35).wrapping_add(0x05)) ^ 0x2B ^ s2;
            s1 = t;
            s2 = v;
            t
        })
        .collect()
}

fn unlisted(rate: u64) -> Error {
    device_error::unsupported_sample_rate(rate, "the rates in the capabilities of the board", None)
}

/// The MODE value and the divisor register for a listed `rate`: the 100 MHz base when it divides
/// cleanly into at most 256 steps, else the 160 MHz base under the same rule.
///
/// # Errors
///
/// `device.unsupported_sample_rate` for a rate that is not in [`SAMPLE_RATES`].
pub fn rate_setting(rate: u64) -> Result<(u8, u8), Error> {
    if !SAMPLE_RATES.contains(&rate) {
        return Err(unlisted(rate));
    }
    let divisor_for = |base: u64| -> Option<u8> {
        if base.checked_rem(rate)? != 0 {
            return None;
        }
        let quotient = base.checked_div(rate)?;
        if quotient > MAX_DIVISOR {
            return None;
        }
        u8::try_from(quotient.checked_sub(1)?).ok()
    };
    if let Some(divisor) = divisor_for(BASE_100_MHZ) {
        return Ok((MODE_100_MHZ, divisor));
    }
    divisor_for(BASE_160_MHZ)
        .map(|divisor| (MODE_160_MHZ, divisor))
        .ok_or_else(|| unlisted(rate))
}

/// The plain command that writes `value` into FPGA register `register`.
#[must_use]
pub fn write_register(register: u8, value: u8) -> Vec<u8> {
    vec![CMD_WRITE_REGISTERS, 1, register, value]
}

/// The plain command that reads FPGA register `register` (one byte back).
#[must_use]
pub fn read_register(register: u8) -> Vec<u8> {
    vec![CMD_READ_REGISTERS, 1, register]
}

/// The plain commands that prepare a capture at `rate` of the channels in `mask` (bit `c` =
/// channel `c`), in the order of the contract.
///
/// # Errors
///
/// `device.unsupported_sample_rate` for an unlisted rate; `device.invalid_channel` when no
/// channel is enabled.
pub fn setup_commands(rate: u64, mask: u16) -> Result<Vec<Vec<u8>>, Error> {
    let (mode, divisor) = rate_setting(rate)?;
    if mask == 0 {
        return Err(device_error::invalid_channel(
            "no channel is enabled".to_owned(),
        ));
    }
    let [low, high] = mask.to_le_bytes();
    Ok(vec![
        vec![CMD_ABORT],
        write_register(REG_STATUS_CONTROL, STATUS_ARMED),
        write_register(REG_MODE, mode),
        write_register(REG_DIVISOR, divisor),
        write_register(REG_CHANNELS_LOW, low),
        write_register(REG_CHANNELS_HIGH, high),
        write_register(REG_STATUS_CONTROL, STATUS_ARMED | STATUS_UPDATE),
        write_register(REG_STATUS_CONTROL, STATUS_ARMED),
    ])
}

/// The plain commands that start the capture, sent after every transfer is submitted.
#[must_use]
pub fn start_commands() -> Vec<Vec<u8>> {
    vec![
        vec![CMD_START],
        write_register(REG_STATUS_CONTROL, STATUS_ARMED | STATUS_RUNNING),
    ]
}

/// The plain commands that stop the capture.
#[must_use]
pub fn stop_commands() -> Vec<Vec<u8>> {
    vec![
        vec![CMD_ABORT],
        write_register(REG_STATUS_CONTROL, STATUS_IDLE),
    ]
}

/// Whether `enabled` channels (1 to 16) at `rate` stay within the board's limit.
#[must_use]
pub fn channel_limit_ok(enabled: usize, rate: u64) -> bool {
    if enabled == 0 || enabled > usize::from(CHANNELS) {
        return false;
    }
    u64::try_from(enabled)
        .ok()
        .and_then(|count| count.checked_mul(rate))
        .is_some_and(|total| total <= CHANNEL_RATE_LIMIT)
}

/// Whether register 0 reads as on a supported board (`0x40` or `0x41`).
#[must_use]
pub fn register0_supported(value: u8) -> bool {
    value & 0xFE == 0x40
}

/// The transfers of one capture: the size of each buffer and how many are in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferPlan {
    /// Bytes of one buffer: 10 ms of the stream rounded up to a multiple of 512 (at least 512).
    pub size: usize,
    /// Buffers in flight: 500 ms of the stream divided by the size, from 4 to 32.
    pub count: usize,
}

/// The buffer plan for `enabled` channels (1 to 16) at `rate`.
///
/// # Errors
///
/// `device.unsupported_sample_rate` for an unlisted rate; `device.invalid_channel` for a channel
/// count out of range.
pub fn buffer_plan(enabled: usize, rate: u64) -> Result<BufferPlan, Error> {
    if !SAMPLE_RATES.contains(&rate) {
        return Err(unlisted(rate));
    }
    if enabled == 0 || enabled > usize::from(CHANNELS) {
        return Err(device_error::invalid_channel(format!(
            "{enabled} channels enabled; the board has 1 to {CHANNELS}"
        )));
    }
    // Two bytes per 16 samples of each enabled channel: enabled × rate / 8 bytes per second.
    let per_second = u64::try_from(enabled)
        .ok()
        .and_then(|count| count.checked_mul(rate))
        .and_then(|bits| bits.checked_div(8))
        .unwrap_or(0);
    let ten_ms = per_second.div_ceil(100);
    let size = ten_ms.div_ceil(512).max(1).checked_mul(512).unwrap_or(512);
    let count = per_second
        .checked_div(2)
        .and_then(|bytes| bytes.checked_div(size))
        .unwrap_or(0)
        .clamp(4, 32);
    Ok(BufferPlan {
        size: usize::try_from(size).unwrap_or(512),
        count: usize::try_from(count).unwrap_or(4),
    })
}
