//! The Parallel decoder over recorded signals built by an independent bus model (spec 029, user story 1:
//! T012, and the density check of T015).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::Part;
use common::parallel::{
    Bus, CHANNELS, DATA_KNOWN, E, EIGHT, FOUR, Fields, Pulse, RS, RW, decode, decode_parts,
    display_setup, setup,
};
use la_decoders::ChannelRef;
use la_decoders::model::{Annotation, Kind, Shape, Style, Target, Text};
use la_decoders::run::ChunkLimits;

const WRITE: u8 = 4;
const READ: u8 = 2;
const UNKNOWN: u8 = 7;

/// The block of a cycle: the direction's key and colour, and the text from long to short.
fn block(pulse: Pulse, read: Option<bool>, long: &str, middle: &str, short: &str) -> Annotation {
    let (key, colour) = match read {
        Some(false) => ("ann-parallel-write-max", WRITE),
        Some(true) => ("ann-parallel-read-max", READ),
        None => ("ann-parallel-cycle-max", UNKNOWN),
    };
    Annotation {
        kind: Kind::Range {
            start: pulse.start,
            end: pulse.end,
        },
        target: Target::Lane,
        style: Style {
            colour: Some(colour),
            shape: Shape::Part,
        },
        text: Text::Message {
            key,
            args: vec![long.to_owned(), middle.to_owned(), short.to_owned()],
        },
        error: false,
    }
}

/// The edges marked on the channel of E.
fn arrows(decoded: &common::parallel::Decoded) -> Vec<(u64, bool)> {
    decoded
        .overlays
        .get(&E)
        .map(|list| {
            list.iter()
                .map(|a| {
                    assert_eq!(a.target, Target::Channel(ChannelRef::Physical(E)));
                    assert_eq!(a.style.shape, Shape::Arrow);
                    match a.kind {
                        Kind::Edge { at, rising } => (at, rising),
                        other => panic!("not an edge: {other:?}"),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_display_wired_directly_gives_one_cycle_per_fall_of_e() {
    let mut bus = Bus::new();
    bus.hold(3);
    let a = bus.display(true, false, 0x41, &EIGHT);
    let b = bus.display(false, false, 0x38, &EIGHT);
    let c = bus.display(false, true, 0x80, &EIGHT);
    let decoded = decode(&bus, &display_setup(&EIGHT));
    assert_eq!(
        decoded.fields(),
        vec![
            Fields::display(false, 0x41, 8, true),
            Fields::display(false, 0x38, 8, false),
            Fields::display(true, 0x80, 8, false),
        ]
    );
    // An item spans the pulse and ends after the sampling edge.
    assert_eq!(
        decoded.spans(),
        vec![
            (a.start, a.end + 1),
            (b.start, b.end + 1),
            (c.start, c.end + 1)
        ]
    );
    assert_eq!(
        decoded.lane,
        vec![
            block(a, Some(false), "0x41 RS=1", "0x41", "0x41"),
            block(b, Some(false), "0x38 RS=0", "0x38", "0x38"),
            block(c, Some(true), "0x80 RS=0", "0x80", "0x80"),
        ]
    );
    assert_eq!(
        arrows(&decoded),
        vec![(a.end, false), (b.end, false), (c.end, false)]
    );
    assert_eq!(decoded.refused, 0);
}

#[test]
fn four_data_lines_give_four_bit_data() {
    let mut bus = Bus::new();
    bus.hold(3);
    let high = bus.display(true, false, 0x4, &FOUR);
    let low = bus.display(true, false, 0x1, &FOUR);
    let decoded = decode(&bus, &display_setup(&FOUR));
    assert_eq!(
        decoded.fields(),
        vec![
            Fields::display(false, 0x4, 4, true),
            Fields::display(false, 0x1, 4, true),
        ]
    );
    assert_eq!(
        decoded.lane,
        vec![
            block(high, Some(false), "0x4 RS=1", "0x4", "0x4"),
            block(low, Some(false), "0x1 RS=1", "0x1", "0x1"),
        ]
    );
}

/// A pulse whose data is 0x11 from its first sample and 0x22 from its middle; 0x00 before it.
fn changing_inside() -> (Bus, Pulse) {
    let mut bus = Bus::new();
    bus.set(RS, true).hold(5);
    bus.set(E, true).data(0x11, &EIGHT);
    let start = bus.pos();
    bus.hold(5);
    bus.data(0x22, &EIGHT).hold(5);
    bus.set(E, false);
    let end = bus.pos();
    bus.hold(5);
    (bus, Pulse { start, end })
}

#[test]
fn the_start_edge_takes_the_levels_from_the_edge_on() {
    let (bus, pulse) = changing_inside();
    let mut start = display_setup(&EIGHT);
    start.options.insert(
        "e_edge".into(),
        la_decoders::setup::Value::Choice("start".into()),
    );
    let decoded = decode(&bus, &start);
    assert_eq!(
        decoded.fields(),
        vec![Fields::display(false, 0x11, 8, true)]
    );
    assert_eq!(decoded.spans(), vec![(pulse.start, pulse.start + 1)]);
    assert_eq!(arrows(&decoded), vec![(pulse.start, true)]);
    assert_eq!(
        decoded.lane,
        vec![block(pulse, Some(false), "0x11 RS=1", "0x11", "0x11")]
    );
    // The end edge takes the levels just before it.
    let decoded = decode(&bus, &display_setup(&EIGHT));
    assert_eq!(
        decoded.fields(),
        vec![Fields::display(false, 0x22, 8, true)]
    );
    assert_eq!(decoded.spans(), vec![(pulse.start, pulse.end + 1)]);
}

#[test]
fn e_without_rw_has_no_direction() {
    let mut bus = Bus::new();
    bus.hold(3);
    let pulse = bus.display(false, true, 0x5A, &EIGHT);
    let decoded = decode(
        &bus,
        &setup(
            &EIGHT,
            &[("e", E)],
            &[("e_level", "high"), ("e_edge", "end")],
        ),
    );
    let fields = decoded.fields();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].direction, 2);
    assert_eq!(fields[0].strobe, 5);
    assert_eq!(fields[0].assigned, 0);
    assert_eq!(fields[0].levels, 0);
    assert_eq!(fields[0].data, 0x5A);
    assert_eq!(
        decoded.lane,
        vec![block(pulse, None, "0x5A", "0x5A", "0x5A")]
    );
}

#[test]
fn a_pulse_cut_by_the_end_of_the_capture_gives_no_cycle() {
    let mut bus = Bus::new();
    bus.hold(3);
    let first = bus.display(true, false, 0x41, &EIGHT);
    bus.set(RS, true).data(0x42, &EIGHT).hold(4);
    bus.set(E, true).hold(5);
    let decoded = decode(&bus, &display_setup(&EIGHT));
    assert_eq!(decoded.spans(), vec![(first.start, first.end + 1)]);
    assert_eq!(decoded.lane.len(), 1);
}

#[test]
fn a_pulse_cut_by_a_gap_gives_no_cycle() {
    // The first part ends inside a pulse of E; the second starts inside it.
    let mut before = Bus::new();
    before.hold(3);
    let first = before.display(true, false, 0x41, &EIGHT);
    before.set(E, true).hold(5);
    let gap = 50;
    let mut after = Bus::new();
    after.set(E, true).set(RS, true).data(0x43, &EIGHT).hold(5);
    after.set(E, false).hold(5);
    let next = after.display(false, false, 0x44, &EIGHT);
    let offset = before.pos() + gap;
    let decoded = decode_parts(
        &[
            Part::Samples(before.words()),
            Part::Gap(gap),
            Part::Samples(after.words()),
        ],
        &display_setup(&EIGHT),
        &ChunkLimits::default(),
    );
    assert_eq!(
        decoded.spans(),
        vec![
            (first.start, first.end + 1),
            (next.start + offset, next.end + offset + 1)
        ]
    );
    assert_eq!(decoded.fields()[1].data, 0x44);
}

#[test]
fn a_data_line_that_is_not_known_makes_the_data_not_known() {
    let mut bus = Bus::new();
    bus.hold(3);
    let pulse = bus.display(true, false, 0x41, &EIGHT);
    // d7 on a channel the capture does not have.
    let mut lines = EIGHT;
    lines[7] = CHANNELS + 5;
    let decoded = decode(&bus, &display_setup(&lines));
    let fields = decoded.fields();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].flags & DATA_KNOWN, 0);
    assert_eq!(fields[0].data, 0);
    assert_eq!(fields[0].data_width, 8);
    assert_eq!(
        decoded.lane,
        vec![block(pulse, Some(false), "? RS=1", "?", "?")]
    );
}

#[test]
fn chunks_of_any_size_give_the_same_result() {
    let mut bus = Bus::new();
    bus.hold(3);
    for n in 0..20_u32 {
        bus.display(n % 2 == 0, n % 3 == 0, n * 13, &EIGHT);
    }
    let whole = decode(&bus, &display_setup(&EIGHT));
    assert_eq!(whole.items.len(), 20);
    for limits in [
        ChunkLimits {
            max_edges: 1,
            max_span: 1_000_000,
        },
        ChunkLimits {
            max_edges: 1_000,
            max_span: 7,
        },
    ] {
        let parts = decode_parts(
            &[Part::Samples(bus.words())],
            &display_setup(&EIGHT),
            &limits,
        );
        assert_eq!(parts.items, whole.items);
        assert_eq!(parts.lane, whole.lane);
        assert_eq!(parts.overlays, whole.overlays);
    }
}

#[test]
fn a_thousand_dense_cycles_keep_every_annotation() {
    let mut bus = Bus::new();
    bus.hold(1);
    for n in 0..1000_u32 {
        bus.set(RS, n % 2 == 1)
            .set(RW, false)
            .data(n & 0xFF, &EIGHT);
        bus.e_pulse(1);
        bus.hold(1);
    }
    let decoded = decode(&bus, &display_setup(&EIGHT));
    assert_eq!(decoded.items.len(), 1000);
    assert_eq!(decoded.lane.len(), 1000);
    assert_eq!(arrows(&decoded).len(), 1000);
    assert_eq!(decoded.refused, 0);
}
