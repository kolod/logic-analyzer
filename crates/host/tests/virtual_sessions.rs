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
            NoticeContent::Error { code } => code.clone(),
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
