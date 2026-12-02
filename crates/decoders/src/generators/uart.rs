//! The generator of the UART decoder (`specs/020-uart-decoder/research.md`, R8).
//!
//! A pure function of the position, the seed and the sample rate, so any way of asking for the samples
//! gives the same signal. Time is cut into **slots** of one fixed length, long enough for a burst of up to
//! three frames laid end to end (no pause between them) or a break, and the idle line around them. In
//! slot `k` the burst begins at a half bit drawn from the seed and `k` (at least two bit times after the
//! slot starts, so the line has been idle for a bit time before it); the level of a sample is that of
//! the half bit `⌊d · 2B / R⌋` of the slot (`d` the sample's offset in the slot, `B` the baud rate, `R`
//! the sample rate), in 128-bit integers, so a baud rate that does not divide the sample rate is exact.
//!
//! With `errors` on, about one slot in `error_rate` carries a planted error: a wrong parity bit in one
//! frame of a burst (when there is parity), a wrong stop bit in the last frame of a burst (a frame cannot
//! be followed at once after one: the line stays at the start level), or a break instead of a burst.

// Everything here is arithmetic on values clamped when the parameters are made (a frame is at most 9 +
// 1 + 1 + 2 bits, a slot some fifty bits) and on positions divided by a slot length greater than zero;
// `sample` runs for every sample of a capture, so the plain operators are kept.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use std::sync::Arc;

use la_devices::SignalSource;

use super::clocked_bits::{instance_seed, mix};
use super::composite::Claim;
use crate::decoders::uart::frame::{Mode, Parity, Settings};
use crate::decoders::uart::items::{self, Event};
use crate::decoders::uart::{ID, settings};
use crate::model::Item;
use crate::setup::Setup;

/// The generator option: 1 plants errors (the key the application edits).
pub const OPTION_ERRORS: &str = "errors";
/// The generator option: about one slot in this many has an error (the key the application edits).
pub const OPTION_ERROR_RATE: &str = "error_rate";
/// The rate of errors when none is given.
pub const DEFAULT_ERROR_RATE: i64 = 8;

/// The most frames in a burst.
const MAX_FRAMES: usize = 3;
/// The length of a break in half bits beyond a whole frame: four bit times.
const BREAK_EXTRA_HALVES: u64 = 8;
/// The latest half bit at which a burst begins (the earliest is 4: two bit times).
const LATEST_START_HALF: u64 = 20;

/// An error the generator planted, with where the decoder must report it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantedError {
    /// The parity bit was wrong: the sample at which it is read.
    BadParity {
        /// The instant the parity bit is read.
        at: u64,
    },
    /// The stop bit was at the start level: the sample at which it is read.
    BadStop {
        /// The instant the stop bit is read.
        at: u64,
    },
    /// The line was held at the start level for more than a frame: from its start edge to the first
    /// idle sample.
    Break {
        /// The start edge.
        start: u64,
        /// The first idle sample.
        end: u64,
    },
}

impl PlantedError {
    /// Where the error begins, for sorting.
    #[must_use]
    pub fn position(&self) -> u64 {
        match self {
            Self::BadParity { at } | Self::BadStop { at } => *at,
            Self::Break { start, .. } => *start,
        }
    }
}

/// The parameters of a generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    channel: u8,
    settings: Settings,
    rate: u64,
    errors: bool,
    error_rate: u64,
    seed: u64,
}

/// One frame of a burst as it is sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameSpec {
    /// The data bits as sent, with the address flag where the mode has one.
    pub value: u16,
    /// Send the parity bit wrong.
    pub bad_parity: bool,
    /// Send the stop bit at the start level.
    pub bad_stop: bool,
}

/// Draws UART frames of chosen bytes on a line: the one definition of what a frame looks like, shared by
/// the generator of this decoder and the generators of the decoders above it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Framer {
    /// The settings of the line.
    pub settings: Settings,
    /// The sample rate in hertz.
    pub rate: u64,
}

impl Framer {
    /// A framer for these settings at this sample rate.
    #[must_use]
    pub fn new(settings: Settings, rate: u64) -> Self {
        Self { settings, rate }
    }

    /// The half bits of a frame.
    #[must_use]
    pub fn halves(&self) -> u64 {
        self.settings.frame_halves()
    }

    /// The samples that `halves` half bits take, rounded down.
    #[must_use]
    pub fn samples_down(&self, halves: u64) -> u64 {
        (u128::from(halves) * u128::from(self.rate) / (2 * u128::from(self.settings.baud).max(1)))
            as u64
    }

    /// The samples that `halves` half bits take, rounded up.
    #[must_use]
    pub fn samples_up(&self, halves: u64) -> u64 {
        (u128::from(halves) * u128::from(self.rate))
            .div_ceil(2 * u128::from(self.settings.baud).max(1)) as u64
    }

    /// The half bit that the sample `offset` samples after the origin lies in.
    #[must_use]
    pub fn half_at(&self, offset: u64) -> u64 {
        (u128::from(offset) * 2 * u128::from(self.settings.baud) / u128::from(self.rate.max(1)))
            as u64
    }

    /// The logical level (idle is `true`) of a run of frames laid end to end from the half bit
    /// `first_half`, at the half bit `half`; idle outside them.
    #[must_use]
    pub fn level(&self, frames: &[FrameSpec], first_half: u64, half: u64) -> bool {
        let h = self.halves().max(1);
        let c = self.settings;
        if half < first_half {
            return true;
        }
        let rel = half - first_half;
        let Some(spec) = usize::try_from(rel / h).ok().and_then(|j| frames.get(j)) else {
            return true;
        };
        let hf = rel % h;
        let data_end = 2 + 2 * u64::from(c.data_bits);
        let parity_end = data_end + if c.parity == Parity::None { 0 } else { 2 };
        if hf < 2 {
            return false;
        }
        if hf < data_end {
            let i = (hf - 2) / 2;
            let place = if c.msb_first {
                u64::from(c.data_bits) - 1 - i
            } else {
                i
            };
            return spec.value >> place & 1 == 1;
        }
        if hf < parity_end {
            let ones = spec.value.count_ones();
            let parity = match c.parity {
                Parity::Even => ones % 2 == 1,
                Parity::Odd => ones % 2 == 0,
                Parity::Mark => true,
                Parity::Space | Parity::None => false,
            };
            return parity != spec.bad_parity;
        }
        !spec.bad_stop
    }
}

/// What a slot holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slot {
    /// The half bit of the slot at which the burst or the break begins.
    start: u64,
    /// The frames of the burst (0 for a break).
    count: usize,
    frames: [FrameSpec; MAX_FRAMES],
    is_break: bool,
}

impl Params {
    /// The parameters for a setup, a capture seed and the sample rate; `None` unless the line is assigned,
    /// the options are valid and the sample rate leaves at least three samples to a bit.
    #[must_use]
    pub fn from_setup(setup: &Setup, seed: u64, sample_rate_hz: u64) -> Option<Self> {
        let channel = *setup.channels.get("line")?;
        let settings = settings(setup).ok()?;
        if sample_rate_hz < settings.baud.saturating_mul(3) {
            return None;
        }
        let option = |key: &str, default: i64| setup.generator.get(key).copied().unwrap_or(default);
        Some(Self {
            channel,
            settings,
            rate: sample_rate_hz,
            errors: option(OPTION_ERRORS, 0) != 0,
            error_rate: option(OPTION_ERROR_RATE, DEFAULT_ERROR_RATE).clamp(2, i64::MAX) as u64,
            seed: instance_seed(seed, setup.instance),
        })
    }

    fn halves(&self) -> u64 {
        self.settings.frame_halves()
    }

    /// The samples that `halves` half bits take, rounded down and up.
    fn samples_down(&self, halves: u64) -> u64 {
        (u128::from(halves) * u128::from(self.rate) / (2 * u128::from(self.settings.baud))) as u64
    }

    fn samples_up(&self, halves: u64) -> u64 {
        (u128::from(halves) * u128::from(self.rate)).div_ceil(2 * u128::from(self.settings.baud))
            as u64
    }

    /// The half bits of a slot.
    fn slot_halves(&self) -> u64 {
        let h = self.halves();
        LATEST_START_HALF + 8 + (MAX_FRAMES as u64 * h).max(h + BREAK_EXTRA_HALVES)
    }

    /// The length of a slot in samples (it does not depend on the content).
    #[must_use]
    pub fn slot_length(&self) -> u64 {
        self.samples_up(self.slot_halves())
    }

    fn data_mask(&self) -> u16 {
        (1_u16 << self.settings.data_bits) - 1
    }

    fn slot(&self, k: u64) -> Slot {
        let hash = |salt: u64| mix(self.seed ^ mix(k.wrapping_mul(0xA24B).wrapping_add(salt)));
        let start = 4 + hash(1) % (LATEST_START_HALF - 4 + 1);
        let mut planted = 0;
        if self.errors && hash(2) % self.error_rate == 0 {
            let mut options = vec![1_u64, 3];
            if self.settings.parity != Parity::None {
                options.push(2);
            }
            planted = options[(hash(3) % options.len() as u64) as usize];
        }
        // 1 a wrong stop bit, 2 a wrong parity bit, 3 a break.
        if planted == 3 {
            return Slot {
                start,
                count: 0,
                frames: [FrameSpec::default(); MAX_FRAMES],
                is_break: true,
            };
        }
        let count = 1 + (hash(4) % MAX_FRAMES as u64) as usize;
        let mut frames = [FrameSpec::default(); MAX_FRAMES];
        for (j, frame) in frames.iter_mut().enumerate().take(count) {
            let mut value = (hash(10 + j as u64) as u16) & self.data_mask();
            // In an address mode about one frame in four is an address: the flag is the top bit.
            if self.settings.mode != Mode::Normal {
                let flag = 1_u16 << (self.settings.data_bits - 1);
                let address = hash(20 + j as u64) % 4 == 0;
                let flag_value = (self.settings.mode == Mode::AddressMsb1) == address;
                value = (value & !flag) | if flag_value { flag } else { 0 };
            }
            frame.value = value;
        }
        if planted == 1 {
            // A frame of zeros with a stop bit at the start level is a break, not a framing error.
            let last = &mut frames[count - 1];
            last.bad_stop = true;
            if last.value == 0 {
                last.value = 1;
            }
        }
        if planted == 2 {
            frames[(hash(5) % count as u64) as usize].bad_parity = true;
        }
        Slot {
            start,
            count,
            frames,
            is_break: false,
        }
    }

    /// The logical level of the line (idle is 1) at the half bit `half` of a slot.
    fn logical(&self, slot: &Slot, half: u64) -> bool {
        if slot.is_break {
            let h = self.halves();
            return !(half >= slot.start && half < slot.start + h + BREAK_EXTRA_HALVES);
        }
        let count = slot.count.min(slot.frames.len());
        Framer::new(self.settings, self.rate).level(&slot.frames[..count], slot.start, half)
    }

    /// The sample at `position` as a word with a bit for the channel.
    fn sample(&self, slot: &Slot, offset: u64) -> u32 {
        let half = (u128::from(offset) * 2 * u128::from(self.settings.baud) / u128::from(self.rate))
            as u64;
        let level = self.logical(slot, half) != self.settings.invert;
        u32::from(level) << self.channel
    }
}

/// The source of the samples.
pub struct UartSource {
    params: Params,
    slot_length: u64,
    cache: Option<(u64, Slot)>,
}

impl SignalSource for UartSource {
    fn fill(&mut self, start: u64, out: &mut [u32]) {
        let mut position = start;
        for word in out.iter_mut() {
            let k = position / self.slot_length;
            let slot = match self.cache {
                Some((cached, slot)) if cached == k => slot,
                _ => {
                    let slot = self.params.slot(k);
                    self.cache = Some((k, slot));
                    slot
                }
            };
            *word = self.params.sample(&slot, position % self.slot_length);
            position = position.saturating_add(1);
        }
    }
}

/// The source for a setup, a capture seed and the sample rate, or `None` if the line is not assigned or
/// the baud rate is too high for the sample rate.
#[must_use]
pub fn source(setup: &Setup, seed: u64, sample_rate_hz: u64) -> Option<UartSource> {
    Params::from_setup(setup, seed, sample_rate_hz).map(|params| UartSource {
        slot_length: params.slot_length(),
        params,
        cache: None,
    })
}

/// The claims of the generators of all the UART setups of a capture: one for each channel that has a
/// UART setup that can be generated, made from the first setup on it (decoders that share a channel read
/// the same signal).
#[must_use]
pub fn claims(setups: &[Setup]) -> Vec<Claim> {
    let mut seen: Vec<u8> = Vec::new();
    let mut claims = Vec::new();
    for setup in setups.iter().filter(|s| s.decoder == ID) {
        let Some(&channel) = setup.channels.get("line") else {
            continue;
        };
        if seen.contains(&channel) || settings(setup).is_err() {
            continue;
        }
        seen.push(channel);
        let setup = setup.clone();
        claims.push(Claim {
            channels: 1_u32.checked_shl(u32::from(channel)).unwrap_or(0),
            make: Arc::new(move |seed, rate| {
                source(&setup, seed, rate).map(|s| Box::new(s) as Box<dyn SignalSource>)
            }),
        });
    }
    claims
}

/// The claim of the generator of one setup.
#[must_use]
pub fn claim(setup: &Setup) -> Option<Claim> {
    claims(std::slice::from_ref(setup)).into_iter().next()
}

/// Everything a correct decode of the first `length` samples must show, for the slots that end inside
/// them.
struct Analysis {
    items: Vec<Item>,
    errors: Vec<PlantedError>,
}

fn analyse(params: &Params, length: u64) -> Analysis {
    let mut analysis = Analysis {
        items: Vec::new(),
        errors: Vec::new(),
    };
    let c = params.settings;
    let h = params.halves();
    let slot_length = params.slot_length();
    let data = c.data_bits;
    let parity_at = 1 + u64::from(data);
    let stop_at = c.stop_index();
    // The sample at which bit `n` of the frame beginning at `edge` is read.
    let instant = |edge: u64, n: u64| edge + params.samples_down(2 * n + 1);
    let mut k = 0_u64;
    while (k + 1) * slot_length <= length {
        let base = k * slot_length;
        let slot = params.slot(k);
        if slot.is_break {
            let start = base + params.samples_up(slot.start);
            let end = base + params.samples_up(slot.start + h + BREAK_EXTRA_HALVES);
            analysis.items.push(
                Event {
                    tag: items::BREAK,
                    kind: items::BYTE,
                    flags: 0,
                    bits: 0,
                    value: 0,
                }
                .item(start, end),
            );
            analysis.errors.push(PlantedError::Break { start, end });
            k += 1;
            continue;
        }
        for j in 0..slot.count {
            let spec = slot.frames[j];
            let edge = base + params.samples_up(slot.start + j as u64 * h);
            let end = edge + params.samples_down(h);
            let (kind, value, bits) = match c.mode {
                Mode::Normal => (items::BYTE, spec.value, data),
                Mode::AddressMsb0 | Mode::AddressMsb1 => {
                    let flag = spec.value >> (data - 1) & 1 == 1;
                    (
                        if flag == (c.mode == Mode::AddressMsb1) {
                            items::ADDRESS
                        } else {
                            items::DATA
                        },
                        spec.value & ((1_u16 << (data - 1)) - 1),
                        data - 1,
                    )
                }
            };
            let mut flags = 0;
            if spec.bad_parity {
                flags |= items::PARITY_ERROR;
                analysis.errors.push(PlantedError::BadParity {
                    at: instant(edge, parity_at),
                });
            }
            if spec.bad_stop {
                flags |= items::FRAMING_ERROR;
                analysis.errors.push(PlantedError::BadStop {
                    at: instant(edge, stop_at),
                });
            }
            analysis.items.push(
                Event {
                    tag: items::FRAME,
                    kind,
                    flags,
                    bits,
                    value,
                }
                .item(edge, end),
            );
        }
        k += 1;
    }
    analysis
}

/// The items a correct decode of the first `length` samples must yield, in order, for the slots that
/// end before `length`.
#[must_use]
pub fn expected(setup: &Setup, seed: u64, sample_rate_hz: u64, length: u64) -> Vec<Item> {
    Params::from_setup(setup, seed, sample_rate_hz)
        .map_or_else(Vec::new, |p| analyse(&p, length).items)
}

/// The errors planted in the slots that end before `length`, in order.
#[must_use]
pub fn expected_errors(
    setup: &Setup,
    seed: u64,
    sample_rate_hz: u64,
    length: u64,
) -> Vec<PlantedError> {
    Params::from_setup(setup, seed, sample_rate_hz)
        .map_or_else(Vec::new, |p| analyse(&p, length).errors)
}

/// The length of a slot of a setup (tests lay captures out in whole slots).
#[must_use]
pub fn slot_length(setup: &Setup, sample_rate_hz: u64) -> Option<u64> {
    Params::from_setup(setup, 0, sample_rate_hz).map(|p| p.slot_length())
}
