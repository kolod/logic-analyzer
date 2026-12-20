//! Building parallel bus signals and reading the Parallel decoder's result, for the tests of feature 029.
//!
//! The **bus model** writes the samples of a bus cycle by cycle, independently of the decoder and of the
//! generator: it sets the lines, holds them, raises and lowers a strobe, and reports where each strobe edge
//! is. Tests state what the decoder must find from those positions. The 16 bytes of an item are read by
//! [`Fields::parse`], written from the contract (`contracts/parallel-items.md`), not from the decoder.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

use la_decoders::ChannelRef;
use la_decoders::decoders::parallel::{DESCRIPTOR, ID, create};
use la_decoders::model::{Annotation, Item, Payload, Target};
use la_decoders::run::{ChunkLimits, Outcome, Pass, Sink, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::store::{Budget, Limits};

use crate::common::{Part, capture_from_parts};

/// The channels of the display wiring of the tests: D0 .. D7 on 0 .. 7.
pub const E: u8 = 8;
pub const RS: u8 = 9;
pub const RW: u8 = 10;
/// The channels the captures have.
pub const CHANNELS: u8 = 11;
/// The sample rate of the captures.
pub const RATE: u64 = 1_000_000;

/// Where a strobe pulse was: its first active sample and the first sample after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    pub start: u64,
    pub end: u64,
}

/// The bus model: a word per sample, bit `c` the level of channel `c`.
#[derive(Debug, Clone, Default)]
pub struct Bus {
    words: Vec<u32>,
    level: u32,
}

impl Bus {
    pub fn new() -> Self {
        Self::default()
    }

    /// The position of the next sample.
    pub fn pos(&self) -> u64 {
        self.words.len() as u64
    }

    /// Sets channel `channel` from the next sample on.
    pub fn set(&mut self, channel: u8, high: bool) -> &mut Self {
        if high {
            self.level |= 1 << channel;
        } else {
            self.level &= !(1 << channel);
        }
        self
    }

    /// Puts `value` on the channels `lines`, bit 0 on the first.
    pub fn data(&mut self, value: u32, lines: &[u8]) -> &mut Self {
        for (bit, channel) in lines.iter().enumerate() {
            self.set(*channel, value >> bit & 1 == 1);
        }
        self
    }

    /// Holds the lines as they are for `n` samples.
    pub fn hold(&mut self, n: u64) -> &mut Self {
        for _ in 0..n {
            self.words.push(self.level);
        }
        self
    }

    /// A pulse of `width` samples on `channel`, active low or high, the other lines held as they are.
    pub fn strobe(&mut self, channel: u8, active_low: bool, width: u64) -> Pulse {
        self.set(channel, !active_low);
        let start = self.pos();
        self.hold(width);
        self.set(channel, active_low);
        Pulse {
            start,
            end: self.pos(),
        }
    }

    /// A memory cycle: the address and the data set, 3 samples, the strobe on `channel` (active low) for
    /// 6 samples, then 3 samples with the lines held.
    pub fn memory(&mut self, strobe: u8, address: u32, data: u32) -> Pulse {
        self.data(address, &ADDRESS).data(data, &EIGHT).hold(3);
        let pulse = self.strobe(strobe, true, 6);
        self.hold(3);
        pulse
    }

    /// A pulse of E (active high) of `width` samples, the lines held as they are.
    pub fn e_pulse(&mut self, width: u64) -> Pulse {
        self.set(E, true);
        let start = self.pos();
        self.hold(width);
        self.set(E, false);
        Pulse {
            start,
            end: self.pos(),
        }
    }

    /// A cycle of a display wired directly: RS, R/W and the data set, 4 samples, E high for 10, then 6
    /// samples with the lines held.
    pub fn display(&mut self, rs: bool, read: bool, value: u32, lines: &[u8]) -> Pulse {
        self.set(RS, rs).set(RW, read).data(value, lines).hold(4);
        let pulse = self.e_pulse(10);
        self.hold(6);
        pulse
    }

    pub fn words(&self) -> Vec<u32> {
        self.words.clone()
    }
}

/// The eight data lines on channels 0 .. 7.
pub const EIGHT: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
/// The four data lines of a display in 4-bit mode: D4 .. D7 on channels 4 .. 7.
pub const FOUR: [u8; 4] = [4, 5, 6, 7];

/// The memory wiring: D0 .. D7 on 0 .. 7, A0 .. A7 on 8 .. 15, then the strobes and controls.
pub const ADDRESS: [u8; 8] = [8, 9, 10, 11, 12, 13, 14, 15];
pub const RD: u8 = 16;
pub const WR: u8 = 17;
pub const CS_LINE: u8 = 18;
pub const IO_M_LINE: u8 = 19;
pub const IORD: u8 = 20;
pub const IOWR: u8 = 21;
/// The lines of the memory wiring that are active low, high when idle.
pub const IDLE_HIGH: [u8; 5] = [RD, WR, CS_LINE, IORD, IOWR];
/// The channels of a capture with every line of the wiring of a test (bit `c` of a word).
pub const ALL: u8 = 32;

/// The fields of an item, read by the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fields {
    /// 0 write, 1 read, 2 not known.
    pub direction: u8,
    /// 0 memory, 1 I/O, 2 program, 3 not known.
    pub space: u8,
    /// 0 none, 1 RD, 2 WR, 3 IORD, 4 IOWR, 5 E, 6 PSEN.
    pub strobe: u8,
    pub flags: u8,
    pub address: u32,
    pub address_width: u8,
    pub data: u32,
    pub data_width: u8,
    pub assigned: u8,
    pub levels: u8,
}

pub const ADDRESS_KNOWN: u8 = 1;
pub const DATA_KNOWN: u8 = 2;
pub const ERROR: u8 = 4;
pub const TRUNCATED: u8 = 8;

pub const CS: u8 = 1;
pub const IO_M: u8 = 2;
pub const RS_BIT: u8 = 4;
pub const READY: u8 = 8;
pub const RW_BIT: u8 = 16;

impl Fields {
    /// The fields of a payload of exactly 16 bytes.
    pub fn parse(item: &Item) -> Self {
        assert_eq!(item.kind, "parallel");
        let Payload::Bytes(b) = &item.payload else {
            panic!("not bytes: {:?}", item.payload);
        };
        assert_eq!(b.len(), 16, "{b:?}");
        let be = |at: usize| u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        Self {
            direction: b[0],
            space: b[1],
            strobe: b[2],
            flags: b[3],
            address: be(4),
            address_width: b[8],
            data: be(9),
            data_width: b[13],
            assigned: b[14],
            levels: b[15],
        }
    }

    /// A write or read on E by a display, data known, no address.
    pub fn display(read: bool, data: u32, width: u8, rs: bool) -> Self {
        Self {
            direction: u8::from(read),
            space: 0,
            strobe: 5,
            flags: DATA_KNOWN,
            address: 0,
            address_width: 0,
            data,
            data_width: width,
            assigned: RS_BIT | RW_BIT,
            levels: if rs { RS_BIT } else { 0 } | if read { RW_BIT } else { 0 },
        }
    }
}

/// A setup of Parallel: the data lines `lines` (d0 first), and single roles on channels.
pub fn setup(lines: &[u8], roles: &[(&str, u8)], options: &[(&str, &str)]) -> Setup {
    let mut setup = Setup::new(1, ID);
    for (line, channel) in lines.iter().enumerate() {
        setup
            .channels
            .insert(format!("d{line}"), ChannelRef::Physical(*channel));
    }
    for (role, channel) in roles {
        setup
            .channels
            .insert((*role).to_owned(), ChannelRef::Physical(*channel));
    }
    for (option, value) in options {
        setup
            .options
            .insert((*option).to_owned(), Value::Choice((*value).to_owned()));
    }
    setup
}

/// The display wiring: `lines`, E, RS and R/W, with the preset HD44780's options.
pub fn display_setup(lines: &[u8]) -> Setup {
    setup(
        lines,
        &[("e", E), ("rs", RS), ("rw", RW)],
        &[
            ("preset", "hd44780"),
            ("e_level", "high"),
            ("e_edge", "end"),
            ("rw_read", "high"),
        ],
    )
}

/// What a decode produced.
#[derive(Debug, Clone)]
pub struct Decoded {
    pub lane: Vec<Annotation>,
    /// The overlays, by channel.
    pub overlays: BTreeMap<u8, Vec<Annotation>>,
    pub items: Vec<Item>,
    pub refused: u64,
}

impl Decoded {
    pub fn fields(&self) -> Vec<Fields> {
        self.items.iter().map(Fields::parse).collect()
    }

    /// The spans of the items.
    pub fn spans(&self) -> Vec<(u64, u64)> {
        self.items.iter().map(|i| (i.start, i.end)).collect()
    }
}

/// A memory bus at rest: the active-low lines high.
pub fn memory_bus() -> Bus {
    let mut bus = Bus::new();
    for line in IDLE_HIGH {
        bus.set(line, true);
    }
    bus.hold(2);
    bus
}

/// The memory wiring with `roles` and the preset memory's levels.
pub fn memory_setup(roles: &[(&str, u8)], options: &[(&str, &str)]) -> Setup {
    let mut setup = setup(&EIGHT, roles, options);
    for (line, channel) in ADDRESS.iter().enumerate() {
        setup
            .channels
            .insert(format!("a{line}"), ChannelRef::Physical(*channel));
    }
    setup
}

/// Decodes a closed capture made of `parts` with `setup`, in chunks of `limits`.
pub fn decode_parts(parts: &[Part], setup: &Setup, limits: &ChunkLimits) -> Decoded {
    decode_capture(CHANNELS, parts, setup, limits)
}

/// Decodes the samples of `bus` with `setup`, on a capture of all 32 channels.
pub fn decode_all(bus: &Bus, setup: &Setup) -> Decoded {
    decode_capture(
        ALL,
        &[Part::Samples(bus.words())],
        setup,
        &ChunkLimits::default(),
    )
}

/// Decodes a closed capture of `channels` channels made of `parts`.
pub fn decode_capture(
    channels: u8,
    parts: &[Part],
    setup: &Setup,
    limits: &ChunkLimits,
) -> Decoded {
    let mut capture = capture_from_parts(channels, RATE, parts);
    capture.close().unwrap();
    let mut pass = Pass::new(
        &DESCRIPTOR,
        setup.clone(),
        create(setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    );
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
    let results = pass.sink().results();
    let lane = results
        .lane
        .window(0, u64::MAX)
        .iter()
        .map(|e| e.annotation.clone())
        .collect();
    let mut overlays = BTreeMap::new();
    for (channel, snapshot) in &results.overlays {
        let list: Vec<Annotation> = snapshot
            .window(0, u64::MAX)
            .iter()
            .map(|e| e.annotation.clone())
            .collect();
        if let Some(c) = channel.physical() {
            overlays.insert(c, list);
        }
    }
    for list in overlays.values() {
        assert!(list.iter().all(|a| matches!(a.target, Target::Channel(_))));
    }
    Decoded {
        lane,
        overlays,
        items: pass.sink().items().to_vec(),
        refused: pass.sink().refused().total(),
    }
}

/// Decodes the samples of `bus` with `setup`.
pub fn decode(bus: &Bus, setup: &Setup) -> Decoded {
    decode_parts(
        &[Part::Samples(bus.words())],
        setup,
        &ChunkLimits::default(),
    )
}
