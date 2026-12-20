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

// ---- user story 2: memory and processor buses (T019) --------------------------------------------

mod memory {
    use super::common::parallel::{
        ADDRESS, ADDRESS_KNOWN, Bus, CS, CS_LINE, DATA_KNOWN, EIGHT, Fields, IO_M, IO_M_LINE, IORD,
        IOWR, RD, WR, decode_all, memory_bus, memory_setup, setup,
    };
    use la_decoders::ChannelRef;

    fn rd_wr() -> la_decoders::setup::Setup {
        memory_setup(
            &[("rd", RD), ("wr", WR)],
            &[("rd_level", "low"), ("wr_level", "low")],
        )
    }

    fn cycle(direction: u8, space: u8, strobe: u8, address: u32, data: u32) -> Fields {
        Fields {
            direction,
            space,
            strobe,
            flags: ADDRESS_KNOWN | DATA_KNOWN,
            address,
            address_width: 8,
            data,
            data_width: 8,
            assigned: 0,
            levels: 0,
        }
    }

    #[test]
    fn reads_and_writes_on_rd_and_wr_have_their_address_and_data() {
        let mut bus = memory_bus();
        let w = bus.memory(WR, 0x12, 0xA5);
        let r = bus.memory(RD, 0x13, 0x5A);
        let decoded = decode_all(&bus, &rd_wr());
        assert_eq!(
            decoded.fields(),
            vec![cycle(0, 0, 2, 0x12, 0xA5), cycle(1, 0, 1, 0x13, 0x5A)]
        );
        assert_eq!(
            decoded.spans(),
            vec![(w.start, w.end + 1), (r.start, r.end + 1)]
        );
        assert_eq!(
            decoded.lane,
            vec![
                super::block(w, Some(false), "0x12 0xA5", "0x12 0xA5", "0xA5"),
                super::block(r, Some(true), "0x13 0x5A", "0x13 0x5A", "0x5A"),
            ]
        );
        // The arrows are on the strobe that sampled, at its rising end.
        assert_eq!(
            decoded.overlays[&WR]
                .iter()
                .map(|a| a.kind)
                .collect::<Vec<_>>(),
            vec![la_decoders::model::Kind::Edge {
                at: w.end,
                rising: true
            }]
        );
    }

    #[test]
    fn io_strobes_and_io_m_give_the_space() {
        let mut bus = memory_bus();
        bus.memory(IORD, 0x01, 0x11);
        bus.memory(IOWR, 0x02, 0x22);
        // IO/M high: I/O; low: memory.
        bus.set(IO_M_LINE, true);
        bus.memory(RD, 0x03, 0x33);
        bus.set(IO_M_LINE, false);
        bus.memory(WR, 0x04, 0x44);
        let setup = memory_setup(
            &[
                ("rd", RD),
                ("wr", WR),
                ("iord", IORD),
                ("iowr", IOWR),
                ("io_m", IO_M_LINE),
            ],
            &[
                ("rd_level", "low"),
                ("wr_level", "low"),
                ("iord_level", "low"),
                ("iowr_level", "low"),
                ("io_m_io", "high"),
            ],
        );
        let decoded = decode_all(&bus, &setup);
        let with_io_m = |mut f: Fields, high: bool| {
            f.assigned = IO_M;
            f.levels = if high { IO_M } else { 0 };
            f
        };
        assert_eq!(
            decoded.fields(),
            vec![
                with_io_m(cycle(1, 1, 3, 0x01, 0x11), false),
                with_io_m(cycle(0, 1, 4, 0x02, 0x22), false),
                with_io_m(cycle(1, 1, 1, 0x03, 0x33), true),
                with_io_m(cycle(0, 0, 2, 0x04, 0x44), false),
            ]
        );
        // The space is shown before the address.
        assert!(matches!(
            &decoded.lane[0].text,
            la_decoders::model::Text::Message { args, .. } if args[0] == "IO 0x01 0x11"
        ));
        // With `io_m_io` low the same levels mean the other space.
        let mut low = setup.clone();
        low.options.insert(
            "io_m_io".into(),
            la_decoders::setup::Value::Choice("low".into()),
        );
        let spaces: Vec<u8> = decode_all(&bus, &low)
            .fields()
            .iter()
            .map(|f| f.space)
            .collect();
        assert_eq!(spaces, vec![1, 1, 0, 1]);
    }

    #[test]
    fn cs_counts_at_the_sampling_edge_only() {
        let mut bus = memory_bus();
        // CS inactive (high) all along: no cycle.
        bus.memory(WR, 0x10, 0x01);
        // CS active only from the middle of the pulse: active at the edge, a cycle.
        bus.data(0x11, &ADDRESS).data(0x02, &EIGHT).hold(3);
        bus.set(WR, false).hold(3);
        bus.set(CS_LINE, false).hold(3);
        bus.set(WR, true).hold(3);
        // CS active, then inactive before the end: no cycle.
        bus.data(0x12, &ADDRESS).data(0x03, &EIGHT).hold(3);
        bus.set(WR, false).hold(3);
        bus.set(CS_LINE, true).hold(3);
        bus.set(WR, true).hold(3);
        let setup = memory_setup(
            &[("wr", WR), ("cs", CS_LINE)],
            &[("wr_level", "low"), ("cs_level", "low")],
        );
        let fields = decode_all(&bus, &setup).fields();
        assert_eq!(fields.len(), 1);
        assert_eq!((fields[0].address, fields[0].data), (0x11, 0x02));
        assert_eq!((fields[0].assigned, fields[0].levels), (CS, 0));
    }

    #[test]
    fn every_width_from_1_to_32_bits() {
        for width in 1..=32_u8 {
            // Data: lines on channels 0 .. width - 1 (the 32nd shares channel 30), the strobe on 31.
            let lines: Vec<u8> = (0..width).map(|l| l.min(30)).collect();
            let value: u32 = 0xDEAD_BEEF & (u32::MAX >> (32 - u32::from(width)));
            let mut bus = Bus::new();
            bus.set(31, true).hold(2);
            bus.data(value, &lines[..width.min(31) as usize]).hold(2);
            bus.strobe(31, true, 4);
            bus.hold(2);
            let mut data = setup(&lines, &[("rd", 31)], &[("rd_level", "low")]);
            data.options.insert(
                "rd_edge".into(),
                la_decoders::setup::Value::Choice("end".into()),
            );
            let fields = decode_all(&bus, &data).fields();
            assert_eq!(fields.len(), 1, "data width {width}");
            let expected = if width == 32 {
                // Bit 31 reads channel 30, as bit 30 does.
                (value & 0x7FFF_FFFF) | ((value >> 30 & 1) << 31)
            } else {
                value
            };
            assert_eq!(fields[0].data_width, width);
            assert_eq!(fields[0].data, expected, "data width {width}");
            // Address: the same lines on `a`, the data on the constant 0.
            let mut address = setup(&[], &[("rd", 31)], &[("rd_level", "low")]);
            address
                .channels
                .insert("d0".into(), ChannelRef::Constant(false));
            for (line, channel) in lines.iter().enumerate() {
                address
                    .channels
                    .insert(format!("a{line}"), ChannelRef::Physical(*channel));
            }
            let fields = decode_all(&bus, &address).fields();
            assert_eq!(fields[0].address_width, width, "address width {width}");
            assert_eq!(fields[0].address, expected, "address width {width}");
            assert_eq!(fields[0].flags & ADDRESS_KNOWN, ADDRESS_KNOWN);
            assert_eq!((fields[0].data, fields[0].data_width), (0, 1));
        }
    }

    #[test]
    fn a_missing_middle_line_on_the_constant_0_reads_as_0() {
        let mut bus = memory_bus();
        bus.memory(RD, 0x00, 0xFF);
        let mut setup = rd_wr();
        setup
            .channels
            .insert("d3".into(), ChannelRef::Constant(false));
        let fields = decode_all(&bus, &setup).fields();
        assert_eq!(fields[0].data, 0xF7);
        assert_eq!(fields[0].data_width, 8);
    }
}
