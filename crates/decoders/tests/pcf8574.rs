//! The I2C port expander decoder over hand-built I2C item streams (the item contract of 008;
//! `specs/027-virtual-channels/contracts/pcf8574-decoder.md`, T032).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::atomic::AtomicBool;

use common::{Part, capture_from_parts};
use la_decoders::decoders::i2c::items::{self as i2c, Event};
use la_decoders::decoders::pcf8574::{DESCRIPTOR, create, text};
use la_decoders::model::{Annotation, Item, Kind, Text};
use la_decoders::run::{Pass, Sink, run_item_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::stack::{ItemInput, ItemStream};
use la_decoders::store::{Budget, Limits};
use la_storage::{DerivedSnapshot, LevelState, Snapshot};

// ---- I2C items by hand --------------------------------------------------------------------

/// Builds the items of a bus: a byte spans 90 positions and its acknowledge's rising SCL edge is
/// its `end − 1`; 10 positions pass between constructs.
struct Bus {
    at: u64,
    items: Vec<Item>,
}

/// Where a byte item lies: `[start, end)`.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: u64,
    end: u64,
}

impl Span {
    /// The rising edge of SCL of the byte's acknowledge.
    fn ack(self) -> u64 {
        self.end - 1
    }
}

impl Bus {
    fn new(at: u64) -> Self {
        Self {
            at,
            items: Vec::new(),
        }
    }

    fn event(kind: u8, direction: u8, ack: u8, ten_bit: bool, value: u16) -> Event {
        Event {
            kind,
            direction,
            ack,
            ten_bit,
            value,
            error: ack == i2c::NAK,
        }
    }

    fn condition(&mut self, kind: u8) -> &mut Self {
        let at = self.at;
        self.items
            .push(Self::event(kind, i2c::UNKNOWN, i2c::NONE, false, 0).item(at, at + 1));
        self.at += 10;
        self
    }

    fn start(&mut self) -> &mut Self {
        self.condition(i2c::START)
    }

    fn repeated_start(&mut self) -> &mut Self {
        self.condition(i2c::REPEATED_START)
    }

    fn stop(&mut self) -> &mut Self {
        self.condition(i2c::STOP)
    }

    fn byte(&mut self, kind: u8, direction: u8, ack: u8, ten_bit: bool, value: u16) -> Span {
        let span = Span {
            start: self.at,
            end: self.at + 90,
        };
        self.items
            .push(Self::event(kind, direction, ack, ten_bit, value).item(span.start, span.end));
        self.at += 100;
        span
    }

    fn address(&mut self, address: u16, read: bool) -> Span {
        let direction = if read { i2c::READ } else { i2c::WRITE };
        self.byte(i2c::ADDRESS, direction, i2c::ACK, false, address)
    }

    fn write(&mut self, value: u8) -> Span {
        self.byte(i2c::DATA, i2c::WRITE, i2c::ACK, false, u16::from(value))
    }

    fn read(&mut self, value: u8, ack: bool) -> Span {
        let ack = if ack { i2c::ACK } else { i2c::NAK };
        self.byte(i2c::DATA, i2c::READ, ack, false, u16::from(value))
    }

    /// A whole write transaction of `bytes` to `address`; the spans of the bytes.
    fn write_to(&mut self, address: u16, bytes: &[u8]) -> Vec<Span> {
        self.start();
        self.address(address, false);
        let spans = bytes.iter().map(|b| self.write(*b)).collect();
        self.stop();
        spans
    }
}

// ---- running the decoder ------------------------------------------------------------------

fn setup(chip: &str, address: i64) -> Setup {
    let mut setup = Setup::new(2, DESCRIPTOR.id);
    setup.source = la_decoders::setup::Source::Instance(1);
    setup
        .options
        .insert("chip".into(), Value::Choice(chip.into()));
    setup
        .options
        .insert("address".into(), Value::Integer(address));
    setup
}

struct Decoded {
    annotations: Vec<Annotation>,
    pins: DerivedSnapshot,
    capture: Snapshot,
    refused: u64,
}

impl Decoded {
    /// The state of the pins at `position`, or `None` where any pin is not known.
    fn state(&self, position: u64) -> Option<u8> {
        let mut state = 0_u8;
        for pin in 0..8 {
            match self.pins.level_at(&self.capture, pin, position).unwrap() {
                LevelState::High => state |= 1 << pin,
                LevelState::Low => {}
                LevelState::Missing => return None,
            }
        }
        Some(state)
    }

    /// The positions where some pin changes, in order.
    fn changes(&self, length: u64) -> Vec<u64> {
        let mut all: Vec<u64> = (0..8)
            .flat_map(|pin| {
                self.pins
                    .transitions(pin, 0, length)
                    .unwrap()
                    .map(|e| e.position)
                    .collect::<Vec<_>>()
            })
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }
}

/// Runs the decoder over `items` on a capture of `length` positions with `gaps` (start, length),
/// the items delivered `step` positions at a time (0: all at once).
fn run_with(items: &[Item], setup: &Setup, length: u64, gaps: &[(u64, u64)], step: u64) -> Decoded {
    let mut parts = Vec::new();
    let mut at = 0;
    for (start, gap) in gaps {
        parts.push(Part::Samples(vec![1; (start - at) as usize]));
        parts.push(Part::Gap(*gap));
        at = start + gap;
    }
    parts.push(Part::Samples(vec![1; (length - at) as usize]));
    let mut capture = capture_from_parts(1, 1_000_000, &parts);
    capture.close().unwrap();
    let stream = ItemStream::new();
    let mut input = ItemInput::new(vec![(0, stream.clone())]);
    let mut pass = Pass::new(
        &DESCRIPTOR,
        setup.clone(),
        create(setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    );
    let mut shown = 0_usize;
    let mut reveal = |upto: u64| {
        while let Some(item) = items.get(shown) {
            if item.end > upto {
                break;
            }
            stream.push(item.clone());
            shown += 1;
        }
        stream.set_covered(upto);
        if upto >= length {
            stream.end(true);
        }
    };
    let mut reached = if step == 0 { length } else { 0 };
    reveal(reached);
    let cancel = AtomicBool::new(false);
    let mut wait = || {
        reached = (reached + step).min(length);
        reveal(reached);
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
    let refused = pass.sink().refused().total();
    let results = pass.sink().results();
    Decoded {
        annotations: results
            .lane
            .window(0, u64::MAX)
            .iter()
            .map(|e| e.annotation.clone())
            .collect(),
        pins: results.channels.expect("the decoder publishes its pins"),
        capture: capture.reader().snapshot(),
        refused,
    }
}

fn run(items: &[Item], setup: &Setup, length: u64) -> Decoded {
    run_with(items, setup, length, &[], 0)
}

fn texts(decoded: &Decoded) -> Vec<(&'static str, Vec<String>)> {
    decoded
        .annotations
        .iter()
        .map(|a| match &a.text {
            Text::Message { key, args } => (*key, args.clone()),
            Text::Literal(text) => panic!("a literal text: {text}"),
        })
        .collect()
}

const LENGTH: u64 = 20_000;

// ---- tests --------------------------------------------------------------------------------

#[test]
fn a_write_sets_the_pins_at_the_acknowledge_edge_with_bit_n_on_pin_n() {
    let mut bus = Bus::new(100);
    let spans = bus.write_to(0x20, &[0xA5]);
    let decoded = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    let ack = spans[0].ack();
    assert_eq!(
        decoded.state(ack - 1),
        None,
        "not known before the first state"
    );
    assert_eq!(decoded.state(ack), Some(0xA5));
    assert_eq!(decoded.state(LENGTH - 1), Some(0xA5));
    // Bit 0 is P0: 0xA5 = 1010 0101.
    for (pin, high) in [
        (0, true),
        (1, false),
        (2, true),
        (5, true),
        (6, false),
        (7, true),
    ] {
        let level = decoded.pins.level_at(&decoded.capture, pin, ack).unwrap();
        assert_eq!(level == LevelState::High, high, "P{pin}");
    }
    assert_eq!(decoded.refused, 0);
}

#[test]
fn writes_to_other_addresses_are_ignored() {
    let mut bus = Bus::new(100);
    bus.write_to(0x21, &[0x11]);
    bus.write_to(0x38, &[0x22]);
    let spans = bus.write_to(0x20, &[0x33]);
    bus.write_to(0x27, &[0x44]);
    let decoded = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    assert_eq!(decoded.state(spans[0].ack() - 1), None);
    assert_eq!(decoded.state(LENGTH - 1), Some(0x33));
    assert_eq!(decoded.annotations.len(), 1);
}

#[test]
fn a_byte_not_acknowledged_is_marked_and_changes_nothing() {
    let mut bus = Bus::new(100);
    let first = bus.write_to(0x20, &[0x0F]);
    bus.start();
    bus.address(0x20, false);
    let nak = bus.byte(i2c::DATA, i2c::WRITE, i2c::NAK, false, 0xF0);
    // A byte after the NAK in the same transaction is not taken: the chip is no longer listening.
    bus.write(0xFF);
    bus.stop();
    let decoded = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    assert_eq!(decoded.state(LENGTH - 1), Some(0x0F));
    assert_eq!(decoded.changes(LENGTH), Vec::<u64>::new());
    assert_eq!(decoded.state(first[0].ack()), Some(0x0F));
    let marks: Vec<&Annotation> = decoded.annotations.iter().filter(|a| a.error).collect();
    assert_eq!(marks.len(), 1);
    assert_eq!(
        marks[0].kind,
        Kind::Range {
            start: nak.start,
            end: nak.end
        }
    );
    assert_eq!(marks[0], &text::not_acknowledged(nak.start, nak.end));
}

#[test]
fn a_read_sets_the_state_at_the_acknowledge_before_the_byte() {
    let mut bus = Bus::new(100);
    bus.start();
    let address = bus.address(0x20, true);
    let first = bus.read(0x5A, true);
    let second = bus.read(0x5B, false);
    bus.stop();
    let decoded = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    assert_eq!(decoded.state(address.ack() - 1), None);
    assert_eq!(decoded.state(address.ack()), Some(0x5A));
    assert_eq!(decoded.state(first.ack()), Some(0x5B));
    assert_eq!(decoded.state(second.ack()), Some(0x5B));
    assert_eq!(
        decoded.annotations,
        vec![
            text::read(first.start, first.end, 0x5A),
            text::read(second.start, second.end, 0x5B),
        ]
    );
}

#[test]
fn a_read_across_chunks_is_placed_where_it_belongs() {
    let mut bus = Bus::new(100);
    bus.start();
    let address = bus.address(0x20, true);
    let first = bus.read(0x01, true);
    let second = bus.read(0x02, false);
    bus.stop();
    let whole = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    for step in [37, 90, 101, 250] {
        let growing = run_with(&bus.items, &setup("pcf8574", 0), LENGTH, &[], step);
        assert_eq!(growing.refused, 0, "step {step}");
        for at in [address.ack(), first.ack(), second.ack(), LENGTH - 1] {
            assert_eq!(growing.state(at), whole.state(at), "step {step} at {at}");
        }
        assert_eq!(growing.annotations, whole.annotations, "step {step}");
    }
}

#[test]
fn an_equal_state_adds_no_transition() {
    let mut bus = Bus::new(100);
    let a = bus.write_to(0x20, &[0x81]);
    bus.write_to(0x20, &[0x81]);
    let c = bus.write_to(0x20, &[0x80]);
    let decoded = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    assert_eq!(decoded.state(a[0].ack()), Some(0x81));
    assert_eq!(decoded.changes(LENGTH), vec![c[0].ack()]);
    assert_eq!(decoded.annotations.len(), 3, "every write is shown");
}

#[test]
fn several_bytes_and_a_repeated_start_each_make_a_state() {
    let mut bus = Bus::new(100);
    bus.start();
    bus.address(0x20, false);
    let one = bus.write(0x01);
    let two = bus.write(0x02);
    bus.repeated_start();
    let address = bus.address(0x20, true);
    let read = bus.read(0x07, false);
    bus.repeated_start();
    bus.address(0x20, false);
    let three = bus.write(0x03);
    bus.stop();
    let decoded = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    assert_eq!(decoded.state(one.ack()), Some(0x01));
    assert_eq!(decoded.state(two.ack()), Some(0x02));
    assert_eq!(decoded.state(address.ack()), Some(0x07));
    assert_eq!(decoded.state(three.ack()), Some(0x03));
    assert_eq!(
        decoded.annotations,
        vec![
            text::written(one.start, one.end, 0x01),
            text::written(two.start, two.end, 0x02),
            text::read(read.start, read.end, 0x07),
            text::written(three.start, three.end, 0x03),
        ]
    );
}

#[test]
fn after_a_gap_the_pins_are_not_known_until_the_next_state() {
    let mut bus = Bus::new(100);
    let before = bus.write_to(0x20, &[0x0A]);
    bus.at = 5_000;
    let after = bus.write_to(0x20, &[0x0B]);
    let decoded = run_with(&bus.items, &setup("pcf8574", 0), LENGTH, &[(2_000, 500)], 0);
    assert_eq!(decoded.state(before[0].ack()), Some(0x0A));
    assert_eq!(decoded.state(1_999), Some(0x0A));
    assert_eq!(decoded.state(2_100), None, "inside the gap");
    assert_eq!(
        decoded.state(3_000),
        None,
        "after the gap, before the next state"
    );
    assert_eq!(decoded.state(after[0].ack()), Some(0x0B));
}

#[test]
fn the_chip_and_the_address_pins_give_the_address() {
    for (chip, pins, address) in [
        ("pcf8574", 0, 0x20),
        ("pcf8574", 7, 0x27),
        ("pcf8574a", 0, 0x38),
        ("pcf8574a", 5, 0x3D),
    ] {
        let mut bus = Bus::new(100);
        for other in 0x20..0x40_u16 {
            bus.write_to(other, &[u8::try_from(other).unwrap()]);
        }
        let decoded = run(&bus.items, &setup(chip, pins), LENGTH * 2);
        assert_eq!(
            decoded.state(LENGTH * 2 - 1),
            Some(u8::try_from(address).unwrap()),
            "{chip} {pins}"
        );
        assert_eq!(decoded.annotations.len(), 1, "{chip} {pins}");
    }
}

#[test]
fn a_ten_bit_address_is_never_its_own() {
    let mut bus = Bus::new(100);
    bus.start();
    bus.byte(i2c::ADDRESS, i2c::WRITE, i2c::ACK, true, 0x20);
    bus.write(0x99);
    bus.stop();
    let decoded = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    assert_eq!(decoded.state(LENGTH - 1), None);
    assert!(decoded.annotations.is_empty());
}

#[test]
fn the_lane_texts_go_from_long_to_short() {
    let mut bus = Bus::new(100);
    bus.write_to(0x20, &[0xA5]);
    bus.start();
    bus.address(0x20, true);
    bus.read(0x3C, false);
    bus.stop();
    bus.start();
    bus.address(0x20, false);
    bus.byte(i2c::DATA, i2c::WRITE, i2c::NAK, false, 0);
    bus.stop();
    let decoded = run(&bus.items, &setup("pcf8574", 0), LENGTH);
    assert_eq!(
        texts(&decoded),
        vec![
            (
                "ann-pcf8574-write-full",
                vec!["A5".to_owned(), "1010 0101".to_owned()]
            ),
            (
                "ann-pcf8574-read-long",
                vec!["3C".to_owned(), "0011 1100".to_owned()]
            ),
            ("ann-pcf8574-nak-long", vec![]),
        ]
    );
    let colours: Vec<Option<u8>> = decoded.annotations.iter().map(|a| a.style.colour).collect();
    assert_eq!(
        colours,
        vec![Some(text::WRITTEN), Some(text::READ), Some(text::ERROR)]
    );
}

#[test]
fn a_transaction_cut_by_the_end_of_the_capture_keeps_what_completed() {
    let mut bus = Bus::new(100);
    bus.start();
    bus.address(0x20, false);
    let one = bus.write(0x42);
    // No stop: the capture ends during the next byte, which the I2C decoder does not report.
    let decoded = run(&bus.items, &setup("pcf8574", 0), one.end + 50);
    assert_eq!(decoded.state(one.ack()), Some(0x42));
    assert_eq!(decoded.state(one.end + 49), Some(0x42));
    assert_eq!(
        decoded.annotations,
        vec![text::written(one.start, one.end, 0x42)]
    );
}

#[test]
fn the_descriptor_publishes_eight_pins_and_reads_i2c_items() {
    let names: Vec<&str> = DESCRIPTOR.virtual_channels.iter().map(|c| c.name).collect();
    assert_eq!(names, ["P0", "P1", "P2", "P3", "P4", "P5", "P6", "P7"]);
    assert!(matches!(
        DESCRIPTOR.input,
        la_decoders::descriptor::Input::Items("i2c")
    ));
    assert!(DESCRIPTOR.validate().is_ok(), "{:?}", DESCRIPTOR.validate());
    assert!(
        la_decoders::registry::Registry::builtin()
            .get("pcf8574")
            .is_some()
    );
    assert!(create(&setup("pcf8574", 8)).is_err());
    assert!(create(&setup("pcf9999", 0)).is_err());
}
