//! The generator of the SPI decoder (`specs/019-spi-decoder/research.md`, R8).
//!
//! A pure function of the position, so any way of asking for the samples gives the same signal. Time
//! is divided into **frames** of one fixed length; frame `k` holds one SPI frame whose content is
//! drawn from the seed and `k`:
//!
//! ```text
//! idle (24 samples) | enable active: lead (8) | bits of 16 samples each | tail (8) | idle (16 +
//! the bits the frame leaves unused)
//! ```
//!
//! In a bit slot the clock idles for samples 0..4, is active for 4..12 and idles for 12..16. With
//! CPHA = 0 a data bit is held for the whole slot (valid before the leading edge, where it is read);
//! with CPHA = 1 it changes two samples into the slot (valid at the trailing edge, where it is read).
//! The data is therefore stable for at least four samples either side of the sampling edge.
//!
//! With `errors` on, about one frame in `error_rate` carries a planted error: a frame that ends in
//! the middle of a word, or (for CPHA = 0) a clock that is not at its idle level when the frame
//! begins.

// Everything here is arithmetic on values clamped when the parameters are made (at most 4 words of 64
// bits of 16 samples in a frame) and on positions divided by a frame length greater than zero;
// `sample` runs for every sample of a capture, so the plain operators are kept.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use std::sync::Arc;

use la_devices::SignalSource;

use super::clocked_bits::{instance_seed, mix};
use super::composite::Claim;
use crate::decoders::spi::frame::Settings;
use crate::decoders::spi::items::{self, Event};
use crate::decoders::spi::settings;
use crate::model::Item;
use crate::setup::Setup;

/// Samples in one clock period.
pub const SAMPLES_PER_BIT: u64 = 16;
/// Idle samples before the enable line goes active (the clock may be set wrong in the last one).
pub const IDLE_BEFORE: u64 = 24;
/// Samples with the enable line active before the first clock pulse.
pub const LEAD: u64 = 8;
/// Samples with the enable line active after the last clock pulse.
pub const TAIL: u64 = 8;
/// Idle samples after the enable line goes inactive.
pub const IDLE_AFTER: u64 = 16;
/// The most words in a frame.
pub const MAX_WORDS_LIMIT: u64 = 4;
/// The generator option: the most words in a frame.
pub const OPTION_MAX_WORDS: &str = "max_words";
/// The generator option: 1 plants errors (the key the application edits).
pub const OPTION_ERRORS: &str = "errors";
/// The generator option: about one frame in this many has an error (the key the application edits).
pub const OPTION_ERROR_RATE: &str = "error_rate";
/// The rate of errors when none is given.
pub const DEFAULT_ERROR_RATE: i64 = 8;

const SLOT: u64 = SAMPLES_PER_BIT;

/// An error the generator planted, with where the decoder must report it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantedError {
    /// The frame ended inside a word: from the clock edge before its first bit to the end of the frame.
    WordCut {
        /// Where the block of the word begins.
        start: u64,
        /// The first sample after the frame.
        end: u64,
    },
    /// The clock was not at its idle level when the frame began, at the first sample of the frame.
    ClockNotIdle {
        /// The first sample of the frame.
        at: u64,
    },
}

impl PlantedError {
    /// Where the error begins, for sorting.
    #[must_use]
    pub fn position(&self) -> u64 {
        match self {
            Self::WordCut { start, .. } => *start,
            Self::ClockNotIdle { at } => *at,
        }
    }
}

/// The parameters of a generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    mosi: Option<u8>,
    miso: Option<u8>,
    clk: u8,
    enable: u8,
    settings: Settings,
    max_words: u64,
    errors: bool,
    error_rate: u64,
    seed: u64,
}

/// Which error a frame carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Planted {
    None,
    WordCut,
    ClockNotIdle,
}

/// The content of one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    /// Whole words.
    words: u64,
    /// Bits of one more word that the frame carries (0: none).
    cut_bits: u64,
    planted: Planted,
}

impl Frame {
    /// The clock pulses of the frame.
    fn bits(&self, bits: u64) -> u64 {
        self.words * bits + self.cut_bits
    }
}

impl Params {
    /// The parameters for a setup and a capture seed; `None` unless the clock, the enable line and a
    /// data line are assigned and the options are valid. Values out of range of the generator's own
    /// options are clamped, never an error.
    #[must_use]
    pub fn from_setup(setup: &Setup, seed: u64) -> Option<Self> {
        let clk = *setup.channels.get("clk")?;
        let enable = *setup.channels.get("enable")?;
        let mosi = setup.channels.get("mosi").copied();
        let miso = setup.channels.get("miso").copied();
        if mosi.is_none() && miso.is_none() {
            return None;
        }
        let option = |key: &str, default: i64| setup.generator.get(key).copied().unwrap_or(default);
        Some(Self {
            mosi,
            miso,
            clk,
            enable,
            settings: settings(setup).ok()?,
            max_words: option(OPTION_MAX_WORDS, 3).clamp(1, MAX_WORDS_LIMIT as i64) as u64,
            errors: option(OPTION_ERRORS, 0) != 0,
            error_rate: option(OPTION_ERROR_RATE, DEFAULT_ERROR_RATE).clamp(2, i64::MAX) as u64,
            seed: instance_seed(seed, setup.instance),
        })
    }

    fn bits(&self) -> u64 {
        u64::from(self.settings.bits)
    }

    /// The length of a frame in samples (it does not depend on the content).
    #[must_use]
    pub fn frame_length(&self) -> u64 {
        IDLE_BEFORE + LEAD + self.max_words * self.bits() * SLOT + TAIL + IDLE_AFTER
    }

    /// A word of the frame `k` on a line (0 MOSI, 1 MISO), the bits it has masked.
    fn word(&self, k: u64, index: u64, line: u64) -> u64 {
        let value =
            mix(self.seed ^ mix(k.wrapping_mul(0x9E37) ^ index.wrapping_mul(0x85EB) ^ line));
        if self.bits() == 64 {
            value
        } else {
            value & ((1_u64 << self.bits()) - 1)
        }
    }

    fn frame(&self, k: u64) -> Frame {
        let hash = |salt: u64| mix(self.seed ^ mix(k.wrapping_mul(0xC2B2).wrapping_add(salt)));
        let cut_possible = self.bits() >= 2 && self.max_words >= 2;
        let idle_possible = !self.settings.cpha_second;
        let mut planted = Planted::None;
        if self.errors && hash(1) % self.error_rate == 0 {
            let mut options = Vec::new();
            if cut_possible {
                options.push(Planted::WordCut);
            }
            if idle_possible {
                options.push(Planted::ClockNotIdle);
            }
            if !options.is_empty() {
                planted = options[(hash(2) % options.len() as u64) as usize];
            }
        }
        let mut words = 1 + hash(3) % self.max_words;
        let mut cut_bits = 0;
        if planted == Planted::WordCut {
            // One word fewer than the most, so that the word cut short has room.
            words = 1 + hash(3) % (self.max_words - 1);
            cut_bits = 1 + hash(4) % (self.bits() - 1);
        }
        Frame {
            words,
            cut_bits,
            planted,
        }
    }

    /// The bit `index` (counted from the first bit sent) of the frame `k` on a line.
    fn bit(&self, k: u64, index: u64, line: u64) -> bool {
        let bits = self.bits();
        let word = self.word(k, index / bits, line);
        let i = index % bits;
        let shift = if self.settings.msb_first {
            bits - 1 - i
        } else {
            i
        };
        word >> shift & 1 == 1
    }

    /// The sample at `position` as a word with a bit for each channel.
    fn sample(&self, position: u64) -> u32 {
        let length = self.frame_length();
        let k = position / length;
        let offset = position % length;
        let frame = self.frame(k);
        let total = frame.bits(self.bits());
        let idle_clock = self.settings.cpol_high;
        let active_from = IDLE_BEFORE;
        let active_to = IDLE_BEFORE + LEAD + total * SLOT + TAIL;
        let (clk, mosi, miso, active);
        if offset >= active_from && offset < active_to {
            active = true;
            let rel = offset - active_from;
            let (slot, s) = if rel < LEAD {
                (0, 0)
            } else if rel < LEAD + total * SLOT {
                ((rel - LEAD) / SLOT, (rel - LEAD) % SLOT)
            } else {
                (total - 1, 0)
            };
            let pulse = rel >= LEAD && rel < LEAD + total * SLOT && (4..12).contains(&s);
            clk = if pulse { !idle_clock } else { idle_clock };
            // With CPHA = 1 the data changes two samples into the slot.
            let source =
                if rel >= LEAD && rel < LEAD + total * SLOT && self.settings.cpha_second && s < 2 {
                    slot.saturating_sub(1)
                } else {
                    slot
                };
            mosi = self.mosi.is_some() && self.bit(k, source, 0);
            miso = self.miso.is_some() && self.bit(k, source, 1);
        } else {
            active = false;
            clk = if frame.planted == Planted::ClockNotIdle && offset + 1 == active_from {
                !idle_clock
            } else {
                idle_clock
            };
            mosi = false;
            miso = false;
        }
        let enable = if active {
            self.settings.enable_high
        } else {
            !self.settings.enable_high
        };
        let mut word = 0_u32;
        for (channel, level) in [(self.clk, clk), (self.enable, enable)] {
            word |= u32::from(level) << channel;
        }
        if let Some(channel) = self.mosi {
            word |= u32::from(mosi) << channel;
        }
        if let Some(channel) = self.miso {
            word |= u32::from(miso) << channel;
        }
        word
    }
}

/// The source of the samples.
pub struct SpiSource {
    params: Params,
}

impl SignalSource for SpiSource {
    fn fill(&mut self, start: u64, out: &mut [u32]) {
        let mut position = start;
        for word in out.iter_mut() {
            *word = self.params.sample(position);
            position = position.saturating_add(1);
        }
    }
}

/// The source for a setup and a capture seed, or `None` if a signal is not assigned.
#[must_use]
pub fn source(setup: &Setup, seed: u64) -> Option<SpiSource> {
    Params::from_setup(setup, seed).map(|params| SpiSource { params })
}

/// The channels the generator of a setup fills (a bit mask).
#[must_use]
pub fn claimed_channels(setup: &Setup) -> u32 {
    ["clk", "enable", "mosi", "miso"]
        .iter()
        .filter_map(|role| setup.channels.get(*role))
        .filter_map(|c| 1_u32.checked_shl(u32::from(*c)))
        .fold(0, |mask, bit| mask | bit)
}

/// The claim of the generator of a setup for the virtual device.
#[must_use]
pub fn claim(setup: &Setup) -> Option<Claim> {
    Params::from_setup(setup, 0)?;
    let setup = setup.clone();
    Some(Claim {
        channels: claimed_channels(&setup),
        make: Arc::new(move |seed| {
            source(&setup, seed).map(|s| Box::new(s) as Box<dyn SignalSource>)
        }),
    })
}

/// Everything a correct decode of the first `length` samples must show, for the frames that end
/// inside them.
struct Analysis {
    items: Vec<Item>,
    errors: Vec<PlantedError>,
}

fn analyse(params: &Params, length: u64) -> Analysis {
    let mut analysis = Analysis {
        items: Vec::new(),
        errors: Vec::new(),
    };
    let bits = params.bits();
    let frame_length = params.frame_length();
    let mut flags = 0_u8;
    if params.mosi.is_some() {
        flags |= items::MOSI_GIVEN;
    }
    if params.miso.is_some() {
        flags |= items::MISO_GIVEN;
    }
    let mut k = 0_u64;
    while k * frame_length < length {
        let base = k * frame_length;
        let frame = params.frame(k);
        let total = frame.bits(bits);
        let start = base + IDLE_BEFORE;
        let end = start + LEAD + total * SLOT + TAIL;
        if end >= length {
            break;
        }
        let slot = |j: u64| start + LEAD + SLOT * j;
        let leading = |j: u64| slot(j) + 4;
        let trailing = |j: u64| slot(j) + 12;
        let cpha = params.settings.cpha_second;
        let errored = frame.planted != Planted::None;
        analysis.items.push(
            Event {
                tag: items::FRAME_START,
                bits: 0,
                flags: 0,
                mosi: 0,
                miso: 0,
            }
            .item(start, start, false),
        );
        let word_count = frame.words + u64::from(frame.cut_bits > 0);
        for w in 0..word_count {
            let first = w * bits;
            let read = if w < frame.words {
                bits
            } else {
                frame.cut_bits
            };
            let last = first + read - 1;
            let word_start = if cpha {
                leading(first)
            } else if first == 0 {
                start
            } else {
                trailing(first - 1)
            };
            let complete = w < frame.words;
            let word_end = if !complete {
                end
            } else if cpha {
                if last + 1 == total {
                    end
                } else {
                    leading(last + 1)
                }
            } else {
                trailing(last)
            };
            // The value of the bits read: the first bit sent is the top one for MSB first.
            let value = |line: u64| {
                let mut v = 0_u64;
                for i in 0..read {
                    if params.bit(k, first + i, line) {
                        let shift = if params.settings.msb_first {
                            read - 1 - i
                        } else {
                            i
                        };
                        v |= 1 << shift;
                    }
                }
                v
            };
            analysis.items.push(
                Event {
                    tag: items::WORD,
                    bits: read as u8,
                    flags: flags | if complete { 0 } else { items::INCOMPLETE },
                    mosi: if params.mosi.is_some() { value(0) } else { 0 },
                    miso: if params.miso.is_some() { value(1) } else { 0 },
                }
                .item(word_start, word_end, !complete),
            );
            if !complete {
                analysis.errors.push(PlantedError::WordCut {
                    start: word_start,
                    end,
                });
            }
        }
        analysis.items.push(
            Event {
                tag: items::FRAME_END,
                bits: 0,
                flags: 0,
                mosi: 0,
                miso: 0,
            }
            .item(end, end, errored),
        );
        if frame.planted == Planted::ClockNotIdle {
            analysis
                .errors
                .push(PlantedError::ClockNotIdle { at: start });
        }
        k += 1;
    }
    analysis
}

/// The items a correct decode of the first `length` samples must yield, in order, for the frames
/// that end before `length`.
#[must_use]
pub fn expected(setup: &Setup, seed: u64, length: u64) -> Vec<Item> {
    Params::from_setup(setup, seed).map_or_else(Vec::new, |p| analyse(&p, length).items)
}

/// The errors planted in the frames that end before `length` that a correct decode reports, in order.
#[must_use]
pub fn expected_errors(setup: &Setup, seed: u64, length: u64) -> Vec<PlantedError> {
    Params::from_setup(setup, seed).map_or_else(Vec::new, |p| analyse(&p, length).errors)
}
