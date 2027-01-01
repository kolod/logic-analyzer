//! The host with Logic expressions (`specs/030-logic-expressions`): applying and refusing texts, inputs filled by
//! names, the remapping of readers by name, and sessions.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::time::{Duration, Instant};

use common::{TempDir, finished_shell};
use la_decoders::ChannelRef;
use la_decoders::error;
use la_decoders::model::{Annotation, Kind, Text};
use la_decoders::setup::{Source, Value};
use la_decoders::testing;
use la_host::channels::ChoiceGroup;
use la_host::decoders::InstanceState;
use la_host::{BusFrom, Command, Outcome, Shell};

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

fn settle(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        shell.poll(Instant::now());
        let busy = shell.state().decoders.instances.iter().any(|i| {
            i.state == InstanceState::Running || (i.state == InstanceState::Waiting && i.ready)
        });
        if !busy {
            return;
        }
        assert!(Instant::now() < deadline, "a decoder did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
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

fn rename(shell: &mut Shell, channel: u8, name: &str) {
    done(
        shell,
        Command::RenameChannel {
            channel,
            name: name.into(),
        },
    );
}

fn set_channel(shell: &mut Shell, id: u32, role: &str, channel: ChannelRef) {
    done(
        shell,
        Command::SetDecoderChannel {
            id,
            role: role.into(),
            channel: Some(channel),
        },
    );
}

fn set_option(shell: &mut Shell, id: u32, option: &str, value: Value) {
    done(
        shell,
        Command::SetDecoderOption {
            id,
            option: option.into(),
            value,
        },
    );
}

fn apply(shell: &mut Shell, id: u32, text: &str) {
    set_option(shell, id, "formulas", Value::Text(text.into()));
}

fn lane(shell: &Shell, id: u32) -> Vec<Annotation> {
    shell
        .decoder_results(id)
        .unwrap()
        .lane
        .window(0, u64::MAX)
        .iter()
        .map(|e| e.annotation.clone())
        .collect()
}

/// Where the cycles of a Parallel instance are.
fn cycles(shell: &Shell, id: u32) -> Vec<(u64, u64)> {
    lane(shell, id)
        .into_iter()
        .filter_map(|a| match (a.kind, a.text) {
            (Kind::Range { start, end }, Text::Message { key, .. })
                if key.starts_with("ann-parallel-cycle") =>
            {
                Some((start, end))
            }
            _ => None,
        })
        .collect()
}

/// A capture of 16 channels named `A0` … `A15`, then `E` and `X` on two more.
fn named_shell(dir: &TempDir) -> Shell {
    let mut shell = finished_shell(dir, 0x3_ffff, 20_000, 30);
    for line in 0..16_u8 {
        rename(&mut shell, line, &format!("A{line}"));
    }
    rename(&mut shell, 16, "E");
    rename(&mut shell, 17, "X");
    shell
}

#[test]
fn a_valid_text_is_set_and_starts_a_pass() {
    let dir = TempDir::new("logic-apply");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E and X;\n");
    let view = shell.state().decoders.instance(logic).unwrap();
    assert_eq!(
        view.setup.options.get("formulas"),
        Some(&Value::Text("Y <= E and X;\n".into()))
    );
    assert!(shell.state().decoders.refusal.is_none());
    assert_ne!(view.state, InstanceState::Finished, "a pass starts");
    settle(&mut shell);
    let view = shell.state().decoders.instance(logic).unwrap();
    assert_eq!(view.state, InstanceState::Finished, "{view:?}");
}

#[test]
fn the_named_inputs_are_filled_by_names() {
    let dir = TempDir::new("logic-fill");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E and A(3);\n");
    let setup = &shell.state().decoders.instance(logic).unwrap().setup;
    assert_eq!(setup.channels.get("e.0"), Some(&ChannelRef::Physical(16)));
    for line in 0..16_u8 {
        let role = format!("a.{line}");
        assert_eq!(
            setup.channels.get(&role),
            Some(&ChannelRef::Physical(line)),
            "{role}"
        );
        assert!(setup.is_filled(&role), "{role}");
    }
    assert!(setup.is_filled("e.0"));
    assert!(!setup.channels.contains_key("x.0"), "X is not named");
    let inputs: Vec<(String, usize)> = shell
        .free_inputs(logic)
        .into_iter()
        .map(|i| (i.name, i.lines.len()))
        .collect();
    assert_eq!(inputs, [("e".to_owned(), 1), ("a".to_owned(), 16)]);

    // An input no channel is named for is listed with its lines empty.
    apply(&mut shell, logic, "Y <= E and B(2);\n");
    let b = shell.free_inputs(logic).pop().unwrap();
    assert_eq!((b.name.as_str(), b.lines), ("b", vec![None; 3]));
}

#[test]
fn an_input_takes_the_bus_of_its_name() {
    let dir = TempDir::new("logic-fill-bus");
    let mut shell = named_shell(&dir);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Physical(0)),
        },
    );
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= A(15);\n");
    let setup = &shell.state().decoders.instance(logic).unwrap().setup;
    for line in 0..16_u8 {
        assert_eq!(
            setup.channels.get(&format!("a.{line}")),
            Some(&ChannelRef::Physical(line))
        );
    }
}

#[test]
fn the_outputs_are_offered_in_order_and_get_lanes() {
    let dir = TempDir::new("logic-outputs");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    let parallel = add(&mut shell, "parallel");
    apply(&mut shell, logic, "Y <= E and X;\nCS_LCD <= not E;\n");
    let offered: Vec<String> = shell
        .channel_choices(parallel, "cs")
        .into_iter()
        .filter(|c| c.group == ChoiceGroup::Instance(logic))
        .map(|c| c.name)
        .collect();
    assert_eq!(offered, ["Y", "CS_LCD"]);
    let channels = shell.virtual_channels(logic);
    assert_eq!(channels.len(), 2);
    assert!(channels.iter().all(|c| c.shown), "{channels:?}");

    // A new output gets a lane; a lane the user hid stays hidden.
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: logic,
            channel: 0,
            shown: false,
        },
    );
    apply(
        &mut shell,
        logic,
        "Y <= E and X;\nCS_LCD <= not E;\nZ <= E xor X;\n",
    );
    let shown: Vec<bool> = shell
        .virtual_channels(logic)
        .iter()
        .map(|c| c.shown)
        .collect();
    assert_eq!(shown, [false, true, true]);
}

#[test]
fn an_output_as_chip_select_keeps_the_cycles_where_it_is_high() {
    let dir = TempDir::new("logic-parallel");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "CS_LCD <= X and not A15;\n");
    let gated = add(&mut shell, "parallel");
    let all = add(&mut shell, "parallel");
    for id in [gated, all] {
        // E and A0 … A15 are filled by names; the data bit is X.
        set_option(&mut shell, id, "e_level", Value::Choice("high".into()));
        set_channel(&mut shell, id, "d0", ChannelRef::Physical(17));
        assert!(shell.state().decoders.refusal.is_none());
    }
    set_option(&mut shell, gated, "cs_level", Value::Choice("high".into()));
    set_channel(
        &mut shell,
        gated,
        "cs",
        ChannelRef::Virtual {
            instance: logic,
            channel: 0,
        },
    );
    settle(&mut shell);
    for id in [logic, gated, all] {
        let view = shell.state().decoders.instance(id).unwrap();
        assert_eq!(view.state, InstanceState::Finished, "{id}: {view:?}");
    }
    let gated = cycles(&shell, gated);
    let all = cycles(&shell, all);
    assert!(!gated.is_empty(), "some cycles have CS high");
    assert!(gated.len() < all.len(), "some cycles have CS low");
    assert!(gated.iter().all(|cycle| all.contains(cycle)), "{gated:?}");
}

#[test]
fn a_chain_through_logic_counts_four_levels() {
    let dir = TempDir::new("logic-chain");
    let mut shell = named_shell(&dir);
    for (descriptor, create) in testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
    let i2c = add(&mut shell, "i2c");
    set_channel(&mut shell, i2c, "scl", ChannelRef::Physical(0));
    set_channel(&mut shell, i2c, "sda", ChannelRef::Physical(1));
    let expander = add(&mut shell, "pcf8574");
    done(
        &mut shell,
        Command::StackDecoder {
            id: expander,
            source: Source::Instance(i2c),
        },
    );
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "E_LCD <= P0 and not P1;\n");
    set_channel(
        &mut shell,
        logic,
        "p0.0",
        ChannelRef::Virtual {
            instance: expander,
            channel: 0,
        },
    );
    set_channel(
        &mut shell,
        logic,
        "p1.0",
        ChannelRef::Virtual {
            instance: expander,
            channel: 1,
        },
    );
    let parallel = add(&mut shell, "parallel");
    set_channel(
        &mut shell,
        parallel,
        "e",
        ChannelRef::Virtual {
            instance: logic,
            channel: 0,
        },
    );
    assert!(shell.state().decoders.refusal.is_none());
    let fifth = add(&mut shell, testing::PARALLEL_READER.id);
    done(
        &mut shell,
        Command::StackDecoder {
            id: fifth,
            source: Source::Instance(parallel),
        },
    );
    assert_eq!(
        shell.state().decoders.refusal.clone().unwrap().code,
        error::STACK_TOO_DEEP
    );
}

#[test]
fn a_text_with_issues_is_refused_with_them_and_changes_nothing() {
    let dir = TempDir::new("logic-refuse");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E and X;\nCS_LCD <= not E;\n");
    let parallel = add(&mut shell, "parallel");
    let cs = ChannelRef::Virtual {
        instance: logic,
        channel: 1,
    };
    set_channel(&mut shell, parallel, "cs", cs);
    settle(&mut shell);
    let setup = shell
        .state()
        .decoders
        .instance(logic)
        .unwrap()
        .setup
        .clone();
    let channels = shell.virtual_channels(logic);

    apply(
        &mut shell,
        logic,
        "Y <= E and;\nCS_LCD <= not E;\nsignal <= X;\n",
    );
    let refusal = shell.state().decoders.refusal.clone().unwrap();
    assert_eq!(refusal.code, error::TEXT_INVALID);
    let places: Vec<(u32, u32, u32)> = refusal
        .issues
        .iter()
        .map(|i| (i.line, i.column, i.length))
        .collect();
    assert_eq!(places, [(1, 11, 1), (3, 1, 6)]);
    for issue in &refusal.issues {
        assert!(!issue.text.is_empty(), "{issue:?}");
        assert!(!issue.text.contains("logic-error"), "localised: {issue:?}");
    }
    assert!(
        refusal.issues[1].text.contains("signal"),
        "{:?}",
        refusal.issues[1]
    );
    assert!(
        refusal.issues[0]
            .text
            .starts_with("Expected a value, found"),
        "the code of the argument selects the words: {:?}",
        refusal.issues[0]
    );
    assert_eq!(shell.state().decoders.instance(logic).unwrap().setup, setup);
    assert_eq!(shell.virtual_channels(logic), channels);
    assert_eq!(
        shell
            .state()
            .decoders
            .instance(parallel)
            .unwrap()
            .setup
            .channels
            .get("cs"),
        Some(&cs)
    );

    // A valid text after it clears the refusal.
    apply(&mut shell, logic, "Y <= E or X;\nCS_LCD <= not E;\n");
    assert!(shell.state().decoders.refusal.is_none());
}

#[test]
fn another_refusal_has_no_issues() {
    let dir = TempDir::new("logic-refuse-other");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    set_option(&mut shell, logic, "formulas", Value::Boolean(true));
    let refusal = shell.state().decoders.refusal.clone().unwrap();
    assert_ne!(refusal.code, error::TEXT_INVALID);
    assert!(refusal.issues.is_empty());
}
