//! Setups that refer to channels by `ChannelRef`: validation, cycles, depth and bus lines
//! (`specs/027-virtual-channels`, contracts/decoder-api-2.0.md "Setup validation", task T013).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_decoders::ChannelRef;
use la_decoders::descriptor::{BlockOutline, Bus, Descriptor, Input, Signal, VirtualChannel};
use la_decoders::error;
use la_decoders::registry::Registry;
use la_decoders::setup::{InstanceId, Setup, Source};

const fn signal(role: &'static str, required: bool, may_share: bool) -> Signal {
    Signal {
        role,
        label: "decoder-test-signal",
        required,
        may_share,
        names: &[],
    }
}

const fn base(id: &'static str) -> Descriptor {
    Descriptor {
        id,
        version: 1,
        name: "decoder-test-name",
        description: "decoder-test-description",
        signals: &[],
        options: &[],
        input: Input::Signals,
        outputs: &[],
        generator: false,
        lane_rows: 1,
        needs_one_of: &[],
        block_outline: BlockOutline::Rectangle,
        buses: &[],
        virtual_channels: &[],
        presets: &[],
        preset_option: None,
        dynamic: None,
    }
}

static Q: [VirtualChannel; 2] = [VirtualChannel { name: "Q0" }, VirtualChannel { name: "Q1" }];
static IN: [Signal; 1] = [signal("in", true, false)];

/// Reads one channel and publishes two (`Q0`, `Q1`); also produces `byte` items.
static PUBLISHER: Descriptor = Descriptor {
    signals: &IN,
    outputs: &["byte"],
    virtual_channels: &Q,
    presets: &[],
    preset_option: None,
    dynamic: None,
    ..base("test.publisher")
};

/// Reads `byte` items and publishes two channels (like the PCF8574 over I2C).
static ITEM_PUBLISHER: Descriptor = Descriptor {
    input: Input::Items("byte"),
    virtual_channels: &Q,
    presets: &[],
    preset_option: None,
    dynamic: None,
    ..base("test.item_publisher")
};

static READER_SIGNALS: [Signal; 3] = [
    signal("clk", true, false),
    signal("data", false, false),
    signal("en", false, true),
];
static D_BUS: [Bus; 1] = [Bus {
    prefix: "d",
    label: "decoder-test-signal",
    min: 0,
    max: 8,
    names: &[],
}];
static D_BUS_TWO: [Bus; 1] = [Bus {
    prefix: "d",
    label: "decoder-test-signal",
    min: 2,
    max: 8,
    names: &[],
}];

/// Reads three signals and an optional bus `d` of up to 8 lines.
static READER: Descriptor = Descriptor {
    signals: &READER_SIGNALS,
    buses: &D_BUS,
    ..base("test.reader")
};

/// Reads a bus `d` of 2 to 8 lines.
static BUS_READER: Descriptor = Descriptor {
    buses: &D_BUS_TWO,
    ..base("test.bus_reader")
};

fn registry() -> Registry {
    let mut r = Registry::new();
    for d in [&PUBLISHER, &ITEM_PUBLISHER, &READER, &BUS_READER] {
        r.register(d).unwrap();
    }
    r
}

fn setup(instance: InstanceId, decoder: &str, channels: &[(&str, ChannelRef)]) -> Setup {
    let mut s = Setup::new(instance, decoder);
    for (role, c) in channels {
        s.channels.insert((*role).to_owned(), *c);
    }
    s
}

fn virt(instance: InstanceId, channel: u8) -> ChannelRef {
    ChannelRef::Virtual { instance, channel }
}

fn publisher(instance: InstanceId, input: ChannelRef) -> Setup {
    setup(instance, "test.publisher", &[("in", input)])
}

fn ok(result: Result<(), la_core::Error>) {
    if let Err(e) = result {
        panic!("refused: {} {}", e.code(), e.detail());
    }
}

fn code(result: Result<(), la_core::Error>) -> &'static str {
    match result {
        Ok(()) => panic!("expected an error"),
        Err(e) => e.code(),
    }
}

#[test]
fn assignments_of_every_kind_validate() {
    let r = registry();
    let p = publisher(1, ChannelRef::Physical(1));
    let s = setup(
        2,
        "test.reader",
        &[
            ("clk", ChannelRef::Physical(0)),
            ("data", ChannelRef::Constant(true)),
            ("en", virt(1, 1)),
        ],
    );
    ok(s.validate(&r, std::slice::from_ref(&p), 8));
}

#[test]
fn a_physical_channel_out_of_range_is_refused() {
    let s = setup(1, "test.reader", &[("clk", ChannelRef::Physical(8))]);
    assert_eq!(code(s.validate(&registry(), &[], 8)), error::INVALID_SETUP);
}

#[test]
fn a_virtual_channel_of_a_missing_instance_or_an_undeclared_channel_is_refused() {
    let r = registry();
    let p = publisher(1, ChannelRef::Physical(1));
    let missing = setup(2, "test.reader", &[("clk", virt(9, 0))]);
    assert_eq!(
        code(missing.validate(&r, std::slice::from_ref(&p), 8)),
        error::VIRTUAL_CHANNEL_UNKNOWN
    );
    let undeclared = setup(2, "test.reader", &[("clk", virt(1, 2))]);
    assert_eq!(
        code(undeclared.validate(&r, std::slice::from_ref(&p), 8)),
        error::VIRTUAL_CHANNEL_UNKNOWN
    );
    // An instance that publishes no channels.
    let reader = setup(3, "test.reader", &[("clk", ChannelRef::Physical(0))]);
    let of_reader = setup(2, "test.reader", &[("clk", virt(3, 0))]);
    assert_eq!(
        code(of_reader.validate(&r, &[p, reader], 8)),
        error::VIRTUAL_CHANNEL_UNKNOWN
    );
}

#[test]
fn a_reference_to_itself_is_a_cycle() {
    let s = publisher(1, virt(1, 0));
    assert_eq!(code(s.validate(&registry(), &[], 8)), error::STACK_CYCLE);
}

#[test]
fn cycles_through_two_and_three_instances_are_refused() {
    let r = registry();
    let a = publisher(1, virt(2, 0));
    let b = publisher(2, virt(1, 0));
    assert_eq!(
        code(a.validate(&r, std::slice::from_ref(&b), 8)),
        error::STACK_CYCLE
    );
    let a = publisher(1, virt(3, 0));
    let b = publisher(2, virt(1, 1));
    let c = publisher(3, virt(2, 0));
    assert_eq!(code(a.validate(&r, &[b, c], 8)), error::STACK_CYCLE);
}

#[test]
fn a_cycle_mixing_item_sources_and_virtual_references_is_refused() {
    let r = registry();
    // X reads Y's channel; Y reads X's items.
    let x = publisher(1, virt(2, 0));
    let mut y = Setup::new(2, "test.item_publisher");
    y.source = Source::Instance(1);
    assert_eq!(
        code(y.validate(&r, std::slice::from_ref(&x), 8)),
        error::STACK_CYCLE
    );
    assert_eq!(
        code(x.validate(&r, std::slice::from_ref(&y), 8)),
        error::STACK_CYCLE
    );
}

#[test]
fn a_chain_deeper_than_the_limit_is_refused() {
    let r = registry();
    // 1 <- 2 <- 3 <- 4 is four deep (the limit); a fifth is too deep.
    let one = publisher(1, ChannelRef::Physical(0));
    let two = publisher(2, virt(1, 0));
    let three = publisher(3, virt(2, 0));
    let four = publisher(4, virt(3, 0));
    ok(four.validate(&r, &[one.clone(), two.clone(), three.clone()], 8));
    let five = publisher(5, virt(4, 0));
    assert_eq!(
        code(five.validate(&r, &[one, two, three, four], 8)),
        error::STACK_TOO_DEEP
    );
}

#[test]
fn bus_lines_are_assigned_from_zero_with_no_gap_and_within_the_limits() {
    let r = registry();
    let p = |i| ChannelRef::Physical(i);
    let full = setup(
        1,
        "test.bus_reader",
        &[("d0", p(0)), ("d1", p(1)), ("d2", p(2))],
    );
    ok(full.validate(&r, &[], 8));
    // Below min: an incomplete setup is fine while it is built, not when complete.
    let one = setup(1, "test.bus_reader", &[("d0", p(0))]);
    ok(one.validate_partial(&r, &[], 8));
    assert_eq!(code(one.validate(&r, &[], 8)), error::BUS_SIZE);
    // A gap.
    let gap = setup(1, "test.bus_reader", &[("d0", p(0)), ("d2", p(2))]);
    assert_eq!(code(gap.validate_partial(&r, &[], 8)), error::BUS_SIZE);
    // Beyond max.
    let beyond = setup(
        1,
        "test.bus_reader",
        &[("d0", p(0)), ("d1", p(1)), ("d8", p(2))],
    );
    assert_eq!(code(beyond.validate_partial(&r, &[], 8)), error::BUS_SIZE);
    // A line repeating a channel.
    let repeat = setup(1, "test.bus_reader", &[("d0", p(0)), ("d1", p(0))]);
    assert_eq!(code(repeat.validate(&r, &[], 8)), error::INVALID_SETUP);
    // Constants may repeat: a bus line tied to a level.
    let tied = setup(
        1,
        "test.bus_reader",
        &[
            ("d0", ChannelRef::Constant(false)),
            ("d1", ChannelRef::Constant(false)),
        ],
    );
    ok(tied.validate(&r, &[], 8));
}

#[test]
fn a_role_that_is_neither_a_signal_nor_a_bus_line_is_refused() {
    let r = registry();
    for role in ["x", "d01", "e0", "D0"] {
        let s = setup(
            1,
            "test.reader",
            &[
                ("clk", ChannelRef::Physical(0)),
                (role, ChannelRef::Physical(1)),
            ],
        );
        assert_eq!(
            code(s.validate_partial(&r, &[], 8)),
            error::INVALID_SETUP,
            "{role}"
        );
    }
}

#[test]
fn two_signal_roles_may_share_a_constant() {
    let s = setup(
        1,
        "test.reader",
        &[
            ("clk", ChannelRef::Physical(0)),
            ("data", ChannelRef::Constant(true)),
            ("en", ChannelRef::Constant(true)),
        ],
    );
    ok(s.validate(&registry(), &[], 8));
    let twice = setup(
        1,
        "test.reader",
        &[
            ("clk", ChannelRef::Physical(0)),
            ("data", ChannelRef::Physical(0)),
        ],
    );
    assert_eq!(
        code(twice.validate(&registry(), &[], 8)),
        error::INVALID_SETUP
    );
}

#[test]
fn below_lists_item_sources_and_virtual_sources_without_duplicates() {
    let mut s = setup(
        5,
        "test.reader",
        &[
            ("clk", virt(3, 0)),
            ("data", virt(1, 0)),
            ("en", virt(3, 1)),
        ],
    );
    assert_eq!(s.below(), vec![3, 1]);
    s.source = Source::Instance(1);
    assert_eq!(s.below(), vec![1, 3]);
}

#[test]
fn the_ordinal_is_kept() {
    let mut s = Setup::new(4, "test.publisher");
    assert_eq!(s.ordinal, 1);
    s.ordinal = 3;
    let copy = s.clone();
    assert_eq!(copy.ordinal, 3);
    assert_eq!(copy, s);
}
