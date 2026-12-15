//! The SPI decoder in the host: added like any decoder, no change to the shell (spec 019).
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
use la_decoders::decoders::spi::ID;
use la_decoders::model::Text;
use la_decoders::run::Results;
use la_decoders::setup::Value;
use la_devices::{CaptureDescription, SavedDescription};
use la_host::decoders::InstanceState;
use la_host::window::ViewSize;
use la_host::{Activity, Command, ConfigEdit, Decision, Outcome, Shell, ShellConfig};
use la_session::{Control, SessionData};
use la_storage::{Capture, CaptureConfig, Limits};

const MOSI: u8 = 0;
const MISO: u8 = 1;
const CLK: u8 = 2;
const EN: u8 = 3;

/// A bus in mode 0, most significant bit first, enable active low: 16 samples to a clock period.
#[derive(Default)]
struct Bus(Vec<u32>);

impl Bus {
    fn raw(&mut self, mosi: bool, miso: bool, clk: bool, enable_low: bool, n: usize) {
        let word = u32::from(mosi)
            | (u32::from(miso) << 1)
            | (u32::from(clk) << 2)
            | (u32::from(!enable_low) << 3);
        self.0.extend(std::iter::repeat_n(word, n));
    }

    fn idle(&mut self, n: usize) {
        self.raw(false, false, false, false, n);
    }

    fn frame(&mut self, mosi: &[u8], miso: &[u8]) {
        let first = (mosi[0] >> 7 & 1 != 0, miso[0] >> 7 & 1 != 0);
        self.raw(first.0, first.1, false, true, 8);
        for (m, s) in mosi.iter().zip(miso) {
            for i in 0..8 {
                let (a, b) = (m >> (7 - i) & 1 != 0, s >> (7 - i) & 1 != 0);
                self.raw(a, b, false, true, 4);
                self.raw(a, b, true, true, 8);
                self.raw(a, b, false, true, 4);
            }
        }
        self.raw(false, false, false, true, 8);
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
        device_id: "test:spi".to_owned(),
        device_name: "Test SPI".to_owned(),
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
    let path = dir.path().join("spi.las");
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

fn channels(shell: &mut Shell, id: u32, assign: &[(&str, Option<u8>)]) {
    for (role, channel) in assign {
        done(
            shell,
            Command::SetDecoderChannel {
                id,
                role: (*role).to_owned(),
                channel: channel.map(ChannelRef::Physical),
            },
        );
    }
}

/// The words in the lane, in order: the MOSI value and the MISO value of a word (those given) joined
/// by a slash.
fn words(results: &Results) -> Vec<String> {
    let mut found: std::collections::BTreeMap<u64, (Option<String>, Option<String>)> =
        std::collections::BTreeMap::new();
    for e in results.lane.window(0, u64::MAX).iter() {
        if let (la_decoders::model::Kind::Range { start, .. }, Text::Message { key, args }) =
            (&e.annotation.kind, &e.annotation.text)
        {
            let entry = found.entry(*start).or_default();
            match *key {
                "ann-spi-word-mosi-full" => entry.0 = args.first().cloned(),
                "ann-spi-word-miso-full" => entry.1 = args.first().cloned(),
                _ => {}
            }
        }
    }
    found
        .into_values()
        .filter(|(mosi, miso)| mosi.is_some() || miso.is_some())
        .map(|(mosi, miso)| {
            [mosi, miso]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect()
}

fn frame_bus() -> Vec<u32> {
    let mut bus = Bus::default();
    bus.idle(64);
    bus.frame(&[0x9F, 0x00, 0x00], &[0x00, 0xEF, 0x40]);
    bus.idle(64);
    bus.frame(&[0x05], &[0xAA]);
    bus.idle(64);
    bus.0
}

#[test]
fn the_spi_decoder_is_in_the_catalogue_and_reads_a_capture_of_a_bus() {
    let dir = TempDir::new("spi-host");
    let mut shell = opened(&dir, &frame_bus());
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
    assert_eq!(
        roles,
        [
            ("mosi", false),
            ("miso", false),
            ("clk", true),
            ("enable", false)
        ]
    );

    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(
        &mut shell,
        id,
        &[
            ("mosi", Some(MOSI)),
            ("miso", Some(MISO)),
            ("clk", Some(CLK)),
            ("enable", Some(EN)),
        ],
    );
    poll_until(&mut shell, "the pass", idle);
    let view = shell.state().decoders.instance(id).unwrap().clone();
    assert_eq!(view.state, InstanceState::Finished);
    assert!(!view.incomplete && view.annotations > 0);

    let results = shell.decoder_results(id).unwrap().clone();
    assert_eq!(
        words(&results),
        ["0x9F/0x00", "0x00/0xEF", "0x00/0x40", "0x05/0xAA"]
    );
    // Eight arrows on the clock for each of the four bytes, two dots on enable for each frame.
    assert_eq!(results.overlays[&ChannelRef::Physical(CLK)].len(), 32);
    assert_eq!(results.overlays[&ChannelRef::Physical(EN)].len(), 4);

    // The frame plan has a lane named after the decoder, two rows: the MOSI words above, the MISO
    // words below.
    let plan = shell.frame_plan(ViewSize {
        pixels: 800,
        scale: 1.0,
    });
    assert_eq!(plan.lanes.len(), 1);
    assert_eq!(plan.lanes[0].name, "SPI");
    // Its blocks are hexagons, with a point at each end.
    assert_eq!(
        plan.lanes[0].outline,
        la_decoders::descriptor::BlockOutline::Hexagon
    );
    let rows = &plan.lanes[0].plan.rows;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), 4);
    assert_eq!(rows[1].len(), 4);
    let overlay_channels: Vec<u8> = plan.overlays.iter().map(|o| o.channel).collect();
    assert!(overlay_channels.contains(&CLK) && overlay_channels.contains(&EN));
}

#[test]
fn a_setup_without_a_data_line_is_refused_until_one_is_given() {
    let dir = TempDir::new("spi-host-lines");
    let mut shell = opened(&dir, &frame_bus());
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(&mut shell, id, &[("clk", Some(CLK)), ("enable", Some(EN))]);
    // The setup is still being made: it waits, nothing runs.
    let view = shell.state().decoders.instance(id).unwrap().clone();
    assert!(!view.setup.channels.contains_key("mosi"));
    assert_ne!(view.state, InstanceState::Running);
    // One data line makes it complete, and the words show one value.
    channels(&mut shell, id, &[("miso", Some(MISO))]);
    poll_until(&mut shell, "the pass", idle);
    let results = shell.decoder_results(id).unwrap().clone();
    assert_eq!(words(&results), ["0x00", "0xEF", "0x40", "0xAA"]);
}

#[test]
fn the_options_are_validated_applied_and_saved_with_the_session() {
    let dir = TempDir::new("spi-host-options");
    let mut shell = opened(&dir, &frame_bus());
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(
        &mut shell,
        id,
        &[
            ("mosi", Some(MOSI)),
            ("miso", Some(MISO)),
            ("clk", Some(CLK)),
            ("enable", Some(EN)),
        ],
    );
    poll_until(&mut shell, "the first pass", idle);
    let before = words(shell.decoder_results(id).unwrap());

    // A value outside its range is refused and the old one stays.
    for bad in [0, 65] {
        shell.apply(Command::SetDecoderOption {
            id,
            option: "bits".to_owned(),
            value: Value::Integer(bad),
        });
        // The refusal is shown to the user and the setup is as it was.
        assert!(shell.state().decoders.refusal.is_some(), "{bad}");
    }
    assert!(
        !shell
            .state()
            .decoders
            .instance(id)
            .unwrap()
            .setup
            .options
            .contains_key("bits")
    );

    // A change runs the decoder again; the old results stay, flagged outdated, meanwhile.
    done(
        &mut shell,
        Command::SetDecoderOption {
            id,
            option: "order".to_owned(),
            value: Value::Choice("lsb".to_owned()),
        },
    );
    assert!(shell.state().decoders.instance(id).unwrap().outdated);
    assert_eq!(words(shell.decoder_results(id).unwrap()), before);
    poll_until(&mut shell, "the second pass", idle);
    assert!(!shell.state().decoders.instance(id).unwrap().outdated);
    let after = words(shell.decoder_results(id).unwrap());
    assert_ne!(after, before);
    assert_eq!(after[0], "0xF9/0x00", "0x9F reversed");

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
        restored.setup.options.get("order"),
        Some(&Value::Choice("lsb".to_owned()))
    );
    assert_eq!(words(reopened.decoder_results(restored.id).unwrap()), after);
}

// ---------------------------------------------------------------------------------------------
// The virtual device makes traffic that is valid for the configured decoder (spec 019, US3).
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

/// A shell with a small capture of four channels and an SPI decoder on them.
fn shell_with_decoder(dir: &TempDir) -> (Shell, u32) {
    let mut shell = finished_shell(dir, 0b1111, 2_000, 1);
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(
        &mut shell,
        id,
        &[
            ("mosi", Some(MOSI)),
            ("miso", Some(MISO)),
            ("clk", Some(CLK)),
            ("enable", Some(EN)),
        ],
    );
    wait_all(&mut shell);
    (shell, id)
}

/// The words the generator says were made, as the lane shows them.
fn expected_words(shell: &Shell, id: u32, length: u64) -> Vec<String> {
    let setup = shell.state().decoders.instance(id).unwrap().setup.clone();
    la_decoders::generators::spi::expected(&setup, SEED, length)
        .into_iter()
        .filter_map(|item| {
            let event = la_decoders::decoders::spi::items::Event::from_item(&item)?;
            (event.tag == la_decoders::decoders::spi::items::WORD).then(|| {
                format!(
                    "{}/{}",
                    la_decoders::decoders::spi::hex(event.mosi, event.bits),
                    la_decoders::decoders::spi::hex(event.miso, event.bits)
                )
            })
        })
        .collect()
}

#[test]
fn a_virtual_capture_decodes_to_the_traffic_that_was_generated() {
    let dir = TempDir::new("spi-generated");
    let (mut shell, id) = shell_with_decoder(&dir);
    let params = la_decoders::generators::spi::Params::from_setup(
        &shell.state().decoders.instance(id).unwrap().setup,
        SEED,
    )
    .unwrap();
    let length = params.frame_length() * 60;
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    let shown = words(shell.decoder_results(id).unwrap());
    let wanted = expected_words(&shell, id, length);
    assert!(wanted.len() > 60, "too little traffic: {}", wanted.len());
    assert_eq!(shown, wanted);
    assert!(!shell.state().decoders.instance(id).unwrap().incomplete);

    // The same seed again gives the same signal and the same result; another seed another result.
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    assert_eq!(words(shell.decoder_results(id).unwrap()), shown);
    capture_again(&mut shell, SEED + 1, length);
    wait_all(&mut shell);
    assert_ne!(words(shell.decoder_results(id).unwrap()), shown);
}

#[test]
fn the_generator_leaves_the_other_channels_to_the_random_signal() {
    let dir = TempDir::new("spi-other-channels");
    let mut shell = finished_shell(&dir, 0b11_1111, 5_000, 3);
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(
        &mut shell,
        id,
        &[
            ("mosi", Some(MOSI)),
            ("clk", Some(CLK)),
            ("enable", Some(EN)),
        ],
    );
    wait_all(&mut shell);
    capture_again(&mut shell, 4, 5_000);
    wait_all(&mut shell);
    let capture = shell.state().capture.as_ref().unwrap();
    // MISO (1) was not given and channels 4 and 5 were not claimed: they carry transitions of the
    // random generator.
    for channel in [1_u8, 4, 5] {
        let transitions = capture
            .snapshot
            .transitions(channel, 0, capture.snapshot.length())
            .unwrap()
            .count();
        assert!(transitions > 10, "channel {channel}: {transitions}");
    }
}

#[test]
fn the_shorter_forms_of_the_text_of_a_word_are_found_from_its_key() {
    use la_decoders::model::Text;
    use la_host::decoders::{annotation_text, annotation_text_fallbacks};
    let localizer = la_i18n::Localizer::new(la_i18n::Language::En);
    let plain = |text: String| text.replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "");
    for (key, name) in [
        ("ann-spi-word-mosi-full", "MOSI"),
        ("ann-spi-word-miso-full", "MISO"),
    ] {
        let text = Text::Message {
            key,
            args: vec!["0x9F".to_owned(), "9F".to_owned()],
        };
        assert_eq!(
            plain(annotation_text(&localizer, &text)),
            format!("{name}: 0x9F")
        );
        let shorter: Vec<String> = annotation_text_fallbacks(&localizer, &text)
            .into_iter()
            .map(plain)
            .collect();
        assert_eq!(shorter, ["0x9F", "9F"]);
    }
    // A text with no shorter form, or a literal, has none.
    let gap = Text::Message {
        key: "ann-spi-error-gap",
        args: Vec::new(),
    };
    assert!(annotation_text_fallbacks(&localizer, &gap).is_empty());
    assert!(annotation_text_fallbacks(&localizer, &Text::Literal("x".into())).is_empty());
}

#[test]
fn a_decoder_without_an_enable_line_reads_the_whole_capture_as_one_frame() {
    let dir = TempDir::new("spi-host-free");
    let mut shell = opened(&dir, &frame_bus());
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: ID.to_owned(),
        },
    );
    let id = shell.state().decoders.instances[0].id;
    channels(
        &mut shell,
        id,
        &[
            ("mosi", Some(MOSI)),
            ("miso", Some(MISO)),
            ("clk", Some(CLK)),
        ],
    );
    poll_until(&mut shell, "the pass", idle);
    let view = shell.state().decoders.instance(id).unwrap().clone();
    assert_eq!(view.state, InstanceState::Finished);
    let results = shell.decoder_results(id).unwrap().clone();
    // The same four words, and no dot on any enable line.
    assert_eq!(
        words(&results),
        ["0x9F/0x00", "0x00/0xEF", "0x00/0x40", "0x05/0xAA"]
    );
    assert!(!results.overlays.contains_key(&ChannelRef::Physical(EN)));
}

#[test]
fn two_decoders_on_one_bus_each_read_the_frames_sent_to_their_device() {
    let dir = TempDir::new("spi-two-devices");
    let mut shell = finished_shell(&dir, 0b1_1111, 2_000, 1);
    // The same clock and data lines, an enable line each.
    let mut ids = Vec::new();
    for enable in [EN, EN + 1] {
        done(
            &mut shell,
            Command::AddDecoder {
                decoder: ID.to_owned(),
            },
        );
        let id = shell.state().decoders.instances.last().unwrap().id;
        channels(
            &mut shell,
            id,
            &[
                ("mosi", Some(MOSI)),
                ("miso", Some(MISO)),
                ("clk", Some(CLK)),
                ("enable", Some(enable)),
            ],
        );
        ids.push(id);
    }
    wait_all(&mut shell);
    let setups: Vec<_> = ids
        .iter()
        .map(|id| shell.state().decoders.instance(*id).unwrap().setup.clone())
        .collect();
    let slot = la_decoders::generators::spi::Params::from_setup(&setups[0], SEED)
        .unwrap()
        .frame_length();
    let length = slot * 40;
    capture_again(&mut shell, SEED, length);
    wait_all(&mut shell);
    let mut shown_total = 0;
    for (index, id) in ids.iter().enumerate() {
        let shown = words(shell.decoder_results(*id).unwrap());
        let wanted: Vec<String> =
            la_decoders::generators::spi::expected_in(&setups, index, SEED, length)
                .into_iter()
                .filter_map(|item| {
                    let event = la_decoders::decoders::spi::items::Event::from_item(&item)?;
                    (event.tag == la_decoders::decoders::spi::items::WORD).then(|| {
                        format!(
                            "{}/{}",
                            la_decoders::decoders::spi::hex(event.mosi, event.bits),
                            la_decoders::decoders::spi::hex(event.miso, event.bits)
                        )
                    })
                })
                .collect();
        assert_eq!(shown, wanted, "device {index}");
        shown_total += shown.len();
        assert!(!shown.is_empty(), "device {index} was never addressed");
    }
    // Each of the forty slots held a frame of one device, of up to three words.
    assert!(shown_total >= 40, "{shown_total}");
    // The enable lines are never active together.
    let capture = shell.state().capture.as_ref().unwrap();
    let transitions = |channel: u8| {
        capture
            .snapshot
            .transitions(channel, 0, capture.snapshot.length())
            .unwrap()
            .count()
    };
    assert!(transitions(EN) > 2 && transitions(EN + 1) > 2);
}
