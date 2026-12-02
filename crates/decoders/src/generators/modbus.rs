//! The generator of the Modbus RTU decoder (`specs/021-modbus-rtu-decoder/research.md`, R14 and R15).
//!
//! The decoder reads UART decoders, so the generator makes the signal on the channels of the UART decoders
//! under it, with the UART renderer ([`Framer`]) drawing the frames of the bytes it chooses. Time is cut into
//! **slots** of one fixed length; slot `k` holds one conversation (a request, a silence, the answer), a pure
//! function of the seed and `k`, so any way of asking for the samples gives the same signal.
//!
//! With `errors` on, about one conversation in `error_rate` carries a planted error: a flipped bit in the
//! check value of the request or of the answer, an answer cut to two or three bytes (two inputs only), or no
//! answer at all.

// Everything here is arithmetic on values bounded when the parameters are made (a message is at most 60
// bytes, a slot some thousand characters) and on positions divided by a slot length greater than zero;
// `sample` runs for every sample of a capture, so the plain operators are kept.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use std::sync::Arc;

use la_devices::SignalSource;

use super::clocked_bits::{instance_seed, mix};
use super::composite::Claim;
use super::uart::{FrameSpec, Framer};
use crate::decoders::modbus::crc::crc_bytes;
use crate::decoders::modbus::framing::silence_samples;
use crate::decoders::modbus::items::{
    BROADCAST, CRC_BAD, EXCEPTION, Event, MESSAGE, REQUEST, RESPONSE, TOO_SHORT, UNANSWERED,
};
use crate::decoders::modbus::{ID, options};
use crate::decoders::uart::settings as uart_settings;
use crate::model::Item;
use crate::setup::Setup;

/// The generator option: 1 plants errors (the key the application edits).
pub use super::uart::{DEFAULT_ERROR_RATE, OPTION_ERROR_RATE, OPTION_ERRORS};

/// The most bytes of a request the generator makes.
const MAX_REQUEST: u64 = 40;
/// The most bytes of an answer the generator makes.
const MAX_RESPONSE: u64 = 60;
/// The functions the generator makes.
const FUNCTIONS: [u8; 11] = [1, 2, 3, 4, 5, 6, 15, 16, 22, 23, 43];

/// An error the generator planted, with where the decoder must report it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantedError {
    /// A wrong check value: the first sample of its first byte.
    BadCrc {
        /// Where the mark is.
        at: u64,
    },
    /// An answer cut to two or three bytes: its span.
    Cut {
        /// The first sample of the first byte.
        start: u64,
        /// One past the last sample of the last byte.
        end: u64,
    },
    /// A request that got no answer: where the mark is.
    NoAnswer {
        /// Where the mark is.
        at: u64,
    },
}

impl PlantedError {
    /// Where the error begins, for sorting.
    #[must_use]
    pub fn position(&self) -> u64 {
        match self {
            Self::BadCrc { at } | Self::NoAnswer { at } => *at,
            Self::Cut { start, .. } => *start,
        }
    }
}

/// One line of the signal: a channel and how its frames are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line {
    channel: u8,
    framer: Framer,
    invert: bool,
}

/// The parameters of a generator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Params {
    /// The line of the master and, with two inputs, the line of the slave.
    lines: Vec<Line>,
    rate: u64,
    silence_us: u64,
    errors: bool,
    error_rate: u64,
    seed: u64,
}

/// What a slot holds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Conversation {
    request: Vec<u8>,
    response: Option<Vec<u8>>,
    request_flags: u16,
    response_flags: u16,
    /// The sample of the slot at which the request begins, and the answer.
    request_at: u64,
    response_at: u64,
    request_frames: Vec<FrameSpec>,
    response_frames: Vec<FrameSpec>,
    /// A request with no answer that the generator planted.
    no_answer: bool,
    /// A check value flipped, in the request or the answer.
    bad_crc: Option<bool>,
    /// An answer cut short.
    cut: bool,
}

/// What the planted error of a conversation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plant {
    None,
    RequestCrc,
    ResponseCrc,
    Cut,
    NoAnswer,
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64, k: u64) -> Self {
        Self(mix(
            seed ^ mix(k.wrapping_mul(0x9E37_79B9).wrapping_add(0x51))
        ))
    }

    fn next(&mut self) -> u64 {
        self.0 = mix(self.0.wrapping_add(0x9E37_79B9_7F4A_7C15));
        self.0
    }

    fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 { 0 } else { self.next() % bound }
    }
}

fn be16(value: u16) -> [u8; 2] {
    value.to_be_bytes()
}

fn with_crc(mut body: Vec<u8>) -> Vec<u8> {
    let crc = crc_bytes(&body);
    body.extend(crc);
    body
}

fn random_bytes(rng: &mut Rng, count: usize) -> Vec<u8> {
    (0..count).map(|_| rng.next() as u8).collect()
}

/// A request and the answer to it, as bodies without their check values.
fn pdu(rng: &mut Rng, slave: u8, function: u8) -> (Vec<u8>, Vec<u8>) {
    let addr = rng.below(65_000) as u16;
    let mut request = vec![slave, function];
    let mut response = vec![slave, function];
    match function {
        1 | 2 => {
            let qty = 1 + rng.below(64) as u16;
            request.extend(be16(addr));
            request.extend(be16(qty));
            let count = usize::from(qty).div_ceil(8);
            response.push(count as u8);
            response.extend(random_bytes(rng, count));
        }
        3 | 4 => {
            let qty = 1 + rng.below(16) as u16;
            request.extend(be16(addr));
            request.extend(be16(qty));
            response.push((qty * 2) as u8);
            response.extend(random_bytes(rng, usize::from(qty) * 2));
        }
        5 => {
            let value = if rng.below(2) == 0 { 0xFF00 } else { 0 };
            request.extend(be16(addr));
            request.extend(be16(value));
            response = request.clone();
        }
        6 => {
            let value = rng.below(65_536) as u16;
            request.extend(be16(addr));
            request.extend(be16(value));
            response = request.clone();
        }
        15 => {
            let qty = 1 + rng.below(64) as u16;
            let count = usize::from(qty).div_ceil(8);
            request.extend(be16(addr));
            request.extend(be16(qty));
            request.push(count as u8);
            request.extend(random_bytes(rng, count));
            response.extend(be16(addr));
            response.extend(be16(qty));
        }
        16 => {
            let qty = 1 + rng.below(8) as u16;
            request.extend(be16(addr));
            request.extend(be16(qty));
            request.push((qty * 2) as u8);
            request.extend(random_bytes(rng, usize::from(qty) * 2));
            response.extend(be16(addr));
            response.extend(be16(qty));
        }
        22 => {
            request.extend(be16(addr));
            request.extend(be16(rng.below(65_536) as u16));
            request.extend(be16(rng.below(65_536) as u16));
            response = request.clone();
        }
        23 => {
            let read_qty = 1 + rng.below(8) as u16;
            let write_qty = 1 + rng.below(4) as u16;
            let write_addr = rng.below(65_000) as u16;
            request.extend(be16(addr));
            request.extend(be16(read_qty));
            request.extend(be16(write_addr));
            request.extend(be16(write_qty));
            request.push((write_qty * 2) as u8);
            request.extend(random_bytes(rng, usize::from(write_qty) * 2));
            response.push((read_qty * 2) as u8);
            response.extend(random_bytes(rng, usize::from(read_qty) * 2));
        }
        _ => {
            // 43: read device identification (MEI type 14), the basic category, one object.
            let code = 1 + rng.below(3) as u8;
            request.extend([0x0E, code, 0x00]);
            let text: Vec<u8> = (0..5 + rng.below(10))
                .map(|_| b'A' + rng.below(26) as u8)
                .collect();
            response.extend([0x0E, code, 0x01, 0x00, 0x00, 0x01, 0x00, text.len() as u8]);
            response.extend(text);
        }
    }
    (request, response)
}

impl Params {
    /// The parameters of the generator of a Modbus decoder's setup, with all the setups of the capture (it
    /// reads the settings and the channels of the UART decoders under it); `None` unless at least one input
    /// is a UART decoder with its line assigned and 8 data bits, the two lines are different channels, and
    /// the sample rate leaves at least three samples to a bit.
    #[must_use]
    pub fn from_setups(
        setup: &Setup,
        all: &[Setup],
        seed: u64,
        sample_rate_hz: u64,
    ) -> Option<Self> {
        if setup.decoder != ID {
            return None;
        }
        let modbus = options(setup).ok()?;
        let mut lines: Vec<Line> = Vec::new();
        let mut taken: Vec<u32> = Vec::new();
        for role in ["tx", "rx"] {
            let Some(below) = setup.inputs.get(role) else {
                continue;
            };
            if taken.contains(below) {
                continue;
            }
            let lower = all.iter().find(|s| s.instance == *below)?;
            let channel = *lower.channels.get("line")?;
            let settings = uart_settings(lower).ok()?;
            if settings.data_bits != 8 || sample_rate_hz < settings.baud.saturating_mul(3) {
                return None;
            }
            if lines.iter().any(|l| l.channel == channel) {
                return None;
            }
            taken.push(*below);
            lines.push(Line {
                channel,
                framer: Framer::new(settings, sample_rate_hz),
                invert: settings.invert,
            });
        }
        if lines.is_empty() {
            return None;
        }
        let option = |key: &str, default: i64| setup.generator.get(key).copied().unwrap_or(default);
        Some(Self {
            lines,
            rate: sample_rate_hz,
            silence_us: modbus.silence_us,
            errors: option(OPTION_ERRORS, 0) != 0,
            error_rate: option(OPTION_ERROR_RATE, DEFAULT_ERROR_RATE).clamp(2, i64::MAX) as u64,
            seed: instance_seed(seed, setup.instance),
        })
    }

    fn two(&self) -> bool {
        self.lines.len() > 1
    }

    /// The samples of a character on the master's line.
    fn character(&self) -> u64 {
        self.lines[0]
            .framer
            .samples_down(self.lines[0].framer.halves())
    }

    /// The silence that separates messages, in samples (the same rule as the decoder's).
    #[must_use]
    pub fn silence(&self) -> u64 {
        silence_samples(self.character(), self.rate, self.silence_us)
    }

    fn longest_character(&self) -> u64 {
        self.lines
            .iter()
            .map(|l| l.framer.samples_up(l.framer.halves()))
            .max()
            .unwrap_or(1)
    }

    /// The length of a slot in samples (it does not depend on the content).
    #[must_use]
    pub fn slot_length(&self) -> u64 {
        let s = self.silence();
        let c = self.longest_character();
        let request = self.lines[0]
            .framer
            .samples_up(MAX_REQUEST * self.lines[0].framer.halves());
        let answer_line = self.lines.last().copied().unwrap_or(self.lines[0]);
        let response = answer_line
            .framer
            .samples_up(MAX_RESPONSE * answer_line.framer.halves());
        (s + 3 * c) + request + (s + 4 * c) + response + (s + 2 * c)
    }

    /// The slave and the plant of conversation `k`: drawn first so that the next one can look back.
    fn head(&self, k: u64) -> (u8, Plant) {
        let mut rng = Rng::new(self.seed, k);
        let slave = 1 + rng.below(247) as u8;
        let roll = rng.below(self.error_rate);
        let kind = rng.below(4);
        let plant = if self.errors && roll == 0 {
            match kind {
                0 => Plant::RequestCrc,
                1 => Plant::ResponseCrc,
                2 if self.two() => Plant::Cut,
                2 => Plant::ResponseCrc,
                _ => Plant::NoAnswer,
            }
        } else {
            Plant::None
        };
        (slave, plant)
    }

    fn conversation(&self, k: u64) -> Conversation {
        let (mut slave, mut plant) = self.head(k);
        // On one line, a request that follows one that got no answer must not look like its answer.
        if k > 0 {
            let (before, before_plant) = self.head(k - 1);
            if before_plant == Plant::NoAnswer && before == slave {
                slave = if slave == 247 { 1 } else { slave + 1 };
            }
        }
        let mut rng = Rng::new(self.seed, k);
        rng.next();
        rng.next();
        rng.next();
        let function = FUNCTIONS[rng.below(FUNCTIONS.len() as u64) as usize];
        // About one write in eight goes to everyone and gets no answer.
        if matches!(function, 5 | 6 | 15 | 16 | 22) && rng.below(8) == 0 {
            slave = 0;
        }
        let (request_body, response_body) = pdu(&mut rng, slave, function);
        let broadcast = slave == 0;
        let exception = !broadcast && plant == Plant::None && rng.below(8) == 0;
        let response_body = if exception {
            let code = [1, 2, 3, 4, 6][rng.below(5) as usize];
            vec![slave, function | 0x80, code]
        } else {
            response_body
        };
        if broadcast && plant != Plant::RequestCrc {
            plant = Plant::None;
        }
        let mut request = with_crc(request_body);
        let mut request_flags = if broadcast { BROADCAST } else { 0 };
        let mut response =
            (!broadcast && plant != Plant::NoAnswer).then(|| with_crc(response_body));
        let mut response_flags = if exception { EXCEPTION } else { 0 };
        let mut bad_crc = None;
        let mut cut = false;
        match plant {
            Plant::RequestCrc => {
                let last = request.len() - 1;
                request[last] ^= 1 << rng.below(8);
                request_flags |= CRC_BAD;
                bad_crc = Some(false);
            }
            Plant::ResponseCrc => {
                if let Some(bytes) = response.as_mut() {
                    let last = bytes.len() - 1;
                    bytes[last] ^= 1 << rng.below(8);
                    response_flags |= CRC_BAD;
                    bad_crc = Some(true);
                }
            }
            Plant::Cut => {
                if let (Some(bytes), false) = (response.as_mut(), exception) {
                    bytes.truncate(2 + rng.below(2) as usize);
                    response_flags |= TOO_SHORT;
                    cut = true;
                }
            }
            Plant::NoAnswer | Plant::None => {}
        }
        let no_answer = plant == Plant::NoAnswer && !broadcast;
        let s = self.silence();
        let c = self.longest_character();
        let request_at = s + c * (1 + rng.below(3));
        let request_frames: Vec<FrameSpec> = request.iter().map(|b| frame(*b)).collect();
        let response_frames: Vec<FrameSpec> = response
            .as_ref()
            .map(|r| r.iter().map(|b| frame(*b)).collect())
            .unwrap_or_default();
        let (_, request_end) = self.span(0, request_at, request.len());
        let response_at = request_end + s + c * rng.below(5);
        Conversation {
            request,
            response,
            request_flags,
            response_flags,
            request_at,
            response_at,
            request_frames,
            response_frames,
            no_answer,
            bad_crc,
            cut,
        }
    }

    /// The first sample of the first byte and one past the last sample of the last, of `count` bytes
    /// laid end to end from `at` on line `line`.
    fn span(&self, line: usize, at: u64, count: usize) -> (u64, u64) {
        let framer = self.lines[line.min(self.lines.len() - 1)].framer;
        let h = framer.halves();
        let last = at + framer.samples_up((count as u64).saturating_sub(1) * h);
        (at, last + framer.samples_down(h))
    }

    /// The first sample of byte `index` of bytes laid out from `at`.
    fn byte_start(&self, line: usize, at: u64, index: usize) -> u64 {
        let framer = self.lines[line.min(self.lines.len() - 1)].framer;
        at + framer.samples_up(index as u64 * framer.halves())
    }

    fn burst_level(framer: &Framer, frames: &[FrameSpec], at: u64, offset: u64) -> bool {
        if frames.is_empty() || offset < at {
            return true;
        }
        framer.level(frames, 0, framer.half_at(offset - at))
    }

    /// The word of the sample `offset` samples into a slot.
    fn sample(&self, conversation: &Conversation, offset: u64) -> u32 {
        let mut word = 0_u32;
        for (index, line) in self.lines.iter().enumerate() {
            let mut logical = true;
            if index == 0 {
                logical &= Self::burst_level(
                    &line.framer,
                    &conversation.request_frames,
                    conversation.request_at,
                    offset,
                );
            }
            if index == 1 || !self.two() {
                logical &= Self::burst_level(
                    &line.framer,
                    &conversation.response_frames,
                    conversation.response_at,
                    offset,
                );
            }
            word |= u32::from(logical != line.invert) << line.channel;
        }
        word
    }
}

fn frame(byte: u8) -> FrameSpec {
    FrameSpec {
        value: u16::from(byte),
        bad_parity: false,
        bad_stop: false,
    }
}

/// The source of the samples.
pub struct ModbusSource {
    params: Params,
    slot_length: u64,
    cache: Option<(u64, Conversation)>,
}

impl SignalSource for ModbusSource {
    fn fill(&mut self, start: u64, out: &mut [u32]) {
        let mut position = start;
        for word in out.iter_mut() {
            let k = position / self.slot_length;
            if self.cache.as_ref().is_none_or(|(cached, _)| *cached != k) {
                self.cache = Some((k, self.params.conversation(k)));
            }
            if let Some((_, conversation)) = &self.cache {
                *word = self
                    .params
                    .sample(conversation, position % self.slot_length);
            }
            position = position.saturating_add(1);
        }
    }
}

/// The source for a Modbus decoder's setup, all the setups, a capture seed and the sample rate.
#[must_use]
pub fn source(
    setup: &Setup,
    all: &[Setup],
    seed: u64,
    sample_rate_hz: u64,
) -> Option<ModbusSource> {
    Params::from_setups(setup, all, seed, sample_rate_hz).map(|params| ModbusSource {
        slot_length: params.slot_length(),
        params,
        cache: None,
    })
}

/// The claim of the generator of a Modbus decoder: the channels of the UART decoders under it.
#[must_use]
pub fn claim(setup: &Setup, all: &[Setup]) -> Option<Claim> {
    let mut mask = 0_u32;
    let mut any = false;
    for role in ["tx", "rx"] {
        let Some(below) = setup.inputs.get(role) else {
            continue;
        };
        let lower = all.iter().find(|s| s.instance == *below)?;
        mask |= 1_u32.checked_shl(u32::from(*lower.channels.get("line")?))?;
        any = true;
    }
    if !any {
        return None;
    }
    let setup = setup.clone();
    let all = all.to_vec();
    Some(Claim {
        channels: mask,
        make: Arc::new(move |seed, rate| {
            source(&setup, &all, seed, rate).map(|s| Box::new(s) as Box<dyn SignalSource>)
        }),
    })
}

struct Analysis {
    items: Vec<Item>,
    errors: Vec<PlantedError>,
}

fn analyse(params: &Params, length: u64) -> Analysis {
    let mut analysis = Analysis {
        items: Vec::new(),
        errors: Vec::new(),
    };
    let slot = params.slot_length();
    let silence = params.silence();
    let message = |direction: u8, flags: u16, bytes: &[u8], start: u64, end: u64| -> Item {
        let data = if bytes.len() >= 4 {
            bytes[2..bytes.len() - 2].to_vec()
        } else {
            Vec::new()
        };
        Event {
            tag: MESSAGE,
            direction,
            flags,
            slave: bytes.first().copied().unwrap_or(0),
            function: bytes.get(1).copied().unwrap_or(0),
            data,
        }
        .item(start, end)
    };
    let mut k = 0_u64;
    while (k + 1) * slot <= length {
        let base = k * slot;
        let c = params.conversation(k);
        let (start, end) = params.span(0, base + c.request_at, c.request.len());
        analysis
            .items
            .push(message(REQUEST, c.request_flags, &c.request, start, end));
        if c.bad_crc == Some(false) {
            analysis.errors.push(PlantedError::BadCrc {
                at: params.byte_start(0, base + c.request_at, c.request.len() - 2),
            });
        }
        if let Some(response) = &c.response {
            let line = usize::from(params.two());
            let (rs, re) = params.span(line, base + c.response_at, response.len());
            analysis
                .items
                .push(message(RESPONSE, c.response_flags, response, rs, re));
            if c.bad_crc == Some(true) {
                analysis.errors.push(PlantedError::BadCrc {
                    at: params.byte_start(line, base + c.response_at, response.len() - 2),
                });
            }
            if c.cut {
                analysis
                    .errors
                    .push(PlantedError::Cut { start: rs, end: re });
            }
        } else if c.no_answer {
            let at = end + silence;
            analysis.items.push(
                Event {
                    tag: UNANSWERED,
                    direction: REQUEST,
                    flags: 0,
                    slave: c.request[0],
                    function: c.request[1],
                    data: Vec::new(),
                }
                .item(at, at),
            );
            analysis.errors.push(PlantedError::NoAnswer { at });
        }
        k += 1;
    }
    analysis
}

/// The items a correct decode of the first `length` samples must yield, in order, for the slots that end
/// inside them.
#[must_use]
pub fn expected(
    setup: &Setup,
    all: &[Setup],
    seed: u64,
    sample_rate_hz: u64,
    length: u64,
) -> Vec<Item> {
    Params::from_setups(setup, all, seed, sample_rate_hz)
        .map_or_else(Vec::new, |p| analyse(&p, length).items)
}

/// The errors planted in the slots that end inside the first `length` samples, in order.
#[must_use]
pub fn expected_errors(
    setup: &Setup,
    all: &[Setup],
    seed: u64,
    sample_rate_hz: u64,
    length: u64,
) -> Vec<PlantedError> {
    Params::from_setups(setup, all, seed, sample_rate_hz).map_or_else(Vec::new, |p| {
        let mut errors = analyse(&p, length).errors;
        errors.sort_by_key(PlantedError::position);
        errors
    })
}

/// The length of a slot (tests lay captures out in whole slots).
#[must_use]
pub fn slot_length(setup: &Setup, all: &[Setup], sample_rate_hz: u64) -> Option<u64> {
    Params::from_setups(setup, all, 0, sample_rate_hz).map(|p| p.slot_length())
}
