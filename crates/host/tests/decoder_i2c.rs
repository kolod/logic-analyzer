//! The I2C decoder in the host: added like any decoder, no change to the shell (spec 008, tasks
//! T014, T020, T027, T029).
//!
//! A capture of a bus is made by hand, saved as a session file and opened, so the host reads it like
//! any capture.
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
use la_decoders::decoders::i2c::ID;
use la_decoders::model::{Kind, Target, Text};
use la_decoders::run::Results;
use la_devices::{CaptureDescription, SavedDescription};
use la_host::decoders::InstanceState;
use la_host::window::ViewSize;
use la_host::{Activity, Command, ConfigEdit, Decision, Outcome, Shell, ShellConfig};
use la_session::{Control, SessionData};
use la_storage::{Capture, CaptureConfig, Limits};

const SCL: u8 = 0;
const SDA: u8 = 1;

/// A bus signal under construction: `(sda, scl)` per sample, 16 samples to a clock period.
#[derive(Default)]
struct Bus(Vec<(bool, bool)>);

impl Bus {
    fn raw(&mut self, sda: bool, scl: bool, n: usize) {
        self.0.extend(std::iter::repeat_n((sda, scl), n));
    }

    fn bit(&mut self, bit: bool) {
        self.raw(bit, false, 4);
        self.raw(bit, true, 8);
        self.raw(bit, false, 4);
    }

    fn byte(&mut self, value: u8, ack: bool) {
        for i in 0..8 {
            self.bit(value >> (7 - i) & 1 != 0);
        }
        self.bit(!ack);
    }

    fn write(&mut self, address: u8, data: &[u8]) {
        self.raw(true, true, 64);
        self.raw(false, true, 4);
        self.byte(address << 1, true);
        for value in data {
            self.byte(*value, true);
        }
        self.raw(false, false, 4);
        self.raw(false, true, 4);
        self.raw(true, true, 64);
    }

    fn words(&self) -> Vec<u32> {
        self.0
            .iter()
            .map(|(sda, scl)| (u32::from(*scl) << SCL) | (u32::from(*sda) << SDA))
            .collect()
    }
}

/// Saves a session file holding a closed capture of these words (two channels).
fn session_file(dir: &TempDir, words: &[u32]) -> PathBuf {
    session_file_recording(dir, words, 0b11)
}

/// The same, with only the channels of `mask` recorded (the others hold data but were switched off).
fn session_file_recording(dir: &TempDir, words: &[u32], mask: u32) -> PathBuf {
    let mut capture = Capture::new(CaptureConfig {
        channels: 2,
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
        device_id: "test:bus".to_owned(),
        device_name: "Test bus".to_owned(),
        simulated: false,
        seed: None,
        requested_sample_rate_hz: 1_000_000,
        sample_rate_hz: 1_000_000,
        channels: 2,
        enabled_mask: la_devices::ChannelSet::from_u32(mask),
        trigger: None,
        samples_before_trigger: 0,
        pattern: None,
        pre_trigger_samples: 0,
        started_at: std::time::SystemTime::UNIX_EPOCH,
    })
    .unwrap();
    let path = dir.path().join("bus.las");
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

fn channels(shell: &mut Shell, id: u32, scl: Option<u8>, sda: Option<u8>) {
    // One at a time through "not assigned", so two roles never share a channel on the way.
    for (role, channel) in [("scl", None), ("sda", None), ("scl", scl), ("sda", sda)] {
        done(
            shell,
            Command::SetDecoderChannel {
                id,
                role: role.to_owned(),
                channel: channel.map(ChannelRef::Physical),
            },
        );
    }
}

fn keys(results: &Results, channel: Option<u8>) -> Vec<&'static str> {
    let snapshot = match channel {
        None => &results.lane,
        Some(c) => match results.overlays.get(&ChannelRef::Physical(c)) {
            Some(s) => s,
            None => return Vec::new(),
        },
    };
    snapshot
        .window(0, u64::MAX)
        .iter()
        .filter_map(|e| match &e.annotation.text {
            Text::Message { key, .. } => Some(*key),
            Text::Literal(_) => None,
        })
        .collect()
}

#[test]
fn the_i2c_decoder_is_in_the_catalogue_and_reads_a_capture_of_a_bus() {
    let dir = TempDir::new("i2c-host");
    let mut bus = Bus::default();
    bus.write(0x50, &[0x12, 0x34]);
    bus.write(0x51, &[0x56]);
    let mut shell = opened(&dir, &bus.words());
    let entry = shell
        .state()
        .decoders
        .catalogue
        .iter()
        .find(|c| c.id == ID)
        .expect("the decoder is registered");
    let roles: Vec<&str> = entry.signals.iter().map(|s| s.role.as_str()).collect();
    assert_eq!(roles, ["sda", "scl"], "data first, then the clock");
    assert!(entry.has_generator);

    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(&mut shell, id, Some(SCL), Some(SDA));
    poll_until(&mut shell, "the pass", idle);
    let view = shell.state().decoders.instance(id).unwrap().clone();
    assert_eq!(view.state, InstanceState::Finished);
    assert!(!view.incomplete && view.annotations > 0);

    let results = shell.decoder_results(id).unwrap().clone();
    let lane = keys(&results, None);
    assert_eq!(
        lane.iter()
            .filter(|k| **k == "ann-i2c-address-write")
            .count(),
        2
    );
    assert_eq!(lane.iter().filter(|k| **k == "ann-i2c-data").count(), 3);
    assert_eq!(lane.iter().filter(|k| **k == "ann-i2c-stop").count(), 2);
    // Dots on SDA, arrows on SCL: 2 starts and 2 stops, and nine pulses for each of the 5 bytes.
    assert_eq!(keys(&results, Some(SDA)).len(), 4);
    assert_eq!(results.overlays[&ChannelRef::Physical(SCL)].len(), 45);

    // The frame plan has a lane named after the decoder and overlays on the two channels.
    let plan = shell.frame_plan(ViewSize {
        pixels: 800,
        scale: 1.0,
    });
    assert_eq!(plan.lanes.len(), 1);
    assert_eq!(plan.lanes[0].name, "I2C");
    // The lane has the two rows the decoder asks for: the parts of the packets above, whole packets
    // below.
    let rows = &plan.lanes[0].plan.rows;
    assert_eq!(rows.len(), 2);
    let shape_of = |cell: &la_decoders::lanes::Cell| match cell {
        la_decoders::lanes::Cell::Span(s) => s.style.shape,
        la_decoders::lanes::Cell::Mark(m) => m.style.shape,
    };
    assert!(
        rows[0]
            .iter()
            .all(|c| shape_of(c) == la_decoders::model::Shape::Part)
    );
    assert!(
        rows[1]
            .iter()
            .all(|c| shape_of(c) == la_decoders::model::Shape::Whole)
    );
    assert_eq!(rows[1].len(), 2);
    let overlay_channels: Vec<u8> = plan.overlays.iter().map(|o| o.channel).collect();
    assert!(overlay_channels.contains(&SCL) && overlay_channels.contains(&SDA));

    // Swapping the channels runs the decoder again and gives another, valid result.
    channels(&mut shell, id, Some(SDA), Some(SCL));
    poll_until(&mut shell, "the second pass", idle);
    let view = shell.state().decoders.instance(id).unwrap().clone();
    assert_eq!(view.state, InstanceState::Finished);
    let swapped = shell.decoder_results(id).unwrap();
    assert_ne!(keys(swapped, None), lane);
    for entry in swapped.lane.window(0, u64::MAX) {
        match entry.annotation.kind {
            Kind::Range { start, end } => assert!(start <= end),
            Kind::Point { .. } | Kind::Edge { .. } => {}
        }
        assert!(matches!(
            entry.annotation.target,
            Target::Lane | Target::Channel(_)
        ));
    }
}

// ---------------------------------------------------------------------------------------------
// The virtual device makes traffic that is valid for the configured decoder (spec 008, T020).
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

/// A shell with a small capture and an I2C decoder on channels 0 and 1, ready for the next capture.
fn shell_with_decoder(dir: &TempDir) -> (Shell, u32) {
    let mut shell = finished_shell(dir, 0b11, 2_000, 1);
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(&mut shell, id, Some(SCL), Some(SDA));
    wait_all(&mut shell);
    (shell, id)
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

/// The addresses and data bytes the decoder showed in the lane, in order: `(key, value)`.
fn decoded_bytes(shell: &Shell, id: u32) -> Vec<(String, u64)> {
    let results = shell.decoder_results(id).unwrap();
    let mut bytes: Vec<(u64, String, u64)> = results
        .lane
        .window(0, u64::MAX)
        .iter()
        .filter_map(|e| match (&e.annotation.kind, &e.annotation.text) {
            (Kind::Range { start, .. }, Text::Message { key, args })
                if key.starts_with("ann-i2c-address") || *key == "ann-i2c-data" =>
            {
                let value = u64::from_str_radix(args[0].trim_start_matches("0x"), 16).unwrap();
                let kind = if *key == "ann-i2c-data" {
                    "data"
                } else {
                    "address"
                };
                Some((*start, kind.to_owned(), value))
            }
            _ => None,
        })
        .collect();
    bytes.sort();
    bytes.into_iter().map(|(_, k, v)| (k, v)).collect()
}

fn expected_bytes(shell: &Shell, id: u32, seed: u64, length: u64) -> Vec<(String, u64)> {
    let setup = shell.state().decoders.instance(id).unwrap().setup.clone();
    la_decoders::generators::i2c::expected(&setup, seed, length)
        .into_iter()
        .filter_map(|item| {
            let la_decoders::model::Payload::Bytes(bytes) = &item.payload else {
                return None;
            };
            let kind = match bytes[0] {
                la_decoders::decoders::i2c::items::ADDRESS => "address",
                la_decoders::decoders::i2c::items::DATA => "data",
                _ => return None,
            };
            Some((
                kind.to_owned(),
                u64::from(bytes[4]) << 8 | u64::from(bytes[5]),
            ))
        })
        .collect()
}

#[test]
fn a_virtual_capture_decodes_to_the_traffic_that_was_generated() {
    let dir = TempDir::new("i2c-generated");
    let (mut shell, id) = shell_with_decoder(&dir);
    let length = 60_000;
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    let shown = decoded_bytes(&shell, id);
    let wanted = expected_bytes(&shell, id, SEED, length);
    assert!(wanted.len() > 100, "too little traffic: {}", wanted.len());
    assert_eq!(shown, wanted);
    assert!(!shell.state().decoders.instance(id).unwrap().incomplete);

    // The same seed again gives the same signal and the same result; another seed another result.
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    assert_eq!(decoded_bytes(&shell, id), shown);
    capture_again(&mut shell, SEED + 1, length);
    wait_all(&mut shell);
    assert_ne!(decoded_bytes(&shell, id), shown);
}

#[test]
fn channels_without_a_decoder_keep_the_ordinary_random_signal() {
    let dir = TempDir::new("i2c-other-channels");
    let mut shell = finished_shell(&dir, 0b1111, 5_000, 3);
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(&mut shell, id, Some(0), Some(1));
    wait_all(&mut shell);
    capture_again(&mut shell, 4, 5_000);
    wait_all(&mut shell);
    let capture = shell.state().capture.as_ref().unwrap();
    // Channels 2 and 3 were not claimed: they carry transitions of the random generator.
    for channel in [2_u8, 3] {
        let transitions = capture
            .snapshot
            .transitions(channel, 0, capture.snapshot.length())
            .unwrap()
            .count();
        assert!(transitions > 10, "channel {channel}: {transitions}");
    }
}

#[test]
fn ten_million_samples_decode_without_holding_the_interface() {
    let dir = TempDir::new("i2c-big");
    let (mut shell, id) = shell_with_decoder(&dir);
    shell.set_decoder_thread_cap(4);
    capture_again(&mut shell, 5, 10_000_000);
    let mut worst = Duration::ZERO;
    let deadline = Instant::now() + Duration::from_secs(300);
    loop {
        let t = Instant::now();
        shell.poll(Instant::now());
        worst = worst.max(t.elapsed());
        if shell.state().activity == Activity::Idle && idle(&shell) {
            break;
        }
        assert!(Instant::now() < deadline, "did not finish");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(worst < Duration::from_millis(100), "a poll took {worst:?}");
    let view = shell.state().decoders.instance(id).unwrap();
    assert_eq!(view.state, InstanceState::Finished);
    assert!(view.annotations > 100_000, "{}", view.annotations);
}

// ---------------------------------------------------------------------------------------------
// Errors on request through the generator options the application edits (spec 008, T027).
// ---------------------------------------------------------------------------------------------

/// The positions of the errors: the arrow of an unacknowledged bit that is an error (at its rising
/// edge), and the first bit of a byte that was cut short (its block begins half a period of 16
/// samples before it). The red blocks that repeat an error (the NAK block, the packet) are not
/// counted twice.
fn error_positions(shell: &Shell, id: u32) -> Vec<u64> {
    let results = shell.decoder_results(id).unwrap();
    let mut list: Vec<u64> = results.overlays[&ChannelRef::Physical(SCL)]
        .window(0, u64::MAX)
        .iter()
        .filter(|e| e.annotation.error)
        .map(|e| e.start())
        .collect();
    for entry in results.lane.window(0, u64::MAX) {
        let is_cut = matches!(
            &entry.annotation.text,
            Text::Message { key, .. } if *key == "ann-i2c-error-byte-cut"
        );
        if entry.annotation.error && is_cut {
            list.push(entry.start() + 8);
        }
    }
    list.sort_unstable();
    list
}

#[test]
fn errors_are_planted_when_the_generator_option_is_on_and_not_otherwise() {
    let dir = TempDir::new("i2c-errors");
    let (mut shell, id) = shell_with_decoder(&dir);
    // Whole frames, so that no byte is cut by the end.
    let frame = la_decoders::generators::i2c::Params::from_setup(
        &shell.state().decoders.instance(id).unwrap().setup,
        SEED,
    )
    .unwrap()
    .frame_length();
    let length = frame * 80;
    // The same command the application sends when the checkbox and the rate field are used.
    let mut setup = shell.state().decoders.instance(id).unwrap().setup.clone();
    setup.generator.insert("errors".to_owned(), 1);
    setup.generator.insert("error_rate".to_owned(), 3);
    done(&mut shell, Command::ConfigureDecoder { id, setup });
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    let setup = shell.state().decoders.instance(id).unwrap().setup.clone();
    let mut planted: Vec<u64> = la_decoders::generators::i2c::expected_errors(&setup, SEED, length)
        .iter()
        .map(la_decoders::generators::i2c::PlantedError::position)
        .collect();
    planted.sort_unstable();
    assert!(planted.len() > 10, "{}", planted.len());
    assert_eq!(error_positions(&shell, id), planted);

    // With the option off there are no errors.
    let mut setup = setup;
    setup.generator.insert("errors".to_owned(), 0);
    done(&mut shell, Command::ConfigureDecoder { id, setup });
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    assert!(error_positions(&shell, id).is_empty());
}

// ---------------------------------------------------------------------------------------------
// The options: a change runs the decoder again, the choice is saved with the session (T029).
// ---------------------------------------------------------------------------------------------

fn address_texts(shell: &Shell, id: u32) -> Vec<String> {
    let results = shell.decoder_results(id).unwrap();
    let mut texts: Vec<String> = results
        .lane
        .window(0, u64::MAX)
        .iter()
        .filter_map(|e| match &e.annotation.text {
            Text::Message { key, args } if key.starts_with("ann-i2c-address") => {
                Some(args[0].clone())
            }
            _ => None,
        })
        .collect();
    texts.sort();
    texts
}

#[test]
fn changing_the_address_notation_runs_the_decoder_again_and_is_saved_with_the_session() {
    let dir = TempDir::new("i2c-options");
    let mut bus = Bus::default();
    bus.write(0x50, &[0x12, 0x34]);
    bus.write(0x51, &[0x56]);
    let mut shell = opened(&dir, &bus.words());
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(&mut shell, id, Some(SCL), Some(SDA));
    poll_until(&mut shell, "the pass", idle);
    assert_eq!(address_texts(&shell, id), ["0x50", "0x51"]);

    done(
        &mut shell,
        Command::SetDecoderOption {
            id,
            option: "address".to_owned(),
            value: la_decoders::setup::Value::Choice("addr8".to_owned()),
        },
    );
    // Right away the old results are still there, flagged outdated, and a pass runs.
    let view = shell.state().decoders.instance(id).unwrap().clone();
    assert!(view.outdated);
    assert_eq!(address_texts(&shell, id), ["0x50", "0x51"]);
    poll_until(&mut shell, "the second pass", idle);
    assert!(!shell.state().decoders.instance(id).unwrap().outdated);
    assert_eq!(address_texts(&shell, id), ["0xA0", "0xA2"]);

    // The choice comes back when the session is saved and opened.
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
        restored.setup.options.get("address"),
        Some(&la_decoders::setup::Value::Choice("addr8".to_owned()))
    );
    assert_eq!(address_texts(&reopened, restored.id), ["0xA0", "0xA2"]);
}

// ---------------------------------------------------------------------------------------------
// A decoder stacked on I2C receives its items; the rules of stacking are those of feature 007 (T033).
// ---------------------------------------------------------------------------------------------

#[test]
fn a_decoder_stacked_on_i2c_reads_its_items_and_removing_i2c_asks_first() {
    let dir = TempDir::new("i2c-stack");
    let (mut shell, id) = shell_with_decoder(&dir);
    for (descriptor, create) in la_decoders::testing::fixtures() {
        if descriptor.id == la_decoders::testing::I2C_READER.id {
            shell.register_decoder(descriptor, create).unwrap();
        }
    }
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: la_decoders::testing::I2C_READER.id.to_owned(),
        },
    );
    let upper = shell.state().decoders.instances[1].id;
    done(
        &mut shell,
        Command::StackDecoder {
            id: upper,
            source: la_decoders::setup::Source::Instance(id),
        },
    );
    let length = 1_008 * 30; // whole frames of the default setup
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    let setup = shell.state().decoders.instance(id).unwrap().setup.clone();
    let wanted = la_decoders::generators::i2c::expected(&setup, SEED, length);
    assert!(wanted.len() > 100);
    // One annotation for every item the I2C decoder produced.
    let results = shell.decoder_results(upper).unwrap();
    assert_eq!(results.lane.len(), wanted.len());
    assert_eq!(
        shell.state().decoders.instance(upper).unwrap().state,
        InstanceState::Finished
    );

    // Removing the decoder below asks first, as for any stack.
    let outcome = shell.apply(Command::RemoveDecoder(id));
    assert_eq!(
        outcome,
        Outcome::NeedsDecision(la_host::Guarded::RemoveDecoder(id))
    );
    done(&mut shell, Command::Decide(Decision::Discard));
    assert!(shell.state().decoders.instances.is_empty());
}

/// FR-026: a decoder whose channel was not recorded does not run, and the shell can tell which
/// channels are recorded (the lists of the panel offer only those).
#[test]
fn a_decoder_on_a_channel_that_is_not_recorded_does_not_run() {
    let dir = TempDir::new("i2c-unrecorded");
    let mut bus = Bus::default();
    bus.write(0x2A, &[0x11]);
    let path = session_file_recording(&dir, &bus.words(), 0b01);
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    done(&mut shell, Command::OpenSession(path));
    poll_until(&mut shell, "the load", |s| {
        s.state().operation.is_none() && s.state().capture.is_some()
    });
    assert_eq!(Shell::recorded_channels(shell.state()), Some(vec![0]));
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(&mut shell, id, Some(SCL), Some(SDA));
    let instance = shell.state().decoders.instance(id).unwrap();
    assert!(!Shell::channels_are_recorded(
        shell.state(),
        &instance.setup
    ));
    assert!(
        !instance.ready,
        "a decoder on a channel that is not recorded must wait"
    );
}

/// The text of a block has a short form: the same message without `-long`.
#[test]
fn a_long_text_has_a_short_form_and_other_texts_have_none() {
    use la_decoders::model::Text;
    use la_host::decoders::{annotation_text, annotation_text_short};
    let localizer = la_i18n::Localizer::new(la_i18n::Language::En);
    let long = Text::Message {
        key: "ann-i2c-transaction-write-long",
        args: vec!["0x50".to_owned(), "0x12 0x34".to_owned()],
    };
    // The formatter wraps each argument in invisible isolating marks.
    let plain = |text: String| -> String {
        text.chars()
            .filter(|c| !('\u{2066}'..='\u{2069}').contains(c))
            .collect()
    };
    assert_eq!(
        plain(annotation_text(&localizer, &long)),
        "Write to 0x50: 0x12 0x34"
    );
    assert_eq!(
        annotation_text_short(&localizer, &long)
            .map(plain)
            .as_deref(),
        Some("Write to 0x50")
    );
    let plain = Text::Message {
        key: "ann-i2c-transaction-read",
        args: vec!["0x50".to_owned()],
    };
    assert_eq!(annotation_text_short(&localizer, &plain), None);
    assert_eq!(
        annotation_text_short(&localizer, &Text::Literal("x".into())),
        None
    );
}
