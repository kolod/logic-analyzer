//! Roles filled by the names of channels (`specs/029-parallel-bus-decoder/research.md` R4, T008): the
//! normalising of a name, the matching of single roles and of buses, presets, and the names the host gathers.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::collections::BTreeMap;

use common::{TempDir, finished_shell};
use la_decoders::ChannelRef;
use la_decoders::descriptor::{
    BlockOutline, Bus, Descriptor, Input, OptionKind, OptionSpec, Preset, Signal,
};
use la_decoders::setup::{Setup, Source};
use la_decoders::testing;
use la_host::presentation::LaneEdit;
use la_host::recognise::{Candidate, Fill, NamedBus, Names, fill_by_names, normalise};
use la_host::{Command, Outcome, Shell};

const LEVEL: OptionKind = OptionKind::Choice {
    choices: &[("high", "x"), ("low", "y")],
    default: "high",
};

const fn signal(role: &'static str, names: &'static [&'static str]) -> Signal {
    Signal {
        role,
        label: "x",
        required: false,
        may_share: false,
        names,
    }
}

static SIGNALS: [Signal; 4] = [
    signal("rd", &["RD", "OE"]),
    signal("e", &["E", "EN"]),
    signal("rs", &["RS"]),
    signal("rw", &["RW"]),
];

static BUSES: [Bus; 2] = [
    Bus {
        prefix: "d",
        label: "x",
        min: 1,
        max: 8,
        names: &["D", "DB"],
    },
    Bus {
        prefix: "a",
        label: "x",
        min: 0,
        max: 16,
        names: &["A"],
    },
];

static OPTIONS: [OptionSpec; 2] = [
    OptionSpec {
        id: "rd_level",
        label: "x",
        kind: LEVEL,
    },
    OptionSpec {
        id: "preset",
        label: "x",
        kind: OptionKind::Choice {
            choices: &[("none", "x"), ("backpack", "x")],
            default: "none",
        },
    },
];

static BACKPACK: Preset = Preset {
    id: "backpack",
    label: "x",
    options: &[],
    names: &[
        ("rs", &["P0"]),
        ("rw", &["P1"]),
        ("e", &["P2"]),
        ("d", &["P4"]),
    ],
};

static DESCRIPTOR: Descriptor = Descriptor {
    id: "test.names",
    version: 1,
    name: "x",
    description: "x",
    signals: &SIGNALS,
    options: &OPTIONS,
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

fn physical(names: &[&str]) -> Names {
    Names {
        channels: (0_u8..)
            .zip(names)
            .map(|(i, name)| Candidate {
                channel: ChannelRef::Physical(i),
                name: (*name).to_owned(),
            })
            .collect(),
        buses: Vec::new(),
    }
}

fn setup() -> Setup {
    Setup::new(1, DESCRIPTOR.id)
}

fn fill(names: &Names) -> Fill {
    fill_by_names(&setup(), &DESCRIPTOR, names, None)
}

fn p(i: u8) -> ChannelRef {
    ChannelRef::Physical(i)
}

fn roles(fill: &Fill) -> BTreeMap<&str, ChannelRef> {
    fill.channels
        .iter()
        .map(|(r, c)| (r.as_str(), *c))
        .collect()
}

#[test]
fn a_name_loses_its_active_low_mark_and_its_case() {
    for name in ["/RD", "nRD", "~RD", "RD#", "RD_n", "RD_N", "RD'", "#RD"] {
        assert_eq!(normalise(name), ("RD".to_owned(), true), "{name}");
    }
    assert_eq!(normalise("nWR"), ("WR".to_owned(), true));
    assert_eq!(normalise("~CS"), ("CS".to_owned(), true));
    assert_eq!(normalise("CS#"), ("CS".to_owned(), true));
    assert_eq!(normalise("WE_n"), ("WE".to_owned(), true));
    assert_eq!(normalise("OE'"), ("OE".to_owned(), true));
    assert_eq!(normalise("R/W"), ("RW".to_owned(), false));
    assert_eq!(normalise("IO/M"), ("IOM".to_owned(), false));
    assert_eq!(normalise("rd"), ("RD".to_owned(), false));
    assert_eq!(normalise("nibble"), ("NIBBLE".to_owned(), false));
    assert_eq!(normalise("EN"), ("EN".to_owned(), false));
    assert_eq!(normalise("n"), ("N".to_owned(), false));
}

#[test]
fn a_single_role_takes_the_one_channel_with_its_name() {
    let found = fill(&physical(&["E", "rs", "R/W", "x"]));
    assert_eq!(
        roles(&found),
        BTreeMap::from([("e", p(0)), ("rs", p(1)), ("rw", p(2))])
    );
    assert!(found.options.is_empty());
}

#[test]
fn two_channels_with_names_of_a_role_leave_it_empty() {
    let found = fill(&physical(&["RD", "OE", "E"]));
    assert_eq!(roles(&found), BTreeMap::from([("e", p(2))]));
    let found = fill(&physical(&["E", "en"]));
    assert!(found.channels.is_empty());
}

#[test]
fn a_channel_used_by_another_role_is_no_candidate() {
    let mut setup = setup();
    setup.channels.insert("rd".into(), p(0));
    let found = fill_by_names(&setup, &DESCRIPTOR, &physical(&["E", "RS"]), None);
    // Channel 0 is RD's, so E is not found; and RD, assigned, is not filled again.
    assert_eq!(roles(&found), BTreeMap::from([("rs", p(1))]));
    // A role already assigned keeps its channel.
    setup
        .channels
        .insert("rs".into(), ChannelRef::Constant(true));
    let found = fill_by_names(&setup, &DESCRIPTOR, &physical(&["x", "RS"]), None);
    assert!(found.channels.is_empty());
}

#[test]
fn an_active_low_name_sets_the_level_option_when_it_exists() {
    let found = fill(&physical(&["/RD", "nRS"]));
    assert_eq!(roles(&found), BTreeMap::from([("rd", p(0)), ("rs", p(1))]));
    // `rs_level` does not exist: only `rd_level` is set.
    assert_eq!(
        found.options,
        BTreeMap::from([("rd_level".to_owned(), "low".to_owned())])
    );
}

#[test]
fn a_bus_takes_the_run_of_its_names_lowest_first() {
    let names = physical(&["D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "E"]);
    let found = fill(&names);
    for line in 0..8 {
        assert_eq!(found.channels[&format!("d{line}")], p(line));
    }
    assert_eq!(found.channels["e"], p(8));
    // D4 to D7 fill d0 to d3, whatever the order of the channels.
    let found = fill(&physical(&["D7", "D5", "D4", "D6"]));
    assert_eq!(
        roles(&found),
        BTreeMap::from([("d0", p(2)), ("d1", p(1)), ("d2", p(3)), ("d3", p(0))])
    );
    // Case is ignored, and a single line is a bus of one.
    let found = fill(&physical(&["db0", "A3"]));
    assert_eq!(roles(&found), BTreeMap::from([("d0", p(0)), ("a0", p(1))]));
}

#[test]
fn two_runs_or_a_number_twice_leave_a_bus_empty() {
    // A gap makes two runs.
    assert!(
        fill(&physical(&["D0", "D1", "D3", "D4"]))
            .channels
            .is_empty()
    );
    // Two names of the bus.
    assert!(
        fill(&physical(&["D0", "D1", "DB0", "DB1"]))
            .channels
            .is_empty()
    );
    // The same number twice.
    assert!(fill(&physical(&["D0", "D1", "d1"])).channels.is_empty());
    // More lines than the bus has.
    let nine: Vec<String> = (0..9).map(|n| format!("D{n}")).collect();
    let nine: Vec<&str> = nine.iter().map(String::as_str).collect();
    assert!(fill(&physical(&nine)).channels.is_empty());
}

#[test]
fn a_bus_of_the_capture_with_a_name_of_the_bus_gives_its_lines() {
    let mut names = physical(&["x0", "x1", "x2", "y"]);
    names.buses.push(NamedBus {
        name: "D".into(),
        lines: vec![p(2), p(0), p(1)],
    });
    assert_eq!(
        roles(&fill(&names)),
        BTreeMap::from([("d0", p(2)), ("d1", p(0)), ("d2", p(1))])
    );
    // Its lines named D0 .. D2 too: still one run.
    let mut names = physical(&["D0", "D1", "D2"]);
    names.buses.push(NamedBus {
        name: "D".into(),
        lines: vec![p(0), p(1), p(2)],
    });
    assert_eq!(fill(&names).channels.len(), 3);
    // A bus named D and another run named DB: two, so none.
    let mut names = physical(&["x0", "x1", "DB0", "DB1"]);
    names.buses.push(NamedBus {
        name: "D".into(),
        lines: vec![p(0), p(1)],
    });
    assert!(fill(&names).channels.is_empty());
}

#[test]
fn a_preset_looks_for_its_names_first_and_a_number_starts_a_run() {
    let pins: Vec<String> = (0..8).map(|n| format!("P{n}")).collect();
    let pins: Vec<&str> = pins.iter().map(String::as_str).collect();
    let names = physical(&pins);
    let found = fill_by_names(&setup(), &DESCRIPTOR, &names, Some(&BACKPACK));
    assert_eq!(
        roles(&found),
        BTreeMap::from([
            ("rs", p(0)),
            ("rw", p(1)),
            ("e", p(2)),
            ("d0", p(4)),
            ("d1", p(5)),
            ("d2", p(6)),
            ("d3", p(7)),
        ])
    );
    // Without the preset, P0 .. P7 mean nothing.
    assert!(fill(&names).channels.is_empty());
    // Two instances that publish P0: the roles of the preset stay empty, and the role's own names are not
    // looked for either.
    let mut twice = physical(&["P0", "P0", "RS"]);
    twice.channels[1].channel = p(9);
    let found = fill_by_names(&setup(), &DESCRIPTOR, &twice, Some(&BACKPACK));
    assert!(!found.channels.contains_key("rs"));
    // A role the preset finds nothing for falls back to its own names.
    let found = fill_by_names(&setup(), &DESCRIPTOR, &physical(&["RS"]), Some(&BACKPACK));
    assert_eq!(roles(&found), BTreeMap::from([("rs", p(0))]));
}

// ---- the names the host gathers -----------------------------------------------------------

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

fn add(shell: &mut Shell, decoder: &str) -> u32 {
    done(
        shell,
        Command::AddDecoder {
            decoder: decoder.into(),
        },
    );
    shell.state().decoders.instances.last().unwrap().id
}

#[test]
fn the_host_offers_channel_names_virtual_pins_and_renamed_lanes() {
    let dir = TempDir::new("recognise-names");
    let mut shell = finished_shell(&dir, 0b1111, 10_000, 3);
    for (descriptor, create) in testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 1,
            name: "nWR".into(),
        },
    );
    let i2c = add(&mut shell, "i2c");
    let expander = add(&mut shell, "pcf8574");
    done(
        &mut shell,
        Command::StackDecoder {
            id: expander,
            source: Source::Instance(i2c),
        },
    );
    let spi = add(&mut shell, "spi");
    let p3 = ChannelRef::Virtual {
        instance: expander,
        channel: 3,
    };
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: expander,
            channel: 3,
            shown: true,
        },
    );
    done(
        &mut shell,
        Command::EditVirtualLane {
            channel: p3,
            edit: LaneEdit::Rename("EN".into()),
        },
    );
    let names = shell.names_for(spi);
    let name_of = |channel: ChannelRef| {
        names
            .channels
            .iter()
            .find(|c| c.channel == channel)
            .map(|c| c.name.clone())
    };
    assert_eq!(name_of(p(1)).as_deref(), Some("nWR"));
    assert!(name_of(p(0)).is_some());
    assert_eq!(name_of(p(4)), None, "channel 4 is not recorded");
    assert_eq!(
        name_of(ChannelRef::Virtual {
            instance: expander,
            channel: 4
        })
        .as_deref(),
        Some("P4")
    );
    assert_eq!(name_of(p3).as_deref(), Some("EN"));
    assert!(
        names
            .channels
            .iter()
            .all(|c| !matches!(c.channel, ChannelRef::Constant(_)))
    );
    // The expander reads nothing of SPI, but I2C's names do not include the expander's pins that read from it.
    let below = shell.names_for(i2c);
    assert!(below.channels.iter().all(
        |c| !matches!(c.channel, ChannelRef::Virtual { instance, .. } if instance == expander)
    ));
    assert_eq!(shell.names_for(999), Names::default());
}
