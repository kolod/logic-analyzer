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
use la_host::notices::NoticeContent;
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

    // An input no channel is named for is listed with its lines empty; `A`, no longer named, after it.
    apply(&mut shell, logic, "Y <= E and B(2);\n");
    let inputs = shell.free_inputs(logic);
    let names: Vec<&str> = inputs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["e", "b", "a"]);
    assert_eq!(inputs[1].lines, vec![None; 3]);
    assert_eq!(inputs[2].lines.len(), 16);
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

fn virt(instance: u32, channel: u8) -> ChannelRef {
    ChannelRef::Virtual { instance, channel }
}

/// The lanes of the virtual channels of `instance`: channel, name and whether shown.
fn lanes(shell: &Shell, instance: u32) -> Vec<(u8, String, bool)> {
    shell
        .virtual_channels(instance)
        .into_iter()
        .map(|c| (c.channel, c.name, c.shown))
        .collect()
}

fn notices(shell: &Shell, key: &str) -> Vec<String> {
    shell
        .state()
        .notices
        .iter()
        .filter_map(|n| match &n.content {
            NoticeContent::Info { key: k, text } if *k == key => text.clone(),
            _ => None,
        })
        .collect()
}

/// Logic with `Y` and `CS_LCD`, the lane of `Y` hidden, and a Parallel reading `CS_LCD` as its CS.
fn reader_shell(dir: &TempDir) -> (Shell, u32, u32) {
    let mut shell = named_shell(dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E and X;\nCS_LCD <= not E;\n");
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: logic,
            channel: 0,
            shown: false,
        },
    );
    let parallel = add(&mut shell, "parallel");
    set_channel(&mut shell, parallel, "d0", ChannelRef::Physical(17));
    set_channel(&mut shell, parallel, "cs", virt(logic, 1));
    settle(&mut shell);
    let view = shell.state().decoders.instance(parallel).unwrap();
    assert_eq!(view.state, InstanceState::Finished, "{view:?}");
    (shell, logic, parallel)
}

fn cs_of(shell: &Shell, parallel: u32) -> Option<ChannelRef> {
    shell
        .state()
        .decoders
        .instance(parallel)
        .unwrap()
        .setup
        .channels
        .get("cs")
        .copied()
}

#[test]
fn a_reader_keeps_its_output_when_outputs_are_added_or_reordered() {
    let dir = TempDir::new("logic-remap-keep");
    let (mut shell, logic, parallel) = reader_shell(&dir);
    // Reordered, with a new output in front: CS_LCD moves from 1 to 2, Y from 0 to 1.
    apply(
        &mut shell,
        logic,
        "N <= X;\nY <= E and X;\ncs_lcd <= not E;\n",
    );
    assert!(shell.state().decoders.refusal.is_none());
    assert_eq!(
        cs_of(&shell, parallel),
        Some(virt(logic, 2)),
        "the case is ignored"
    );
    assert_eq!(
        lanes(&shell, logic),
        [
            (0, "N".to_owned(), true),
            (1, "Y".to_owned(), false),
            (2, "cs_lcd".to_owned(), true),
        ],
        "a new output is shown, a hidden one stays hidden"
    );
    assert!(notices(&shell, "notice-outputs-removed").is_empty());
    settle(&mut shell);
    let view = shell.state().decoders.instance(parallel).unwrap();
    assert_eq!(view.state, InstanceState::Finished, "{view:?}");
}

#[test]
fn a_renamed_output_is_cleared_from_its_readers_with_one_notice() {
    let dir = TempDir::new("logic-remap-gone");
    let (mut shell, logic, parallel) = reader_shell(&dir);
    let second = add(&mut shell, "parallel");
    set_channel(&mut shell, second, "cs", virt(logic, 1));
    let keeps = add(&mut shell, "parallel");
    set_channel(&mut shell, keeps, "cs", virt(logic, 0));
    apply(&mut shell, logic, "Y <= E and X;\nCS_KEY <= not E;\n");
    assert_eq!(cs_of(&shell, parallel), None);
    assert_eq!(cs_of(&shell, second), None);
    assert_eq!(cs_of(&shell, keeps), Some(virt(logic, 0)));
    for id in [parallel, second] {
        assert!(
            shell.state().decoders.instance(id).unwrap().incomplete,
            "{id}"
        );
    }
    let named = notices(&shell, "notice-outputs-removed");
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(
        named[0].contains("parallel_1") && named[0].contains("parallel_2"),
        "{named:?}"
    );
    assert!(!named[0].contains("parallel_3"), "{named:?}");
    // The lane of the old name is gone; the new name gets one; the hidden lane of Y stays hidden.
    assert_eq!(
        lanes(&shell, logic),
        [(0, "Y".to_owned(), false), (1, "CS_KEY".to_owned(), true)]
    );
    assert_eq!(
        shell
            .state()
            .presentation
            .virtual_lanes
            .iter()
            .filter(|l| l.channel == virt(logic, 1))
            .count(),
        1
    );
}

#[test]
fn a_bus_of_outputs_keeps_its_lines_by_name() {
    let dir = TempDir::new("logic-remap-bus");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "B0 <= E;\nB1 <= X;\nB2 <= E xor X;\n");
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(virt(logic, 0)),
        },
    );
    let lines = |shell: &Shell| -> Vec<ChannelRef> {
        shell.state().presentation.buses[0]
            .lines
            .iter()
            .map(|l| l.channel)
            .collect()
    };
    assert_eq!(
        lines(&shell),
        [virt(logic, 0), virt(logic, 1), virt(logic, 2)]
    );
    apply(&mut shell, logic, "B2 <= E xor X;\nB0 <= E;\nB1 <= X;\n");
    assert_eq!(
        lines(&shell),
        [virt(logic, 1), virt(logic, 2), virt(logic, 0)]
    );
    // B1 gone: its line leaves the bus.
    apply(&mut shell, logic, "B2 <= E xor X;\nB0 <= E;\n");
    assert_eq!(lines(&shell), [virt(logic, 1), virt(logic, 0)]);
}

#[test]
fn configuring_the_setup_remaps_as_applying_the_text() {
    let dir = TempDir::new("logic-remap-configure");
    let (mut shell, logic, parallel) = reader_shell(&dir);
    let mut setup = shell
        .state()
        .decoders
        .instance(logic)
        .unwrap()
        .setup
        .clone();
    setup.options.insert(
        "formulas".into(),
        Value::Text("CS_LCD <= not E;\nY <= E and X;\n".into()),
    );
    done(&mut shell, Command::ConfigureDecoder { id: logic, setup });
    assert_eq!(cs_of(&shell, parallel), Some(virt(logic, 0)));
    assert_eq!(
        lanes(&shell, logic),
        [(0, "CS_LCD".to_owned(), true), (1, "Y".to_owned(), false)]
    );
}

#[test]
fn copying_the_decoders_to_another_tab_keeps_the_reader_on_its_output() {
    let dir = TempDir::new("logic-remap-copy");
    let (mut shell, _, _) = reader_shell(&dir);
    done(&mut shell, Command::KeepCapture);
    let from = shell.state().tabs[0].id;
    let to = shell.state().tabs[1].id;
    done(
        &mut shell,
        Command::CopyToTab {
            from,
            to,
            what: la_host::tabs::CopyWhat::Decoders,
        },
    );
    let instances = &shell.state().decoders.instances;
    let logic = instances
        .iter()
        .find(|i| i.setup.decoder == "logic")
        .unwrap()
        .id;
    let parallel = instances
        .iter()
        .find(|i| i.setup.decoder == "parallel")
        .unwrap()
        .id;
    assert_eq!(cs_of(&shell, parallel), Some(virt(logic, 1)));
    assert_eq!(
        lanes(&shell, logic),
        [(0, "Y".to_owned(), false), (1, "CS_LCD".to_owned(), true)]
    );
}

#[test]
fn a_session_keeps_the_formulas_the_inputs_the_lanes_and_the_reader() {
    let dir = TempDir::new("logic-session");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    // E and X are filled by names; K has no channel of its name and is chosen by hand.
    apply(&mut shell, logic, "Y <= E and X;\nCS_LCD <= X or K;\n");
    set_channel(&mut shell, logic, "k.0", ChannelRef::Physical(3));
    // W is added in the block and no formula names it: kept and saved once it has a channel.
    set_channel(&mut shell, logic, "w.0", ChannelRef::Physical(2));
    done(
        &mut shell,
        Command::ShowVirtualChannel {
            id: logic,
            channel: 0,
            shown: false,
        },
    );
    let parallel = add(&mut shell, "parallel");
    set_channel(&mut shell, parallel, "d0", ChannelRef::Physical(17));
    set_option(
        &mut shell,
        parallel,
        "e_level",
        Value::Choice("high".into()),
    );
    set_option(
        &mut shell,
        parallel,
        "cs_level",
        Value::Choice("high".into()),
    );
    set_channel(&mut shell, parallel, "cs", virt(logic, 1));
    settle(&mut shell);
    let setup = shell
        .state()
        .decoders
        .instance(logic)
        .unwrap()
        .setup
        .clone();
    assert!(setup.is_filled("e.0") && setup.is_filled("x.0"));
    assert!(!setup.is_filled("k.0"), "chosen by hand");
    assert_eq!(setup.channels.get("w.0"), Some(&ChannelRef::Physical(2)));
    let before_lanes = lanes(&shell, logic);
    let before_cycles = cycles(&shell, parallel);
    assert!(!before_cycles.is_empty());

    let path = dir.path().join("logic.lasession");
    done(&mut shell, Command::SaveSessionAs(path.clone()));
    common::wait_operation(&mut shell);
    drop(shell);

    let mut shell = Shell::new(la_host::ShellConfig::for_tests(dir.path()));
    done(&mut shell, Command::OpenSession(path));
    common::wait_operation(&mut shell);
    settle(&mut shell);
    let instances = &shell.state().decoders.instances;
    let logic = instances
        .iter()
        .find(|i| i.setup.decoder == "logic")
        .unwrap();
    assert_eq!(logic.setup.options, setup.options);
    assert_eq!(logic.setup.channels, setup.channels);
    assert_eq!(logic.setup.filled, setup.filled);
    let (logic, parallel) = (
        logic.id,
        instances
            .iter()
            .find(|i| i.setup.decoder == "parallel")
            .unwrap()
            .id,
    );
    assert_eq!(lanes(&shell, logic), before_lanes);
    assert_eq!(cs_of(&shell, parallel), Some(virt(logic, 1)));
    assert_eq!(cycles(&shell, parallel), before_cycles, "the same cycles");
}

fn setup_of(shell: &Shell, id: u32) -> la_decoders::setup::Setup {
    shell.state().decoders.instance(id).unwrap().setup.clone()
}

fn refusal_code(shell: &Shell) -> Option<&'static str> {
    shell.state().decoders.refusal.as_ref().map(|r| r.code)
}

#[test]
fn a_channel_chosen_by_hand_stays_when_the_formulas_are_applied_again() {
    let dir = TempDir::new("logic-inputs-hand");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E;\n");
    assert!(setup_of(&shell, logic).is_filled("e.0"));
    set_channel(&mut shell, logic, "e.0", ChannelRef::Physical(5));
    apply(&mut shell, logic, "Y <= E and X;\n");
    let setup = setup_of(&shell, logic);
    assert_eq!(setup.channels.get("e.0"), Some(&ChannelRef::Physical(5)));
    assert!(!setup.is_filled("e.0"), "chosen by hand");
    assert!(setup.is_filled("x.0"));
}

#[test]
fn an_input_with_no_channel_of_its_name_makes_the_instance_incomplete() {
    let dir = TempDir::new("logic-inputs-none");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E and Q;\n");
    assert!(shell.state().decoders.refusal.is_none());
    let view = shell.state().decoders.instance(logic).unwrap();
    assert!(!view.setup.channels.contains_key("q.0"));
    assert!(!view.ready, "Q is to be chosen");
    set_channel(&mut shell, logic, "q.0", ChannelRef::Physical(4));
    assert!(shell.state().decoders.instance(logic).unwrap().ready);
}

#[test]
fn an_input_no_formula_names_keeps_its_channels() {
    let dir = TempDir::new("logic-inputs-kept");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E and X;\n");
    apply(&mut shell, logic, "Y <= E;\n");
    assert_eq!(
        setup_of(&shell, logic).channels.get("x.0"),
        Some(&ChannelRef::Physical(17))
    );
    // One added in the block and given a channel, with no formula naming it, is kept too.
    set_channel(&mut shell, logic, "k.0", ChannelRef::Physical(3));
    apply(&mut shell, logic, "Y <= not E;\n");
    assert_eq!(
        setup_of(&shell, logic).channels.get("k.0"),
        Some(&ChannelRef::Physical(3))
    );
    assert!(shell.state().decoders.instance(logic).unwrap().ready);
}

#[test]
fn renaming_an_input_renames_its_roles_and_the_formulas_in_one_change() {
    let dir = TempDir::new("logic-inputs-rename");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(
        &mut shell,
        logic,
        "Y <= E and X; -- E is the strobe\nZ <= not e;\n",
    );
    done(
        &mut shell,
        Command::RenameDecoderInput {
            id: logic,
            from: "E".into(),
            to: "EN".into(),
        },
    );
    assert!(shell.state().decoders.refusal.is_none());
    let setup = setup_of(&shell, logic);
    assert_eq!(setup.channels.get("en.0"), Some(&ChannelRef::Physical(16)));
    assert!(!setup.channels.contains_key("e.0"));
    assert!(setup.is_filled("en.0"), "the mark moves with the role");
    assert_eq!(
        setup.options.get("formulas"),
        Some(&Value::Text(
            "Y <= EN and X; -- E is the strobe\nZ <= not EN;\n".into()
        ))
    );

    // Refused for a name another input or an output has, and for a name the language refuses.
    for (to, code) in [
        ("x", error::INPUT_IN_USE),
        ("Z", error::INPUT_IN_USE),
        ("signal", error::TEXT_INVALID),
    ] {
        done(
            &mut shell,
            Command::RenameDecoderInput {
                id: logic,
                from: "en".into(),
                to: to.into(),
            },
        );
        assert_eq!(refusal_code(&shell), Some(code), "{to}");
        assert_eq!(setup_of(&shell, logic), setup, "{to}: nothing changes");
    }
    let issues = &shell.state().decoders.refusal.as_ref().unwrap().issues;
    assert!(!issues.is_empty(), "the issues of the renamed text");
}

#[test]
fn an_input_a_formula_names_cannot_be_removed() {
    let dir = TempDir::new("logic-inputs-remove");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E and X;\n");
    done(
        &mut shell,
        Command::RemoveDecoderInput {
            id: logic,
            name: "X".into(),
        },
    );
    assert_eq!(refusal_code(&shell), Some(error::INPUT_IN_USE));
    assert!(setup_of(&shell, logic).channels.contains_key("x.0"));
    apply(&mut shell, logic, "Y <= E;\n");
    done(
        &mut shell,
        Command::RemoveDecoderInput {
            id: logic,
            name: "X".into(),
        },
    );
    assert!(shell.state().decoders.refusal.is_none());
    let setup = setup_of(&shell, logic);
    assert!(!setup.channels.contains_key("x.0"));
    assert!(!setup.filled.contains("x.0"));
}

#[test]
fn an_index_beyond_the_channels_of_an_input_is_an_issue() {
    let dir = TempDir::new("logic-inputs-index");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= X;\n");
    apply(&mut shell, logic, "Y <= X(1);\n");
    let refusal = shell.state().decoders.refusal.clone().unwrap();
    assert_eq!(refusal.code, error::TEXT_INVALID);
    assert_eq!(
        refusal
            .issues
            .iter()
            .map(|i| (i.line, i.column))
            .collect::<Vec<_>>(),
        [(1, 6)]
    );
}

#[test]
fn the_fill_buttons_and_a_bus_fill_a_free_input() {
    let dir = TempDir::new("logic-inputs-bus");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= B(3);\n");
    assert!(!setup_of(&shell, logic).channels.contains_key("b.0"));
    set_channel(&mut shell, logic, "b.0", ChannelRef::Physical(4));
    assert!(
        shell.state().decoders.refusal.is_none(),
        "{:?}",
        shell.state().decoders.refusal
    );
    done(
        &mut shell,
        Command::FillBus {
            id: logic,
            prefix: "b.".into(),
            by: la_host::FillBy::Names,
        },
    );
    assert!(
        shell.state().decoders.refusal.is_none(),
        "{:?}",
        shell.state().decoders.refusal
    );
    let setup = setup_of(&shell, logic);
    for line in 0..4_u8 {
        assert_eq!(
            setup.channels.get(&format!("b.{line}")),
            Some(&ChannelRef::Physical(4 + line)),
            "A4, A5, … follow A4 by name"
        );
    }
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Physical(0)),
        },
    );
    let bus = shell.state().presentation.buses[0].id;
    // The picker of the first line offers the bus, and a line of a free input has its choices.
    assert_eq!(
        shell
            .bus_choices(logic, "b.0")
            .iter()
            .map(|c| c.bus)
            .collect::<Vec<_>>(),
        [bus]
    );
    assert!(shell.bus_choices(logic, "b.1").is_empty());
    assert!(!shell.channel_choices(logic, "b.5").is_empty());
    done(
        &mut shell,
        Command::AssignBus {
            id: logic,
            prefix: "b.".into(),
            bus,
        },
    );
    assert!(shell.state().decoders.refusal.is_none());
    let setup = setup_of(&shell, logic);
    for line in 0..16_u8 {
        assert_eq!(
            setup.channels.get(&format!("b.{line}")),
            Some(&ChannelRef::Physical(line))
        );
    }
}

#[test]
fn a_new_input_needs_a_free_name_the_formulas_can_use() {
    use la_host::free_inputs::InputNameRefused::{Invalid, Taken};
    let dir = TempDir::new("logic-inputs-new");
    let mut shell = named_shell(&dir);
    let logic = add(&mut shell, "logic");
    apply(&mut shell, logic, "Y <= E;\n");
    assert_eq!(
        shell.new_input_name(logic, " Strobe_2 "),
        Ok("strobe_2".into())
    );
    for (name, refused) in [
        ("e", Taken),
        ("Y", Taken),
        ("and", Invalid),
        ("signal", Invalid),
        ("2a", Invalid),
        ("a__b", Invalid),
        ("", Invalid),
    ] {
        assert_eq!(shell.new_input_name(logic, name), Err(refused), "{name}");
    }
}
