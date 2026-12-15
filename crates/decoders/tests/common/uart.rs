//! Building UART signals and reading the decoder's result, for the tests of feature 020.
//!
//! The **line builder** turns bytes into samples with an exact rational timing of its own, written
//! independently of the decoder and of the generator: the level of the sample `i` of a frame whose start
//! edge is the sample `s` is that of the bit that holds the half bit `⌊(i − s) · 2B · 1000 / (R · skew)⌋`
//! (`skew` is 1000 for a sender at the right speed, 1020 for one whose bit time is 2% longer). Tests
//! state their expectations by hand from the instants it reports: bit `n` is read at
//! `s + ((2n + 1) · R) / (2B)`.
#![allow(dead_code)]

use std::sync::atomic::AtomicBool;

use la_decoders::ChannelRef;
use la_decoders::decoders::uart::{DESCRIPTOR, ID, create};
use la_decoders::model::{Annotation, Item, Kind, Shape, Style, Target, Text};
use la_decoders::run::{ChunkLimits, Outcome, Pass, Sink, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::store::{Budget, Limits};

/// The channel the helpers put the line on.
pub const LINE: u8 = 0;

/// The palette indexes the decoder uses.
pub const RED: u8 = 0;
pub const YELLOW: u8 = 1;
pub const BLUE: u8 = 4;
pub const GREY: u8 = 7;

/// How the line is set up and sampled.
#[derive(Debug, Clone, Copy)]
pub struct Cfg {
    pub rate: u64,
    pub baud: u64,
    pub data_bits: u8,
    /// 0 none, 1 even, 2 odd, 3 mark, 4 space.
    pub parity: u8,
    /// 2, 3 or 4.
    pub stop_halves: u8,
    pub msb: bool,
    pub invert: bool,
    /// 0 normal, 1 address when the top bit is 0, 2 address when it is 1.
    pub mode: u8,
}

impl Cfg {
    /// 9600 baud, 8 data bits, no parity, 1 stop bit, LSB first, normal, sampled at 1 MHz.
    pub fn default_cfg() -> Self {
        Self {
            rate: 1_000_000,
            baud: 9600,
            data_bits: 8,
            parity: 0,
            stop_halves: 2,
            msb: false,
            invert: false,
            mode: 0,
        }
    }

    /// The half bits of a frame.
    pub fn halves(&self) -> u64 {
        2 + 2 * u64::from(self.data_bits)
            + if self.parity == 0 { 0 } else { 2 }
            + u64::from(self.stop_halves)
    }

    /// The number of the first stop bit.
    pub fn stop_index(&self) -> u64 {
        1 + u64::from(self.data_bits) + u64::from(self.parity != 0)
    }

    /// `⌊n · R / (2B)⌋`: the sample that `n` half bits end at, counted from the start edge.
    pub fn after_halves(&self, halves: u64) -> u64 {
        (u128::from(halves) * u128::from(self.rate) / (2 * u128::from(self.baud))) as u64
    }

    /// The same rounded up.
    pub fn after_halves_up(&self, halves: u64) -> u64 {
        (u128::from(halves) * u128::from(self.rate)).div_ceil(2 * u128::from(self.baud)) as u64
    }

    /// The sample at which bit `n` of the frame starting at `start` is read.
    pub fn instant(&self, start: u64, n: u64) -> u64 {
        start + self.after_halves(2 * n + 1)
    }
}

/// What the builder says about one frame it built.
#[derive(Debug, Clone)]
pub struct FrameInfo {
    pub start: u64,
    /// The first sample after the frame, by the nominal timing.
    pub end: u64,
    /// The sample at which each bit (start, data, parity, first stop) is read.
    pub instants: Vec<u64>,
    pub parity_instant: u64,
    pub stop_instant: u64,
    /// The value as sent, `data_bits` wide.
    pub value: u16,
}

/// Faults to put into a frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Faults {
    pub bad_parity: bool,
    pub bad_stop: bool,
}

/// The line builder.
pub struct Line {
    pub cfg: Cfg,
    /// 1000 for the right speed; 1020 for a sender whose bit time is 2% longer.
    pub skew_permille: u64,
    samples: Vec<u32>,
}

impl Line {
    /// A line idle for `length` samples.
    pub fn new(cfg: Cfg, length: u64) -> Self {
        let idle = u32::from(!cfg.invert);
        Self {
            cfg,
            skew_permille: 1000,
            samples: vec![idle; usize::try_from(length).unwrap()],
        }
    }

    pub fn length(&self) -> u64 {
        self.samples.len() as u64
    }

    pub fn words(&self) -> Vec<u32> {
        self.samples.clone()
    }

    fn physical(&self, logical: bool) -> u32 {
        u32::from(logical != self.cfg.invert)
    }

    fn set(&mut self, at: u64, logical: bool) {
        let level = self.physical(logical);
        if let Some(sample) = self.samples.get_mut(usize::try_from(at).unwrap()) {
            *sample = level;
        }
    }

    /// The logical bits of a frame, each with its length in half bits: the start bit, the data bits in
    /// the order sent, the parity bit and the stop bits (as one bit of the stop length).
    fn bits(&self, value: u16, faults: Faults) -> Vec<(bool, u64)> {
        let c = self.cfg;
        let mut bits = vec![(false, 2)];
        let mut ones = 0;
        for i in 0..c.data_bits {
            let place = if c.msb { c.data_bits - 1 - i } else { i };
            let bit = value >> place & 1 == 1;
            ones += u32::from(bit);
            bits.push((bit, 2));
        }
        if c.parity != 0 {
            let mut parity = match c.parity {
                1 => ones % 2 == 1,
                2 => ones % 2 == 0,
                3 => true,
                _ => false,
            };
            if faults.bad_parity {
                parity = !parity;
            }
            bits.push((parity, 2));
        }
        bits.push((!faults.bad_stop, u64::from(c.stop_halves)));
        bits
    }

    /// Writes a frame whose start edge is the sample `start`; the line is idle after it.
    pub fn frame(&mut self, start: u64, value: u16, faults: Faults) -> FrameInfo {
        let c = self.cfg;
        let bits = self.bits(value, faults);
        let total: u64 = bits.iter().map(|(_, halves)| *halves).sum();
        // The sender's bit time may be skewed: its frame is that much longer or shorter.
        let sent_samples = (u128::from(total) * u128::from(c.rate) * u128::from(self.skew_permille))
            .div_ceil(2 * u128::from(c.baud) * 1000) as u64;
        for offset in 0..sent_samples {
            let half = (u128::from(offset) * 2 * u128::from(c.baud) * 1000
                / (u128::from(c.rate) * u128::from(self.skew_permille)))
                as u64;
            let mut at = 0;
            let mut level = true;
            for (bit, halves) in &bits {
                if half < at + halves {
                    level = *bit;
                    break;
                }
                at += halves;
            }
            self.set(start + offset, level);
        }
        let instants: Vec<u64> = (0..=c.stop_index()).map(|n| c.instant(start, n)).collect();
        FrameInfo {
            start,
            end: start + c.after_halves(c.halves()),
            parity_instant: c.instant(start, 1 + u64::from(c.data_bits)),
            stop_instant: c.instant(start, c.stop_index()),
            instants,
            value,
        }
    }

    /// The start edge of a frame that follows the one that began at `start` without a pause.
    pub fn next_start(&self, start: u64) -> u64 {
        start + self.cfg.after_halves_up(self.cfg.halves())
    }

    /// Holds the line at the start level from `from` to `to`.
    pub fn hold_start_level(&mut self, from: u64, to: u64) {
        for at in from..to {
            self.set(at, false);
        }
    }

    /// Holds the line at the idle level from `from` to `to`.
    pub fn hold_idle(&mut self, from: u64, to: u64) {
        for at in from..to {
            self.set(at, true);
        }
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

/// A value as the decoder writes it: hexadecimal, a digit for each four bits, with its `0x`.
pub fn hex(value: u16, bits: u8) -> String {
    format!("0x{}", digits(value, bits))
}

/// The same without the `0x`.
pub fn digits(value: u16, bits: u8) -> String {
    let width = usize::from(bits).div_ceil(4).max(1);
    format!("{value:0width$X}")
}

/// The block of a byte of a link with no address flag.
pub fn byte_block(start: u64, end: u64, value: u16, bits: u8, error: bool) -> Annotation {
    let mut args = vec![hex(value, bits), digits(value, bits)];
    let key = match u8::try_from(value)
        .ok()
        .filter(|b| (0x20..=0x7E).contains(b))
    {
        Some(b) => {
            args.push(format!("'{}'", char::from(b)));
            "ann-uart-char-full"
        }
        None => "ann-uart-byte-full",
    };
    annotation(
        Kind::Range { start, end },
        Target::Lane,
        Some(if error { RED } else { YELLOW }),
        Shape::Part,
        key,
        args,
        error,
    )
}

/// The block of an address frame (`address`) or of a data frame of a link with an address flag.
pub fn flagged_block(
    start: u64,
    end: u64,
    value: u16,
    bits: u8,
    address: bool,
    error: bool,
) -> Annotation {
    annotation(
        Kind::Range { start, end },
        Target::Lane,
        Some(if error {
            RED
        } else if address {
            BLUE
        } else {
            YELLOW
        }),
        Shape::Part,
        if address {
            "ann-uart-address-full"
        } else {
            "ann-uart-data-full"
        },
        vec![hex(value, bits), digits(value, bits)],
        error,
    )
}

/// The block of a frame the capture ended inside, or that lost samples.
pub fn incomplete_block(start: u64, end: u64) -> Annotation {
    annotation(
        Kind::Range { start, end },
        Target::Lane,
        Some(GREY),
        Shape::Part,
        "ann-uart-incomplete",
        Vec::new(),
        false,
    )
}

/// The block of a break.
pub fn break_block(start: u64, end: u64) -> Annotation {
    annotation(
        Kind::Range { start, end },
        Target::Lane,
        Some(RED),
        Shape::Part,
        "ann-uart-break",
        Vec::new(),
        true,
    )
}

/// The dot at the start of a frame.
pub fn dot(at: u64) -> Annotation {
    annotation(
        Kind::Point { at },
        Target::Channel(ChannelRef::Physical(LINE)),
        None,
        Shape::Dot,
        "ann-uart-start",
        Vec::new(),
        false,
    )
}

/// The arrow at the instant a bit is read.
pub fn arrow(at: u64) -> Annotation {
    annotation(
        Kind::Point { at },
        Target::Channel(ChannelRef::Physical(LINE)),
        None,
        Shape::Arrow,
        "ann-uart-bit-read",
        Vec::new(),
        false,
    )
}

/// The mark at a wrong parity bit or a stop bit that is not at the stop level.
pub fn flag(at: u64, parity: bool) -> Annotation {
    annotation(
        Kind::Point { at },
        Target::Lane,
        None,
        Shape::Flag,
        if parity {
            "ann-uart-error-parity"
        } else {
            "ann-uart-error-framing"
        },
        Vec::new(),
        true,
    )
}

/// What the decoder must show of a good frame of a link with no address flag.
pub fn expected_byte(cfg: &Cfg, info: &FrameInfo) -> Vec<Annotation> {
    let mut all = vec![
        byte_block(info.start, info.end, info.value, cfg.data_bits, false),
        dot(info.start),
    ];
    all.extend(info.instants.iter().map(|at| arrow(*at)));
    all
}

/// Sorts annotations the way [`Decoded::all`] is sorted.
pub fn sorted(mut list: Vec<Annotation>) -> Vec<Annotation> {
    list.sort_by_key(sort_key);
    list
}

fn key_of(text: &Text) -> String {
    match text {
        Text::Message { key, .. } => (*key).to_owned(),
        Text::Literal(t) => t.clone(),
    }
}

fn sort_key(a: &Annotation) -> (Option<u8>, (u64, u64), String) {
    let channel = match a.target {
        Target::Lane => None,
        Target::Channel(c) => c.physical(),
    };
    (channel, a.span(), key_of(&a.text))
}

// Decoding.

/// The setup of a UART instance for a configuration.
pub fn setup(cfg: &Cfg) -> Setup {
    let mut setup = Setup::new(1, ID);
    setup
        .channels
        .insert("line".into(), ChannelRef::Physical(LINE));
    let choice = |s: &str| Value::Choice(s.to_owned());
    setup.options.insert(
        "baud".into(),
        Value::Integer(i64::try_from(cfg.baud).unwrap()),
    );
    setup
        .options
        .insert("data_bits".into(), Value::Integer(i64::from(cfg.data_bits)));
    setup.options.insert(
        "parity".into(),
        choice(["none", "even", "odd", "mark", "space"][usize::from(cfg.parity)]),
    );
    setup.options.insert(
        "stop_bits".into(),
        choice(match cfg.stop_halves {
            2 => "1",
            3 => "1.5",
            _ => "2",
        }),
    );
    setup
        .options
        .insert("order".into(), choice(if cfg.msb { "msb" } else { "lsb" }));
    setup
        .options
        .insert("invert".into(), Value::Boolean(cfg.invert));
    setup.options.insert(
        "mode".into(),
        choice(["normal", "address_msb0", "address_msb1"][usize::from(cfg.mode)]),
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

    /// The annotations of the overlay on the line.
    pub fn overlay(&self) -> Vec<Annotation> {
        self.all
            .iter()
            .filter(|a| a.target == Target::Channel(ChannelRef::Physical(LINE)))
            .cloned()
            .collect()
    }

    /// The annotations that are errors.
    pub fn errors(&self) -> Vec<Annotation> {
        self.all.iter().filter(|a| a.error).cloned().collect()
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
pub fn decode_capture(
    capture: &la_storage::Capture,
    setup: &Setup,
    limits: &ChunkLimits,
) -> Decoded {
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

/// Decodes a closed capture of `words` (the line on channel 0) sampled at the configuration's rate.
pub fn decode_with(words: &[u32], cfg: &Cfg, limits: &ChunkLimits) -> Decoded {
    let mut capture = crate::common::capture_from_parts(
        1,
        cfg.rate,
        &[crate::common::Part::Samples(words.to_vec())],
    );
    capture.close().unwrap();
    decode_capture(&capture, &setup(cfg), limits)
}

/// Decodes with the default chunk limits.
pub fn decode(words: &[u32], cfg: &Cfg) -> Decoded {
    decode_with(words, cfg, &ChunkLimits::default())
}
