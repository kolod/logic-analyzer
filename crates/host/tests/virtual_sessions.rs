//! The `VLAN` section: the shown virtual lanes saved with a session (spec 027, T044-T045,
//! `contracts/vlan-section.md`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::cast_possible_truncation,
    clippy::field_reassign_with_default
)]

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::{Lcg, TempDir, finished_shell, wait_operation};
use la_decoders::ChannelRef;
use la_decoders::decoders::pcf8574;
use la_decoders::setup::Source;
use la_decoders::testing;
use la_host::decoders::InstanceState;
use la_host::notices::NoticeContent;
use la_host::presentation::{Colour, LaneEdit, MAX_HEIGHT, Presentation, VirtualLane};
use la_host::vlan_section::{Decoded, decode, encode};
use la_host::{Command, Outcome, Shell, ShellConfig};
use la_session::{Control, LoadLimits, Section, SectionTag, SessionData};

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}

fn register(shell: &mut Shell) {
    for (descriptor, create) in testing::fixtures() {
        shell.register_decoder(descriptor, create).unwrap();
    }
}

fn settle(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        shell.poll(Instant::now());
        let busy = shell.state().decoders.instances.iter().any(|i| {
            i.state == InstanceState::Running || (i.state == InstanceState::Waiting && i.ready)
        });
        if !busy && shell.state().operation.is_none() {
            return;
        }
        assert!(Instant::now() < deadline, "did not settle");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn virt(instance: u32, channel: u8) -> ChannelRef {
    ChannelRef::Virtual { instance, channel }
}

/// I2C on channels 0 and 1 with the expander stacked on it: (shell, expander).
fn expander(dir: &TempDir) -> (Shell, u32) {
    let mut shell = finished_shell(dir, 0b1111, 10_000, 3);
    register(&mut shell);
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: "i2c".into(),
        },
    );
    let i2c = shell.state().decoders.instances[0].id;
    for (role, channel) in [("scl", 0), ("sda", 1)] {
        done(
            &mut shell,
            Command::SetDecoderChannel {
                id: i2c,
                role: role.into(),
                channel: Some(ChannelRef::Physical(channel)),
            },
        );
    }
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: pcf8574::ID.into(),
        },
    );
    let expander = shell.state().decoders.instances[1].id;
    done(
        &mut shell,
        Command::StackDecoder {
            id: expander,
            source: Source::Instance(i2c),
        },
    );
    settle(&mut shell);
    (shell, expander)
}

fn show(shell: &mut Shell, id: u32, channel: u8) {
    done(
        shell,
        Command::ShowVirtualChannel {
            id,
            channel,
            shown: true,
        },
    );
}

fn edit(shell: &mut Shell, channel: ChannelRef, edit: LaneEdit) {
    done(shell, Command::EditVirtualLane { channel, edit });
}

fn save(shell: &mut Shell, path: &Path) {
    done(shell, Command::SaveSessionAs(path.to_path_buf()));
    wait_operation(shell);
}

fn open(dir: &TempDir, path: &Path) -> Shell {
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    register(&mut shell);
    done(&mut shell, Command::OpenSession(path.to_path_buf()));
    wait_operation(&mut shell);
    settle(&mut shell);
    shell
}

fn codes(shell: &Shell) -> Vec<String> {
    shell
        .state()
        .notices
        .iter()
        .map(|n| match &n.content {
            NoticeContent::Error { code, .. } => code.clone(),
            NoticeContent::Info { key, .. } => (*key).to_owned(),
        })
        .collect()
}

/// The payload of the `VLAN` section of a file, if it has one.
fn vlan(path: &Path) -> Option<Vec<u8>> {
    let session = la_session::load_blocking(path, &LoadLimits::default(), &Control::new()).unwrap();
    session
        .extras()
        .iter()
        .find(|s| s.tag.as_str() == "VLAN")
        .map(|s| s.payload.clone())
}

/// Writes a file like `source` with this `VLAN` payload instead of its own.
fn with_vlan(source: &Path, target: &Path, payload: Vec<u8>) {
    let session =
        la_session::load_blocking(source, &LoadLimits::default(), &Control::new()).unwrap();
    let mut data = SessionData::new(session.description().clone(), session.snapshot());
    for section in session.extras() {
        if section.tag.as_str() != "VLAN" {
            data = data.with_section(section.clone()).unwrap();
        }
    }
    data = data
        .with_section(Section {
            tag: SectionTag::new("VLAN").unwrap(),
            critical: false,
            payload,
        })
        .unwrap();
    la_session::save_blocking(target, &data, &Control::new()).unwrap();
}

/// A saved expander with P2 and P5 shown and P5 styled: (dir, file, expander).
fn saved_expander(name: &str) -> (TempDir, std::path::PathBuf, u32) {
    let dir = TempDir::new(name);
    let (mut shell, expander) = expander(&dir);
    show(&mut shell, expander, 5);
    show(&mut shell, expander, 2);
    let p5 = virt(expander, 5);
    edit(&mut shell, p5, LaneEdit::Rename("CS".into()));
    edit(&mut shell, p5, LaneEdit::Colour(Colour::Rgb(10, 200, 30)));
    edit(&mut shell, p5, LaneEdit::Height(MAX_HEIGHT));
    let path = dir.path().join("a.lasession");
    save(&mut shell, &path);
    (dir, path, expander)
}

// ---- sessions ----------------------------------------------------------------------------

#[test]
fn shown_lanes_come_back_with_their_names_colours_heights_and_places() {
    let dir = TempDir::new("vsess-round");
    let (mut shell, expander) = expander(&dir);
    show(&mut shell, expander, 5);
    show(&mut shell, expander, 2);
    let (p2, p5) = (virt(expander, 2), virt(expander, 5));
    edit(&mut shell, p5, LaneEdit::Rename("CS".into()));
    edit(&mut shell, p5, LaneEdit::Colour(Colour::Rgb(10, 200, 30)));
    edit(&mut shell, p5, LaneEdit::Height(MAX_HEIGHT));
    edit(&mut shell, p2, LaneEdit::Visible(false));
    done(&mut shell, Command::MoveLane { from: 6, to: 0 });
    let before = shell.state().presentation.virtual_lanes.clone();
    assert_eq!(before.len(), 2);
    let path = dir.path().join("a.lasession");
    save(&mut shell, &path);
    let payload = vlan(&path).expect("a VLAN section");

    let mut reopened = open(&dir, &path);
    assert_eq!(reopened.state().presentation.virtual_lanes, before);
    assert!(
        !codes(&reopened).iter().any(|c| c.contains("virtual")),
        "{:?}",
        codes(&reopened)
    );
    // Canonical: saved again, the same bytes.
    let again = dir.path().join("b.lasession");
    save(&mut reopened, &again);
    assert_eq!(vlan(&again), Some(payload));
}

#[test]
fn no_shown_lane_writes_no_section() {
    let dir = TempDir::new("vsess-none");
    let (mut shell, _) = expander(&dir);
    let path = dir.path().join("a.lasession");
    save(&mut shell, &path);
    assert_eq!(vlan(&path), None);
}

#[test]
fn a_malformed_section_is_dropped_with_a_warning_and_the_file_opens() {
    let (dir, path, _) = saved_expander("vsess-bad");
    for (n, payload) in [
        vec![],
        vec![1],
        vec![1, 0],
        vec![0, 1, 2, 0, 1, 0, 0, 0, 0],
        vec![1, 1, 2, 0, 0x04, 0, 0, 0, 0],
        vec![1, 1, 2, 0, 1, 0, 0, 0, 0, 0xff],
    ]
    .into_iter()
    .enumerate()
    {
        let bad = dir.path().join(format!("bad{n}.lasession"));
        with_vlan(&path, &bad, payload);
        let mut shell = open(&dir, &bad);
        assert!(shell.state().capture.is_some(), "the capture opens");
        assert_eq!(shell.state().decoders.instances.len(), 2, "DECO is kept");
        assert!(shell.state().presentation.virtual_lanes.is_empty());
        assert!(
            codes(&shell).contains(&"host.virtual_lanes_invalid".to_owned()),
            "{:?}",
            codes(&shell)
        );
        // Not written back.
        let saved = dir.path().join(format!("saved{n}.lasession"));
        save(&mut shell, &saved);
        assert_eq!(vlan(&saved), None);
    }
}

#[test]
fn entries_of_unknown_instances_or_channels_are_dropped_with_one_warning() {
    let (dir, path, expander) = saved_expander("vsess-unknown");
    let lane = |channel| VirtualLane {
        channel,
        name: String::new(),
        colour: Colour::Palette(1),
        visible: true,
        height: 0,
        slot: 4,
    };
    let mut presentation = Presentation::default();
    presentation.virtual_lanes = vec![
        lane(virt(expander, 3)),
        lane(virt(999, 0)),
        lane(virt(expander, 8)),
        lane(virt(expander, 31)),
    ];
    let payload = encode(&presentation).unwrap();
    let odd = dir.path().join("odd.lasession");
    with_vlan(&path, &odd, payload);
    let shell = open(&dir, &odd);
    let kept: Vec<ChannelRef> = shell
        .state()
        .presentation
        .virtual_lanes
        .iter()
        .map(|l| l.channel)
        .collect();
    assert_eq!(kept, vec![virt(expander, 3)]);
    let dropped: Vec<_> = shell
        .state()
        .notices
        .iter()
        .filter_map(|n| match &n.content {
            NoticeContent::Info {
                key: "notice-virtual-lanes-dropped",
                text,
            } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(dropped, vec![Some("3".to_owned())]);
}

#[test]
fn a_newer_version_is_kept_and_written_back() {
    let (dir, path, _) = saved_expander("vsess-newer");
    let payload = vec![2, 9, 9, 9];
    let newer = dir.path().join("newer.lasession");
    with_vlan(&path, &newer, payload.clone());
    let mut shell = open(&dir, &newer);
    assert!(shell.state().presentation.virtual_lanes.is_empty());
    assert!(codes(&shell).contains(&"notice-virtual-lanes-newer".to_owned()));
    assert!(!codes(&shell).contains(&"host.virtual_lanes_invalid".to_owned()));
    let saved = dir.path().join("saved.lasession");
    save(&mut shell, &saved);
    assert_eq!(vlan(&saved), Some(payload), "kept untouched");
}

// ---- the payload -------------------------------------------------------------------------

fn lane(instance: u32, channel: u8) -> VirtualLane {
    VirtualLane {
        channel: virt(instance, channel),
        name: String::new(),
        colour: Colour::Palette(0),
        visible: true,
        height: 0,
        slot: 0,
    }
}

#[test]
fn the_payload_has_the_layout_of_the_contract() {
    let mut presentation = Presentation::default();
    presentation.virtual_lanes = vec![
        VirtualLane {
            name: "CS".into(),
            colour: Colour::Rgb(1, 2, 3),
            height: 200,
            slot: 300,
            ..lane(300, 7)
        },
        VirtualLane {
            visible: false,
            colour: Colour::Palette(5),
            ..lane(2, 0)
        },
    ];
    let payload = encode(&presentation).unwrap();
    assert_eq!(
        payload,
        vec![
            1, 2, // version, count
            0xac, 0x02, 7, 0b11, 1, 2, 3, 2, b'C', b'S', 0xc8, 0x01, 0xac, 0x02, // first
            2, 0, 0b00, 5, 0, 0, 0, // second
        ]
    );
    assert_eq!(
        decode(&payload).unwrap(),
        Decoded::Lanes(presentation.virtual_lanes)
    );
    assert_eq!(encode(&Presentation::default()), None);
}

#[test]
fn what_is_not_canonical_is_refused() {
    let good = vec![1, 1, 2, 0, 1, 0, 0, 0, 0];
    assert_eq!(decode(&good).unwrap(), Decoded::Lanes(vec![lane(2, 0)]));
    for bad in [
        vec![1, 0],                                           // no lane
        vec![1, 0x81, 0x00, 2, 0, 1, 0, 0, 0, 0],             // an overlong count
        vec![1, 1, 2, 32, 1, 0, 0, 0, 0],                     // channel 32
        vec![1, 1, 2, 0, 0x05, 0, 0, 0, 0],                   // an unknown flag
        vec![1, 1, 2, 0, 1, 16, 0, 0, 0],                     // palette 16
        vec![1, 1, 2, 0, 1, 0, 1, 0xff, 0, 0],                // a name that is not UTF-8
        vec![1, 1, 2, 0, 1, 0, 2, b' ', b'a', 0, 0],          // a name that is not sanitized
        vec![1, 1, 2, 0, 1, 0, 0, 23, 0],                     // a height under the least
        vec![1, 1, 2, 0, 1, 0, 0, 0xf1, 0x01, 0],             // a height over the most
        vec![1, 1, 2, 0, 1, 0, 0, 0, 0x80, 0x80, 4],          // a slot over u16
        vec![1, 2, 2, 0, 1, 0, 0, 0, 0, 2, 0, 1, 0, 0, 0, 0], // a repeated lane
        vec![1, 1, 2, 0, 1, 0, 0, 0],                         // too short
    ] {
        assert!(decode(&bad).is_err(), "{bad:?}");
    }
    let mut many = vec![1, 0x81, 0x02];
    for n in 0..257_u32 {
        let mut entry = Vec::new();
        entry.push((n & 0x7f) as u8 | if n >= 128 { 0x80 } else { 0 });
        if n >= 128 {
            entry.push((n >> 7) as u8);
        }
        entry.extend_from_slice(&[0, 1, 0, 0, 0, 0]);
        many.extend(entry);
    }
    assert!(decode(&many).is_err(), "257 lanes");
    assert_eq!(decode(&[2]).unwrap(), Decoded::Newer);
    assert_eq!(decode(&[0xff, 1, 2]).unwrap(), Decoded::Newer);
}

#[test]
fn random_bytes_never_panic_and_what_is_accepted_is_canonical() {
    let mut random = Lcg(27);
    let mut accepted = 0;
    for round in 0..20_000_u32 {
        let mut payload: Vec<u8> = if round % 3 == 0 {
            // Pure noise, version 1 most of the time.
            let length = random.below(16) as usize;
            let mut bytes: Vec<u8> = (0..length).map(|_| random.below(256) as u8).collect();
            if let Some(first) = bytes.first_mut() {
                if random.below(4) != 0 {
                    *first = 1;
                }
            }
            bytes
        } else {
            // A well-formed payload that may then be damaged by one change.
            let count = 1 + random.below(4);
            let mut bytes = vec![1, count as u8];
            let mut instance = 1 + random.below(3);
            for _ in 0..count {
                bytes.push(instance as u8);
                bytes.push(random.below(8) as u8);
                let custom = random.below(2) == 1;
                bytes.push(random.below(2) as u8 | if custom { 2 } else { 0 });
                if custom {
                    bytes.extend((0..3).map(|_| random.below(256) as u8));
                } else {
                    bytes.push(random.below(16) as u8);
                }
                let name_length = random.below(3) as u8;
                bytes.push(name_length);
                bytes.extend((0..name_length).map(|_| b'a' + random.below(26) as u8));
                bytes.push(if random.below(2) == 0 {
                    0
                } else {
                    24 + random.below(100) as u8
                });
                bytes.push(random.below(100) as u8);
                instance += 1 + random.below(3);
            }
            if round % 3 == 2 {
                let at = random.below(bytes.len() as u64) as usize;
                bytes[at] = random.below(256) as u8;
            }
            bytes
        };
        if round % 7 == 0 {
            payload.push(random.below(256) as u8);
        }
        if let Ok(Decoded::Lanes(lanes)) = decode(&payload) {
            accepted += 1;
            let mut presentation = Presentation::default();
            presentation.virtual_lanes = lanes;
            assert_eq!(encode(&presentation), Some(payload));
        }
    }
    assert!(accepted > 3_000, "{accepted}");
}

// ---- Old files, names, cycles and results as a cache (spec 027, US6, T051) -------------------

use std::collections::BTreeMap;

use la_decoders::persist::{dann, deco};
use la_decoders::setup::Setup;
use la_decoders::testing::COPY;
use la_host::ConfigEdit;

/// Writes a file like `source` where each `(tag, payload)` replaces that section (`None` removes
/// it, a tag the file does not have is added).
fn with_sections(source: &Path, target: &Path, changes: &[(&str, Option<Vec<u8>>)]) {
    let session =
        la_session::load_blocking(source, &LoadLimits::default(), &Control::new()).unwrap();
    let mut data = SessionData::new(session.description().clone(), session.snapshot());
    for section in session.extras() {
        if !changes.iter().any(|(tag, _)| *tag == section.tag.as_str()) {
            data = data.with_section(section.clone()).unwrap();
        }
    }
    for (tag, payload) in changes {
        if let Some(payload) = payload {
            data = data
                .with_section(Section {
                    tag: SectionTag::new(tag).unwrap(),
                    critical: false,
                    payload: payload.clone(),
                })
                .unwrap();
        }
    }
    la_session::save_blocking(target, &data, &Control::new()).unwrap();
}

fn section(path: &Path, tag: &str) -> Option<Vec<u8>> {
    let session = la_session::load_blocking(path, &LoadLimits::default(), &Control::new()).unwrap();
    session
        .extras()
        .iter()
        .find(|s| s.tag.as_str() == tag)
        .map(|s| s.payload.clone())
}

fn count(shell: &Shell, code: &str) -> usize {
    codes(shell).iter().filter(|c| *c == code).count()
}

/// The text of the notices with this key.
fn notice_texts(shell: &Shell, wanted: &str) -> Vec<String> {
    shell
        .state()
        .notices
        .iter()
        .filter_map(|n| match &n.content {
            NoticeContent::Info { key, text } if *key == wanted => {
                Some(text.clone().unwrap_or_default())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn old_decoder_sections_are_dropped_and_the_rest_of_the_file_opens() {
    let dir = TempDir::new("vsess-old");
    let (mut shell, _) = expander(&dir);
    done(&mut shell, Command::SetSaveDecoderResults(true));
    done(
        &mut shell,
        Command::RenameChannel {
            channel: 2,
            name: "CS".into(),
        },
    );
    done(
        &mut shell,
        Command::SetChannelHeight {
            channel: 3,
            height: 100,
        },
    );
    let marker = common::place_single(&mut shell, 1_000);
    let path = dir.path().join("a.lasession");
    save(&mut shell, &path);
    for (n, changes) in [
        vec![("DECO", Some(vec![2, 0, 0])), ("DANN", Some(vec![1, 0]))],
        vec![("DECO", Some(vec![1, 0]))],
        vec![("DECO", Some(vec![2, 0, 0])), ("DANN", None)],
    ]
    .iter()
    .enumerate()
    {
        let old = dir.path().join(format!("old{n}.lasession"));
        with_sections(&path, &old, changes);
        let mut shell = open(&dir, &old);
        let state = shell.state();
        assert_eq!(state.capture.as_ref().unwrap().snapshot.length(), 10_000);
        assert!(state.decoders.instances.is_empty());
        assert_eq!(state.presentation.channels[2].name, "CS");
        assert_eq!(state.presentation.channels[3].height, 100);
        assert!(state.markers.get(marker).is_some());
        assert_eq!(
            count(&shell, "session.decoders_dropped"),
            1,
            "{:?}",
            codes(&shell)
        );
        // Only that warning: the lanes of the dropped instances go without another.
        assert!(
            !codes(&shell)
                .iter()
                .any(|c| c.contains("virtual") || c.contains("section_invalid")),
            "{:?}",
            codes(&shell)
        );
        let saved = dir.path().join(format!("saved{n}.lasession"));
        save(&mut shell, &saved);
        assert_eq!(section(&saved, "DECO"), None);
        assert_eq!(section(&saved, "DANN"), None);
    }
}

fn persistent(dir: &TempDir) -> ShellConfig {
    let mut config = ShellConfig::for_tests(dir.path());
    config.persist_tabs = true;
    config
}

fn close(shell: &mut Shell) {
    done(shell, Command::RequestClose);
    let deadline = Instant::now() + Duration::from_secs(60);
    while !shell.state().closing_done {
        shell.poll(Instant::now());
        assert!(Instant::now() < deadline, "closing did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_temporary_tab_file_with_old_decoders_restores_its_capture() {
    let dir = TempDir::new("vsess-old-tab");
    let mut shell = Shell::new(persistent(&dir));
    register(&mut shell);
    for edit in [
        ConfigEdit::Realtime(false),
        ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b1111)),
        ConfigEdit::SampleRate(1_000_000),
        ConfigEdit::Length(10_000),
        ConfigEdit::Seed(Some(3)),
    ] {
        shell.apply(Command::EditConfig(edit));
    }
    done(&mut shell, Command::StartCapture);
    settle(&mut shell);
    done(
        &mut shell,
        Command::AddDecoder {
            decoder: "i2c".into(),
        },
    );
    close(&mut shell);
    drop(shell);
    // The temporary file of the unsaved capture, as the previous version wrote it.
    let tabs = dir.path().join("tabs");
    let temp = std::fs::read_dir(&tabs)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "lasession"))
        .expect("a temporary file");
    let old = dir.path().join("old.lasession");
    with_sections(&temp, &old, &[("DECO", Some(vec![2, 0, 0]))]);
    std::fs::copy(&old, &temp).unwrap();

    let mut shell = Shell::new(persistent(&dir));
    register(&mut shell);
    wait_operation(&mut shell);
    settle(&mut shell);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000,
        "no capture is lost"
    );
    assert!(shell.state().decoders.instances.is_empty());
    assert_eq!(
        count(&shell, "session.decoders_dropped"),
        1,
        "{:?}",
        codes(&shell)
    );
}

#[test]
fn names_that_repeat_or_hold_a_dot_are_cleared_on_opening() {
    let dir = TempDir::new("vsess-names");
    let mut shell = finished_shell(&dir, 0b11_1111, 10_000, 3);
    register(&mut shell);
    // Names the rules of today allow, patched in the file below into the ones of an old file.
    for (channel, name) in [
        (0, "CLK"),
        (1, "XLK"),
        (2, "aXb"),
        (3, "0"),
        (4, "1"),
        (5, "DATA"),
    ] {
        done(
            &mut shell,
            Command::RenameChannel {
                channel,
                name: name.into(),
            },
        );
    }
    let path = dir.path().join("a.lasession");
    save(&mut shell, &path);
    let mut view = section(&path, "VIEW").unwrap();
    for (from, to) in [(&b"XLK"[..], &b"clk"[..]), (&b"aXb"[..], &b"a.b"[..])] {
        let at = view.windows(3).position(|w| w == from).unwrap();
        view[at..at + 3].copy_from_slice(to);
    }
    let old = dir.path().join("old.lasession");
    with_sections(&path, &old, &[("VIEW", Some(view))]);
    let shell = open(&dir, &old);
    let names: Vec<&str> = shell
        .state()
        .presentation
        .channels
        .iter()
        .take(6)
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["CLK", "", "", "0", "1", "DATA"]);
    let cleared = notice_texts(&shell, "notice-channel-names-cleared");
    assert_eq!(cleared.len(), 1, "{cleared:?}");
    assert!(
        cleared[0].contains("clk") && cleared[0].contains("a.b"),
        "{cleared:?}"
    );
}

#[test]
fn a_file_that_cannot_be_read_is_refused_and_the_tab_stays() {
    let dir = TempDir::new("vsess-unreadable");
    let (mut shell, _) = expander(&dir);
    let before = shell.state().decoders.instances.len();
    let bad = dir.path().join("bad.lasession");
    std::fs::write(&bad, b"not a session at all").unwrap();
    let _ = shell.apply(Command::OpenSession(bad));
    wait_operation(&mut shell);
    assert_eq!(
        shell.state().capture.as_ref().unwrap().snapshot.length(),
        10_000
    );
    assert_eq!(shell.state().decoders.instances.len(), before);
    assert_eq!(shell.state().tabs.len(), 1);
    assert!(codes(&shell).iter().any(|c| c.starts_with("session.")));
}

#[test]
fn a_file_without_decoders_opens_as_before() {
    let dir = TempDir::new("vsess-plain");
    let mut shell = finished_shell(&dir, 0b1111, 10_000, 3);
    let path = dir.path().join("a.lasession");
    save(&mut shell, &path);
    assert_eq!(section(&path, "DECO"), None);
    let shell = open(&dir, &path);
    assert!(shell.state().capture.is_some());
    assert!(codes(&shell).is_empty(), "{:?}", codes(&shell));
}

#[test]
fn a_cycle_written_by_hand_unassigns_the_later_reference() {
    let (dir, path, _) = saved_expander("vsess-cycle");
    let copy = |instance: u32, ordinal: u32, reads: u32| {
        let mut setup = Setup::new(instance, COPY.id);
        setup.ordinal = ordinal;
        setup.channels.insert("in".into(), virt(reads, 0));
        deco::encode_instance(&setup, COPY.version)
    };
    let next = BTreeMap::from([(COPY.id.to_owned(), 3)]);
    let payload = deco::assemble(&next, &[copy(1, 1, 2), copy(2, 2, 1)]);
    let cyclic = dir.path().join("cycle.lasession");
    with_sections(
        &path,
        &cyclic,
        &[("DECO", Some(payload)), ("DANN", None), ("VLAN", None)],
    );
    // Opened without waiting for the passes: the first instance reads one that cannot run.
    let mut shell = Shell::new(ShellConfig::for_tests(dir.path()));
    register(&mut shell);
    done(&mut shell, Command::OpenSession(cyclic));
    wait_operation(&mut shell);
    let instances = &shell.state().decoders.instances;
    assert_eq!(instances.len(), 2);
    assert_eq!(instances[0].setup.channels.get("in"), Some(&virt(2, 0)));
    assert!(!instances[1].setup.channels.contains_key("in"));
    assert!(!instances[1].ready);
    assert_eq!(
        count(&shell, "decoder.stack_cycle"),
        1,
        "{:?}",
        codes(&shell)
    );
}

/// An I2C bus under construction, `(sda, scl)` per sample, 16 samples to a clock period.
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

    fn byte(&mut self, value: u8) {
        for i in 0..8 {
            self.bit(value >> (7 - i) & 1 != 0);
        }
        self.bit(false);
    }

    /// One write of `data` to the expander at 0x20.
    fn write(&mut self, data: &[u8]) {
        self.raw(true, true, 64);
        self.raw(false, true, 4);
        self.byte(0x20 << 1);
        for value in data {
            self.byte(*value);
        }
        self.raw(false, false, 4);
        self.raw(false, true, 4);
        self.raw(true, true, 64);
    }
}

/// A file of a closed capture on two channels (SCL 0, SDA 1): the expander bit-bangs the SPI
/// bytes 0xA5 and 0x3C in mode 0 on P0 (clock) and P1 (data), one write per byte.
fn chain_file(dir: &TempDir) -> std::path::PathBuf {
    let mut bus = Bus::default();
    for value in [0xA5_u8, 0x3C] {
        let mut states = Vec::new();
        for i in (0..8).rev() {
            let bit = u8::from(value >> i & 1 != 0) << 1;
            states.push(0xFC | bit);
            states.push(0xFC | bit | 1);
        }
        states.push(0xFC);
        bus.write(&states);
    }
    let words: Vec<u32> = bus
        .0
        .iter()
        .map(|(sda, scl)| u32::from(*scl) | (u32::from(*sda) << 1))
        .collect();
    let mut capture = la_storage::Capture::new(la_storage::CaptureConfig {
        channels: 2,
        sample_rate_hz: 1_000_000,
        limits: la_storage::Limits::default(),
    })
    .unwrap();
    capture.append(0, &words).unwrap();
    capture.close().unwrap();
    let description = la_devices::CaptureDescription::restore(la_devices::SavedDescription {
        device_id: "test:bus".to_owned(),
        device_name: "Test bus".to_owned(),
        simulated: false,
        seed: None,
        requested_sample_rate_hz: 1_000_000,
        sample_rate_hz: 1_000_000,
        channels: 2,
        enabled_mask: la_devices::ChannelSet::from_u32(0b11),
        trigger: None,
        samples_before_trigger: 0,
        pattern: None,
        pre_trigger_samples: 0,
        started_at: std::time::SystemTime::UNIX_EPOCH,
    })
    .unwrap();
    let path = dir.path().join("bus.lasession");
    let data = SessionData::new(description, capture.reader().snapshot());
    la_session::save_blocking(&path, &data, &Control::new()).unwrap();
    path
}

/// I2C → expander → SPI on P0 and P1, with P0 shown, decoded: (shell, i2c, expander, spi).
fn chain(dir: &TempDir) -> (Shell, u32, u32, u32) {
    let bus = chain_file(dir);
    let mut shell = open(dir, &bus);
    let add = |shell: &mut Shell, decoder: &str| {
        done(
            shell,
            Command::AddDecoder {
                decoder: decoder.into(),
            },
        );
        shell.state().decoders.instances.last().unwrap().id
    };
    let i2c = add(&mut shell, "i2c");
    let expander = add(&mut shell, pcf8574::ID);
    let spi = add(&mut shell, "spi");
    let assign = |shell: &mut Shell, id: u32, role: &str, channel: ChannelRef| {
        done(
            shell,
            Command::SetDecoderChannel {
                id,
                role: role.into(),
                channel: Some(channel),
            },
        );
    };
    assign(&mut shell, i2c, "scl", ChannelRef::Physical(0));
    assign(&mut shell, i2c, "sda", ChannelRef::Physical(1));
    done(
        &mut shell,
        Command::StackDecoder {
            id: expander,
            source: Source::Instance(i2c),
        },
    );
    assign(&mut shell, spi, "clk", virt(expander, 0));
    assign(&mut shell, spi, "mosi", virt(expander, 1));
    show(&mut shell, expander, 0);
    settle(&mut shell);
    (shell, i2c, expander, spi)
}

/// Each instance: (setup, annotations), and the virtual lanes.
fn picture(shell: &Shell) -> (Vec<(Setup, u64)>, Vec<VirtualLane>) {
    (
        shell
            .state()
            .decoders
            .instances
            .iter()
            .map(|i| (i.setup.clone(), i.annotations))
            .collect(),
        shell.state().presentation.virtual_lanes.clone(),
    )
}

#[test]
fn a_full_chain_comes_back_the_same() {
    let dir = TempDir::new("vsess-chain");
    let (mut shell, ..) = chain(&dir);
    let before = picture(&shell);
    assert!(before.0.iter().all(|(_, n)| *n > 0), "{:?}", before.0);
    let path = dir.path().join("a.lasession");
    save(&mut shell, &path);
    let shell = open(&dir, &path);
    assert_eq!(picture(&shell), before);
}

fn view(shell: &Shell, id: u32) -> la_host::decoders::InstanceView {
    shell.state().decoders.instance(id).unwrap().clone()
}

/// The chain saved with its results: (dir, file, i2c, expander, spi).
fn saved_chain(name: &str) -> (TempDir, std::path::PathBuf, u32, u32, u32) {
    let dir = TempDir::new(name);
    let (mut shell, i2c, expander, spi) = chain(&dir);
    done(&mut shell, Command::SetSaveDecoderResults(true));
    let path = dir.path().join("a.lasession");
    save(&mut shell, &path);
    (dir, path, i2c, expander, spi)
}

/// The file with the `decoder_ver` of the blocks of `outdated` changed.
fn with_versions(dir: &TempDir, path: &Path, ids: &[u32], outdated: &[u32]) -> std::path::PathBuf {
    let payload = section(path, "DANN").unwrap();
    let length = la_session::load_blocking(path, &LoadLimits::default(), &Control::new())
        .unwrap()
        .snapshot()
        .length();
    let context = dann::Context {
        capture_length: length,
        channels: 2,
        instances: ids,
    };
    let mut blocks = dann::decode(&payload, &context).unwrap();
    for block in &mut blocks {
        if outdated.contains(&block.instance) {
            block.decoder_version += 1;
        }
    }
    let target = dir.path().join("outdated.lasession");
    with_sections(path, &target, &[("DANN", Some(dann::encode(&blocks)))]);
    target
}

#[test]
fn saved_results_of_current_decoders_are_shown_without_a_pass() {
    let (dir, path, i2c, expander, spi) = saved_chain("vsess-cache");
    let shell = open(&dir, &path);
    let loaded = view(&shell, i2c);
    assert!(loaded.loaded, "{loaded:?}");
    assert_eq!(loaded.state, InstanceState::Finished);
    // The expander's channels are read: it decodes again, and so does what reads them.
    for id in [expander, spi] {
        assert!(!view(&shell, id).loaded);
        assert_eq!(view(&shell, id).state, InstanceState::Finished);
    }
    assert!(notice_texts(&shell, "notice-results-outdated").is_empty());
}

#[test]
fn results_of_a_changed_decoder_and_of_everything_above_it_are_decoded_again() {
    let (dir, path, i2c, expander, spi) = saved_chain("vsess-cache-i2c");
    let outdated = with_versions(&dir, &path, &[i2c, expander, spi], &[i2c]);
    let shell = open(&dir, &outdated);
    for id in [i2c, expander, spi] {
        let again = view(&shell, id);
        assert!(!again.loaded, "{again:?}");
        assert_eq!(again.state, InstanceState::Finished);
        assert!(again.annotations > 0);
    }
    let named = notice_texts(&shell, "notice-results-outdated");
    assert_eq!(named.len(), 1, "{named:?}");
    for prefix in ["i2c_1", "pcf8574_1", "spi_1"] {
        assert!(named[0].contains(prefix), "{named:?}");
    }
}

#[test]
fn results_of_a_changed_reader_alone_are_decoded_again() {
    let (dir, path, i2c, expander, spi) = saved_chain("vsess-cache-spi");
    let outdated = with_versions(&dir, &path, &[i2c, expander, spi], &[spi]);
    let shell = open(&dir, &outdated);
    assert!(view(&shell, i2c).loaded);
    assert!(!view(&shell, spi).loaded);
    assert_eq!(view(&shell, spi).state, InstanceState::Finished);
    let named = notice_texts(&shell, "notice-results-outdated");
    assert_eq!(named.len(), 1, "{named:?}");
    assert!(
        named[0].contains("spi_1") && !named[0].contains("i2c_1"),
        "{named:?}"
    );
}
