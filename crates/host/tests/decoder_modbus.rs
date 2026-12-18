//! The Modbus RTU decoder in the host: it reads the results of UART decoders (spec 021).
//!
//! A capture of two serial lines is made by hand, saved as a session file and opened; two UART decoders
//! and a Modbus decoder are added on it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use la_decoders::ChannelRef;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::TempDir;
use la_decoders::decoders::modbus::ID as MODBUS;
use la_decoders::decoders::uart::ID as UART;
use la_decoders::model::{Kind, Text};
use la_decoders::run::Results;
use la_decoders::setup::Value;
use la_devices::{CaptureDescription, SavedDescription};
use la_host::decoders::InstanceState;
use la_host::window::ViewSize;
use la_host::{Command, Outcome, Shell, ShellConfig};
use la_session::{Control, SessionData};
use la_storage::{Capture, CaptureConfig, Limits};

/// Samples to a bit: 10,000 baud at 1 MHz.
const BIT: usize = 100;

/// Eight data bits, no parity, one stop bit, least significant bit first, on the lines `a` and `b`.
fn serial(bytes: &[u8], idle_before: usize) -> Vec<bool> {
    let mut out = vec![true; idle_before];
    for byte in bytes {
        out.extend(std::iter::repeat_n(false, BIT));
        for i in 0..8 {
            out.extend(std::iter::repeat_n(byte >> i & 1 != 0, BIT));
        }
        out.extend(std::iter::repeat_n(true, BIT));
    }
    out
}

fn crc(bytes: &[u8]) -> Vec<u8> {
    let mut crc = 0xFFFF_u16;
    for byte in bytes {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
        }
    }
    let mut all = bytes.to_vec();
    all.extend(crc.to_le_bytes());
    all
}

/// The request of the Modbus guide on channel 0 and its answer on channel 1.
fn conversation() -> Vec<u32> {
    let request = crc(&[0x11, 0x03, 0x00, 0x6B, 0x00, 0x03]);
    let response = crc(&[0x11, 0x03, 0x06, 0xAE, 0x41, 0x56, 0x52, 0x43, 0x40]);
    let mut a = serial(&request, 2_000);
    let mut b = serial(&response, 2_000 + request.len() * 10 * BIT + 6_000);
    let length = a.len().max(b.len()) + 5_000;
    a.resize(length, true);
    b.resize(length, true);
    a.iter()
        .zip(&b)
        .map(|(x, y)| u32::from(*x) | (u32::from(*y) << 1))
        .collect()
}

fn session_file(dir: &TempDir, words: &[u32]) -> PathBuf {
    let mut capture = Capture::new(CaptureConfig {
        channels: 4,
        sample_rate_hz: 1_000_000,
        limits: Limits::default(),
    })
    .unwrap();
    let mut start = 0_u64;
    for chunk in words.chunks(60_000) {
        capture.append(start, chunk).unwrap();
        start += chunk.len() as u64;
    }
    capture.close().unwrap();
    let description = CaptureDescription::restore(SavedDescription {
        device_id: "test:modbus".to_owned(),
        device_name: "Test Modbus".to_owned(),
        simulated: false,
        seed: None,
        requested_sample_rate_hz: 1_000_000,
        sample_rate_hz: 1_000_000,
        channels: 4,
        enabled_mask: la_devices::ChannelSet::from_u32(0b1111),
        trigger: None,
        samples_before_trigger: 0,
        pattern: None,
        pre_trigger_samples: 0,
        started_at: std::time::SystemTime::UNIX_EPOCH,
    })
    .unwrap();
    let path = dir.path().join("modbus.las");
    let data = SessionData::new(description, capture.reader().snapshot());
    la_session::save_blocking(&path, &data, &Control::new()).unwrap();
    path
}

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

fn poll_until(shell: &mut Shell, what: &str, mut condition: impl FnMut(&Shell) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !condition(shell) {
        shell.poll(Instant::now());
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn idle(shell: &Shell) -> bool {
    shell.state().decoders.instances.iter().all(|i| {
        !(i.state == InstanceState::Running || (i.state == InstanceState::Waiting && i.ready))
    })
}

fn opened(dir: &TempDir, words: &[u32]) -> Shell {
    let path = session_file(dir, words);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    done(&mut shell, Command::OpenSession(path));
    poll_until(&mut shell, "the load", |s| {
        s.state().operation.is_none() && s.state().capture.is_some()
    });
    shell.apply(Command::SetViewSize(ViewSize {
        pixels: 800,
        scale: 1.0,
    }));
    shell
}

fn add_uart(shell: &mut Shell, channel: u8) -> u32 {
    done(
        shell,
        Command::AddDecoder {
            decoder: UART.to_owned(),
        },
    );
    let id = shell.state().decoders.instances.last().unwrap().id;
    done(
        shell,
        Command::SetDecoderChannel {
            id,
            role: "line".to_owned(),
            channel: Some(ChannelRef::Physical(channel)),
        },
    );
    done(
        shell,
        Command::SetDecoderOption {
            id,
            option: "baud".to_owned(),
            value: Value::Integer(10_000),
        },
    );
    id
}

fn add_modbus(shell: &mut Shell) -> u32 {
    done(
        shell,
        Command::AddDecoder {
            decoder: MODBUS.to_owned(),
        },
    );
    shell.state().decoders.instances.last().unwrap().id
}

fn input(shell: &mut Shell, id: u32, role: &str, source: Option<u32>) -> Outcome {
    shell.apply(Command::SetDecoderInput {
        id,
        role: role.to_owned(),
        source,
    })
}

/// The keys and arguments of the blocks of the lane, in order.
fn blocks(results: &Results) -> Vec<(String, Vec<String>)> {
    results
        .lane
        .window(0, u64::MAX)
        .iter()
        .filter_map(|e| match (&e.annotation.kind, &e.annotation.text) {
            (Kind::Range { .. }, Text::Message { key, args }) => {
                Some(((*key).to_owned(), args.clone()))
            }
            _ => None,
        })
        .collect()
}

fn guide_blocks() -> Vec<(String, Vec<String>)> {
    vec![
        (
            "ann-modbus-req-3-full".to_owned(),
            vec!["17".to_owned(), "107".to_owned(), "3".to_owned()],
        ),
        (
            "ann-modbus-rsp-3-full".to_owned(),
            vec![
                "17".to_owned(),
                "3".to_owned(),
                "0xAE41 0x5652 0x4340".to_owned(),
            ],
        ),
    ]
}

#[test]
fn the_modbus_decoder_is_in_the_catalogue_with_two_inputs_and_reads_two_uart_decoders() {
    let dir = TempDir::new("modbus-host");
    let mut shell = opened(&dir, &conversation());
    let entry = shell
        .state()
        .decoders
        .catalogue
        .iter()
        .find(|c| c.id == MODBUS)
        .expect("the decoder is registered");
    let roles: Vec<&str> = entry.inputs.iter().map(|i| i.role.as_str()).collect();
    assert_eq!(roles, ["tx", "rx"]);
    assert!(entry.signals.is_empty());

    let tx = add_uart(&mut shell, 0);
    let rx = add_uart(&mut shell, 1);
    let modbus = add_modbus(&mut shell);
    // With no input the setup is not complete and nothing runs.
    let view = shell.state().decoders.instance(modbus).unwrap().clone();
    assert!(!view.ready);
    assert_ne!(view.state, InstanceState::Running);

    assert!(matches!(
        input(&mut shell, modbus, "tx", Some(tx)),
        Outcome::Done(_)
    ));
    assert!(matches!(
        input(&mut shell, modbus, "rx", Some(rx)),
        Outcome::Done(_)
    ));
    poll_until(&mut shell, "the passes", idle);
    let view = shell.state().decoders.instance(modbus).unwrap().clone();
    assert_eq!(view.state, InstanceState::Finished);
    assert!(!view.incomplete && view.annotations > 0);
    let results = shell.decoder_results(modbus).unwrap().clone();
    assert_eq!(blocks(&results), guide_blocks());
    // Nothing is drawn on the channels.
    assert!(results.overlays.is_empty());

    // The lane is named after the decoder, one row of hexagon blocks.
    let plan = shell.frame_plan(ViewSize {
        pixels: 800,
        scale: 1.0,
    });
    let lane = plan.lanes.iter().find(|l| l.name == "Modbus RTU").unwrap();
    assert_eq!(lane.outline, la_decoders::descriptor::BlockOutline::Hexagon);
    assert_eq!(lane.plan.rows.len(), 1);
    assert_eq!(lane.plan.rows[0].len(), 2);

    // Clearing the answer line leaves the request line, which carries only the request.
    assert!(matches!(
        input(&mut shell, modbus, "rx", None),
        Outcome::Done(_)
    ));
    poll_until(&mut shell, "the second pass", idle);
    let results = shell.decoder_results(modbus).unwrap().clone();
    assert_eq!(blocks(&results), guide_blocks()[..1]);
}

#[test]
fn an_input_that_is_not_a_uart_decoder_or_a_bad_role_is_refused() {
    let dir = TempDir::new("modbus-host-refused");
    let mut shell = opened(&dir, &conversation());
    let tx = add_uart(&mut shell, 0);
    let first = add_modbus(&mut shell);
    let second = add_modbus(&mut shell);
    // Another Modbus decoder does not produce `uart` items: the refusal is shown, the setup is as it was.
    input(&mut shell, second, "tx", Some(first));
    assert!(shell.state().decoders.refusal.is_some());
    assert!(
        shell
            .state()
            .decoders
            .instance(second)
            .unwrap()
            .setup
            .inputs
            .is_empty()
    );
    // An unknown role, an instance that is not there, itself.
    for (role, source) in [("zzz", tx), ("tx", 99), ("tx", second)] {
        shell.apply(Command::SetDecoderOption {
            id: second,
            option: "check".to_owned(),
            value: Value::Boolean(true),
        });
        assert!(shell.state().decoders.refusal.is_none());
        input(&mut shell, second, role, Some(source));
        assert!(shell.state().decoders.refusal.is_some(), "{role} {source}");
        assert!(
            shell
                .state()
                .decoders
                .instance(second)
                .unwrap()
                .setup
                .inputs
                .is_empty(),
            "{role} {source}"
        );
    }
    // The decoders that read channels have no inputs.
    input(&mut shell, tx, "tx", Some(first));
    assert!(shell.state().decoders.refusal.is_some());
    assert!(
        shell
            .state()
            .decoders
            .instance(tx)
            .unwrap()
            .setup
            .inputs
            .is_empty()
    );
}

#[test]
fn the_inputs_follow_a_change_below_and_removal_asks_first_and_the_session_keeps_them() {
    let dir = TempDir::new("modbus-host-follow");
    let mut shell = opened(&dir, &conversation());
    let tx = add_uart(&mut shell, 0);
    let rx = add_uart(&mut shell, 1);
    let modbus = add_modbus(&mut shell);
    input(&mut shell, modbus, "tx", Some(tx));
    input(&mut shell, modbus, "rx", Some(rx));
    poll_until(&mut shell, "the passes", idle);
    assert_eq!(
        blocks(shell.decoder_results(modbus).unwrap()),
        guide_blocks()
    );

    // A change of the UART decoder below runs the Modbus decoder again, the old results kept meanwhile.
    done(
        &mut shell,
        Command::SetDecoderOption {
            id: tx,
            option: "baud".to_owned(),
            value: Value::Integer(5_000),
        },
    );
    poll_until(&mut shell, "the second pass", idle);
    let wrong = blocks(shell.decoder_results(modbus).unwrap());
    assert_ne!(wrong, guide_blocks());
    done(
        &mut shell,
        Command::SetDecoderOption {
            id: tx,
            option: "baud".to_owned(),
            value: Value::Integer(10_000),
        },
    );
    poll_until(&mut shell, "the third pass", idle);
    assert_eq!(
        blocks(shell.decoder_results(modbus).unwrap()),
        guide_blocks()
    );

    // The session keeps the decoders, their inputs and their options.
    let path = dir.path().join("saved.las");
    done(&mut shell, Command::SaveSessionAs(path.clone()));
    poll_until(&mut shell, "the save", |s| s.state().operation.is_none());
    let mut reopened = Shell::new(ShellConfig::for_tests(dir.path()));
    done(&mut reopened, Command::OpenSession(path));
    poll_until(&mut reopened, "the load", |s| {
        s.state().operation.is_none() && s.state().capture.is_some() && idle(s)
    });
    let restored = reopened
        .state()
        .decoders
        .instances
        .iter()
        .find(|i| i.setup.decoder == MODBUS)
        .unwrap()
        .clone();
    assert_eq!(restored.setup.inputs.len(), 2);
    poll_until(&mut reopened, "the restored passes", idle);
    assert_eq!(
        blocks(reopened.decoder_results(restored.id).unwrap()),
        guide_blocks()
    );

    // Removing a decoder that others read asks first.
    let outcome = shell.apply(Command::RemoveDecoder(tx));
    assert!(
        matches!(outcome, Outcome::NeedsDecision(_)),
        "removing a decoder that is read asks first: {outcome:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// The virtual device makes Modbus traffic for the configured decoders (spec 021, US3).
// ---------------------------------------------------------------------------------------------

const SEED: u64 = 77;

fn wait_all(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        shell.poll(Instant::now());
        if shell.state().activity == la_host::Activity::Idle && idle(shell) {
            return;
        }
        assert!(Instant::now() < deadline, "did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn capture_again(shell: &mut Shell, seed: u64, length: u64) {
    for edit in [
        la_host::ConfigEdit::Seed(Some(seed)),
        la_host::ConfigEdit::Length(length),
    ] {
        done(shell, Command::EditConfig(edit));
    }
    let outcome = shell.apply(Command::StartCapture);
    if matches!(outcome, Outcome::NeedsDecision(_)) {
        done(shell, Command::Decide(la_host::Decision::Discard));
    } else {
        assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
    }
}

fn setups(shell: &Shell) -> Vec<la_decoders::setup::Setup> {
    shell
        .state()
        .decoders
        .instances
        .iter()
        .map(|i| i.setup.clone())
        .collect()
}

/// Two UART decoders at 115,200 baud on channels 0 and 1 and a Modbus decoder reading them (or only the
/// first).
fn virtual_shell(dir: &TempDir, two: bool) -> (Shell, u32, Option<u32>, u32) {
    let mut shell = common::finished_shell(dir, 0b11, 2_000, 1);
    let mut uart_ids = Vec::new();
    for channel in 0..if two { 2 } else { 1 } {
        let id = add_uart(&mut shell, channel);
        done(
            &mut shell,
            Command::SetDecoderOption {
                id,
                option: "baud".to_owned(),
                value: Value::Integer(115_200),
            },
        );
        uart_ids.push(id);
    }
    let modbus = add_modbus(&mut shell);
    input(&mut shell, modbus, "tx", Some(uart_ids[0]));
    if two {
        input(&mut shell, modbus, "rx", Some(uart_ids[1]));
    }
    wait_all(&mut shell);
    (shell, uart_ids[0], uart_ids.get(1).copied(), modbus)
}

#[test]
fn a_virtual_capture_decodes_to_the_traffic_that_was_generated() {
    for two in [true, false] {
        let dir = TempDir::new("modbus-generated");
        let (mut shell, _, _, modbus) = virtual_shell(&dir, two);
        let all = setups(&shell);
        let setup = all.iter().find(|s| s.instance == modbus).unwrap().clone();
        let slot = la_decoders::generators::modbus::slot_length(&setup, &all, 1_000_000).unwrap();
        let length = slot * 30;
        capture_again(&mut shell, SEED, length);
        wait_all(&mut shell);
        let results = shell.decoder_results(modbus).unwrap().clone();
        let shown = blocks(&results);
        let wanted =
            la_decoders::generators::modbus::expected(&setup, &all, SEED, 1_000_000, length);
        let messages = wanted
            .iter()
            .filter(|i| {
                la_decoders::decoders::modbus::items::Event::from_item(i)
                    .unwrap()
                    .tag
                    == 1
            })
            .count();
        assert!(messages >= 30, "too little traffic: {messages}");
        assert_eq!(shown.len(), messages, "two inputs: {two}");
        assert!(
            results
                .lane
                .window(0, u64::MAX)
                .iter()
                .all(|e| !e.annotation.error),
            "no error without errors planted"
        );
        assert!(!shell.state().decoders.instance(modbus).unwrap().incomplete);

        // The same seed gives the same result, another seed another.
        capture_again(&mut shell, SEED, length);
        wait_all(&mut shell);
        assert_eq!(blocks(shell.decoder_results(modbus).unwrap()), shown);
        capture_again(&mut shell, SEED + 1, length);
        wait_all(&mut shell);
        assert_ne!(blocks(shell.decoder_results(modbus).unwrap()), shown);
    }
}

#[test]
fn with_two_inputs_each_channel_carries_its_own_direction_and_not_the_random_signal() {
    let dir = TempDir::new("modbus-channels");
    let (mut shell, tx, rx, modbus) = virtual_shell(&dir, true);
    let all = setups(&shell);
    let setup = all.iter().find(|s| s.instance == modbus).unwrap().clone();
    let slot = la_decoders::generators::modbus::slot_length(&setup, &all, 1_000_000).unwrap();
    capture_again(&mut shell, SEED, slot * 12);
    wait_all(&mut shell);
    // Both UART decoders read frames that are valid (no error) and the second carries the answers.
    for id in [tx, rx.unwrap()] {
        let results = shell.decoder_results(id).unwrap().clone();
        assert!(!blocks(&results).is_empty(), "decoder {id} read nothing");
        assert!(
            results
                .lane
                .window(0, u64::MAX)
                .iter()
                .all(|e| !e.annotation.error),
            "decoder {id}: a UART error without errors planted"
        );
    }
}
