//! Descriptor validation, the registry and setup validation (spec FR-001 to FR-004, FR-018,
//! data-model.md "Decoder descriptor" and "Decoder setup").
//!
//! Expected outcomes are written by hand from the data model.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use la_decoders::ChannelRef;
use la_decoders::descriptor::{
    Bus, CheckText, Descriptor, Dynamic, FreeInputs, Input, InputRole, MAX_OPTIONS, MAX_SIGNALS,
    OptionKind, OptionSpec, Preset, Signal, TextIssue, VirtualChannel, is_identifier,
};
use la_decoders::error;
use la_decoders::registry::Registry;
use la_decoders::setup::{MAX_INSTANCES, Setup, Source, Value};

const fn signal(role: &'static str, required: bool, may_share: bool) -> Signal {
    Signal {
        role,
        label: "decoder-test-signal",
        required,
        may_share,
        names: &[],
    }
}

static SIGNALS: [Signal; 3] = [
    signal("clock", true, false),
    signal("data", true, false),
    signal("enable", false, true),
];

static OPTIONS: [OptionSpec; 3] = [
    OptionSpec {
        id: "order",
        label: "decoder-test-option",
        kind: OptionKind::Choice {
            choices: &[
                ("lsb", "decoder-test-choice"),
                ("msb", "decoder-test-choice"),
            ],
            default: "lsb",
        },
    },
    OptionSpec {
        id: "bits",
        label: "decoder-test-option",
        kind: OptionKind::Integer {
            min: 1,
            max: 16,
            default: 8,
        },
    },
    OptionSpec {
        id: "invert",
        label: "decoder-test-option",
        kind: OptionKind::Boolean { default: false },
    },
];

/// Reads channels and produces `byte` items.
static LOW: Descriptor = Descriptor {
    id: "test.low",
    version: 1,
    name: "decoder-test-name",
    description: "decoder-test-description",
    signals: &SIGNALS,
    options: &OPTIONS,
    input: Input::Signals,
    outputs: &["byte"],
    generator: false,
    lane_rows: 3,
    needs_one_of: &[],
    block_outline: la_decoders::descriptor::BlockOutline::Rectangle,
    buses: &[],
    virtual_channels: &[],
    presets: &[],
    preset_option: None,
    dynamic: None,
};

/// Reads `byte` items and produces `word` items.
static MIDDLE: Descriptor = Descriptor {
    id: "test.middle",
    version: 1,
    name: "decoder-test-name",
    description: "decoder-test-description",
    signals: &[],
    options: &[],
    input: Input::Items("byte"),
    outputs: &["word"],
    generator: false,
    lane_rows: 3,
    needs_one_of: &[],
    block_outline: la_decoders::descriptor::BlockOutline::Rectangle,
    buses: &[],
    virtual_channels: &[],
    presets: &[],
    preset_option: None,
    dynamic: None,
};

/// Reads `word` items and produces nothing.
static TOP: Descriptor = Descriptor {
    id: "test.top",
    version: 1,
    name: "decoder-test-name",
    description: "decoder-test-description",
    signals: &[],
    options: &[],
    input: Input::Items("word"),
    outputs: &["byte", "word"],
    generator: false,
    lane_rows: 3,
    needs_one_of: &[],
    block_outline: la_decoders::descriptor::BlockOutline::Rectangle,
    buses: &[],
    virtual_channels: &[],
    presets: &[],
    preset_option: None,
    dynamic: None,
};

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register(&LOW).unwrap();
    registry.register(&MIDDLE).unwrap();
    registry.register(&TOP).unwrap();
    registry
}

fn low(instance: u32) -> Setup {
    let mut setup = Setup::new(instance, "test.low");
    setup
        .channels
        .insert("clock".into(), ChannelRef::Physical(0));
    setup
        .channels
        .insert("data".into(), ChannelRef::Physical(1));
    setup
}

fn stacked(instance: u32, decoder: &str, below: u32) -> Setup {
    let mut setup = Setup::new(instance, decoder);
    setup.source = Source::Instance(below);
    setup
}

/// The code of the error and whether its detail names `setting`.
fn refusal(setup: &Setup, others: &[Setup]) -> (&'static str, String) {
    let e = setup.validate(&registry(), others, 8).unwrap_err();
    (e.code(), e.detail().to_owned())
}

#[test]
fn identifiers_have_the_documented_form() {
    for ok in ["a", "i2c.byte", "clocked_bits", "x9", &"a".repeat(48)] {
        assert!(is_identifier(ok), "{ok}");
    }
    for bad in ["", "A", "a b", "a-b", "é", "a/b", &"a".repeat(49)] {
        assert!(!is_identifier(bad), "{bad:?}");
    }
}

#[test]
fn a_valid_descriptor_is_accepted_and_found() {
    let registry = registry();
    assert_eq!(registry.list().len(), 3);
    assert_eq!(registry.get("test.low").unwrap().id, "test.low");
    assert!(registry.get("test.none").is_none());
    assert_eq!(registry.list()[0].id, "test.low", "registration order");
}

#[test]
fn an_invalid_descriptor_is_refused_and_leaves_the_registry_unchanged() {
    let mut registry = registry();
    let bad_id = Descriptor {
        id: "Bad Id",
        ..LOW
    };
    // Descriptors are static: leak the variants the test builds.
    let refuse = |registry: &mut Registry, d: Descriptor| {
        let d: &'static Descriptor = Box::leak(Box::new(d));
        let e = registry.register(d).unwrap_err();
        assert_eq!(e.code(), error::FAILED);
    };
    refuse(&mut registry, bad_id);
    refuse(
        &mut registry,
        Descriptor {
            id: "test.v0",
            version: 0,
            ..LOW
        },
    );
    // A duplicate id.
    refuse(&mut registry, LOW);
    // Duplicate roles.
    let dup_roles: &'static [Signal] = Box::leak(Box::new([
        signal("a", true, false),
        signal("a", false, false),
    ]));
    refuse(
        &mut registry,
        Descriptor {
            id: "test.dup1",
            signals: dup_roles,
            ..LOW
        },
    );
    // Duplicate options.
    let dup_opts: &'static [OptionSpec] = Box::leak(Box::new([OPTIONS[1], OPTIONS[1]]));
    refuse(
        &mut registry,
        Descriptor {
            id: "test.dup2",
            options: dup_opts,
            ..LOW
        },
    );
    // A default outside its range, a default that is not a choice, an empty choice list.
    for kind in [
        OptionKind::Integer {
            min: 1,
            max: 4,
            default: 5,
        },
        OptionKind::Integer {
            min: 4,
            max: 1,
            default: 2,
        },
        OptionKind::Choice {
            choices: &[("a", "k")],
            default: "b",
        },
        OptionKind::Choice {
            choices: &[],
            default: "a",
        },
        OptionKind::Choice {
            choices: &[("a", "k"), ("a", "k")],
            default: "a",
        },
    ] {
        let options: &'static [OptionSpec] = Box::leak(Box::new([OptionSpec {
            id: "o",
            label: "k",
            kind,
        }]));
        refuse(
            &mut registry,
            Descriptor {
                id: "test.range",
                options,
                ..LOW
            },
        );
    }
    // Too many signals or options.
    let many_signals: &'static [Signal] = Box::leak(
        (0..=MAX_SIGNALS)
            .map(|i| {
                let role: &'static str = Box::leak(format!("s{i}").into_boxed_str());
                signal(role, false, false)
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    refuse(
        &mut registry,
        Descriptor {
            id: "test.many1",
            signals: many_signals,
            ..LOW
        },
    );
    let many_options: &'static [OptionSpec] = Box::leak(
        (0..=MAX_OPTIONS)
            .map(|i| {
                let id: &'static str = Box::leak(format!("o{i}").into_boxed_str());
                OptionSpec {
                    id,
                    label: "k",
                    kind: OptionKind::Boolean { default: false },
                }
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    refuse(
        &mut registry,
        Descriptor {
            id: "test.many2",
            options: many_options,
            ..LOW
        },
    );
    // A decoder that reads items has no signals.
    refuse(
        &mut registry,
        Descriptor {
            id: "test.items",
            input: Input::Items("byte"),
            ..LOW
        },
    );
    assert_eq!(registry.list().len(), 3, "nothing was added");
}

#[test]
fn a_valid_setup_is_accepted_with_defaults_for_missing_options() {
    let registry = registry();
    let mut setup = low(1);
    assert_eq!(setup.validate(&registry, &[], 8).ok(), Some(()));
    assert_eq!(
        setup.option_value(&LOW, "bits"),
        Some(Value::Integer(8)),
        "a missing option takes its default"
    );
    assert_eq!(
        setup.option_value(&LOW, "order"),
        Some(Value::Choice("lsb".into()))
    );
    assert_eq!(
        setup.option_value(&LOW, "invert"),
        Some(Value::Boolean(false))
    );
    assert_eq!(setup.option_value(&LOW, "none"), None);
    setup.options.insert("bits".into(), Value::Integer(16));
    assert_eq!(setup.option_value(&LOW, "bits"), Some(Value::Integer(16)));
    assert_eq!(setup.validate(&registry, &[], 8).ok(), Some(()));
}

#[test]
fn an_unknown_decoder_is_refused_and_named() {
    let (code, detail) = refusal(&Setup::new(1, "test.nothing"), &[]);
    assert_eq!(code, error::INVALID_SETUP);
    assert!(detail.contains("decoder"), "{detail}");
}

#[test]
fn channels_must_exist_be_assigned_and_not_shared() {
    // A channel the capture does not have.
    let mut setup = low(1);
    setup
        .channels
        .insert("data".into(), ChannelRef::Physical(8));
    let (code, detail) = refusal(&setup, &[]);
    assert_eq!(
        (code, detail.contains("channels.data")),
        (error::INVALID_SETUP, true)
    );
    // A required role without a channel.
    let mut setup = low(1);
    setup.channels.remove("clock");
    let (code, detail) = refusal(&setup, &[]);
    assert_eq!(
        (code, detail.contains("channels.clock")),
        (error::INVALID_SETUP, true)
    );
    // A role the decoder does not have.
    let mut setup = low(1);
    setup
        .channels
        .insert("mystery".into(), ChannelRef::Physical(3));
    let (code, detail) = refusal(&setup, &[]);
    assert_eq!(
        (code, detail.contains("channels.mystery")),
        (error::INVALID_SETUP, true)
    );
    // Two roles on one channel where sharing is not allowed.
    let mut setup = low(1);
    setup
        .channels
        .insert("data".into(), ChannelRef::Physical(0));
    let (code, _) = refusal(&setup, &[]);
    assert_eq!(code, error::INVALID_SETUP);
    // An optional role may stay unassigned, and two roles that both allow sharing may share
    // (here only `enable` allows it, so sharing with `clock` is still refused).
    let mut setup = low(1);
    setup
        .channels
        .insert("enable".into(), ChannelRef::Physical(5));
    assert!(setup.validate(&registry(), &[], 8).is_ok());
    setup
        .channels
        .insert("enable".into(), ChannelRef::Physical(0));
    assert_eq!(refusal(&setup, &[]).0, error::INVALID_SETUP);
}

#[test]
fn options_must_be_of_their_type_and_inside_their_rules() {
    for (id, value) in [
        ("nothing", Value::Boolean(true)),
        ("bits", Value::Integer(0)),
        ("bits", Value::Integer(17)),
        ("bits", Value::Boolean(true)),
        ("order", Value::Choice("middle".into())),
        ("order", Value::Integer(1)),
        ("invert", Value::Integer(1)),
    ] {
        let mut setup = low(1);
        setup.options.insert(id.into(), value.clone());
        let (code, detail) = refusal(&setup, &[]);
        assert_eq!(code, error::INVALID_SETUP, "{id} {value:?}");
        assert!(detail.contains(&format!("options.{id}")), "{detail}");
    }
    // The ends of the range are inside it.
    for bits in [1, 16] {
        let mut setup = low(1);
        setup.options.insert("bits".into(), Value::Integer(bits));
        assert!(setup.validate(&registry(), &[], 8).is_ok(), "{bits}");
    }
}

#[test]
fn an_instance_name_is_limited_after_sanitizing() {
    let mut setup = low(1);
    setup.name = "n".repeat(64);
    assert!(setup.validate(&registry(), &[], 8).is_ok());
    setup.name = "n".repeat(65);
    let (code, detail) = refusal(&setup, &[]);
    assert_eq!(
        (code, detail.contains("name")),
        (error::INVALID_SETUP, true)
    );
    // Characters that sanitizing removes do not count.
    setup.name = format!("{}\u{200b}\u{202e}", "n".repeat(64));
    assert!(setup.validate(&registry(), &[], 8).is_ok());
}

#[test]
fn the_source_must_exist_and_match_the_input_kind() {
    let others = [low(1)];
    // A decoder that reads channels cannot read an instance.
    let mut setup = low(2);
    setup.source = Source::Instance(1);
    assert_eq!(refusal(&setup, &others).0, error::STACK_INCOMPATIBLE);
    // A decoder that reads items cannot read the capture.
    let setup = Setup::new(2, "test.middle");
    assert_eq!(refusal(&setup, &others).0, error::STACK_INCOMPATIBLE);
    // The source must exist.
    assert_eq!(
        refusal(&stacked(2, "test.middle", 9), &others).0,
        error::INVALID_SETUP
    );
    // The source must produce what the decoder reads: `low` produces bytes, `top` reads words.
    assert_eq!(
        refusal(&stacked(2, "test.top", 1), &others).0,
        error::STACK_INCOMPATIBLE
    );
    // A matching source is accepted.
    assert!(
        stacked(2, "test.middle", 1)
            .validate(&registry(), &others, 8)
            .is_ok()
    );
}

#[test]
fn a_stack_may_not_be_a_cycle() {
    let one = low(1);
    let two = stacked(2, "test.middle", 1);
    let three = stacked(3, "test.top", 2);
    assert!(
        three
            .validate(&registry(), &[one.clone(), two.clone()], 8)
            .is_ok()
    );
    // 2 reads 3 and 3 reads 2: a cycle (`top` produces bytes, which `middle` reads).
    let loop_back = stacked(2, "test.middle", 3);
    let (code, _) = refusal(&loop_back, &[one, two, three]);
    assert_eq!(code, error::STACK_CYCLE);
    // An instance cannot read itself.
    assert_eq!(
        refusal(&stacked(2, "test.middle", 2), &[]).0,
        error::STACK_CYCLE
    );
}

#[test]
fn a_chain_is_at_most_four_deep() {
    // 1 low, 2 middle, 3 top, 4 middle: four levels. `top` produces bytes as well as words.
    let mut chain = vec![
        low(1),
        stacked(2, "test.middle", 1),
        stacked(3, "test.top", 2),
    ];
    let four = stacked(4, "test.middle", 3);
    assert!(four.validate(&registry(), &chain, 8).is_ok(), "four levels");
    chain.push(four);
    let (code, _) = refusal(&stacked(5, "test.top", 4), &chain);
    assert_eq!(code, error::STACK_TOO_DEEP);
}

#[test]
fn moving_an_instance_above_a_long_chain_counts_the_instances_stacked_on_it() {
    // 1..4 as above, and a separate chain 5 low, 6 middle, 7 top (three levels).
    let others = vec![
        low(1),
        stacked(2, "test.middle", 1),
        stacked(3, "test.top", 2),
        stacked(4, "test.middle", 3),
        low(5),
        stacked(6, "test.middle", 5),
        stacked(7, "test.top", 6),
    ];
    // Moving 2 (with 3 and 4 stacked on it) onto 7 would make 5, 6, 7, 2, 3, 4: six levels.
    let moved = stacked(2, "test.middle", 7);
    assert_eq!(refusal(&moved, &others).0, error::STACK_TOO_DEEP);
    // Moving it onto 5 makes 5, 2, 3, 4: four levels, which is allowed.
    assert!(
        stacked(2, "test.middle", 5)
            .validate(&registry(), &others, 8)
            .is_ok()
    );
}

#[test]
fn the_instance_limit_is_enforced_and_replacing_an_instance_does_not_count_twice() {
    let others: Vec<Setup> = (1..=MAX_INSTANCES as u32).map(low).collect();
    assert_eq!(others.len(), 8);
    let (code, _) = refusal(&low(100), &others);
    assert_eq!(code, error::TOO_MANY_INSTANCES);
    // Changing the setup of an existing instance is not adding one.
    assert!(low(3).validate(&registry(), &others, 8).is_ok());
}

#[test]
fn the_rows_of_a_lane_are_one_to_three() {
    let mut registry = Registry::new();
    for (id, rows, ok) in [
        ("test.rows0", 0_u8, false),
        ("test.rows1", 1, true),
        ("test.rows2", 2, true),
        ("test.rows3", 3, true),
        ("test.rows4", 4, false),
    ] {
        let d: &'static Descriptor = Box::leak(Box::new(Descriptor {
            id,
            lane_rows: rows,
            ..LOW
        }));
        assert_eq!(registry.register(d).is_ok(), ok, "{rows} rows");
    }
}

/// A descriptor with the roles `a` (not required), `b` (not required) and `c` (required).
const fn group(needs_one_of: &'static [&'static str]) -> Descriptor {
    Descriptor {
        id: "test.group",
        version: 1,
        name: "decoder-test-name",
        description: "decoder-test-description",
        signals: &GROUP_SIGNALS,
        options: &[],
        input: Input::Signals,
        outputs: &[],
        generator: false,
        lane_rows: 3,
        needs_one_of,
        block_outline: la_decoders::descriptor::BlockOutline::Rectangle,
        buses: &[],
        virtual_channels: &[],
        presets: &[],
        preset_option: None,
        dynamic: None,
    }
}

static GROUP_SIGNALS: [Signal; 3] = [
    signal("a", false, false),
    signal("b", false, false),
    signal("c", true, false),
];

#[test]
fn needs_one_of_must_name_existing_optional_roles_once() {
    let ok = group(&["a", "b"]);
    assert!(ok.validate().is_ok());
    assert!(group(&[]).validate().is_ok());
    for bad in [&["nope"][..], &["c"], &["a", "a"]] {
        assert!(group(bad).validate().is_err(), "{bad:?}");
    }
}

#[test]
fn a_complete_setup_needs_one_of_the_roles_but_a_partial_one_does_not() {
    let descriptor: &'static Descriptor = Box::leak(Box::new(group(&["a", "b"])));
    let mut registry = Registry::new();
    registry.register(descriptor).unwrap();
    let mut setup = Setup::new(1, "test.group");
    setup.channels.insert("c".into(), ChannelRef::Physical(2));
    let error = setup.validate(&registry, &[], 8).unwrap_err();
    assert_eq!(error.code(), error::INVALID_SETUP);
    assert!(error.detail().contains("channels.a"), "{}", error.detail());
    assert!(setup.validate_partial(&registry, &[], 8).is_ok());
    for role in ["a", "b"] {
        let mut one = setup.clone();
        one.channels.insert(role.into(), ChannelRef::Physical(0));
        assert!(one.validate(&registry, &[], 8).is_ok(), "{role}");
    }
    let mut both = setup.clone();
    both.channels.insert("a".into(), ChannelRef::Physical(0));
    both.channels.insert("b".into(), ChannelRef::Physical(1));
    assert!(both.validate(&registry, &[], 8).is_ok());
}

// ---------------------------------------------------------------------------------------------
// Several item inputs (decoder API 1.4).
// ---------------------------------------------------------------------------------------------

const fn role(role: &'static str) -> InputRole {
    InputRole { role, label: "k" }
}

static TX_RX: [InputRole; 2] = [role("tx"), role("rx")];
static TX_ONLY: [InputRole; 1] = [role("tx")];
static UPPER_TX: [InputRole; 1] = [role("TX")];
static FIVE: [InputRole; 5] = [role("a"), role("b"), role("c"), role("d"), role("e")];
static TX_TWICE: [InputRole; 2] = [role("tx"), role("tx")];

#[test]
fn a_decoder_with_item_roles_validates_and_malformed_roles_are_refused() {
    let base = Descriptor {
        id: "test.roles",
        input: Input::ItemRoles {
            kind: "byte",
            roles: &TX_RX,
        },
        signals: &[],
        needs_one_of: &[],
        ..LOW
    };
    assert_eq!(base.validate(), Ok(()));
    assert!(base.has_input_role("tx") && !base.has_input_role("x"));
    for input in [
        Input::ItemRoles {
            kind: "Bad Kind",
            roles: &TX_ONLY,
        },
        Input::ItemRoles {
            kind: "byte",
            roles: &[],
        },
        Input::ItemRoles {
            kind: "byte",
            roles: &FIVE,
        },
        Input::ItemRoles {
            kind: "byte",
            roles: &TX_TWICE,
        },
        Input::ItemRoles {
            kind: "byte",
            roles: &UPPER_TX,
        },
    ] {
        let d = Descriptor { input, ..base };
        assert!(d.validate().is_err(), "{input:?}");
    }
    // Signals and item roles do not go together.
    let with_signals = Descriptor {
        signals: LOW.signals,
        needs_one_of: &[],
        ..base
    };
    assert!(with_signals.validate().is_err());
}

// ---- decoder API 2.0: virtual channels and buses (specs/027-virtual-channels, T011) ----

const fn vc(name: &'static str) -> VirtualChannel {
    VirtualChannel { name }
}

const fn bus(prefix: &'static str, min: u8, max: u8) -> Bus {
    Bus {
        prefix,
        label: "decoder-test-signal",
        min,
        max,
        names: &[],
    }
}

static PINS: [VirtualChannel; 8] = [
    vc("P0"),
    vc("P1"),
    vc("P2"),
    vc("P3"),
    vc("P4"),
    vc("P5"),
    vc("P6"),
    vc("P7"),
];
static THIRTY_THREE: [VirtualChannel; 33] = {
    const NAMES: [&str; 33] = [
        "Q0", "Q1", "Q2", "Q3", "Q4", "Q5", "Q6", "Q7", "Q8", "Q9", "Q10", "Q11", "Q12", "Q13",
        "Q14", "Q15", "Q16", "Q17", "Q18", "Q19", "Q20", "Q21", "Q22", "Q23", "Q24", "Q25", "Q26",
        "Q27", "Q28", "Q29", "Q30", "Q31", "Q32",
    ];
    let mut out = [vc("Q0"); 33];
    let mut i = 0;
    while i < 33 {
        out[i] = vc(NAMES[i]);
        i += 1;
    }
    out
};
static D_BUS: [Bus; 1] = [bus("d", 1, 8)];
static TWO_BUSES: [Bus; 2] = [bus("d", 0, 32), bus("a", 0, 32)];

#[test]
fn virtual_channels_are_validated() {
    let ok = Descriptor {
        virtual_channels: &PINS,
        presets: &[],
        preset_option: None,
        dynamic: None,
        ..LOW
    };
    assert_eq!(ok.validate(), Ok(()));
    static BAD: [&[VirtualChannel]; 5] = [
        &[VirtualChannel { name: "" }],
        &[VirtualChannel { name: "0P" }],
        &[VirtualChannel { name: "P.0" }],
        &[VirtualChannel {
            name: "ABCDEFGHIJKLMNOPQ",
        }],
        &[vc("P0"), vc("P0")],
    ];
    for channels in BAD {
        let d = Descriptor {
            virtual_channels: channels,
            presets: &[],
            preset_option: None,
            dynamic: None,
            ..LOW
        };
        assert!(d.validate().is_err(), "{channels:?}");
    }
    let too_many = Descriptor {
        virtual_channels: &THIRTY_THREE,
        presets: &[],
        preset_option: None,
        dynamic: None,
        ..LOW
    };
    assert!(too_many.validate().is_err());
    // A decoder that reads items may publish channels (the PCF8574 does).
    let reader = Descriptor {
        input: Input::Items("byte"),
        signals: &[],
        needs_one_of: &[],
        virtual_channels: &PINS,
        presets: &[],
        preset_option: None,
        dynamic: None,
        ..LOW
    };
    assert_eq!(reader.validate(), Ok(()));
    assert_eq!(reader.virtual_channel("P3"), Some(3));
    assert_eq!(reader.virtual_channel("P8"), None);
}

#[test]
fn buses_are_validated() {
    let ok = Descriptor {
        buses: &D_BUS,
        ..LOW
    };
    assert_eq!(ok.validate(), Ok(()));
    assert_eq!(
        ok.bus_line("d0").map(|(b, n)| (b.prefix, n)),
        Some(("d", 0))
    );
    assert_eq!(
        ok.bus_line("d7").map(|(b, n)| (b.prefix, n)),
        Some(("d", 7))
    );
    assert!(ok.bus_line("d8").is_none(), "beyond max");
    assert!(ok.bus_line("d01").is_none(), "a leading zero");
    assert!(ok.bus_line("d").is_none());
    assert!(ok.bus_line("clock").is_none());
    assert!(ok.reads_role("d3") && ok.reads_role("clock") && !ok.reads_role("x"));
    assert_eq!(
        Descriptor {
            buses: &TWO_BUSES,
            ..LOW
        }
        .validate(),
        Ok(())
    );
    static BAD: [&[Bus]; 7] = [
        &[bus("", 0, 8)],
        &[bus("D", 0, 8)],
        &[bus("d1", 0, 8)],
        &[bus("abcdefghi", 0, 8)],
        &[bus("d", 0, 0)],
        &[bus("d", 0, 33)],
        &[bus("d", 9, 8)],
    ];
    for buses in BAD {
        let d = Descriptor { buses, ..LOW };
        assert!(d.validate().is_err(), "{buses:?}");
    }
    static REPEATED: [Bus; 2] = [bus("d", 0, 8), bus("d", 0, 4)];
    assert!(
        Descriptor {
            buses: &REPEATED,
            ..LOW
        }
        .validate()
        .is_err()
    );
    // A signal role that reads like a line of a bus.
    static CLASH: [Signal; 1] = [signal("d3", false, false)];
    assert!(
        Descriptor {
            signals: &CLASH,
            needs_one_of: &[],
            buses: &D_BUS,
            ..LOW
        }
        .validate()
        .is_err()
    );
    // A decoder that reads items declares no buses.
    assert!(
        Descriptor {
            input: Input::Items("byte"),
            signals: &[],
            needs_one_of: &[],
            buses: &D_BUS,
            ..LOW
        }
        .validate()
        .is_err()
    );
}

#[test]
fn at_most_96_channels_are_read() {
    static THREE: [Bus; 3] = [bus("d", 0, 32), bus("a", 0, 32), bus("c", 0, 32)];
    // LOW has 3 signals: 3 + 96 > 96.
    assert!(
        Descriptor {
            buses: &THREE,
            ..LOW
        }
        .validate()
        .is_err()
    );
    static FITS: [Bus; 3] = [bus("d", 0, 32), bus("a", 0, 32), bus("c", 0, 29)];
    assert_eq!(
        Descriptor {
            buses: &FITS,
            ..LOW
        }
        .validate(),
        Ok(())
    );
}

#[test]
fn the_decoder_api_is_version_2_2() {
    assert_eq!(la_decoders::DECODER_API_VERSION, "2.2");
}

/// Options for the preset tests: a preset option and a level, both choices.
static PRESET_OPTIONS: [OptionSpec; 3] = [
    OptionSpec {
        id: "preset",
        label: "decoder-test-option",
        kind: OptionKind::Choice {
            choices: &[
                ("none", "decoder-test-choice"),
                ("fast", "decoder-test-choice"),
            ],
            default: "none",
        },
    },
    OptionSpec {
        id: "clock_level",
        label: "decoder-test-option",
        kind: OptionKind::Choice {
            choices: &[
                ("low", "decoder-test-choice"),
                ("high", "decoder-test-choice"),
            ],
            default: "high",
        },
    },
    OptionSpec {
        id: "bits",
        label: "decoder-test-option",
        kind: OptionKind::Integer {
            min: 1,
            max: 16,
            default: 8,
        },
    },
];

const fn preset(
    options: &'static [(&'static str, &'static str)],
    names: &'static [(&'static str, &'static [&'static str])],
) -> Preset {
    Preset {
        id: "fast",
        label: "decoder-test-choice",
        options,
        names,
    }
}

static FAST: [Preset; 1] = [preset(
    &[("clock_level", "low")],
    &[("clock", &["SCK"]), ("d", &["DB"])],
)];

const fn with_presets(
    presets: &'static [Preset],
    preset_option: Option<&'static str>,
) -> Descriptor {
    Descriptor {
        options: &PRESET_OPTIONS,
        buses: &D_BUS,
        presets,
        preset_option,
        ..LOW
    }
}

#[test]
fn names_and_presets_are_validated() {
    static NAMED: [Signal; 3] = [
        Signal {
            names: &["CLK", "SCK"],
            ..signal("clock", true, false)
        },
        signal("data", true, false),
        signal("enable", false, true),
    ];
    let ok = Descriptor {
        signals: &NAMED,
        ..with_presets(&FAST, Some("preset"))
    };
    assert_eq!(ok.validate(), Ok(()));

    // Malformed or repeated names of a role.
    for names in [
        &["clk"][..],
        &[""],
        &["ABCDEFGHI"],
        &["R/W"],
        &["CLK", "CLK"],
    ] {
        let signals: &'static [Signal] = Box::leak(Box::new([
            Signal {
                names,
                ..signal("clock", true, false)
            },
            signal("data", true, false),
        ]));
        let d = Descriptor {
            signals,
            needs_one_of: &[],
            ..LOW
        };
        assert!(d.validate().is_err(), "{names:?}");
    }

    let bad: [Descriptor; 9] = [
        // Presets with no preset option, and a preset option with no presets.
        with_presets(&FAST, None),
        with_presets(&[], Some("preset")),
        // The preset option is not a choice, or not there.
        with_presets(&FAST, Some("bits")),
        with_presets(&FAST, Some("missing")),
        // A preset sets an unknown option, a value that is not a choice, or the preset option itself.
        with_presets(
            Box::leak(Box::new([preset(&[("speed", "low")], &[])])),
            Some("preset"),
        ),
        with_presets(
            Box::leak(Box::new([preset(&[("clock_level", "medium")], &[])])),
            Some("preset"),
        ),
        with_presets(
            Box::leak(Box::new([preset(&[("preset", "fast")], &[])])),
            Some("preset"),
        ),
        // A preset names an unknown role, or gives a malformed name.
        with_presets(
            Box::leak(Box::new([preset(&[], &[("strobe", &["STB"])])])),
            Some("preset"),
        ),
        with_presets(
            Box::leak(Box::new([preset(&[], &[("clock", &["sck"])])])),
            Some("preset"),
        ),
    ];
    for d in bad {
        assert!(d.validate().is_err(), "{:?}", d.presets);
    }
    // The preset ids must be the choices of the preset option, besides `none`.
    static OTHER: [Preset; 1] = [Preset {
        id: "slow",
        ..preset(&[], &[])
    }];
    assert!(with_presets(&OTHER, Some("preset")).validate().is_err());
}

#[test]
fn every_built_in_decoder_and_fixture_follows_the_rules_of_2_2() {
    for descriptor in Registry::builtin().list() {
        assert_eq!(descriptor.validate(), Ok(()), "{}", descriptor.id);
    }
    for (descriptor, _) in la_decoders::testing::fixtures() {
        assert_eq!(descriptor.validate(), Ok(()), "{}", descriptor.id);
    }
}

// Decoder API 2.2 (`specs/030-logic-expressions/data-model.md`): text options, channels decided by the
// setup, text checks and free inputs.

fn no_issues(_: &Setup, _: &str, _: &str, _: la_decoders::descriptor::TextCheck) -> Vec<TextIssue> {
    Vec::new()
}

fn two_channels(_: &Setup) -> Vec<String> {
    vec!["X".to_owned(), "Y".to_owned()]
}

fn any_name(name: &str) -> bool {
    !name.is_empty()
}

fn text_option(max_bytes: u32) -> &'static [OptionSpec] {
    Box::leak(Box::new([OptionSpec {
        id: "formulas",
        label: "decoder-test-option",
        kind: OptionKind::Text {
            max_bytes,
            multiline: true,
        },
    }]))
}

fn dynamic(
    check_text: Option<CheckText>,
    channels_of: Option<fn(&Setup) -> Vec<String>>,
    free_inputs: Option<FreeInputs>,
) -> Option<&'static Dynamic> {
    Some(Box::leak(Box::new(Dynamic {
        check_text,
        channels_of,
        free_inputs,
        inputs_of: None,
        rename_input: None,
    })))
}

/// A decoder of 2.2: one text option, channels from the setup, free inputs.
fn free() -> Descriptor {
    Descriptor {
        id: "test.free",
        signals: &[],
        options: text_option(16_000),
        dynamic: dynamic(
            Some(no_issues),
            Some(two_channels),
            Some(FreeInputs {
                max_lines: 96,
                accepts: any_name,
            }),
        ),
        ..LOW
    }
}

#[test]
fn a_decoder_with_a_text_option_free_inputs_and_channels_from_its_setup_is_valid() {
    assert_eq!(free().validate(), Ok(()));
    let setup = Setup::new(1, "test.free");
    assert_eq!(
        free().published(&setup),
        vec!["X".to_owned(), "Y".to_owned()]
    );
    // Without `channels_of`, the published channels are those of the descriptor.
    static NAMED: [VirtualChannel; 1] = [VirtualChannel { name: "P0" }];
    let declared = Descriptor {
        virtual_channels: &NAMED,
        ..LOW
    };
    assert_eq!(declared.published(&setup), vec!["P0".to_owned()]);
}

#[test]
fn the_rules_of_2_2_refuse_what_breaks_them() {
    static NAMED: [VirtualChannel; 1] = [VirtualChannel { name: "P0" }];
    let bad = [
        // Channels from the setup and declared channels together.
        Descriptor {
            virtual_channels: &NAMED,
            ..free()
        },
        // Free inputs with signals, or with buses.
        Descriptor {
            signals: &SIGNALS,
            ..free()
        },
        Descriptor {
            buses: Box::leak(Box::new([Bus {
                prefix: "d",
                label: "decoder-test-bus",
                min: 0,
                max: 8,
                names: &[],
            }])),
            ..free()
        },
        // More free lines than a decoder may read.
        Descriptor {
            dynamic: dynamic(
                None,
                None,
                Some(FreeInputs {
                    max_lines: 97,
                    accepts: any_name,
                }),
            ),
            signals: &[],
            ..LOW
        },
        // A text option of no bytes, or of more than the limit.
        Descriptor {
            options: text_option(0),
            ..free()
        },
        Descriptor {
            options: text_option(65_537),
            ..free()
        },
    ];
    for d in bad {
        assert!(d.validate().is_err(), "{:?}", d.options);
    }
}
