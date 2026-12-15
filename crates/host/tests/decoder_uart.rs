//! The UART decoder in the host: added like any decoder, no change to the shell (spec 020).
//!
//! A capture of a line is made by hand, saved as a session file and opened, so the host reads it like
//! any capture; the virtual device makes traffic for the configured decoder.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{TempDir, finished_shell};
use la_decoders::ChannelRef;
use la_decoders::decoders::uart::ID;
use la_decoders::decoders::uart::items::{BREAK, Event, FRAME};
use la_decoders::model::{Kind, Text};
use la_decoders::run::Results;
use la_decoders::setup::Value;
use la_devices::{CaptureDescription, SavedDescription};
use la_host::decoders::InstanceState;
use la_host::window::ViewSize;
use la_host::{Activity, Command, ConfigEdit, Decision, Outcome, Shell, ShellConfig};
use la_session::{Control, SessionData};
use la_storage::{Capture, CaptureConfig, Limits};

const LINE: u8 = 1;
/// Samples to a bit: 9600 baud is about 104 at 1 MHz; the hand-made capture uses a round 100 and a
/// baud rate of 10,000.
const BIT: usize = 100;

/// A line at 10,000 baud, 8N1, least significant bit first, 100 samples to a bit.
#[derive(Default)]
struct Line(Vec<u32>);

impl Line {
    fn level(&mut self, high: bool, n: usize) {
        self.0
            .extend(std::iter::repeat_n(u32::from(high) << LINE, n));
    }

    fn byte(&mut self, value: u8) {
        self.level(false, BIT);
        for i in 0..8 {
            self.level(value >> i & 1 != 0, BIT);
        }
        self.level(true, BIT);
    }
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
        device_id: "test:uart".to_owned(),
        device_name: "Test UART".to_owned(),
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
    let path = dir.path().join("uart.las");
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

fn add(shell: &mut Shell, baud: i64) -> u32 {
    done(
        shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances.last().unwrap().id;
    done(
        shell,
        Command::SetDecoderChannel {
            id,
            role: "line".to_owned(),
            channel: Some(ChannelRef::Physical(LINE)),
        },
    );
    done(
        shell,
        Command::SetDecoderOption {
            id,
            option: "baud".to_owned(),
            value: Value::Integer(baud),
        },
    );
    id
}

/// The texts of the blocks in the lane, in order.
fn blocks(results: &Results) -> Vec<String> {
    results
        .lane
        .window(0, u64::MAX)
        .iter()
        .filter_map(|e| match (&e.annotation.kind, &e.annotation.text) {
            (Kind::Range { .. }, Text::Message { key, args }) => Some(format!(
                "{key}:{}",
                args.first().cloned().unwrap_or_default()
            )),
            _ => None,
        })
        .collect()
}

fn hand_made() -> Vec<u32> {
    let mut line = Line::default();
    line.level(true, 500);
    for byte in [0x48, 0x69, 0x21] {
        line.byte(byte);
    }
    line.level(true, 500);
    line.byte(0x0D);
    line.level(true, 500);
    line.0
}

#[test]
fn the_uart_decoder_is_in_the_catalogue_and_reads_a_capture_of_a_line() {
    let dir = TempDir::new("uart-host");
    let mut shell = opened(&dir, &hand_made());
    let entry = shell
        .state()
        .decoders
        .catalogue
        .iter()
        .find(|c| c.id == ID)
        .expect("the decoder is registered");
    let roles: Vec<(&str, bool)> = entry
        .signals
        .iter()
        .map(|s| (s.role.as_str(), s.required))
        .collect();
    assert_eq!(roles, [("line", true)]);

    let id = add(&mut shell, 10_000);
    poll_until(&mut shell, "the pass", idle);
    let view = shell.state().decoders.instance(id).unwrap().clone();
    assert_eq!(view.state, InstanceState::Finished);
    assert!(!view.incomplete && view.annotations > 0);

    let results = shell.decoder_results(id).unwrap().clone();
    let shown = blocks(&results);
    assert_eq!(shown.len(), 4, "{shown:?}");
    assert_eq!(
        shown
            .iter()
            .map(|s| s.split(':').nth(1).unwrap().to_owned())
            .collect::<Vec<_>>(),
        ["0x48", "0x69", "0x21", "0x0D"]
    );
    // A dot at the start of each frame and an arrow at each of the ten bits read of it (start, 8, stop).
    assert_eq!(
        results.overlays[&ChannelRef::Physical(LINE)].len(),
        4 * (1 + 10)
    );

    // One lane named after the decoder, one row, hexagon blocks.
    let plan = shell.frame_plan(ViewSize {
        pixels: 800,
        scale: 1.0,
    });
    assert_eq!(plan.lanes.len(), 1);
    assert_eq!(plan.lanes[0].name, "UART");
    assert_eq!(
        plan.lanes[0].outline,
        la_decoders::descriptor::BlockOutline::Hexagon
    );
    assert_eq!(plan.lanes[0].plan.rows.len(), 1);
    assert_eq!(plan.lanes[0].plan.rows[0].len(), 4);
}

#[test]
fn a_setup_without_the_line_waits_and_bad_options_are_refused_and_the_choice_is_saved() {
    let dir = TempDir::new("uart-host-options");
    let mut shell = opened(&dir, &hand_made());
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    assert_ne!(
        shell.state().decoders.instance(id).unwrap().state,
        InstanceState::Running
    );
    done(
        &mut shell,
        Command::SetDecoderChannel {
            id,
            role: "line".to_owned(),
            channel: Some(ChannelRef::Physical(LINE)),
        },
    );
    done(
        &mut shell,
        Command::SetDecoderOption {
            id,
            option: "baud".to_owned(),
            value: Value::Integer(10_000),
        },
    );
    poll_until(&mut shell, "the first pass", idle);
    let before = blocks(shell.decoder_results(id).unwrap());

    for (option, bad) in [
        ("baud", 0),
        ("baud", 100_000_001),
        ("data_bits", 4),
        ("data_bits", 10),
    ] {
        shell.apply(Command::SetDecoderOption {
            id,
            option: option.to_owned(),
            value: Value::Integer(bad),
        });
        assert!(shell.state().decoders.refusal.is_some(), "{option} {bad}");
    }
    assert_eq!(
        shell
            .state()
            .decoders
            .instance(id)
            .unwrap()
            .setup
            .options
            .get("baud"),
        Some(&Value::Integer(10_000))
    );

    // Reading the same line with the most significant bit first gives other values.
    done(
        &mut shell,
        Command::SetDecoderOption {
            id,
            option: "order".to_owned(),
            value: Value::Choice("msb".to_owned()),
        },
    );
    assert!(shell.state().decoders.instance(id).unwrap().outdated);
    poll_until(&mut shell, "the second pass", idle);
    let after = blocks(shell.decoder_results(id).unwrap());
    assert_ne!(after, before);
    assert!(after[0].ends_with("0x12"), "0x48 reversed: {after:?}");

    let path = dir.path().join("saved.las");
    done(&mut shell, Command::SaveSessionAs(path.clone()));
    poll_until(&mut shell, "the save", |s| s.state().operation.is_none());
    let mut reopened = Shell::new(ShellConfig::for_tests(dir.path()));
    done(&mut reopened, Command::OpenSession(path));
    poll_until(&mut reopened, "the load", |s| {
        s.state().operation.is_none() && s.state().capture.is_some() && idle(s)
    });
    let restored = reopened.state().decoders.instances[0].clone();
    assert_eq!(restored.setup.decoder, ID);
    assert_eq!(
        restored.setup.options.get("order"),
        Some(&Value::Choice("msb".to_owned()))
    );
    assert_eq!(
        blocks(reopened.decoder_results(restored.id).unwrap()),
        after
    );
}

// ---------------------------------------------------------------------------------------------
// The virtual device makes traffic that is valid for the configured decoder (spec 020, US3).
// ---------------------------------------------------------------------------------------------

const SEED: u64 = 99;

fn wait_all(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        shell.poll(Instant::now());
        if shell.state().activity == Activity::Idle && idle(shell) {
            return;
        }
        assert!(Instant::now() < deadline, "did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn capture_again(shell: &mut Shell, seed: u64, length: u64) {
    for edit in [ConfigEdit::Seed(Some(seed)), ConfigEdit::Length(length)] {
        done(shell, Command::EditConfig(edit));
    }
    let outcome = shell.apply(Command::StartCapture);
    if matches!(outcome, Outcome::NeedsDecision(_)) {
        done(shell, Command::Decide(Decision::Discard));
    } else {
        assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
    }
}

fn expected_values(shell: &Shell, id: u32, length: u64) -> Vec<String> {
    let setup = shell.state().decoders.instance(id).unwrap().setup.clone();
    la_decoders::generators::uart::expected(&setup, SEED, 1_000_000, length)
        .into_iter()
        .filter_map(|item| {
            let event = Event::from_item(&item)?;
            (event.tag == FRAME).then(|| la_decoders::decoders::uart::hex(event.value, event.bits))
        })
        .collect()
}

fn shown_values(results: &Results) -> Vec<String> {
    blocks(results)
        .into_iter()
        .filter(|b| !b.starts_with("ann-uart-break"))
        .map(|b| b.split(':').nth(1).unwrap().to_owned())
        .collect()
}

#[test]
fn a_virtual_capture_decodes_to_the_traffic_that_was_generated() {
    let dir = TempDir::new("uart-generated");
    let mut shell = finished_shell(&dir, 0b11, 2_000, 1);
    let id = add(&mut shell, 115_200);
    wait_all(&mut shell);
    let setup = shell.state().decoders.instance(id).unwrap().setup.clone();
    let slot = la_decoders::generators::uart::slot_length(&setup, 1_000_000).unwrap();
    let length = slot * 40;
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    let shown = shown_values(shell.decoder_results(id).unwrap());
    let wanted = expected_values(&shell, id, length);
    assert!(wanted.len() >= 40, "too little traffic: {}", wanted.len());
    assert_eq!(shown, wanted);
    assert!(!shell.state().decoders.instance(id).unwrap().incomplete);

    // The same seed gives the same signal and the same result; another seed another result.
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    assert_eq!(shown_values(shell.decoder_results(id).unwrap()), shown);
    capture_again(&mut shell, SEED + 1, length);
    wait_all(&mut shell);
    assert_ne!(shown_values(shell.decoder_results(id).unwrap()), shown);
    let _ = BREAK;
}

#[test]
fn two_decoders_on_two_lines_each_read_their_own_traffic() {
    let dir = TempDir::new("uart-two-lines");
    let mut shell = finished_shell(&dir, 0b1111, 2_000, 1);
    let first = add(&mut shell, 115_200);
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let second = shell.state().decoders.instances.last().unwrap().id;
    done(
        &mut shell,
        Command::SetDecoderChannel {
            id: second,
            role: "line".to_owned(),
            channel: Some(ChannelRef::Physical(3)),
        },
    );
    done(
        &mut shell,
        Command::SetDecoderOption {
            id: second,
            option: "baud".to_owned(),
            value: Value::Integer(115_200),
        },
    );
    wait_all(&mut shell);
    let setup = shell
        .state()
        .decoders
        .instance(first)
        .unwrap()
        .setup
        .clone();
    let length = la_decoders::generators::uart::slot_length(&setup, 1_000_000).unwrap() * 30;
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    for id in [first, second] {
        let shown = shown_values(shell.decoder_results(id).unwrap());
        let wanted = expected_values(&shell, id, length);
        assert!(wanted.len() >= 20, "decoder {id}: {}", wanted.len());
        assert_eq!(shown, wanted, "decoder {id}");
    }
}
