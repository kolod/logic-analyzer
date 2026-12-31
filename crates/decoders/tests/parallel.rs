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

/// A pulse whose data is 0x11 from the sample before it and 0x22 from its middle; 0x00 before that.
fn changing_inside() -> (Bus, Pulse) {
    let mut bus = Bus::new();
    bus.set(RS, true).hold(5);
    bus.data(0x11, &EIGHT).hold(1);
    bus.set(E, true);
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

// ---- user story 5: what is wrong on the bus (T023) ----------------------------------------------

mod errors {
    use super::common::parallel::{
        Bus, E, EIGHT, ERROR, Fields, RD, WR, decode, decode_all, display_setup, memory_bus,
        memory_setup,
    };
    use la_decoders::model::{Annotation, Kind, Shape, Text};
    use la_decoders::setup::Value;

    /// The errors of row 1: their position, key and arguments.
    fn row_1(lane: &[Annotation]) -> Vec<(u64, &'static str, Vec<String>)> {
        lane.iter()
            .filter(|a| a.style.shape == Shape::Whole)
            .map(|a| {
                assert!(a.error);
                let Kind::Range { start, end } = a.kind else {
                    panic!("{a:?}")
                };
                assert_eq!(end, start + 1);
                let Text::Message { key, args } = &a.text else {
                    panic!("{a:?}")
                };
                (start, *key, args.clone())
            })
            .collect()
    }

    fn blocks(lane: &[Annotation]) -> Vec<&Annotation> {
        lane.iter()
            .filter(|a| a.style.shape == Shape::Part)
            .collect()
    }

    #[test]
    fn a_line_changing_on_the_end_edge_is_not_stable_and_keeps_its_value_before() {
        let mut bus = Bus::new();
        bus.hold(3);
        bus.set(super::common::parallel::RS, true)
            .data(0x0F, &EIGHT)
            .hold(4);
        bus.set(E, true).hold(5);
        // E falls in the same sample as D0 and D4 change.
        bus.set(E, false).data(0x1E, &EIGHT);
        let edge = bus.pos();
        bus.hold(5);
        let good = bus.display(false, false, 0x42, &EIGHT);
        let decoded = decode(&bus, &display_setup(&EIGHT));
        let fields = decoded.fields();
        assert_eq!(fields[0].data, 0x0F);
        assert_eq!(fields[0].flags & ERROR, ERROR);
        assert!(decoded.items[0].error);
        assert_eq!(fields[1].flags & ERROR, 0);
        assert!(!decoded.items[1].error);
        assert_eq!(
            row_1(&decoded.lane),
            vec![(edge, "ann-parallel-unstable", vec!["D0, D4".to_owned()])]
        );
        let blocks = blocks(&decoded.lane);
        assert!(blocks[0].error && !blocks[1].error);
        assert_eq!(decoded.spans()[1], (good.start, good.end + 1));
    }

    #[test]
    fn a_line_changing_on_the_start_edge_keeps_its_value_after() {
        let mut bus = Bus::new();
        bus.hold(3);
        bus.data(0x01, &EIGHT).hold(4);
        // E rises in the same sample as D1 changes.
        bus.set(E, true).data(0x03, &EIGHT);
        let edge = bus.pos();
        bus.hold(5);
        bus.set(E, false).hold(5);
        let mut setup = display_setup(&EIGHT);
        setup
            .options
            .insert("e_edge".into(), Value::Choice("start".into()));
        let decoded = decode(&bus, &setup);
        assert_eq!(decoded.fields()[0].data, 0x03);
        assert_eq!(
            row_1(&decoded.lane),
            vec![(edge, "ann-parallel-unstable", vec!["D1".to_owned()])]
        );
    }

    #[test]
    fn an_address_line_changing_on_the_edge_is_named() {
        let mut bus = memory_bus();
        bus.data(0x10, &super::common::parallel::ADDRESS)
            .data(0x55, &EIGHT)
            .hold(3);
        bus.set(RD, false).hold(4);
        bus.set(RD, true)
            .data(0x11, &super::common::parallel::ADDRESS);
        let edge = bus.pos();
        bus.hold(3);
        let setup = memory_setup(&[("rd", RD)], &[("rd_level", "low")]);
        let decoded = decode_all(&bus, &setup);
        assert_eq!(decoded.fields()[0].address, 0x10);
        assert_eq!(
            row_1(&decoded.lane),
            vec![(edge, "ann-parallel-unstable", vec!["A0".to_owned()])]
        );
    }

    #[test]
    fn read_and_write_active_together_is_one_overlap_and_its_cycles_have_no_direction() {
        let mut bus = memory_bus();
        bus.data(0x20, &super::common::parallel::ADDRESS)
            .data(0x99, &EIGHT)
            .hold(3);
        bus.set(RD, false).hold(3);
        bus.set(WR, false);
        let overlap = bus.pos();
        bus.hold(3);
        bus.set(RD, true).hold(3);
        // WR goes inactive, active again while RD is idle: no second overlap.
        bus.set(WR, true).hold(3);
        let alone = bus.memory(WR, 0x21, 0x98);
        let setup = memory_setup(
            &[("rd", RD), ("wr", WR)],
            &[("rd_level", "low"), ("wr_level", "low")],
        );
        let decoded = decode_all(&bus, &setup);
        assert_eq!(
            row_1(&decoded.lane),
            vec![(overlap, "ann-parallel-overlap", Vec::new())]
        );
        let fields = decoded.fields();
        assert_eq!(fields.len(), 3);
        for f in &fields[..2] {
            assert_eq!(f.direction, 2);
            assert_eq!(f.flags & ERROR, ERROR);
        }
        assert_eq!(fields[2].direction, 0);
        assert_eq!(fields[2].flags & ERROR, 0);
        assert_eq!(decoded.spans()[2], (alone.start, alone.end + 1));
        let keys: Vec<&str> = blocks(&decoded.lane)
            .iter()
            .map(|a| match &a.text {
                Text::Message { key, .. } => *key,
                Text::Literal(_) => "",
            })
            .collect();
        assert_eq!(
            keys,
            [
                "ann-parallel-cycle-max",
                "ann-parallel-cycle-max",
                "ann-parallel-write-max"
            ]
        );
    }

    #[test]
    fn a_pulse_of_one_sample_is_a_normal_cycle() {
        let mut bus = Bus::new();
        bus.hold(3);
        bus.set(super::common::parallel::RS, false)
            .data(0x77, &EIGHT)
            .hold(3);
        let pulse = bus.e_pulse(1);
        bus.hold(3);
        let decoded = decode(&bus, &display_setup(&EIGHT));
        assert_eq!(
            decoded.fields(),
            vec![Fields::display(false, 0x77, 8, false)]
        );
        assert_eq!(decoded.spans(), vec![(pulse.start, pulse.start + 2)]);
        assert!(row_1(&decoded.lane).is_empty());
    }

    #[test]
    fn clean_captures_report_no_error() {
        let mut bus = Bus::new();
        bus.hold(3);
        for n in 0..30_u32 {
            bus.display(n % 2 == 0, n % 3 == 0, n * 5, &EIGHT);
        }
        let decoded = decode(&bus, &display_setup(&EIGHT));
        assert!(decoded.lane.iter().all(|a| !a.error));
        assert!(decoded.items.iter().all(|i| !i.error));
        let mut memory = memory_bus();
        for n in 0..30_u32 {
            memory.memory(if n % 2 == 0 { RD } else { WR }, n, n * 3);
        }
        let setup = memory_setup(
            &[("rd", RD), ("wr", WR)],
            &[("rd_level", "low"), ("wr_level", "low")],
        );
        let decoded = decode_all(&memory, &setup);
        assert_eq!(decoded.items.len(), 30);
        assert!(decoded.lane.iter().all(|a| !a.error));
    }
}

/// The same faults read through virtual channels report the same (research R13).
mod virtual_lines {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::common::parallel::{Bus, CHANNELS, E, EIGHT, RATE, RS, display_setup};
    use super::common::{Part, capture_from_parts};
    use la_decoders::ChannelRef;
    use la_decoders::decoders::parallel;
    use la_decoders::descriptor::Descriptor;
    use la_decoders::model::{Kind, Text};
    use la_decoders::run::{
        ChunkLimits, Deadlines, DerivedSource, Ended, Job, JobEnd, JobSpec, Outcome, Results,
    };
    use la_decoders::setup::{InstanceId, Setup};
    use la_decoders::stack::ItemStream;
    use la_decoders::store::{Budget, Limits};
    use la_decoders::testing::{self, COPY};
    use la_storage::Capture;

    fn spawn(
        capture: &Capture,
        setup: Setup,
        descriptor: &'static Descriptor,
        run: Box<dyn la_decoders::run::Run>,
        sources: Vec<(InstanceId, DerivedSource)>,
        output: Option<DerivedSource>,
    ) -> Job {
        Job::spawn(JobSpec {
            descriptor,
            run,
            setup,
            capture: Arc::new(capture.reader()),
            chunk_limits: ChunkLimits {
                max_edges: 16,
                max_span: 64,
            },
            limits: Limits::default(),
            budget: Budget::new(1 << 30),
            deadlines: Deadlines::default(),
            output: ItemStream::new(),
            inputs: Vec::new(),
            channel_sources: sources,
            channel_output: output,
        })
    }

    fn wait(job: &mut Job) -> JobEnd {
        let started = Instant::now();
        loop {
            if let Some(ended) = job.poll() {
                return match ended {
                    Ended::Done(end) => end,
                    Ended::Panicked { failure, .. } => panic!("{failure}"),
                };
            }
            assert!(started.elapsed() < Duration::from_secs(60), "did not end");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn lane(results: &Results) -> Vec<(Kind, Text, bool)> {
        results
            .lane
            .window(0, u64::MAX)
            .iter()
            .map(|e| {
                (
                    e.annotation.kind,
                    e.annotation.text.clone(),
                    e.annotation.error,
                )
            })
            .collect()
    }

    fn copy_of(channel: u8, instance: InstanceId) -> Setup {
        let mut setup = Setup::new(instance, COPY.id);
        setup
            .channels
            .insert("in".into(), ChannelRef::Physical(channel));
        setup
    }

    #[test]
    fn a_virtual_line_changing_on_the_edge_is_not_stable_as_a_physical_one() {
        let mut bus = Bus::new();
        bus.hold(3);
        for n in 0..10_u32 {
            bus.display(n % 2 == 0, false, n, &EIGHT);
            // Every other cycle, D0 changes in the same sample as E falls.
            bus.set(RS, true).data(0x40 | n, &EIGHT).hold(4);
            bus.set(E, true).hold(5);
            bus.set(E, false).data(0x41 ^ n, &EIGHT).hold(5);
        }
        let mut capture = capture_from_parts(CHANNELS, RATE, &[Part::Samples(bus.words())]);
        capture.close().unwrap();
        let physical = display_setup(&EIGHT);
        let mut direct = spawn(
            &capture,
            physical.clone(),
            &parallel::DESCRIPTOR,
            parallel::create(&physical).unwrap(),
            Vec::new(),
            None,
        );
        let direct = wait(&mut direct);
        // E and D0 through copies published by instances 1 and 2.
        let mut through = physical.clone();
        through.instance = 3;
        through.channels.insert(
            "e".into(),
            ChannelRef::Virtual {
                instance: 1,
                channel: 0,
            },
        );
        through.channels.insert(
            "d0".into(),
            ChannelRef::Virtual {
                instance: 2,
                channel: 0,
            },
        );
        let (e, d0) = (DerivedSource::new(), DerivedSource::new());
        let registry = testing::registry();
        let mut reader = spawn(
            &capture,
            through.clone(),
            &parallel::DESCRIPTOR,
            parallel::create(&through).unwrap(),
            vec![(1, e.clone()), (2, d0.clone())],
            None,
        );
        let mut copies = [(copy_of(E, 1), e), (copy_of(0, 2), d0)].map(|(setup, out)| {
            let run = registry.create(&setup).unwrap();
            spawn(&capture, setup, &COPY, run, Vec::new(), Some(out))
        });
        for copy in &mut copies {
            assert_eq!(wait(copy).outcome.unwrap(), Outcome::Complete);
        }
        let through = wait(&mut reader);
        assert_eq!(through.outcome.unwrap(), Outcome::Complete);
        assert_eq!(direct.outcome.unwrap(), Outcome::Complete);
        let expected = lane(&direct.results);
        let errors = expected.iter().filter(|(_, _, error)| *error).count();
        // Ten blocks marked and ten marks in row 1.
        assert_eq!(errors, 20);
        assert_eq!(lane(&through.results), expected);
    }
}

// ---- user story 4: the address multiplexed on the data (T025) -----------------------------------

mod multiplexed {
    use super::common::parallel::{
        ADDRESS, ADDRESS_KNOWN, Bus, DATA_KNOWN, EIGHT, ERROR, Pulse, RD, TRUNCATED, WR,
        decode_all, setup,
    };
    use la_decoders::ChannelRef;
    use la_decoders::model::{Annotation, Kind, Shape, Text};

    const ALE: u8 = 22;
    const PSEN: u8 = 23;

    /// An i8051 at rest: /RD, /WR and /PSEN high, ALE low.
    fn bus() -> Bus {
        let mut bus = Bus::new();
        for line in [RD, WR, PSEN] {
            bus.set(line, true);
        }
        bus.hold(2);
        bus
    }

    /// ALE high for 3 samples with the low address on AD and the high one on A, then 2 samples.
    fn ale(bus: &mut Bus, address: u16) {
        bus.data(u32::from(address & 0xFF), &EIGHT)
            .data(u32::from(address >> 8), &ADDRESS)
            .hold(2);
        bus.strobe(ALE, false, 3);
        bus.hold(2);
    }

    /// The data on AD, 2 samples, the strobe low for 4, 2 more.
    fn access(bus: &mut Bus, strobe: u8, data: u8) -> Pulse {
        bus.data(u32::from(data), &EIGHT).hold(2);
        let pulse = bus.strobe(strobe, true, 4);
        bus.hold(2);
        pulse
    }

    fn i8051() -> la_decoders::setup::Setup {
        let mut s = setup(
            &EIGHT,
            &[("ale", ALE), ("psen", PSEN), ("rd", RD), ("wr", WR)],
            &[
                ("rd_level", "low"),
                ("wr_level", "low"),
                ("psen_level", "low"),
                ("ale_level", "high"),
            ],
        );
        for (line, channel) in ADDRESS.iter().enumerate() {
            s.channels
                .insert(format!("a{line}"), ChannelRef::Physical(*channel));
        }
        s
    }

    fn row_1(lane: &[Annotation]) -> Vec<(u64, String)> {
        lane.iter()
            .filter(|a| a.style.shape == Shape::Whole)
            .map(|a| {
                let Kind::Range { start, .. } = a.kind else {
                    panic!()
                };
                let Text::Message { key, args } = &a.text else {
                    panic!()
                };
                (start, format!("{key} {}", args.join(" ")))
            })
            .collect()
    }

    #[test]
    fn a_code_fetch_and_data_accesses_have_the_latched_address() {
        let mut b = bus();
        ale(&mut b, 0x1234);
        access(&mut b, PSEN, 0x75);
        ale(&mut b, 0x00A0);
        access(&mut b, RD, 0x5A);
        ale(&mut b, 0x00A1);
        let w = access(&mut b, WR, 0xC3);
        let decoded = decode_all(&b, &i8051());
        let got: Vec<(u8, u8, u8, u32, u8, u32)> = decoded
            .fields()
            .iter()
            .map(|f| {
                (
                    f.direction,
                    f.space,
                    f.strobe,
                    f.address,
                    f.address_width,
                    f.data,
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![
                (1, 2, 6, 0x1234, 16, 0x75),
                (1, 0, 1, 0x00A0, 16, 0x5A),
                (0, 0, 2, 0x00A1, 16, 0xC3),
            ]
        );
        for f in decoded.fields() {
            assert_eq!(f.flags, ADDRESS_KNOWN | DATA_KNOWN);
        }
        // The text: `PRG` before the address of a code fetch.
        let texts: Vec<String> = decoded
            .lane
            .iter()
            .filter(|a| a.style.shape == Shape::Part)
            .map(|a| match &a.text {
                Text::Message { args, .. } => args[0].clone(),
                Text::Literal(t) => t.clone(),
            })
            .collect();
        assert_eq!(texts, ["PRG 0x1234 0x75", "0x00A0 0x5A", "0x00A1 0xC3"]);
        assert_eq!(decoded.spans()[2], (w.start, w.end + 1));
        assert!(row_1(&decoded.lane).is_empty());
    }

    #[test]
    fn a_strobe_with_no_ale_since_the_last_cycle_has_no_address() {
        let mut b = bus();
        ale(&mut b, 0x0102);
        access(&mut b, RD, 0x11);
        access(&mut b, RD, 0x22);
        let fields = decode_all(&b, &i8051()).fields();
        assert_eq!(fields[0].address, 0x0102);
        assert_eq!(fields[1].flags & ADDRESS_KNOWN, 0);
        assert_eq!((fields[1].address, fields[1].address_width), (0, 0));
        assert_eq!(fields[1].data, 0x22);
    }

    #[test]
    fn the_second_of_two_ale_pulses_counts() {
        let mut b = bus();
        ale(&mut b, 0x0101);
        ale(&mut b, 0x0202);
        access(&mut b, RD, 0x33);
        assert_eq!(decode_all(&b, &i8051()).fields()[0].address, 0x0202);
    }

    #[test]
    fn an_address_over_32_bits_keeps_its_low_32_and_says_so() {
        // 32 data lines and 8 address lines: 40 bits. The data lines take channels 0 .. 21 then 24 .. 31
        // twice over; the address lines 8 .. 15 again, so their levels are those of the data.
        let data: Vec<u8> = (0..32_u8).map(|l| l % 8).collect();
        let mut s = setup(
            &data,
            &[("ale", ALE), ("rd", RD)],
            &[("rd_level", "low"), ("ale_level", "high")],
        );
        for (line, channel) in ADDRESS.iter().enumerate() {
            s.channels
                .insert(format!("a{line}"), ChannelRef::Physical(*channel));
        }
        let mut b = bus();
        ale(&mut b, 0xFF81);
        access(&mut b, RD, 0x00);
        let f = decode_all(&b, &s).fields()[0];
        // Latched: 0x81 four times; above it A = 0xFF, shifted out but for nothing.
        assert_eq!(f.address, 0x8181_8181);
        assert_eq!(f.address_width, 32);
        assert_eq!(
            f.flags & (ADDRESS_KNOWN | TRUNCATED),
            ADDRESS_KNOWN | TRUNCATED
        );
    }

    #[test]
    fn a_line_changing_on_the_end_of_ale_is_not_stable() {
        let mut b = bus();
        b.data(0x10, &EIGHT).hold(2);
        b.set(ALE, true).hold(3);
        // ALE falls in the same sample as AD3 changes.
        b.set(ALE, false).data(0x18, &EIGHT);
        let edge = b.pos();
        b.hold(2);
        access(&mut b, RD, 0x44);
        let decoded = decode_all(&b, &i8051());
        let f = decoded.fields()[0];
        assert_eq!(f.address & 0xFF, 0x10);
        assert_eq!(f.flags & ERROR, ERROR);
        assert_eq!(
            row_1(&decoded.lane),
            vec![(edge, "ann-parallel-unstable D3".to_owned())]
        );
    }
}

// ---- user story 7: a set of pins with no strobe (T034) ------------------------------------------

mod no_strobe {
    use std::sync::atomic::AtomicBool;

    use super::common::parallel::{Bus, EIGHT, RATE, decode_all, decode_capture, setup};
    use super::common::{Part, capture_from_parts};
    use la_decoders::decoders::parallel::{DESCRIPTOR, create};
    use la_decoders::run::{ChunkLimits, Outcome, Pass, Sink, run_pass};
    use la_decoders::setup::{Setup, Value};
    use la_decoders::store::{Budget, Limits};

    fn pins(settle: i64) -> Setup {
        let mut s = setup(&EIGHT, &[], &[]);
        s.options.insert("settle".into(), Value::Integer(settle));
        s
    }

    /// `(start, end, direction, strobe, data)` of every item.
    fn cycles(bus: &Bus, setup: &Setup) -> Vec<(u64, u64, u8, u8, u32)> {
        decode_all(bus, setup)
            .items
            .iter()
            .map(|i| {
                let f = super::common::parallel::Fields::parse(i);
                (i.start, i.end, f.direction, f.strobe, f.data)
            })
            .collect()
    }

    #[test]
    fn each_change_is_a_cycle_with_the_values_after_it() {
        let mut b = Bus::new();
        b.data(0x01, &EIGHT).hold(3);
        b.data(0x12, &EIGHT);
        let first = b.pos();
        b.hold(5);
        // Two lines in one sample: one cycle.
        b.data(0x21, &EIGHT);
        let second = b.pos();
        b.hold(1);
        b.data(0x20, &EIGHT);
        let third = b.pos();
        b.hold(6);
        assert_eq!(
            cycles(&b, &pins(0)),
            vec![
                (first, first + 1, 2, 0, 0x12),
                (second, second + 1, 2, 0, 0x21),
                (third, third + 1, 2, 0, 0x20),
            ]
        );
    }

    #[test]
    fn changes_within_the_settle_time_make_one_cycle() {
        let mut b = Bus::new();
        b.hold(3);
        // Changes 2 and 3 samples apart: one cycle with the values after the last.
        b.data(0x01, &EIGHT);
        let first = b.pos();
        b.hold(2);
        b.data(0x03, &EIGHT).hold(3);
        b.data(0x07, &EIGHT);
        let last = b.pos();
        b.hold(10);
        // 4 samples after the one before: more than the settle time, a cycle of its own.
        b.data(0x0F, &EIGHT);
        let alone = b.pos();
        b.hold(4);
        b.data(0x1F, &EIGHT);
        let next = b.pos();
        b.hold(10);
        // A change the capture ends within the settle time of: no cycle.
        b.data(0x3F, &EIGHT).hold(2);
        assert_eq!(
            cycles(&b, &pins(3)),
            vec![
                (first, last + 1, 2, 0, 0x07),
                (alone, alone + 1, 2, 0, 0x0F),
                (next, next + 1, 2, 0, 0x1F),
            ]
        );
    }

    #[test]
    fn the_results_do_not_depend_on_the_chunks() {
        let mut b = Bus::new();
        b.hold(2);
        for n in 0..40_u32 {
            b.data((n * 7) & 0xFF, &EIGHT).hold(u64::from(n % 5) + 1);
        }
        b.hold(8);
        for settle in [0, 2, 3] {
            let s = pins(settle);
            let whole = decode_all(&b, &s);
            assert!(!whole.items.is_empty());
            for limits in [
                ChunkLimits {
                    max_edges: 1,
                    max_span: 1_000_000,
                },
                ChunkLimits {
                    max_edges: 1_000,
                    max_span: 3,
                },
            ] {
                let cut = decode_capture(32, &[Part::Samples(b.words())], &s, &limits);
                assert_eq!(cut.items, whole.items, "settle {settle}, {limits:?}");
                assert_eq!(cut.lane, whole.lane, "settle {settle}, {limits:?}");
            }
        }
    }

    #[test]
    fn final_through_holds_back_the_pending_change() {
        let mut b = Bus::new();
        b.hold(2);
        b.data(0x01, &EIGHT);
        let change = b.pos();
        b.hold(20);
        let mut capture = capture_from_parts(32, RATE, &[Part::Samples(b.words())]);
        capture.close().unwrap();
        let s = pins(50);
        let mut pass = Pass::new(
            &DESCRIPTOR,
            s.clone(),
            create(&s).unwrap(),
            Sink::new(Limits::default(), Budget::new(1 << 30)),
        );
        let mut seen = Vec::new();
        let outcome = run_pass(
            &mut pass,
            &capture.reader(),
            &ChunkLimits {
                max_edges: 1_000,
                max_span: 4,
            },
            &AtomicBool::new(false),
            &mut || false,
            &mut |position, sink| seen.push((position, sink.results().coverage.covered)),
        )
        .unwrap();
        assert_eq!(outcome, Outcome::Complete);
        // After the change, the coverage stays at it while the change waits for the settle time.
        let after: Vec<u64> = seen
            .iter()
            .filter(|(end, _)| *end > change + 1)
            .map(|(_, covered)| *covered)
            .collect();
        assert!(!after.is_empty());
        assert!(after.iter().all(|c| *c <= change), "{seen:?}");
    }
}
