//! Presets applied to a setup, and the roles filled by them kept apart from those assigned by hand
//! (`specs/029-parallel-bus-decoder`, T014 and later parts).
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
use la_decoders::model::Text;
use la_decoders::setup::Value;
use la_host::decoders::{annotation_text, annotation_text_fallbacks};
use la_host::{Command, Outcome, Shell};

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

/// A finished capture of channels 0 to 10 named `D0` .. `D7`, `E`, `RS`, `RW`.
fn display_capture(dir: &TempDir) -> Shell {
    let mut shell = finished_shell(dir, 0x7FF, 10_000, 3);
    let names = [
        "D0", "D1", "D2", "D3", "D4", "D5", "D6", "D7", "E", "RS", "RW",
    ];
    for (channel, name) in (0_u8..).zip(names) {
        done(
            &mut shell,
            Command::RenameChannel {
                channel,
                name: name.into(),
            },
        );
    }
    shell
}

fn add_parallel(shell: &mut Shell) -> u32 {
    done(
        shell,
        Command::AddDecoder {
            decoder: "parallel".into(),
        },
    );
    shell.state().decoders.instances.last().unwrap().id
}

fn setup_of(shell: &Shell, id: u32) -> la_decoders::setup::Setup {
    shell.state().decoders.instance(id).unwrap().setup.clone()
}

fn p(i: u8) -> ChannelRef {
    ChannelRef::Physical(i)
}

#[test]
fn adding_parallel_fills_every_role_named_and_marks_it() {
    let dir = TempDir::new("presets-display");
    let mut shell = display_capture(&dir);
    let id = add_parallel(&mut shell);
    let setup = setup_of(&shell, id);
    let mut expected: BTreeMap<String, ChannelRef> =
        (0..8).map(|line| (format!("d{line}"), p(line))).collect();
    expected.insert("e".into(), p(8));
    expected.insert("rs".into(), p(9));
    expected.insert("rw".into(), p(10));
    assert_eq!(setup.channels, expected);
    let filled: Vec<&String> = setup.filled_roles().collect();
    assert_eq!(filled.len(), 11);
    assert!(setup.is_filled("d0") && setup.is_filled("e") && setup.is_filled("rw"));
    // No name with an active-low mark: no level option set.
    assert!(setup.options.is_empty());
    // The pickers mark the channel of a filled role, and only that one.
    let choices = shell.channel_choices(id, "e");
    let marked: Vec<Option<ChannelRef>> = choices
        .iter()
        .filter(|c| c.recognised)
        .map(|c| c.channel)
        .collect();
    assert_eq!(marked, vec![Some(p(8))]);
    assert!(
        shell
            .channel_choices(id, "rd")
            .iter()
            .all(|c| !c.recognised)
    );
}

#[test]
fn an_active_low_name_sets_the_level_of_its_role() {
    let dir = TempDir::new("presets-active-low");
    let mut shell = finished_shell(&dir, 0b111, 10_000, 3);
    for (channel, name) in [(0, "D0"), (1, "/RD"), (2, "nWR")] {
        done(
            &mut shell,
            Command::RenameChannel {
                channel,
                name: name.into(),
            },
        );
    }
    let id = add_parallel(&mut shell);
    let setup = setup_of(&shell, id);
    assert_eq!(setup.channels.get("rd"), Some(&p(1)));
    assert_eq!(setup.channels.get("wr"), Some(&p(2)));
    assert_eq!(
        setup.options.get("rd_level"),
        Some(&Value::Choice("low".into()))
    );
    assert_eq!(
        setup.options.get("wr_level"),
        Some(&Value::Choice("low".into()))
    );
}

#[test]
fn choosing_the_preset_hd44780_sets_its_options() {
    let dir = TempDir::new("presets-hd44780");
    let mut shell = display_capture(&dir);
    let id = add_parallel(&mut shell);
    done(
        &mut shell,
        Command::SetDecoderOption {
            id,
            option: "preset".into(),
            value: Value::Choice("hd44780".into()),
        },
    );
    let setup = setup_of(&shell, id);
    for (option, value) in [
        ("preset", "hd44780"),
        ("e_level", "high"),
        ("e_edge", "end"),
        ("rw_read", "high"),
    ] {
        assert_eq!(
            setup.options.get(option),
            Some(&Value::Choice(value.into())),
            "{option}"
        );
    }
    // The roles are filled again, the same.
    assert_eq!(setup.channels.len(), 11);
    assert_eq!(setup.filled_roles().count(), 11);
    // Another option is set as it always was.
    done(
        &mut shell,
        Command::SetDecoderOption {
            id,
            option: "e_edge".into(),
            value: Value::Choice("start".into()),
        },
    );
    let setup = setup_of(&shell, id);
    assert_eq!(
        setup.options.get("preset"),
        Some(&Value::Choice("hd44780".into()))
    );
    assert_eq!(
        setup.options.get("e_edge"),
        Some(&Value::Choice("start".into()))
    );
}

#[test]
fn the_text_of_a_cycle_has_four_forms_from_long_to_short() {
    let localizer = la_i18n::Localizer::new(la_i18n::Language::En);
    let plain = |text: String| text.replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "");
    let text = Text::Message {
        key: "ann-parallel-write-max",
        args: vec![
            "0x1234 0x5A RS=1".to_owned(),
            "0x1234 0x5A".to_owned(),
            "0x5A".to_owned(),
        ],
    };
    assert_eq!(
        plain(annotation_text(&localizer, &text)),
        "W 0x1234 0x5A RS=1"
    );
    let shorter: Vec<String> = annotation_text_fallbacks(&localizer, &text)
        .into_iter()
        .map(plain)
        .collect();
    assert_eq!(shorter, ["W 0x1234 0x5A", "W 0x5A", "W"]);
}

// ---- part 2: presets and roles assigned by hand (T020, clarification Q3) ---------------------------

mod by_hand {
    use std::time::{Duration, Instant};

    use super::common::{TempDir, finished_shell};
    use super::{add_parallel, done, p, setup_of};
    use la_decoders::ChannelRef;
    use la_decoders::setup::Value;
    use la_host::plan::LaneSlot;
    use la_host::window::ViewSize;
    use la_host::{BusFrom, Command, FillBy, Shell};

    const SIZE: ViewSize = ViewSize {
        pixels: 800,
        scale: 1.0,
    };

    /// Channels 0 .. 7 named `A0` .. `A7`, 8 .. 15 `D0` .. `D7`, 16 .. 19 with their default names.
    fn memory_capture(dir: &TempDir) -> Shell {
        let mut shell = finished_shell(dir, 0xF_FFFF, 10_000, 3);
        for channel in 0..16_u8 {
            let name = if channel < 8 {
                format!("A{channel}")
            } else {
                format!("D{}", channel - 8)
            };
            done(&mut shell, Command::RenameChannel { channel, name });
        }
        shell
    }

    fn preset(shell: &mut Shell, id: u32, value: &str) {
        done(
            shell,
            Command::SetDecoderOption {
                id,
                option: "preset".into(),
                value: Value::Choice(value.into()),
            },
        );
    }

    fn assign(shell: &mut Shell, id: u32, role: &str, channel: Option<ChannelRef>) {
        done(
            shell,
            Command::SetDecoderChannel {
                id,
                role: role.into(),
                channel,
            },
        );
    }

    fn filled(shell: &Shell, id: u32) -> Vec<String> {
        setup_of(shell, id).filled_roles().cloned().collect()
    }

    fn lines(prefix: &str, count: u8) -> Vec<String> {
        let mut roles: Vec<String> = (0..count).map(|l| format!("{prefix}{l}")).collect();
        roles.sort();
        roles
    }

    #[test]
    fn a_new_preset_refills_its_roles_and_keeps_those_by_hand() {
        let dir = TempDir::new("presets-memory");
        let mut shell = memory_capture(&dir);
        let id = add_parallel(&mut shell);
        preset(&mut shell, id, "memory");
        let mut expected = lines("a", 8);
        expected.extend(lines("d", 8));
        expected.sort();
        assert_eq!(filled(&shell, id), expected);
        // `/OE` and `/WE` on the channels with no name, by hand.
        assign(&mut shell, id, "rd", Some(p(16)));
        assign(&mut shell, id, "wr", Some(p(17)));
        preset(&mut shell, id, "i8080");
        let setup = setup_of(&shell, id);
        assert_eq!(filled(&shell, id), expected);
        assert_eq!(setup.channels.get("a0"), Some(&p(0)));
        assert_eq!(setup.channels.get("d7"), Some(&p(15)));
        assert_eq!(setup.channels.get("rd"), Some(&p(16)));
        assert_eq!(setup.channels.get("wr"), Some(&p(17)));
        assert!(!setup.is_filled("rd") && !setup.is_filled("wr"));
        assert_eq!(
            setup.options.get("io_m_io"),
            Some(&Value::Choice("high".into()))
        );
        // The pickers mark only what a preset or a name filled.
        assert!(shell.channel_choices(id, "a0").iter().any(|c| c.recognised));
        assert!(
            shell
                .channel_choices(id, "rd")
                .iter()
                .all(|c| !c.recognised)
        );
    }

    #[test]
    fn a_filled_role_changed_or_cleared_by_hand_leaves_the_filled_roles() {
        let dir = TempDir::new("presets-changed");
        let mut shell = memory_capture(&dir);
        let id = add_parallel(&mut shell);
        // a7 moved by hand to channel 18: by hand, and kept by a later preset.
        assign(&mut shell, id, "a7", Some(p(18)));
        assert!(!setup_of(&shell, id).is_filled("a7"));
        // a6 set by hand to the very channel it had: by hand too.
        assign(&mut shell, id, "a6", Some(p(6)));
        assert!(!setup_of(&shell, id).is_filled("a6"));
        preset(&mut shell, id, "memory");
        let setup = setup_of(&shell, id);
        assert_eq!(setup.channels.get("a7"), Some(&p(18)));
        assert!(!setup.is_filled("a7") && !setup.is_filled("a6"));
        assert!(setup.is_filled("a5"));
        // Cleared: out of the filled roles (a later preset may fill it again).
        assign(&mut shell, id, "d7", None);
        let setup = setup_of(&shell, id);
        assert!(!setup.channels.contains_key("d7"));
        assert!(!setup.filled.contains("d7"));
        // A whole setup sent back: what kept its channel stays filled, what changed is by hand, and a role
        // marked filled that was not stays by hand.
        let mut sent = setup_of(&shell, id);
        sent.channels.insert("d6".into(), p(19));
        sent.filled.insert("a7".into());
        done(&mut shell, Command::ConfigureDecoder { id, setup: sent });
        let setup = setup_of(&shell, id);
        assert!(setup.is_filled("d5"));
        assert!(!setup.is_filled("d6"));
        assert!(!setup.is_filled("a7"));
    }

    #[test]
    fn a_bus_filled_or_assigned_by_hand_leaves_the_filled_roles() {
        let dir = TempDir::new("presets-bus-hand");
        let mut shell = memory_capture(&dir);
        let id = add_parallel(&mut shell);
        // Fill: d0 set by hand, then the lines after it by the picker's order.
        assign(&mut shell, id, "d0", Some(p(16)));
        done(
            &mut shell,
            Command::FillBus {
                id,
                prefix: "d".into(),
                by: FillBy::Following,
            },
        );
        let setup = setup_of(&shell, id);
        assert!(setup.channels.contains_key("d1"));
        assert!((0..8).all(|l| !setup.is_filled(&format!("d{l}"))));
        assert!(setup.is_filled("a0"));
        // A bus of the capture (028) assigned to `a`: every line by hand.
        done(
            &mut shell,
            Command::MakeBus {
                from: BusFrom::Run(p(0)),
            },
        );
        let bus = shell.state().presentation.buses[0].id;
        done(
            &mut shell,
            Command::AssignBus {
                id,
                prefix: "a".into(),
                bus,
            },
        );
        let setup = setup_of(&shell, id);
        assert_eq!(setup.channels.get("a0"), Some(&p(0)));
        assert!((0..8).all(|l| !setup.is_filled(&format!("a{l}"))));
    }

    #[test]
    fn a_channel_picked_on_its_lane_is_by_hand() {
        let dir = TempDir::new("presets-pick");
        let mut shell = memory_capture(&dir);
        let id = add_parallel(&mut shell);
        assert!(setup_of(&shell, id).is_filled("a3"));
        done(
            &mut shell,
            Command::BeginChannelPick {
                id,
                role: "a3".into(),
            },
        );
        let plan = shell.frame_plan(SIZE);
        let lane = plan
            .order()
            .into_iter()
            .find(|slot| matches!(slot, LaneSlot::Channel(n) if plan.channels[*n].channel == 19))
            .expect("the lane of channel 19");
        done(&mut shell, Command::PickLane(lane));
        let setup = setup_of(&shell, id);
        assert_eq!(setup.channels.get("a3"), Some(&p(19)));
        assert!(!setup.is_filled("a3"));
    }

    #[test]
    fn a_session_keeps_the_preset_the_channels_and_how_they_were_assigned() {
        let dir = TempDir::new("presets-session");
        let mut shell = memory_capture(&dir);
        let id = add_parallel(&mut shell);
        preset(&mut shell, id, "memory");
        assign(&mut shell, id, "rd", Some(p(16)));
        assign(&mut shell, id, "a7", Some(p(18)));
        let before = setup_of(&shell, id);
        let path = dir.path().join("memory.lasession");
        done(&mut shell, Command::SaveSessionAs(path.clone()));
        let deadline = Instant::now() + Duration::from_secs(30);
        while shell.state().operation.is_some() {
            shell.poll(Instant::now());
            assert!(Instant::now() < deadline, "the save did not end");
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut reopened = Shell::new(la_host::ShellConfig::for_tests(dir.path()));
        done(&mut reopened, Command::OpenSession(path));
        while reopened.state().operation.is_some() || reopened.state().capture.is_none() {
            reopened.poll(Instant::now());
            assert!(Instant::now() < deadline, "the load did not end");
            std::thread::sleep(Duration::from_millis(2));
        }
        let instances = &reopened.state().decoders.instances;
        assert_eq!(instances.len(), 1);
        let after = &instances[0].setup;
        assert_eq!(after.options, before.options);
        assert_eq!(after.channels, before.channels);
        assert_eq!(
            after.filled_roles().collect::<Vec<_>>(),
            before.filled_roles().collect::<Vec<_>>()
        );
        assert!(after.is_filled("a0") && !after.is_filled("a7") && !after.is_filled("rd"));
    }
}

/// T025: the preset `i8051` takes the low address and the data from `AD0` .. `AD7` and the high address from
/// `A8` .. `A15`, line 0 of `a` being `A8`.
#[test]
fn the_preset_i8051_fills_the_multiplexed_bus() {
    let dir = TempDir::new("presets-i8051");
    let mut shell = finished_shell(&dir, 0xF_FFFF, 10_000, 3);
    let mut names: Vec<String> = (0..8).map(|line| format!("AD{line}")).collect();
    names.extend((8..16).map(|line| format!("A{line}")));
    names.extend(["ALE", "/PSEN", "/RD", "/WR"].map(String::from));
    for (channel, name) in (0_u8..).zip(&names) {
        done(
            &mut shell,
            Command::RenameChannel {
                channel,
                name: name.clone(),
            },
        );
    }
    let id = add_parallel(&mut shell);
    done(
        &mut shell,
        Command::SetDecoderOption {
            id,
            option: "preset".into(),
            value: Value::Choice("i8051".into()),
        },
    );
    let setup = setup_of(&shell, id);
    let mut expected: BTreeMap<String, ChannelRef> =
        (0..8).map(|line| (format!("d{line}"), p(line))).collect();
    expected.extend((0..8).map(|line| (format!("a{line}"), p(line + 8))));
    for (role, channel) in [("ale", 16), ("psen", 17), ("rd", 18), ("wr", 19)] {
        expected.insert(role.into(), p(channel));
    }
    assert_eq!(setup.channels, expected);
    assert_eq!(setup.filled_roles().count(), 20);
    for (option, value) in [
        ("preset", "i8051"),
        ("rd_level", "low"),
        ("wr_level", "low"),
        ("psen_level", "low"),
        ("ale_level", "high"),
    ] {
        assert_eq!(
            setup.options.get(option),
            Some(&Value::Choice(value.into())),
            "{option}"
        );
    }
}

/// T030: the backpack preset takes its lines from the pins of one PCF8574 instance.
mod backpack {
    use super::common::{TempDir, finished_shell};
    use super::{add_parallel, done, setup_of};
    use la_decoders::ChannelRef;
    use la_decoders::setup::{Source, Value};
    use la_host::{Command, Shell};

    fn add(shell: &mut Shell, decoder: &str) -> u32 {
        done(
            shell,
            Command::AddDecoder {
                decoder: decoder.into(),
            },
        );
        shell.state().decoders.instances.last().unwrap().id
    }

    /// An I2C instance and `count` expanders reading it.
    fn expanders(shell: &mut Shell, count: usize) -> Vec<u32> {
        let i2c = add(shell, "i2c");
        (0..count)
            .map(|_| {
                let expander = add(shell, "pcf8574");
                done(
                    shell,
                    Command::StackDecoder {
                        id: expander,
                        source: Source::Instance(i2c),
                    },
                );
                expander
            })
            .collect()
    }

    fn pin(instance: u32, channel: u8) -> ChannelRef {
        ChannelRef::Virtual { instance, channel }
    }

    fn preset(shell: &mut Shell, id: u32) {
        done(
            shell,
            Command::SetDecoderOption {
                id,
                option: "preset".into(),
                value: Value::Choice("hd44780_backpack".into()),
            },
        );
    }

    #[test]
    fn one_expander_gives_every_line() {
        let dir = TempDir::new("presets-backpack-one");
        let mut shell = finished_shell(&dir, 0b11, 10_000, 3);
        let expander = expanders(&mut shell, 1)[0];
        let id = add_parallel(&mut shell);
        preset(&mut shell, id);
        let setup = setup_of(&shell, id);
        let mut expected = std::collections::BTreeMap::new();
        expected.insert("rs".to_owned(), pin(expander, 0));
        expected.insert("rw".to_owned(), pin(expander, 1));
        expected.insert("e".to_owned(), pin(expander, 2));
        for line in 0..4_u8 {
            expected.insert(format!("d{line}"), pin(expander, line + 4));
        }
        assert_eq!(setup.channels, expected);
        assert_eq!(setup.filled_roles().count(), 7);
        for (option, value) in [("e_level", "high"), ("e_edge", "end"), ("rw_read", "high")] {
            assert_eq!(
                setup.options.get(option),
                Some(&Value::Choice(value.into())),
                "{option}"
            );
        }
    }

    #[test]
    fn two_expanders_leave_the_roles_empty() {
        let dir = TempDir::new("presets-backpack-two");
        let mut shell = finished_shell(&dir, 0b11, 10_000, 3);
        expanders(&mut shell, 2);
        let id = add_parallel(&mut shell);
        preset(&mut shell, id);
        let setup = setup_of(&shell, id);
        for role in ["rs", "rw", "e", "d0"] {
            assert!(!setup.channels.contains_key(role), "{role}");
        }
    }

    #[test]
    fn a_role_set_by_hand_is_kept() {
        let dir = TempDir::new("presets-backpack-hand");
        let mut shell = finished_shell(&dir, 0b111, 10_000, 3);
        let expander = expanders(&mut shell, 1)[0];
        let id = add_parallel(&mut shell);
        preset(&mut shell, id);
        // E by hand on a channel of the capture, then the preset again.
        done(
            &mut shell,
            Command::SetDecoderChannel {
                id,
                role: "e".into(),
                channel: Some(ChannelRef::Physical(2)),
            },
        );
        done(
            &mut shell,
            Command::SetDecoderOption {
                id,
                option: "preset".into(),
                value: Value::Choice("none".into()),
            },
        );
        preset(&mut shell, id);
        let setup = setup_of(&shell, id);
        assert_eq!(setup.channels.get("e"), Some(&ChannelRef::Physical(2)));
        assert!(!setup.is_filled("e"));
        assert_eq!(setup.channels.get("rs"), Some(&pin(expander, 0)));
        assert!(setup.is_filled("rs"));
    }
}
