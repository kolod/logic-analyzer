//! Building the items of UART decoders and reading the result of the Modbus RTU decoder, for the tests
//! of feature 021.
//!
//! The **wire** turns bytes into the items a UART decoder would produce, with a character time and a gap of its
//! own and no use of the UART decoder, so the tests state their expectations by hand from the spans it
//! reports: byte `i` of a message that starts at `s` occupies `[s + i·C, s + (i+1)·C)`.
#![allow(dead_code)]

use std::sync::atomic::AtomicBool;

use la_decoders::decoders::modbus::items::{Event, MESSAGE};
use la_decoders::decoders::modbus::{DESCRIPTOR, create};
use la_decoders::decoders::uart::items as uart;
use la_decoders::model::{Annotation, Item, Kind, Shape, Style, Target, Text};
use la_decoders::run::{Pass, Sink, run_item_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::stack::{ItemInput, ItemStream};
use la_decoders::store::{Budget, Limits};

/// The palette indexes the decoder uses.
pub const RED: u8 = 0;
pub const GREEN: u8 = 2;
pub const BLUE: u8 = 4;
pub const ORANGE: u8 = 6;
pub const GREY: u8 = 7;

/// The sample rate of the tests: a character of `C` samples is `C` microseconds.
pub const RATE: u64 = 1_000_000;

/// The table of the CRC, written for the tests apart from the decoder's.
pub fn crc(bytes: &[u8]) -> [u8; 2] {
    let mut crc = 0xFFFF_u16;
    for byte in bytes {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
        }
    }
    crc.to_le_bytes()
}

/// A message with its check value appended.
pub fn with_crc(body: &[u8]) -> Vec<u8> {
    let mut all = body.to_vec();
    all.extend(crc(body));
    all
}

/// What is wrong with a byte on the line.
#[derive(Clone, Copy, Default)]
pub struct Damage {
    pub parity: bool,
    pub framing: bool,
    pub incomplete: bool,
    /// The frame is not 8 bits wide.
    pub bits: Option<u8>,
}

/// The items a UART decoder would produce for bytes laid end to end.
pub struct Wire {
    /// The samples of one character (a frame).
    pub character: u64,
}

impl Wire {
    pub fn new(character: u64) -> Self {
        Self { character }
    }

    /// The item of one byte starting at `start`.
    pub fn byte(&self, value: u8, start: u64, damage: Damage) -> Item {
        let mut flags = 0;
        if damage.parity {
            flags |= uart::PARITY_ERROR;
        }
        if damage.framing {
            flags |= uart::FRAMING_ERROR;
        }
        if damage.incomplete {
            flags |= uart::INCOMPLETE;
        }
        uart::Event {
            tag: uart::FRAME,
            kind: uart::BYTE,
            flags,
            bits: damage.bits.unwrap_or(8),
            value: u16::from(value),
        }
        .item(start, start + self.character)
    }

    /// Bytes laid end to end from `start`.
    pub fn bytes(&self, bytes: &[u8], start: u64) -> Vec<Item> {
        bytes
            .iter()
            .enumerate()
            .map(|(i, b)| self.byte(*b, start + i as u64 * self.character, Damage::default()))
            .collect()
    }

    /// Bytes with damage on some of them (`(index, damage)`).
    pub fn damaged(&self, bytes: &[u8], start: u64, damage: &[(usize, Damage)]) -> Vec<Item> {
        bytes
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let d = damage
                    .iter()
                    .find(|(at, _)| *at == i)
                    .map_or_else(Damage::default, |(_, d)| *d);
                self.byte(*b, start + i as u64 * self.character, d)
            })
            .collect()
    }

    /// A break over `[start, end)`.
    pub fn line_break(&self, start: u64, end: u64) -> Item {
        uart::Event {
            tag: uart::BREAK,
            kind: uart::BYTE,
            flags: 0,
            bits: 0,
            value: 0,
        }
        .item(start, end)
    }

    /// The end of the last of `items`.
    pub fn end_of(items: &[Item]) -> u64 {
        items.last().map_or(0, |i| i.end)
    }
}

/// The setup of a Modbus decoder reading these `(role, instance)` inputs, with options.
pub fn setup(inputs: &[(&str, u32)], options: &[(&str, Value)]) -> Setup {
    let mut setup = Setup::new(9, "modbus");
    for (role, instance) in inputs {
        setup.inputs.insert((*role).to_owned(), *instance);
    }
    for (id, value) in options {
        setup.options.insert((*id).to_owned(), value.clone());
    }
    setup
}

/// The usual two inputs.
pub fn two() -> Setup {
    setup(&[("tx", 1), ("rx", 2)], &[])
}

/// One input.
pub fn one() -> Setup {
    setup(&[("tx", 1)], &[])
}

/// What a pass produced.
#[derive(Debug, Clone)]
pub struct Decoded {
    /// Every annotation, sorted.
    pub all: Vec<Annotation>,
    /// The items.
    pub items: Vec<Item>,
    /// How many records the sink refused.
    pub refused: u64,
    /// The refusals by reason.
    pub refusals: String,
    /// The coverage reported.
    pub covered: u64,
    pub incomplete: bool,
}

impl Decoded {
    /// The annotations that are errors.
    pub fn errors(&self) -> Vec<Annotation> {
        self.all.iter().filter(|a| a.error).cloned().collect()
    }

    /// The blocks (ranges).
    pub fn blocks(&self) -> Vec<Annotation> {
        self.all
            .iter()
            .filter(|a| matches!(a.kind, Kind::Range { .. }))
            .cloned()
            .collect()
    }

    /// The marks (points).
    pub fn marks(&self) -> Vec<Annotation> {
        self.all
            .iter()
            .filter(|a| matches!(a.kind, Kind::Point { .. }))
            .cloned()
            .collect()
    }

    /// The items read back as events with their spans.
    pub fn events(&self) -> Vec<(Event, u64, u64)> {
        self.items
            .iter()
            .map(|i| (Event::from_item(i).unwrap(), i.start, i.end))
            .collect()
    }
}

fn key_of(text: &Text) -> String {
    match text {
        Text::Message { key, .. } => (*key).to_owned(),
        Text::Literal(t) => t.clone(),
    }
}

/// Sorts annotations the way [`Decoded::all`] is sorted.
pub fn sorted(mut list: Vec<Annotation>) -> Vec<Annotation> {
    list.sort_by_key(|a| (a.span(), key_of(&a.text)));
    list
}

/// How the streams are shown to the pass.
#[derive(Clone, Copy)]
pub enum Delivery {
    /// All items and the end at once.
    Whole,
    /// The items revealed as the capture grows in steps of this many samples, then the end.
    Growing(u64),
}

/// Runs the decoder over streams of items: `streams[i]` is read as role index `i`; the capture is
/// `length` samples long at [`RATE`]; the chunk size of the read is `chunk` items.
pub fn run_with(
    streams: &[Vec<Item>],
    setup: &Setup,
    length: u64,
    delivery: Delivery,
    complete: bool,
) -> Decoded {
    run_full(RATE, streams, setup, length, delivery, complete)
}

/// Runs with everything delivered at once, at a given sample rate.
pub fn run_at(rate: u64, streams: &[Vec<Item>], setup: &Setup, length: u64) -> Decoded {
    run_full(rate, streams, setup, length, Delivery::Whole, true)
}

/// Runs the decoder over streams of items at a sample rate.
pub fn run_full(
    rate: u64,
    streams: &[Vec<Item>],
    setup: &Setup,
    length: u64,
    delivery: Delivery,
    complete: bool,
) -> Decoded {
    let mut capture = crate::common::capture_from_parts(
        1,
        rate,
        &[crate::common::Part::Samples(vec![1; length as usize])],
    );
    capture.close().unwrap();
    let lanes: Vec<ItemStream> = streams.iter().map(|_| ItemStream::new()).collect();
    let mut input = ItemInput::new(
        lanes
            .iter()
            .enumerate()
            .map(|(i, s)| (u8::try_from(i).unwrap(), s.clone()))
            .collect(),
    );
    let mut pass = Pass::new(
        &DESCRIPTOR,
        setup.clone(),
        create(setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    );
    let reveal = |upto: u64, lanes: &[ItemStream], shown: &mut Vec<usize>| {
        for (i, stream) in lanes.iter().enumerate() {
            while let Some(item) = streams[i].get(shown[i]) {
                if item.end > upto {
                    break;
                }
                stream.push(item.clone());
                shown[i] += 1;
            }
            stream.set_covered(upto);
        }
    };
    let mut shown = vec![0_usize; streams.len()];
    let mut at = 0_u64;
    match delivery {
        Delivery::Whole => {
            reveal(length, &lanes, &mut shown);
            for stream in &lanes {
                stream.end(complete);
            }
        }
        Delivery::Growing(_) => {}
    }
    let cancel = AtomicBool::new(false);
    let mut wait = || {
        let Delivery::Growing(step) = delivery else {
            return false;
        };
        at = (at + step).min(length);
        reveal(at, &lanes, &mut shown);
        if at >= length {
            for stream in &lanes {
                stream.end(complete);
            }
        }
        true
    };
    run_item_pass(
        &mut pass,
        &mut input,
        &capture.reader(),
        &cancel,
        &mut wait,
        &mut |_, _| {},
    )
    .unwrap();
    collect(&mut pass)
}

/// Runs with everything delivered at once and a complete end.
pub fn run(streams: &[Vec<Item>], setup: &Setup, length: u64) -> Decoded {
    run_with(streams, setup, length, Delivery::Whole, true)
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
        refusals: [
            "order",
            "position",
            "item_order",
            "payload",
            "target",
            "arguments",
            "argument_length",
            "text",
        ]
        .iter()
        .map(|r| format!("{r}={}", pass.sink().refused().by(r)))
        .collect::<Vec<_>>()
        .join(" "),
        covered: results.coverage.covered,
        incomplete: results.coverage.incomplete,
    }
}

// Expected annotations.

fn text(key: &'static str, args: &[&str]) -> Text {
    Text::Message {
        key,
        args: args.iter().map(|a| (*a).to_owned()).collect(),
    }
}

/// The hexagon block of a message.
pub fn block(
    start: u64,
    end: u64,
    key: &'static str,
    args: &[&str],
    colour: u8,
    error: bool,
) -> Annotation {
    Annotation {
        kind: Kind::Range { start, end },
        target: Target::Lane,
        style: Style {
            colour: Some(colour),
            shape: Shape::Part,
        },
        text: text(key, args),
        error,
    }
}

/// A mark on the lane.
pub fn mark(at: u64, key: &'static str, args: &[&str]) -> Annotation {
    Annotation {
        kind: Kind::Point { at },
        target: Target::Lane,
        style: Style {
            colour: None,
            shape: Shape::Flag,
        },
        text: text(key, args),
        error: true,
    }
}

/// The item of a message.
pub fn message_item(direction: u8, flags: u16, bytes: &[u8], start: u64, end: u64) -> Item {
    let slave = bytes.first().copied().unwrap_or(0);
    let function = bytes.get(1).copied().unwrap_or(0);
    let data = if bytes.len() >= 4 {
        bytes[2..bytes.len() - 2].to_vec()
    } else {
        Vec::new()
    };
    Event {
        tag: MESSAGE,
        direction,
        flags,
        slave,
        function,
        data,
    }
    .item(start, end)
}

/// The example request of the Modbus guide: slave 17, read 3 holding registers from 107.
pub fn guide_request() -> Vec<u8> {
    with_crc(&[0x11, 0x03, 0x00, 0x6B, 0x00, 0x03])
}

/// Its answer: 6 bytes, 0xAE41, 0x5652, 0x4340.
pub fn guide_response() -> Vec<u8> {
    with_crc(&[0x11, 0x03, 0x06, 0xAE, 0x41, 0x56, 0x52, 0x43, 0x40])
}

/// A request to read `qty` holding registers from `addr` of `slave`, with its check value.
pub fn read3(slave: u8, addr: u16, qty: u16) -> Vec<u8> {
    let mut body = vec![slave, 0x03];
    body.extend(addr.to_be_bytes());
    body.extend(qty.to_be_bytes());
    with_crc(&body)
}

/// The answer to a read of holding registers with these values.
pub fn answer3(slave: u8, values: &[u16]) -> Vec<u8> {
    let mut body = vec![slave, 0x03, u8::try_from(values.len() * 2).unwrap()];
    for v in values {
        body.extend(v.to_be_bytes());
    }
    with_crc(&body)
}

/// The block of a read-registers request.
pub fn read3_block(
    start: u64,
    end: u64,
    slave: u8,
    addr: u16,
    qty: u16,
    error: bool,
) -> Annotation {
    block(
        start,
        end,
        "ann-modbus-req-3-full",
        &[&slave.to_string(), &addr.to_string(), &qty.to_string()],
        if error { RED } else { BLUE },
        error,
    )
}

/// The block of the answer to a read of holding registers (values shown in hexadecimal).
pub fn answer3_block(start: u64, end: u64, slave: u8, values: &[u16], error: bool) -> Annotation {
    let list = values
        .iter()
        .map(|v| format!("0x{v:04X}"))
        .collect::<Vec<_>>()
        .join(" ");
    block(
        start,
        end,
        "ann-modbus-rsp-3-full",
        &[&slave.to_string(), &values.len().to_string(), &list],
        if error { RED } else { GREEN },
        error,
    )
}
