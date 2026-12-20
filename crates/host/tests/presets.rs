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
