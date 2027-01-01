//! `SignalReader` over recorded, derived and constant channels, and bus lines
//! (`specs/027-virtual-channels`, contracts/decoder-api-2.0.md "Reading channels", task T016), and free
//! inputs (`specs/030-logic-expressions`, decoder API 2.2, task T008).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::{Part, capture_from_parts, words_from_edges};
use la_decoders::ChannelRef;
use la_decoders::descriptor::{BlockOutline, Bus, Descriptor, Dynamic, FreeInputs, Input, Signal};
use la_decoders::input::{Edge, Level, SignalReader};
use la_decoders::setup::Setup;
use la_storage::{DerivedChannels, DerivedSnapshot, Gap};

const LENGTH: u64 = 100;
const GAP: Gap = Gap {
    start: 60,
    length: 10,
};
/// Where the derived channel is published to.
const WATERMARK: u64 = 80;

static SIGNALS: [Signal; 3] = [
    Signal {
        role: "clk",
        label: "decoder-test-signal",
        required: true,
        may_share: false,
        names: &[],
    },
    Signal {
        role: "x",
        label: "decoder-test-signal",
        required: false,
        may_share: false,
        names: &[],
    },
    Signal {
        role: "k",
        label: "decoder-test-signal",
        required: false,
        may_share: false,
        names: &[],
    },
];
static BUSES: [Bus; 1] = [Bus {
    prefix: "d",
    label: "decoder-test-signal",
    min: 0,
    max: 4,
    names: &[],
}];
static READER: Descriptor = Descriptor {
    id: "test.sources",
    version: 1,
    name: "decoder-test-name",
    description: "decoder-test-description",
    signals: &SIGNALS,
    options: &[],
    input: Input::Signals,
    outputs: &[],
    generator: false,
    lane_rows: 1,
    needs_one_of: &[],
    block_outline: BlockOutline::Rectangle,
    buses: &BUSES,
    virtual_channels: &[],
    presets: &[],
    preset_option: None,
    dynamic: None,
};

/// Channel 0: high at 10, low at 30, high at 50; channel 1: high at 30. A gap of 10 positions
/// at 60.
fn snapshot() -> la_storage::Snapshot {
    let words = words_from_edges(
        LENGTH,
        &[(10, 0, true), (30, 0, false), (30, 1, true), (50, 0, true)],
    );
    let gap_end = (GAP.start + GAP.length) as usize;
    let capture = capture_from_parts(
        2,
        1_000_000,
        &[
            Part::Samples(words[..GAP.start as usize].to_vec()),
            Part::Gap(GAP.length),
            Part::Samples(words[gap_end..].to_vec()),
        ],
    );
    capture.reader().snapshot()
}

/// Instance 1 publishes channel 0: not known before 1, low, high at 30, low at 70; published to
/// `WATERMARK`. Its channel 1 is never written.
fn derived() -> DerivedSnapshot {
    let mut d = DerivedChannels::new(2);
    d.set_level(0, 1, false).unwrap();
    d.set_level(0, 30, true).unwrap();
    d.set_level(0, 70, false).unwrap();
    d.publish(WATERMARK)
}

fn setup() -> Setup {
    let mut s = Setup::new(2, READER.id);
    let virt = ChannelRef::Virtual {
        instance: 1,
        channel: 0,
    };
    for (role, c) in [
        ("clk", ChannelRef::Physical(0)),
        ("x", virt),
        ("k", ChannelRef::Constant(true)),
        ("d0", ChannelRef::Physical(1)),
        ("d1", virt),
        ("d2", ChannelRef::Constant(false)),
    ] {
        s.channels.insert(role.to_owned(), c);
    }
    s
}

fn reader() -> SignalReader {
    let derived = derived();
    SignalReader::from_setup(snapshot(), &READER, &setup(), &|id| {
        (id == 1).then(|| derived.clone())
    })
}

fn edge(position: u64, role: &'static str, line: u8, rising: bool) -> Edge {
    Edge {
        position,
        role,
        line,
        rising,
    }
}

fn in_gap(p: u64) -> bool {
    (GAP.start..GAP.start + GAP.length).contains(&p)
}

#[test]
fn levels_follow_the_kind_of_channel() {
    let r = reader();
    for p in 0..LENGTH + 5 {
        let recorded = if p >= LENGTH || in_gap(p) {
            Level::Missing
        } else if (10..30).contains(&p) || p >= 50 {
            Level::High
        } else {
            Level::Low
        };
        assert_eq!(r.level("clk", p), recorded, "clk at {p}");
        let virtual_level = if !(1..WATERMARK).contains(&p) || in_gap(p) {
            Level::Missing
        } else if (30..70).contains(&p) {
            Level::High
        } else {
            Level::Low
        };
        assert_eq!(r.level("x", p), virtual_level, "x at {p}");
        assert_eq!(r.level("d1", p), virtual_level, "d1 at {p}");
        // A constant is never missing before the capture length, gaps included.
        let constant = if p >= LENGTH {
            Level::Missing
        } else {
            Level::High
        };
        assert_eq!(r.level("k", p), constant, "k at {p}");
        assert_eq!(r.line_level("d", 1, p), r.level("d1", p));
        assert_eq!(r.line_level("d", 0, p), r.level("d0", p));
        assert_eq!(r.line_level("d", 2, p), r.level("d2", p));
    }
    assert_eq!(r.level("d3", 5), Level::Missing);
    assert_eq!(r.line_level("d", 3, 5), Level::Missing);
}

#[test]
fn edges_merge_every_kind_in_role_then_line_order() {
    let r = reader();
    let expected = vec![
        edge(10, "clk", 0, true),
        edge(30, "clk", 0, false),
        edge(30, "x", 0, true),
        edge(30, "d", 0, true),
        edge(30, "d", 1, true),
        edge(50, "clk", 0, true),
        edge(70, "x", 0, false),
        edge(70, "d", 1, false),
    ];
    assert_eq!(r.edges(0, LENGTH).collect::<Vec<_>>(), expected);
    // Any partition gives the same edges.
    for split in [1, 10, 30, 31, 65, 70, 71, 99] {
        let mut parts: Vec<Edge> = r.edges(0, split).collect();
        parts.extend(r.edges(split, LENGTH));
        assert_eq!(parts, expected, "split at {split}");
    }
}

#[test]
fn a_derived_channel_has_no_edges_at_or_beyond_its_watermark() {
    let mut d = DerivedChannels::new(1);
    d.set_level(0, 1, false).unwrap();
    d.set_level(0, 40, true).unwrap();
    d.set_level(0, 45, false).unwrap();
    let published = d.publish(42);
    let mut s = Setup::new(2, READER.id);
    s.channels.insert(
        "x".to_owned(),
        ChannelRef::Virtual {
            instance: 1,
            channel: 0,
        },
    );
    let r = SignalReader::from_setup(snapshot(), &READER, &s, &|_| Some(published.clone()));
    assert_eq!(
        r.edges(0, LENGTH).collect::<Vec<_>>(),
        vec![edge(40, "x", 0, true)]
    );
    assert_eq!(r.level("x", 41), Level::High);
    assert_eq!(r.level("x", 42), Level::Missing);
}

#[test]
fn buses_count_their_lines_from_zero() {
    let r = reader();
    assert_eq!(r.bus_len("d"), 3);
    assert_eq!(r.bus_len("e"), 0);
    assert!(r.role_assigned("d2"));
    assert!(!r.role_assigned("d3"));
}

#[test]
fn gaps_are_those_of_the_capture() {
    let r = reader();
    assert_eq!(r.gaps_in(0, LENGTH), vec![GAP]);
    assert_eq!(r.gaps_in(0, 60), vec![]);
}

#[test]
fn a_source_that_is_not_known_reads_as_unassigned() {
    let r = SignalReader::from_setup(snapshot(), &READER, &setup(), &|_| None);
    assert!(!r.role_assigned("x"));
    assert_eq!(r.level("x", 40), Level::Missing);
    // The bus keeps its length: only the unknown line is missing.
    assert_eq!(r.bus_len("d"), 3);
    assert_eq!(r.line_level("d", 2, 40), Level::Low);
    assert_eq!(r.line_level("d", 1, 40), Level::Missing);
    assert!(r.edges(0, LENGTH).all(|e| e.role != "x" && e.line != 1));
}

/// US4: a role tied to `0` reads Low over the whole capture, gaps included, and never changes;
/// only beyond the end is it missing.
#[test]
fn a_role_on_the_constant_0_reads_low_everywhere_with_no_edges() {
    let mut s = Setup::new(2, READER.id);
    s.channels
        .insert("clk".to_owned(), ChannelRef::Constant(false));
    let r = SignalReader::from_setup(snapshot(), &READER, &s, &|_| None);
    assert!(r.role_assigned("clk"));
    for p in 0..LENGTH {
        assert_eq!(r.level("clk", p), Level::Low, "at {p}");
    }
    assert!(in_gap(GAP.start));
    assert_eq!(r.level("clk", GAP.start), Level::Low);
    assert_eq!(r.level("clk", LENGTH), Level::Missing);
    assert_eq!(r.edges(0, LENGTH).count(), 0);
}

fn any_lowercase(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase())
}

static FREE_DYNAMIC: Dynamic = Dynamic {
    check_text: None,
    channels_of: None,
    free_inputs: Some(FreeInputs {
        max_lines: 96,
        accepts: any_lowercase,
    }),
    inputs_of: None,
    rename_input: None,
};

static FREE: Descriptor = Descriptor {
    id: "test.free",
    signals: &[],
    buses: &[],
    dynamic: Some(&FREE_DYNAMIC),
    ..READER
};

/// Free inputs `cs` (lines 0 to 1 on channels 0 and 1) and `we` (line 0 on the derived channel,
/// line 1 high), with a line 3 of `we` after a gap that is not read.
fn free_reader() -> SignalReader {
    let derived = derived();
    let mut s = Setup::new(2, FREE.id);
    for (role, c) in [
        ("cs.0", ChannelRef::Physical(0)),
        ("cs.1", ChannelRef::Physical(1)),
        (
            "we.0",
            ChannelRef::Virtual {
                instance: 1,
                channel: 0,
            },
        ),
        ("we.1", ChannelRef::Constant(true)),
        ("we.3", ChannelRef::Physical(1)),
    ] {
        s.channels.insert(role.to_owned(), c);
    }
    SignalReader::from_setup(snapshot(), &FREE, &s, &|id| {
        (id == 1).then(|| derived.clone())
    })
}

#[test]
fn a_free_input_reads_as_a_bus_with_its_name_and_a_dot() {
    let r = free_reader();
    assert_eq!(r.bus_len("cs."), 2);
    assert_eq!(r.bus_len("we."), 2, "a line after a gap is not read");
    assert_eq!(r.bus_len("cs"), 0);
    assert_eq!(r.free_lines(), 4);
    for p in 0..LENGTH {
        assert_eq!(r.line_level("cs.", 0, p), r.level("cs.0", p), "cs.0 at {p}");
        assert_eq!(r.line_level("cs.", 1, p), r.level("cs.1", p), "cs.1 at {p}");
        assert_eq!(r.line_level("we.", 0, p), r.level("we.0", p), "we.0 at {p}");
    }
    assert_eq!(r.line_level("cs.", 0, 20), Level::High);
    assert_eq!(r.line_level("we.", 1, 20), Level::High);
    assert_eq!(r.line_level("we.", 3, 20), Level::Missing);
    assert!(!r.role_assigned("we.3"));
}

#[test]
fn the_edges_of_a_free_line_carry_its_index_among_the_free_lines() {
    let r = free_reader();
    let names: Vec<(&str, u8)> = (0..4).map(|i| r.free_line(i).unwrap()).collect();
    assert_eq!(names, vec![("cs", 0), ("cs", 1), ("we", 0), ("we", 1)]);
    assert_eq!(r.free_line(4), None);
    assert_eq!(
        r.edges(0, LENGTH).collect::<Vec<_>>(),
        vec![
            edge(10, "", 0, true),
            edge(30, "", 0, false),
            edge(30, "", 1, true),
            edge(30, "", 2, true),
            edge(50, "", 0, true),
            edge(70, "", 2, false),
        ]
    );
}

#[test]
fn levels_read_free_lines_with_cursors() {
    let r = free_reader();
    let mut levels = r.levels();
    for p in 0..LENGTH {
        assert_eq!(levels.line_level("cs.", 0, p), r.level("cs.0", p), "at {p}");
    }
    let mut levels = r.levels();
    assert_eq!(levels.line_around("cs.", 0, 10), (Level::Low, Level::High));
    assert_eq!(levels.line_around("cs.", 0, 30), (Level::High, Level::Low));
    assert_eq!(levels.line_around("cs.", 1, 30), (Level::Low, Level::High));
    assert_eq!(levels.level("cs.1", 40), Level::High);
    assert!(levels.assigned("we.1"));
}

#[test]
fn the_not_known_ranges_are_those_of_the_channels_of_other_instances() {
    let reader = reader();
    // Channel 0 of instance 1 is not known before 1; the gap of the capture is not one of them.
    let ranges = reader.not_known_in(0, LENGTH);
    assert_eq!(ranges.first().map(|g| g.start), Some(0));
    assert!(ranges.iter().all(|g| g.start != GAP.start));
    assert!(reader.not_known_in(10, 20).iter().all(|g| g.start < 20));
}
