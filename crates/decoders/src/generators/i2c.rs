//! The generator of the I2C decoder (`specs/008-i2c-decoder-generator/contracts/i2c-generator.md`).
//!
//! A pure function of the position, so any way of asking for the samples gives the same signal.
//! Time is divided into **frames** of one fixed length; frame `k` holds one transaction whose content
//! is drawn from the seed and `k`. A frame is
//!
//! ```text
//! lead-in (64 samples, both lines high) | start (12) | bytes of 9 slots of 16 samples each
//!   [ | repeated start (24) | bytes ] | stop (12) | idle
//! ```
//!
//! In a bit slot SCL is low for samples 0..4, high for 4..12 and low for 12..16. SDA takes the bit in the
//! sample where SCL falls (sample 12 of the slot before) and holds it for 16 samples, so the data is
//! stable around the rising edge of SCL, which is where the decoder reads. A start, a repeated start
//! and a stop put the edge of SDA 8 samples from an edge of SCL.
//!
//! With `errors` on, about one frame in `error_rate` carries a planted error: the address is not
//! acknowledged, a written byte is not acknowledged, or the transaction is cut short by a stop in the
//! middle of a byte. With `startup` on, a start-up precedes frame 0: both lines low, then noise whose
//! highs are shorter than a bus period, which the decoder must ignore without a trace.

// Everything here is arithmetic on values clamped when the parameters are made (at most 9 bytes of 9
// slots of 16 samples in a frame) and on positions that are saturated or divided by a constant
// frame length greater than zero; `sample` runs for every sample of a capture, so the plain
// operators are kept.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use std::sync::Arc;

use la_devices::SignalSource;

use super::clocked_bits::{instance_seed, mix};
use super::composite::Claim;
use crate::decoders::i2c::items::{self, Event};
use crate::decoders::i2c::period::Period;
use crate::model::Item;
use crate::setup::Setup;

/// Samples in one SCL period.
pub const SAMPLES_PER_BIT: u64 = 16;
/// Samples with both lines high at the beginning of a frame (more than any bus period found).
pub const LEAD_IN: u64 = 64;
/// Samples of idle bus after the stop of a frame.
pub const TAIL: u64 = 32;
/// The most data bytes in a transaction.
pub const MAX_BYTES_LIMIT: u64 = 6;
/// The generator option: the most data bytes in a transaction.
pub const OPTION_MAX_BYTES: &str = "max_bytes";
/// The generator option: 1 plants errors (the key the application edits).
pub const OPTION_ERRORS: &str = "errors";
/// The generator option: about one transaction in this many has an error (the key the application
/// edits).
pub const OPTION_ERROR_RATE: &str = "error_rate";
/// The generator option: 1 uses 10-bit addresses.
pub const OPTION_TEN_BIT: &str = "ten_bit";
/// The generator option: 1 puts a start-up before the first frame.
pub const OPTION_STARTUP: &str = "startup";
/// The rate of errors when none is given.
pub const DEFAULT_ERROR_RATE: i64 = 8;

const SLOT: u64 = SAMPLES_PER_BIT;
const BYTE: u64 = 9 * SLOT;
/// A start: SDA falls with SCL high, SCL falls 8 samples later (and SDA takes the first bit), 4 more
/// samples of low before the clock pulse of the first bit.
const START: u64 = 12;
/// A repeated start: SDA high with SCL low (4), SCL high (8), SDA low with SCL high (8), SCL low and the
/// first bit set (4).
const RESTART: u64 = 24;
/// A stop: SDA low with SCL low (4), SCL high with SDA low (8), then SDA rises.
const STOP: u64 = 12;

/// An error the generator planted, with where the decoder must report it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantedError {
    /// The address was not acknowledged; `at` is the rising edge of SCL of the acknowledge bit.
    AddressNak {
        /// The position of the acknowledge bit.
        at: u64,
    },
    /// A written byte was not acknowledged; `at` as above.
    DataNak {
        /// The position of the acknowledge bit.
        at: u64,
    },
    /// A byte was cut short by a stop: from its first bit to the stop.
    ByteCut {
        /// The rising edge of SCL of the first bit that was read.
        start: u64,
        /// The position of the stop.
        end: u64,
    },
}

impl PlantedError {
    /// Where the error begins, for sorting.
    #[must_use]
    pub fn position(&self) -> u64 {
        match self {
            Self::AddressNak { at } | Self::DataNak { at } => *at,
            Self::ByteCut { start, .. } => *start,
        }
    }
}

/// The parameters of a generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    scl: u8,
    sda: u8,
    max_bytes: u64,
    errors: bool,
    error_rate: u64,
    startup: bool,
    ten_bit: bool,
    seed: u64,
}

/// What a byte of a transaction is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Role {
    /// A data byte.
    #[default]
    Data,
    /// A 7-bit address with the direction bit.
    Address,
    /// The first byte of a 10-bit address, written.
    Header,
    /// The second byte of a 10-bit address.
    Low,
    /// The first byte of a 10-bit address again, in the read part after a repeated start.
    ReadHeader,
}

/// One byte of a transaction as it is put on the bus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Byte {
    /// The eight bits as sent (an address byte includes the direction bit).
    value: u8,
    /// The ninth bit is high (not acknowledged).
    nak: bool,
    /// What the byte is.
    role: Role,
    /// The direction of the part the byte belongs to.
    read: bool,
}

impl Byte {
    /// A byte that belongs to an address.
    fn is_address(&self) -> bool {
        self.role != Role::Data
    }
}

/// Which error a frame carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Planted {
    None,
    AddressNak,
    DataNak,
    ByteCut,
}

/// One transaction as it is put on the bus: the content of a frame, drawn by [`I2cFramer`]. The
/// I2C generator draws its own from the seed; the generators of the decoders above it build theirs
/// with [`Transaction::new`] and [`Transaction::push`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transaction {
    bytes: [Byte; 12],
    /// The bytes that are sent whole.
    count: usize,
    /// A repeated start comes before byte `restart_before`.
    restart: bool,
    restart_before: usize,
    /// Bits of byte `count` that are sent before the stop cuts it short (0: none).
    cut_bits: u64,
    planted: Planted,
}

impl Transaction {
    /// The most bytes a transaction holds, its address bytes included.
    pub const MAX_BYTES: usize = 12;

    fn empty() -> Self {
        Self {
            bytes: [Byte::default(); 12],
            count: 0,
            restart: false,
            restart_before: 0,
            cut_bits: 0,
            planted: Planted::None,
        }
    }

    /// A transaction to the 7-bit `address` in the direction `read`: its address byte,
    /// acknowledged, and no data yet.
    #[must_use]
    pub fn new(address: u8, read: bool) -> Self {
        let mut transaction = Self::empty();
        transaction.bytes[0] = Byte {
            value: address << 1 | u8::from(read),
            nak: false,
            role: Role::Address,
            read,
        };
        transaction.count = 1;
        transaction.restart_before = 1;
        transaction
    }

    /// Adds a data byte; `nak` makes its ninth bit high (not acknowledged: by the target for a
    /// write, by the controller after the last byte of a read). `false` when the transaction is
    /// full or its address was not acknowledged, and nothing is added.
    pub fn push(&mut self, value: u8, nak: bool) -> bool {
        if self.count == 0 || self.count >= Self::MAX_BYTES || self.bytes[0].nak {
            return false;
        }
        let read = self.bytes[0].read;
        self.bytes[self.count] = Byte {
            value,
            nak,
            role: Role::Data,
            read,
        };
        self.count += 1;
        self.restart_before = self.count;
        true
    }

    /// The address is not acknowledged: the transaction ends after it.
    pub fn nak_address(&mut self) {
        self.bytes[0].nak = true;
        self.count = 1;
        self.restart_before = 1;
    }

    /// The bytes sent, the address included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether it holds no byte.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

impl Params {
    /// The parameters for a setup and a capture seed; `None` unless both signals are assigned.
    /// Values out of range are clamped, never an error.
    #[must_use]
    pub fn from_setup(setup: &Setup, seed: u64) -> Option<Self> {
        let scl = setup.physical("scl")?;
        let sda = setup.physical("sda")?;
        let option = |key: &str, default: i64| setup.generator.get(key).copied().unwrap_or(default);
        Some(Self {
            scl,
            sda,
            max_bytes: option(OPTION_MAX_BYTES, 4).clamp(1, MAX_BYTES_LIMIT as i64) as u64,
            errors: option(OPTION_ERRORS, 0) != 0,
            error_rate: option(OPTION_ERROR_RATE, DEFAULT_ERROR_RATE).clamp(2, i64::MAX) as u64,
            startup: option(OPTION_STARTUP, 0) != 0,
            ten_bit: option(OPTION_TEN_BIT, 0) != 0,
            seed: instance_seed(seed, setup.instance),
        })
    }

    /// The length of a frame in samples (it does not depend on the content).
    #[must_use]
    pub fn frame_length(&self) -> u64 {
        let bytes = self.max_bytes + if self.ten_bit { 3 } else { 2 };
        LEAD_IN + START + bytes * BYTE + RESTART + STOP + TAIL
    }

    /// The length of the start-up before frame 0: 0 without one, else a multiple of 16 from 32 to
    /// 128 drawn from the seed.
    #[must_use]
    pub fn startup_length(&self) -> u64 {
        if self.startup {
            SLOT * (2 + mix(self.seed ^ 0x57) % 7)
        } else {
            0
        }
    }

    fn frame(&self, k: u64) -> Transaction {
        let h = mix(self.seed ^ k.wrapping_mul(0xD6E8_FEB8_6659_FD93));
        let draw = |n: u64| mix(h ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let address = 0x08 + (draw(1) % 0x68) as u8;
        let read = draw(2) & 1 != 0;
        let mut split = self.max_bytes >= 2 && draw(3) % 4 == 0;
        let mut frame = Transaction::empty();
        let push = |frame: &mut Transaction, byte: Byte| {
            frame.bytes[frame.count] = byte;
            frame.count += 1;
        };
        let data = |index: u64| (draw(0x100 + index) & 0xFF) as u8;
        let byte = |value: u8, nak: bool, role: Role, read: bool| Byte {
            value,
            nak,
            role,
            read,
        };
        if self.ten_bit {
            // A 10-bit read is a write of the address, a repeated start and a read.
            let ten = (draw(6) % 1024) as u16;
            let (high, low) = ((ten >> 8) as u8, (ten & 0xFF) as u8);
            let (header, read_header) = (0xF0 | high << 1, 0xF0 | high << 1 | 1);
            split = (split || read) && self.max_bytes >= 2 || (read && self.max_bytes == 1);
            push(&mut frame, byte(header, false, Role::Header, false));
            push(&mut frame, byte(low, false, Role::Low, false));
            if split {
                let total = if self.max_bytes >= 2 {
                    2 + draw(4) % (self.max_bytes - 1)
                } else {
                    1
                };
                let first = if total >= 2 {
                    1 + draw(5) % (total - 1)
                } else {
                    0
                };
                for i in 0..first {
                    push(&mut frame, byte(data(i), false, Role::Data, false));
                }
                frame.restart = true;
                frame.restart_before = frame.count;
                push(&mut frame, byte(read_header, false, Role::ReadHeader, true));
                let second = total - first;
                for i in 0..second {
                    push(
                        &mut frame,
                        byte(data(first + i), i + 1 == second, Role::Data, true),
                    );
                }
            } else {
                let total = 1 + draw(4) % self.max_bytes;
                for i in 0..total {
                    push(&mut frame, byte(data(i), false, Role::Data, false));
                }
                frame.restart_before = frame.count;
            }
        } else if split {
            // A write of `first` bytes, a repeated start and a read of the rest.
            let total = 2 + draw(4) % (self.max_bytes - 1);
            let first = 1 + draw(5) % (total - 1);
            push(&mut frame, byte(address << 1, false, Role::Address, false));
            for i in 0..first {
                push(&mut frame, byte(data(i), false, Role::Data, false));
            }
            frame.restart = true;
            frame.restart_before = frame.count;
            push(
                &mut frame,
                byte(address << 1 | 1, false, Role::Address, true),
            );
            let second = total - first;
            for i in 0..second {
                push(
                    &mut frame,
                    byte(data(first + i), i + 1 == second, Role::Data, true),
                );
            }
        } else {
            let total = 1 + draw(4) % self.max_bytes;
            push(
                &mut frame,
                byte(address << 1 | u8::from(read), false, Role::Address, read),
            );
            for i in 0..total {
                push(
                    &mut frame,
                    byte(data(i), read && i + 1 == total, Role::Data, read),
                );
            }
            frame.restart_before = frame.count;
        }
        if self.errors && draw(7) % self.error_rate == 0 {
            self.plant(&mut frame, &draw);
        }
        frame
    }

    /// Puts an error into a frame: the transaction ends early.
    fn plant(&self, frame: &mut Transaction, draw: &dyn Fn(u64) -> u64) {
        // A data byte written to the target, in the first part, that can go unacknowledged.
        let writable: Vec<usize> = (1..frame.restart_before.min(frame.count))
            .filter(|i| !frame.bytes[*i].read && !frame.bytes[*i].is_address())
            .collect();
        let mut kind = draw(8) % 3;
        if kind == 1 && (writable.is_empty() || frame.bytes[0].read) {
            kind = 0;
        }
        match kind {
            0 => {
                // The address ends with its first byte, or with its second if it has two.
                let last = usize::from(frame.bytes[0].role == Role::Header);
                frame.count = last + 1;
                frame.restart = false;
                frame.restart_before = frame.count;
                frame.bytes[last].nak = true;
                frame.planted = Planted::AddressNak;
            }
            1 => {
                let index = writable[(draw(9) % writable.len() as u64) as usize];
                frame.count = index + 1;
                frame.restart = false;
                frame.restart_before = frame.count;
                frame.bytes[index].nak = true;
                frame.planted = Planted::DataNak;
            }
            _ => {
                let index = (draw(9) % frame.count as u64) as usize;
                frame.cut_bits = 1 + draw(10) % 8;
                frame.restart = frame.restart && index >= frame.restart_before;
                frame.count = index;
                frame.restart_before = frame.restart_before.min(index);
                frame.planted = Planted::ByteCut;
            }
        }
    }

    /// The sample word at a position.
    fn sample(&self, position: u64, startup: u64, cache: &mut Option<(u64, Transaction)>) -> u32 {
        let (sda, scl) = if position < startup {
            I2cFramer::startup_levels(position, startup)
        } else {
            let position = position - startup;
            let length = self.frame_length();
            let (k, r) = (position / length, position % length);
            let frame = match cache {
                Some((cached, frame)) if *cached == k => *frame,
                _ => {
                    let frame = self.frame(k);
                    *cache = Some((k, frame));
                    frame
                }
            };
            I2cFramer::levels(&frame, r)
        };
        (u32::from(scl) << self.scl) | (u32::from(sda) << self.sda)
    }
}

/// Draws I2C transactions with the timing of this generator: the one definition of what a frame
/// looks like, shared by the I2C generator and the generators of the decoders above it (as UART's
/// `Framer` is for Modbus). A frame is a lead-in, the transaction, a stop and idle bus; offsets are
/// counted from the first sample of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct I2cFramer;

impl I2cFramer {
    /// The `(sda, scl)` levels at offset `r` of a frame.
    ///
    /// SDA changes in the sample where SCL falls (the bit of a slot is set 4 samples before the slot's
    /// clock pulse starts, and held until the pulse has ended); in a start, a repeated start and a stop
    /// the edge of SDA is 8 samples from an edge of SCL.
    #[must_use]
    pub fn levels(frame: &Transaction, r: u64) -> (bool, bool) {
        if r < LEAD_IN {
            return (true, true);
        }
        let mut t = r - LEAD_IN;
        // The bit at `u` samples into the part of the body that begins with byte `from`.
        let bit_at = |from: usize, u: u64| {
            let slot = u / SLOT;
            let byte = from + (slot / 9) as usize;
            let bit = slot % 9;
            let b = frame.bytes[byte];
            if bit < 8 {
                b.value >> (7 - bit) & 1 != 0
            } else {
                b.nak
            }
        };
        if t < START {
            // SDA falls with SCL high; 8 samples later SCL falls and the first bit is set.
            return if t < 8 {
                (false, true)
            } else {
                (bit_at(0, 0), false)
            };
        }
        t -= START;
        let cut = frame.cut_bits * SLOT;
        let (first, second) = if frame.restart {
            (
                frame.restart_before as u64 * BYTE,
                (frame.count - frame.restart_before) as u64 * BYTE + cut,
            )
        } else {
            (frame.count as u64 * BYTE + cut, 0)
        };
        // A part of the body: `len` samples; the last 4 hold the level `after` (SDA high before a
        // repeated start, low before a stop).
        let body = |t: u64, from: usize, len: u64, after: bool| {
            let u = t + 4;
            let sda = if u >= len { after } else { bit_at(from, u) };
            (sda, (4..12).contains(&(t % SLOT)))
        };
        if t < first {
            return body(t, 0, first, frame.restart);
        }
        t -= first;
        if frame.restart {
            if t < RESTART {
                return match t {
                    0..=3 => (true, false),
                    4..=11 => (true, true),
                    12..=19 => (false, true),
                    _ => (bit_at(frame.restart_before, 0), false),
                };
            }
            t -= RESTART;
            if t < second {
                return body(t, frame.restart_before, second, false);
            }
            t -= second;
        }
        match t {
            0..=3 => (false, false),
            4..=11 => (false, true),
            _ => (true, true),
        }
    }

    /// The levels at a position of the start-up (which is `length` samples long).
    #[must_use]
    pub fn startup_levels(position: u64, length: u64) -> (bool, bool) {
        let half = length / 2;
        if position < half {
            return (false, false);
        }
        // Eight samples a round: both high for two, SDA falls while SCL is still high, both low.
        match (position - half) % 8 {
            0 | 1 => (true, true),
            2 => (false, true),
            _ => (false, false),
        }
    }

    /// The offset in a frame of the first sample of a byte's first bit slot.
    #[must_use]
    pub fn slot_start(frame: &Transaction, byte: usize) -> u64 {
        let body = if frame.restart && byte >= frame.restart_before {
            frame.restart_before as u64 * BYTE
                + RESTART
                + (byte - frame.restart_before) as u64 * BYTE
        } else {
            byte as u64 * BYTE
        };
        LEAD_IN + START + body
    }

    /// The offset in a frame at which the body (everything between the start and the stop) ends.
    #[must_use]
    pub fn body_end(frame: &Transaction) -> u64 {
        let cut = frame.cut_bits * SLOT;
        let restart = if frame.restart { RESTART } else { 0 };
        LEAD_IN + START + frame.count as u64 * BYTE + restart + cut
    }

    /// The offset of the rising edge of SCL in the acknowledge bit of byte `byte`: where the
    /// decoder ends the byte's item (`item.end - 1`).
    #[must_use]
    pub fn ack_edge(frame: &Transaction, byte: usize) -> u64 {
        Self::slot_start(frame, byte) + 8 * SLOT + 4
    }

    /// The samples a frame of `frame` needs: up to the end of its stop and a short idle bus.
    #[must_use]
    pub fn length(frame: &Transaction) -> u64 {
        Self::body_end(frame) + STOP + TAIL
    }
}

/// The signal source of one I2C generator.
pub struct I2cSource {
    params: Params,
    startup: u64,
    cache: Option<(u64, Transaction)>,
}

impl SignalSource for I2cSource {
    fn fill(&mut self, start: u64, out: &mut [u32]) {
        let mut position = start;
        for word in out.iter_mut() {
            *word = self.params.sample(position, self.startup, &mut self.cache);
            position = position.saturating_add(1);
        }
    }
}

/// The source for a setup and a capture seed, or `None` if a signal is not assigned.
#[must_use]
pub fn source(setup: &Setup, seed: u64) -> Option<I2cSource> {
    Params::from_setup(setup, seed).map(|params| I2cSource {
        startup: params.startup_length(),
        params,
        cache: None,
    })
}

/// The channels the generator of a setup fills (a bit mask).
#[must_use]
pub fn claimed_channels(setup: &Setup) -> u32 {
    ["scl", "sda"]
        .iter()
        .filter_map(|role| setup.physical(role))
        .filter_map(|c| 1_u32.checked_shl(u32::from(c)))
        .fold(0, |mask, bit| mask | bit)
}

/// The claim of the generator of a setup for the virtual device.
#[must_use]
pub fn claim(setup: &Setup) -> Option<Claim> {
    Params::from_setup(setup, 0)?;
    let setup = setup.clone();
    Some(Claim {
        channels: claimed_channels(&setup),
        make: Arc::new(move |seed, _sample_rate_hz| {
            source(&setup, seed).map(|s| Box::new(s) as Box<dyn SignalSource>)
        }),
    })
}

/// Everything a correct decode of the first `length` samples must show.
struct Analysis {
    items: Vec<Item>,
    errors: Vec<PlantedError>,
    /// Whether the bus period is found from the clock pulses (without it nothing is decoded).
    calibrated: bool,
}

fn analyse(params: &Params, length: u64) -> Analysis {
    let mut analysis = Analysis {
        items: Vec::new(),
        errors: Vec::new(),
        calibrated: false,
    };
    let mut period = Period::new();
    let mut rise = |position: u64, analysis: &mut Analysis| {
        if position < length && period.edge(position).is_some() {
            analysis.calibrated = true;
        }
    };
    let startup = params.startup_length();
    if startup > 0 {
        let half = startup / 2;
        for position in (half..startup).step_by(8) {
            rise(position, &mut analysis);
        }
        // The lead-in of the first frame raises both lines.
        rise(startup, &mut analysis);
    }
    let frame_length = params.frame_length();
    let mut k = 0_u64;
    while startup + k * frame_length < length {
        let base = startup + k * frame_length;
        let frame = params.frame(k);
        let mut direction = items::UNKNOWN;
        let start_edge = base + LEAD_IN;
        if start_edge < length {
            analysis.items.push(
                Event::condition(items::START, items::UNKNOWN).item(start_edge, start_edge + 1),
            );
        }
        for index in 0..=frame.count {
            if frame.restart && index == frame.restart_before {
                let setup = base + I2cFramer::slot_start(&frame, index) - RESTART + 4;
                rise(setup, &mut analysis);
                let at = setup + 8;
                if at < length {
                    analysis.items.push(
                        Event::condition(items::REPEATED_START, items::UNKNOWN).item(at, at + 1),
                    );
                }
            }
            let first = base + I2cFramer::slot_start(&frame, index) + 4;
            if index == frame.count {
                // The byte that is cut short, if there is one: its pulses and nothing else.
                for bit in 0..frame.cut_bits {
                    rise(first + bit * SLOT, &mut analysis);
                }
                continue;
            }
            let byte = frame.bytes[index];
            for bit in 0..9 {
                rise(first + bit * SLOT, &mut analysis);
            }
            let ack = first + 8 * SLOT;
            // The byte counts once the clock pulse of its acknowledge bit has ended.
            if ack + 8 < length {
                let error = byte.nak && (byte.is_address() || !byte.read);
                // Where its item begins, and the address it names.
                let (begin, ten) = match byte.role {
                    Role::Low => (
                        base + I2cFramer::slot_start(&frame, index - 1) + 4,
                        Some(
                            u16::from(frame.bytes[index - 1].value >> 1 & 3) << 8
                                | u16::from(byte.value),
                        ),
                    ),
                    Role::ReadHeader => (
                        first,
                        Some(u16::from(byte.value >> 1 & 3) << 8 | u16::from(frame.bytes[1].value)),
                    ),
                    _ => (first, None),
                };
                if byte.role != Role::Header {
                    direction = if byte.read { items::READ } else { items::WRITE };
                    analysis.items.push(
                        Event {
                            kind: if byte.is_address() {
                                items::ADDRESS
                            } else {
                                items::DATA
                            },
                            direction,
                            ack: if byte.nak { items::NAK } else { items::ACK },
                            ten_bit: ten.is_some(),
                            value: match (byte.role, ten) {
                                (_, Some(address)) => address,
                                (Role::Address, None) => u16::from(byte.value >> 1),
                                _ => u16::from(byte.value),
                            },
                            error,
                        }
                        .item(begin, ack + 1),
                    );
                }
                if error {
                    analysis.errors.push(if byte.is_address() {
                        PlantedError::AddressNak { at: ack }
                    } else {
                        PlantedError::DataNak { at: ack }
                    });
                }
            }
        }
        let body_end = base + I2cFramer::body_end(&frame);
        // The rising edge of SCL that sets the stop up, and the stop itself.
        rise(body_end + 4, &mut analysis);
        let stop = body_end + 12;
        if stop < length {
            analysis
                .items
                .push(Event::condition(items::STOP, direction).item(stop, stop + 1));
            if frame.planted == Planted::ByteCut {
                let start = base + I2cFramer::slot_start(&frame, frame.count) + 4;
                analysis
                    .errors
                    .push(PlantedError::ByteCut { start, end: stop });
            }
        }
        k += 1;
    }
    if !analysis.calibrated {
        analysis.items.clear();
        analysis.errors.clear();
    }
    analysis
}

/// The items a correct decode of the first `length` samples must yield, in order. A capture with too
/// few clock pulses for the bus period to be found yields none.
#[must_use]
pub fn expected(setup: &Setup, seed: u64, length: u64) -> Vec<Item> {
    Params::from_setup(setup, seed).map_or_else(Vec::new, |p| analyse(&p, length).items)
}

/// The errors planted in the first `length` samples that a correct decode reports, in order.
#[must_use]
pub fn expected_errors(setup: &Setup, seed: u64, length: u64) -> Vec<PlantedError> {
    Params::from_setup(setup, seed).map_or_else(Vec::new, |p| analyse(&p, length).errors)
}
