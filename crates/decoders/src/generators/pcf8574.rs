//! The stacked generator of the I2C port expander decoder: I2C writes and reads to a PCF8574 that
//! change its pins in a pattern from a seed (`specs/027-virtual-channels/contracts/pcf8574-decoder.md`).
//!
//! The decoder reads an I2C decoder, so the generator makes the signal on the SCL and SDA channels
//! of the I2C instance under it, with [`I2cFramer`] drawing its transactions. Time is cut into
//! frames of one fixed length; frame `k` holds one transaction, a pure function of the seed and
//! `k`, so any way of asking for the samples gives the same signal:
//!
//! - when `k % 8 == 7`, a read of one byte (the controller does not acknowledge it, as after the
//!   last byte of a read): the pins read back become the state;
//! - otherwise a write of one byte: the previous state with 1 to 8 pins flipped.
//!
//! With `errors` on, about one write in `error_rate` is a planted error instead: a write to another
//! address, which the decoder ignores, or a write the chip does not acknowledge, which it marks.
//! Either leaves the state as it was. The I2C generator's `startup` option, on the instance below,
//! puts its start-up before frame 0.
//!
//! The state after frame `k` depends only on the frames since the last read, so a frame is drawn
//! in at most eight steps wherever it is asked for.
//!
//! A decoder that reads the pins (Parallel, spec 029) can give a [`PinSource`] instead: frame `k` is
//! then a write of the state it gives for `k`, with no reads and no planted errors.

// Everything here is arithmetic on positions divided by a constant frame length greater than zero,
// on bytes, and on frame numbers; `sample` runs for every sample of a capture, so the plain
// operators are kept.
#![allow(clippy::arithmetic_side_effects)]

use std::sync::Arc;

use la_devices::SignalSource;

use super::clocked_bits::{instance_seed, mix};
use super::composite::Claim;
use super::i2c::{I2cFramer, Transaction};
use crate::decoders::pcf8574;
use crate::setup::{Setup, Source};

pub use super::i2c::{DEFAULT_ERROR_RATE, OPTION_ERROR_RATE, OPTION_ERRORS};

/// The states the frames write, by frame number, for a decoder that reads the pins.
pub type PinSource = Arc<dyn Fn(u64) -> u8 + Send + Sync>;

/// Makes the [`PinSource`] for the seed of the capture.
pub type MakePins = Arc<dyn Fn(u64) -> Option<PinSource> + Send + Sync>;

/// Whether a state was written or read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Written by the controller.
    Written,
    /// Read back from the pins.
    Read,
}

/// An error the generator planted, with where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantedError {
    /// A write to another address: the rising edge of SCL in the acknowledge bit of its data byte.
    OtherAddress {
        /// The position.
        at: u64,
    },
    /// A write the chip did not acknowledge: the rising edge of SCL in that acknowledge bit.
    Nak {
        /// The position.
        at: u64,
    },
}

impl PlantedError {
    /// Where the error is, for sorting.
    #[must_use]
    pub fn position(&self) -> u64 {
        match self {
            Self::OtherAddress { at } | Self::Nak { at } => *at,
        }
    }
}

/// What frame `k` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    /// A write of the state, to the chip.
    Write(u8),
    /// A read of the state.
    Read(u8),
    /// A write of a byte to another address.
    Other { address: u8, value: u8 },
    /// A write of a byte the chip does not acknowledge.
    Nak(u8),
}

/// The parameters of a generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Params {
    scl: u8,
    sda: u8,
    address: u8,
    errors: bool,
    error_rate: u64,
    startup: u64,
    seed: u64,
}

/// The length of a frame: a transaction of an address and one byte, its stop and idle bus.
fn frame_length() -> u64 {
    let mut transaction = Transaction::new(0x20, false);
    transaction.push(0, false);
    I2cFramer::length(&transaction)
}

impl Params {
    /// The parameters for the setup of an expander, the setups of the capture and a seed: `None`
    /// unless it reads an I2C instance whose SCL and SDA are on channels of the capture, and its
    /// options are valid.
    fn new(setup: &Setup, all: &[Setup], seed: u64) -> Option<Self> {
        let Source::Instance(below) = setup.source else {
            return None;
        };
        let lower = all
            .iter()
            .find(|s| s.instance == below && s.decoder == crate::decoders::i2c::ID)?;
        let scl = lower.physical("scl")?;
        let sda = lower.physical("sda")?;
        let address = u8::try_from(pcf8574::address(setup).ok()?).ok()?;
        let option = |key: &str, default: i64| setup.generator.get(key).copied().unwrap_or(default);
        // The start-up is the I2C generator's, from the instance below.
        let startup = super::i2c::Params::from_setup(lower, seed).map_or(0, |p| p.startup_length());
        Some(Self {
            scl,
            sda,
            address,
            errors: option(OPTION_ERRORS, 0) != 0,
            error_rate: option(OPTION_ERROR_RATE, DEFAULT_ERROR_RATE).clamp(2, i64::MAX) as u64,
            startup,
            seed: instance_seed(seed, setup.instance),
        })
    }

    /// The draws of frame `k`.
    fn draw(&self, k: u64, n: u64) -> u64 {
        let h = mix(self.seed ^ k.wrapping_mul(0xD6E8_FEB8_6659_FD93));
        mix(h ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    /// What frame `k` holds, and the state after it.
    fn content(&self, k: u64) -> (Content, u8) {
        // The state before the first frame of the run of eight that `k` is in: after the read
        // that ends the run before, or drawn for the first run.
        let first = k - k % 8;
        let mut state = if first == 0 {
            (mix(self.seed ^ 0x5EED) & 0xFF) as u8
        } else {
            (self.draw(first - 1, 1) & 0xFF) as u8
        };
        let mut content = Content::Write(state);
        for j in first..=k {
            content = self.frame(j, state);
            if let Content::Write(next) | Content::Read(next) = content {
                state = next;
            }
        }
        (content, state)
    }

    /// Frame `j`, after `state`.
    fn frame(&self, j: u64, state: u8) -> Content {
        if j % 8 == 7 {
            return Content::Read((self.draw(j, 1) & 0xFF) as u8);
        }
        // From one to eight pins change.
        let mut flip = (self.draw(j, 2) & 0xFF) as u8;
        if flip == 0 {
            flip = 1 << (self.draw(j, 3) % 8);
        }
        let next = state ^ flip;
        if self.errors && self.draw(j, 4) % self.error_rate == 0 {
            if self.draw(j, 5) % 2 == 0 {
                // A valid 7-bit address that is not the chip's.
                let mut address = 0x08 + (self.draw(j, 6) % 0x68) as u8;
                if address == self.address {
                    address = if address == 0x77 { 0x08 } else { address + 1 };
                }
                return Content::Other {
                    address,
                    value: next,
                };
            }
            return Content::Nak(next);
        }
        Content::Write(next)
    }

    /// The transaction of a frame.
    fn transaction(&self, content: Content) -> Transaction {
        let mut transaction = match content {
            Content::Read(_) => Transaction::new(self.address, true),
            Content::Other { address, .. } => Transaction::new(address, false),
            Content::Write(_) | Content::Nak(_) => Transaction::new(self.address, false),
        };
        let (value, nak) = match content {
            Content::Write(value) => (value, false),
            // The controller does not acknowledge the last byte it reads.
            Content::Read(value) | Content::Nak(value) => (value, true),
            Content::Other { value, .. } => (value, false),
        };
        transaction.push(value, nak);
        transaction
    }

    /// Where frame `k` begins.
    fn frame_start(&self, k: u64) -> u64 {
        self.startup + k * frame_length()
    }

    /// The sample word at a position; with `pins`, frame `k` writes the state they give.
    fn sample(
        &self,
        position: u64,
        cache: &mut Option<(u64, Transaction)>,
        pins: Option<&PinSource>,
    ) -> u32 {
        let (sda, scl) = if position < self.startup {
            I2cFramer::startup_levels(position, self.startup)
        } else {
            let position = position - self.startup;
            let length = frame_length();
            let (k, r) = (position / length, position % length);
            let transaction = match cache {
                Some((cached, transaction)) if *cached == k => *transaction,
                _ => {
                    let content = match pins {
                        Some(pins) => Content::Write(pins(k)),
                        None => self.content(k).0,
                    };
                    let transaction = self.transaction(content);
                    *cache = Some((k, transaction));
                    transaction
                }
            };
            I2cFramer::levels(&transaction, r)
        };
        (u32::from(scl) << self.scl) | (u32::from(sda) << self.sda)
    }
}

/// The signal source of one expander generator.
pub struct Pcf8574Source {
    params: Params,
    cache: Option<(u64, Transaction)>,
    pins: Option<PinSource>,
}

impl SignalSource for Pcf8574Source {
    fn fill(&mut self, start: u64, out: &mut [u32]) {
        let mut position = start;
        for word in out.iter_mut() {
            *word = self
                .params
                .sample(position, &mut self.cache, self.pins.as_ref());
            position = position.saturating_add(1);
        }
    }
}

/// The source for the setup of an expander among the setups of a capture, or `None` if it does not
/// read an I2C instance on two channels of the capture.
#[must_use]
pub fn source(setup: &Setup, all: &[Setup], seed: u64) -> Option<Pcf8574Source> {
    Params::new(setup, all, seed).map(|params| Pcf8574Source {
        params,
        cache: None,
        pins: None,
    })
}

/// The source for the setup of an expander whose frames write the states of `pins`.
#[must_use]
pub fn source_with_pins(
    setup: &Setup,
    all: &[Setup],
    seed: u64,
    pins: PinSource,
) -> Option<Pcf8574Source> {
    Params::new(setup, all, seed).map(|params| Pcf8574Source {
        params,
        cache: None,
        pins: Some(pins),
    })
}

/// The claim of an expander whose frames write the states `pins` makes for the seed: the SCL and SDA
/// channels of the I2C instance below, as [`claim`].
#[must_use]
pub fn claim_with_pins(setup: &Setup, all: &[Setup], pins: MakePins) -> Option<Claim> {
    let params = Params::new(setup, all, 0)?;
    let channels =
        1_u32.checked_shl(u32::from(params.scl))? | 1_u32.checked_shl(u32::from(params.sda))?;
    let setup = setup.clone();
    let all = all.to_vec();
    Some(Claim {
        channels,
        make: Arc::new(move |seed, _sample_rate_hz| {
            let pins = pins(seed)?;
            source_with_pins(&setup, &all, seed, pins).map(|s| Box::new(s) as Box<dyn SignalSource>)
        }),
    })
}

/// Where the state written by frame `k` takes effect on the pins, when the frames write given states:
/// the rising edge of SCL in the acknowledge bit of the data byte.
#[must_use]
pub fn write_effect(setup: &Setup, all: &[Setup], seed: u64, k: u64) -> Option<u64> {
    let params = Params::new(setup, all, seed)?;
    let transaction = params.transaction(Content::Write(0));
    Some(params.frame_start(k) + I2cFramer::ack_edge(&transaction, 1))
}

/// Where frame `k` ends.
#[must_use]
pub fn frame_end(setup: &Setup, all: &[Setup], seed: u64, k: u64) -> Option<u64> {
    Params::new(setup, all, seed).map(|params| params.frame_start(k + 1))
}

/// The claim of the generator for the virtual device: the SCL and SDA channels of the I2C instance
/// below, whose own claim gives way.
#[must_use]
pub fn claim(setup: &Setup, all: &[Setup]) -> Option<Claim> {
    let params = Params::new(setup, all, 0)?;
    let channels =
        1_u32.checked_shl(u32::from(params.scl))? | 1_u32.checked_shl(u32::from(params.sda))?;
    let setup = setup.clone();
    let all = all.to_vec();
    Some(Claim {
        channels,
        make: Arc::new(move |seed, _sample_rate_hz| {
            source(&setup, &all, seed).map(|s| Box::new(s) as Box<dyn SignalSource>)
        }),
    })
}

/// The frames that end within `length` samples, with where each begins.
fn whole_frames(params: &Params, length: u64) -> impl Iterator<Item = (u64, u64)> + '_ {
    let frame = frame_length();
    (0..)
        .map(move |k| (k, params.frame_start(k)))
        .take_while(move |(_, start)| start.saturating_add(frame) <= length)
}

/// The states of the pins that a correct decode of the first `length` samples shows: where each
/// takes effect, the state, and whether it was written or read. A written state takes effect at
/// the rising edge of SCL in the acknowledge bit of its byte; a read one at the acknowledge bit of
/// the address, when the port was sampled. Only frames that end within `length` count; a write
/// equal to the state before is listed too (it makes no transition).
#[must_use]
pub fn expected(setup: &Setup, all: &[Setup], seed: u64, length: u64) -> Vec<(u64, u8, Kind)> {
    let Some(params) = Params::new(setup, all, seed) else {
        return Vec::new();
    };
    whole_frames(&params, length)
        .filter_map(|(k, start)| {
            let (content, _) = params.content(k);
            let transaction = params.transaction(content);
            match content {
                Content::Write(state) => Some((
                    start + I2cFramer::ack_edge(&transaction, 1),
                    state,
                    Kind::Written,
                )),
                Content::Read(state) => Some((
                    start + I2cFramer::ack_edge(&transaction, 0),
                    state,
                    Kind::Read,
                )),
                Content::Other { .. } | Content::Nak(_) => None,
            }
        })
        .collect()
}

/// The errors planted in the frames that end within `length` samples.
#[must_use]
pub fn expected_errors(setup: &Setup, all: &[Setup], seed: u64, length: u64) -> Vec<PlantedError> {
    let Some(params) = Params::new(setup, all, seed) else {
        return Vec::new();
    };
    whole_frames(&params, length)
        .filter_map(|(k, start)| {
            let (content, _) = params.content(k);
            let at = start + I2cFramer::ack_edge(&params.transaction(content), 1);
            match content {
                Content::Other { .. } => Some(PlantedError::OtherAddress { at }),
                Content::Nak(_) => Some(PlantedError::Nak { at }),
                Content::Write(_) | Content::Read(_) => None,
            }
        })
        .collect()
}

/// Where the last frame that ends within `length` samples ends: what [`expected`] covers.
#[must_use]
pub fn complete_until(setup: &Setup, all: &[Setup], seed: u64, length: u64) -> u64 {
    Params::new(setup, all, seed)
        .and_then(|params| whole_frames(&params, length).last().map(|(_, start)| start))
        .map_or(0, |start| start + frame_length())
}
