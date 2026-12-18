//! Building SPI bus signals and reading the decoder's result, for the tests of feature 019.
//!
//! The **bus builder** turns frames into samples, 16 samples to a clock period: in a slot the clock
//! idles for samples 0..4, is active for 4..12 and idles for 12..16, so the leading edge is at slot
//! sample 4 and the trailing edge at slot sample 12. In mode CPHA = 0 a data bit is held for the whole
//! slot (it is valid before the leading edge, where it is read); in CPHA = 1 it changes two samples
//! after the start of the slot (before the leading edge, valid at the trailing edge, where it is
//! read). The enable line is active 8 samples before the first slot and 8 samples after the last.
//! The builder is written independently of the decoder and of the generator; tests state their
//! expectations by hand from the positions it reports.
#![allow(dead_code)]

use std::sync::atomic::AtomicBool;

use la_decoders::ChannelRef;
use la_decoders::decoders::spi::{DESCRIPTOR, ID, create};
use la_decoders::model::{Annotation, Item, Kind, Shape, Style, Target, Text};
use la_decoders::run::{ChunkLimits, Outcome, Pass, Sink, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::store::{Budget, Limits};

/// The channels the helpers use.
pub const MOSI: u8 = 0;
pub const MISO: u8 = 1;
pub const CLK: u8 = 2;
pub const EN: u8 = 3;

/// Samples to a clock period, and the lead and tail of the enable line.
pub const SLOT: u64 = 16;
pub const LEAD: u64 = 8;
pub const TAIL: u64 = 8;

/// The palette indexes the decoder uses (as the I2C decoder does).
pub const YELLOW: u8 = 1;
pub const ORANGE: u8 = 6;
pub const GREEN: u8 = 2;
pub const RED: u8 = 0;
pub const GREY: u8 = 7;

/// How the bus is set up.
#[derive(Debug, Clone, Copy)]
pub struct Mode {
    pub cpol: bool,
    pub cpha: bool,
    pub msb: bool,
    pub bits: u8,
    pub enable_high: bool,
    /// The enable line is given to the decoder.
    pub enable: bool,
    pub mosi: bool,
    pub miso: bool,
}

impl Mode {
    /// Mode 0, MSB first, 8 bits, enable active low, both data lines.
    pub fn default_mode() -> Self {
        Self {
            cpol: false,
            cpha: false,
            msb: true,
            bits: 8,
            enable_high: false,
            enable: true,
            mosi: true,
            miso: true,
        }
    }

    /// Whether the sampling edge rises.
    pub fn sampling_rising(&self) -> bool {
        // The leading edge leaves the idle level: it rises when the clock idles low.
        let leading_rising = !self.cpol;
        if self.cpha {
            !leading_rising
        } else {
            leading_rising
        }
    }
}

/// What the builder says about one frame it built.
#[derive(Debug, Clone, Default)]
pub struct FrameInfo {
    /// The first active sample and the first sample after it.
    pub start: u64,
    pub end: u64,
    /// The sampling edges: position and whether it rises.
    pub sampling: Vec<(u64, bool)>,
    /// The words, in order.
    pub words: Vec<WordInfo>,
}

/// One word the builder made.
#[derive(Debug, Clone)]
pub struct WordInfo {
    pub start: u64,
    pub end: u64,
    pub mosi: u64,
    pub miso: u64,
    /// Bits in it (less than the mode's for a cut word).
    pub bits: u8,
}

/// The bus builder.
pub struct Bus {
    pub mode: Mode,
    samples: Vec<u32>,
}

impl Bus {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            samples: Vec::new(),
        }
    }

    pub fn pos(&self) -> u64 {
        self.samples.len() as u64
    }

    fn raw(&mut self, mosi: bool, miso: bool, clk: bool, active: bool, n: u64) {
        let enable_level = if active {
            self.mode.enable_high
        } else {
            !self.mode.enable_high
        };
        let word = u32::from(mosi)
            | (u32::from(miso) << 1)
            | (u32::from(clk) << 2)
            | (u32::from(enable_level) << 3);
        for _ in 0..n {
            self.samples.push(word);
        }
    }

    /// `n` samples with the enable line inactive and the clock idle.
    pub fn idle(&mut self, n: u64) -> &mut Self {
        self.raw(false, false, self.mode.cpol, false, n);
        self
    }

    /// `n` samples with the enable line inactive and the clock at the given level.
    pub fn idle_clock(&mut self, clk: bool, n: u64) -> &mut Self {
        self.raw(false, false, clk, false, n);
        self
    }

    /// `count` clock pulses with the enable line inactive (no frame).
    pub fn inactive_pulses(&mut self, count: u64) -> &mut Self {
        for _ in 0..count {
            for s in 0..SLOT {
                let clk = if (4..12).contains(&s) {
                    !self.mode.cpol
                } else {
                    self.mode.cpol
                };
                self.raw(true, true, clk, false, 1);
            }
        }
        self
    }

    /// Sets the clock level of one sample (to make a clock that is not idle).
    pub fn patch_clock(&mut self, at: u64, clk: bool) {
        let word = &mut self.samples[at as usize];
        *word = (*word & !(1 << 2)) | (u32::from(clk) << 2);
    }

    pub fn words(&self) -> Vec<u32> {
        self.samples.clone()
    }

    /// The bits of the words, in the order they are sent.
    pub fn bits_of(&self, words: &[u64]) -> Vec<bool> {
        let mut bits = Vec::new();
        for word in words {
            for i in 0..self.mode.bits {
                let index = if self.mode.msb {
                    self.mode.bits - 1 - i
                } else {
                    i
                };
                bits.push((word >> index) & 1 == 1);
            }
        }
        bits
    }

    /// A frame of these words (the same on both lines' own values).
    pub fn frame(&mut self, mosi: &[u64], miso: &[u64]) -> FrameInfo {
        let mosi_bits = self.bits_of(mosi);
        let miso_bits = self.bits_of(miso);
        self.frame_bits(&mosi_bits, &miso_bits)
    }

    /// A frame of these bits on the two lines (the same length), cut into words by the mode.
    pub fn frame_bits(&mut self, mosi: &[bool], miso: &[bool]) -> FrameInfo {
        assert_eq!(mosi.len(), miso.len());
        let m = self.mode;
        let n = mosi.len() as u64;
        let start = self.pos();
        let first = (
            mosi.first().copied().unwrap_or(false),
            miso.first().copied().unwrap_or(false),
        );
        self.raw(first.0, first.1, m.cpol, true, LEAD);
        let mut last = first;
        for k in 0..mosi.len() {
            for s in 0..SLOT {
                let source = if m.cpha && s < 2 {
                    k.saturating_sub(1)
                } else {
                    k
                };
                let bit = (mosi[source], miso[source]);
                let clk = if (4..12).contains(&s) {
                    !m.cpol
                } else {
                    m.cpol
                };
                self.raw(bit.0, bit.1, clk, true, 1);
                last = (mosi[k], miso[k]);
            }
        }
        self.raw(last.0, last.1, m.cpol, true, TAIL);
        let end = self.pos();
        // After the frame: the enable line inactive, the data as it was.
        let mut info = FrameInfo {
            start,
            end,
            ..FrameInfo::default()
        };
        let base = |k: u64| start + LEAD + SLOT * k;
        let leading = |k: u64| base(k) + 4;
        let trailing = |k: u64| base(k) + 12;
        for k in 0..n {
            let at = if m.cpha { trailing(k) } else { leading(k) };
            info.sampling.push((at, m.sampling_rising()));
        }
        let bits = u64::from(m.bits);
        let mut k0 = 0;
        while k0 < n {
            let count = bits.min(n - k0);
            let k1 = k0 + count - 1;
            // A block reaches one pulse width (half a slot) before its first reading edge and after its
            // last at most, so a pause of the clock is not part of a word: with the data read at the
            // leading edge it begins half a slot before it (the trailing edge of the bit before, in an
            // unbroken stream), with the data read at the trailing edge it begins at the leading edge
            // and ends half a slot after the trailing edge (the next leading edge, in an unbroken
            // stream).
            let wstart = if m.cpha {
                leading(k0)
            } else {
                leading(k0) - SLOT / 2
            };
            let wend = if m.cpha {
                trailing(k1) + SLOT / 2
            } else {
                trailing(k1)
            };
            let value = |line: &[bool]| {
                let slice = &line[k0 as usize..=k1 as usize];
                let mut v = 0_u64;
                for (i, b) in slice.iter().enumerate() {
                    if *b {
                        let index = if m.msb { slice.len() - 1 - i } else { i };
                        v |= 1 << index;
                    }
                }
                v
            };
            info.words.push(WordInfo {
                start: wstart,
                end: wend,
                mosi: value(mosi),
                miso: value(miso),
                bits: count as u8,
            });
            k0 += count;
        }
        info
    }
}

/// A value as the decoder writes it: hexadecimal, a digit for each four bits.
pub fn hex(value: u64, bits: u8) -> String {
    format!("0x{}", digits(value, bits))
}

/// The same without the `0x`.
pub fn digits(value: u64, bits: u8) -> String {
    let width = usize::from(bits).div_ceil(4).max(1);
    format!("{value:0width$X}")
}

fn key_of(text: &Text) -> String {
    match text {
        Text::Message { key, .. } => (*key).to_owned(),
        Text::Literal(t) => t.clone(),
    }
}

// Constructors of expected annotations.

fn annotation(
    kind: Kind,
    target: Target,
    colour: Option<u8>,
    shape: Shape,
    key: &'static str,
    args: Vec<String>,
    error: bool,
) -> Annotation {
    Annotation {
        kind,
        target,
        style: Style { colour, shape },
        text: Text::Message { key, args },
        error,
    }
}

/// The block of a word on one data line: MOSI is the upper band (orange), MISO the lower (yellow).
pub fn line_block(
    mosi: bool,
    start: u64,
    end: u64,
    key: &'static str,
    args: Vec<String>,
    colour: Option<u8>,
    error: bool,
) -> Annotation {
    annotation(
        Kind::Range { start, end },
        Target::Lane,
        Some(colour.unwrap_or(if mosi { ORANGE } else { YELLOW })),
        if mosi { Shape::Part } else { Shape::Whole },
        key,
        args,
        error,
    )
}

/// The blocks of a word that is whole: one for each data line that is given.
pub fn word_blocks(mode: &Mode, w: &WordInfo) -> Vec<Annotation> {
    let bits = mode.bits;
    let mut blocks = Vec::new();
    if mode.mosi {
        blocks.push(line_block(
            true,
            w.start,
            w.end,
            "ann-spi-word-mosi-full",
            vec![hex(w.mosi, bits), digits(w.mosi, bits)],
            None,
            false,
        ));
    }
    if mode.miso {
        blocks.push(line_block(
            false,
            w.start,
            w.end,
            "ann-spi-word-miso-full",
            vec![hex(w.miso, bits), digits(w.miso, bits)],
            None,
            false,
        ));
    }
    blocks
}

/// The blocks of a word cut short, one for each data line that is given: red when the enable line
/// ended the frame, grey when the capture did.
pub fn incomplete_blocks(
    mode: &Mode,
    start: u64,
    end: u64,
    read: u8,
    mosi: &str,
    miso: &str,
    error: bool,
) -> Vec<Annotation> {
    let colour = Some(if error { RED } else { GREY });
    let mut blocks = Vec::new();
    for (given, is_mosi, value) in [(mode.mosi, true, mosi), (mode.miso, false, miso)] {
        if given {
            blocks.push(line_block(
                is_mosi,
                start,
                end,
                "ann-spi-word-incomplete",
                vec![value.to_owned(), format!("{read}/{}", mode.bits)],
                colour,
                error,
            ));
        }
    }
    blocks
}

/// The arrow on the clock at a sampling edge.
pub fn arrow(at: u64, rising: bool) -> Annotation {
    annotation(
        Kind::Edge { at, rising },
        Target::Channel(ChannelRef::Physical(CLK)),
        None,
        Shape::Arrow,
        "ann-spi-clock-sample",
        Vec::new(),
        false,
    )
}

/// The dots on the enable line at the start and the end of a frame.
pub fn dot(at: u64, start: bool) -> Annotation {
    annotation(
        Kind::Point { at },
        Target::Channel(ChannelRef::Physical(EN)),
        None,
        Shape::Dot,
        if start {
            "ann-spi-enable-start"
        } else {
            "ann-spi-enable-end"
        },
        Vec::new(),
        false,
    )
}

/// All the annotations the decoder must give for a frame that is whole and has no fault.
pub fn expected_frame(mode: &Mode, info: &FrameInfo) -> Vec<Annotation> {
    let mut all = vec![dot(info.start, true), dot(info.end, false)];
    all.extend(info.words.iter().flat_map(|w| word_blocks(mode, w)));
    all.extend(info.sampling.iter().map(|(at, rising)| arrow(*at, *rising)));
    all
}

/// Sorts annotations the way [`Decoded::all`] is sorted.
pub fn sorted(mut list: Vec<Annotation>) -> Vec<Annotation> {
    list.sort_by_key(sort_key);
    list
}

fn sort_key(a: &Annotation) -> (Option<u8>, (u64, u64), String) {
    let channel = match a.target {
        Target::Lane => None,
        Target::Channel(c) => c.physical(),
    };
    (channel, a.span(), key_of(&a.text))
}

// Decoding.

/// The setup of an SPI instance for a mode.
pub fn setup(mode: &Mode) -> Setup {
    let mut setup = Setup::new(1, ID);
    setup
        .channels
        .insert("clk".into(), ChannelRef::Physical(CLK));
    if mode.enable {
        setup
            .channels
            .insert("enable".into(), ChannelRef::Physical(EN));
    }
    if mode.mosi {
        setup
            .channels
            .insert("mosi".into(), ChannelRef::Physical(MOSI));
    }
    if mode.miso {
        setup
            .channels
            .insert("miso".into(), ChannelRef::Physical(MISO));
    }
    let choice = |s: &str| Value::Choice(s.to_owned());
    setup
        .options
        .insert("order".into(), choice(if mode.msb { "msb" } else { "lsb" }));
    setup
        .options
        .insert("bits".into(), Value::Integer(i64::from(mode.bits)));
    setup
        .options
        .insert("cpol".into(), choice(if mode.cpol { "1" } else { "0" }));
    setup
        .options
        .insert("cpha".into(), choice(if mode.cpha { "1" } else { "0" }));
    setup.options.insert(
        "enable_active".into(),
        choice(if mode.enable_high { "high" } else { "low" }),
    );
    setup
}

/// A fresh pass of the decoder over a setup.
pub fn new_pass(setup: &Setup) -> Pass {
    Pass::new(
        &DESCRIPTOR,
        setup.clone(),
        create(setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    )
}

/// What a decode produced.
#[derive(Debug, Clone)]
pub struct Decoded {
    /// Every annotation, sorted.
    pub all: Vec<Annotation>,
    /// The items.
    pub items: Vec<Item>,
    /// How many records the sink refused.
    pub refused: u64,
}

impl Decoded {
    /// The annotations of the lane.
    pub fn lane(&self) -> Vec<Annotation> {
        self.all
            .iter()
            .filter(|a| a.target == Target::Lane)
            .cloned()
            .collect()
    }

    /// The annotations of the overlay on a channel.
    pub fn overlay(&self, channel: u8) -> Vec<Annotation> {
        self.all
            .iter()
            .filter(|a| a.target == Target::Channel(ChannelRef::Physical(channel)))
            .cloned()
            .collect()
    }
}

/// Reads the results of a pass.
pub fn collect(pass: &mut Pass) -> Decoded {
    let results = pass.sink().results();
    let mut all = Vec::new();
    for entry in results.lane.window(0, u64::MAX) {
        all.push(entry.annotation.clone());
    }
    for snapshot in results.overlays.values() {
        for entry in snapshot.window(0, u64::MAX) {
            all.push(entry.annotation.clone());
        }
    }
    Decoded {
        all: sorted(all),
        items: pass.sink().items().to_vec(),
        refused: pass.sink().refused().total(),
    }
}

/// Decodes a closed capture in chunks of `limits`.
pub fn decode_capture(capture: &la_storage::Capture, mode: &Mode, limits: &ChunkLimits) -> Decoded {
    let setup = setup(mode);
    let mut pass = new_pass(&setup);
    let outcome = run_pass(
        &mut pass,
        &capture.reader(),
        limits,
        &AtomicBool::new(false),
        &mut || false,
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Complete);
    collect(&mut pass)
}

/// Decodes a closed capture of `words` (channels as the constants above) for a mode.
pub fn decode_with(words: &[u32], mode: &Mode, limits: &ChunkLimits) -> Decoded {
    let mut capture = crate::common::capture_from_parts(
        4,
        1_000_000,
        &[crate::common::Part::Samples(words.to_vec())],
    );
    capture.close().unwrap();
    decode_capture(&capture, mode, limits)
}

/// Decodes with the default chunk limits.
pub fn decode(words: &[u32], mode: &Mode) -> Decoded {
    decode_with(words, mode, &ChunkLimits::default())
}

/// Decodes a closed capture of `channels` channels with a setup of its own (for tests with more than
/// one instance on the same bus).
pub fn decode_setup_words(
    words: &[u32],
    channels: u8,
    setup: &Setup,
    limits: &ChunkLimits,
) -> Decoded {
    let mut capture = crate::common::capture_from_parts(
        channels,
        1_000_000,
        &[crate::common::Part::Samples(words.to_vec())],
    );
    capture.close().unwrap();
    let mut pass = new_pass(setup);
    let outcome = run_pass(
        &mut pass,
        &capture.reader(),
        limits,
        &AtomicBool::new(false),
        &mut || false,
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Complete);
    collect(&mut pass)
}
