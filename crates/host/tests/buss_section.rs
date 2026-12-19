//! The `BUSS` section: the channel buses saved with a session (`specs/028-channel-buses`,
//! `contracts/buss-section.md`, T027).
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

use common::{Lcg, TempDir, finished_shell, wait_operation};
use la_decoders::ChannelRef;
use la_host::buses::{Bus, BusLine, BusMode};
use la_host::buss_section::{Decoded, decode, encode};
use la_host::notices::NoticeContent;
use la_host::presentation::{Colour, Presentation};
use la_host::{BusFrom, Command, Outcome, Shell, ShellConfig};
use la_session::{Control, LoadLimits, Section, SectionTag, SessionData};

fn line(bit: u8, channel: ChannelRef) -> BusLine {
    BusLine { bit, channel }
}

fn physical(bit: u8, index: u8) -> BusLine {
    line(bit, ChannelRef::Physical(index))
}

fn bus(id: u32, lines: Vec<BusLine>, width: u8) -> Bus {
    Bus {
        id,
        name: String::new(),
        low: 0,
        width,
        lines,
        mode: BusMode::Lines,
        folded: false,
        colour: None,
        height: 0,
    }
}

fn round_trip(buses: Vec<Bus>) -> Vec<u8> {
    let mut presentation = Presentation::default();
    presentation.buses = buses.clone();
    let payload = encode(&presentation).unwrap();
    assert_eq!(decode(&payload).unwrap(), Decoded::Buses(buses));
    payload
}

#[test]
fn every_flag_mode_colour_and_line_kind_comes_back() {
    let mut folded = bus(1, vec![physical(0, 3), physical(2, 4), physical(7, 9)], 8);
    folded.name = "Data bus".into();
    folded.folded = true;
    folded.colour = Some(Colour::Palette(11));
    folded.height = 90;
    folded.low = 4_000_000_000;
    let mut hex = bus(
        2,
        vec![
            physical(0, 0),
            line(
                1,
                ChannelRef::Virtual {
                    instance: 300,
                    channel: 31,
                },
            ),
        ],
        2,
    );
    hex.mode = BusMode::Hex;
    hex.colour = Some(Colour::Rgb(1, 200, 3));
    let mut later = bus(3, vec![physical(0, 10), physical(31, 11)], 32);
    later.mode = BusMode::Other(7);
    round_trip(vec![folded, hex, later]);
}

#[test]
fn no_bus_writes_no_section() {
    assert_eq!(encode(&Presentation::default()), None);
}

#[test]
fn the_payload_has_the_layout_of_the_contract() {
    let mut first = bus(1, vec![physical(0, 2), physical(2, 3)], 3);
    first.name = "D".into();
    first.colour = Some(Colour::Palette(5));
    first.low = 4;
    let payload = round_trip(vec![first]);
    assert_eq!(
        payload,
        [
            1, // version
            1, // one bus
            1, b'D', // name
            0b10, // flags: a custom colour
            0,    // mode: lines
            0, 5, // palette colour 5
            0, // height: automatic
            4, // low
            3, // width
            2, // two lines
            0, 0, 2, // bit 0, physical, channel 2
            2, 0, 3, // bit 2, physical, channel 3
        ]
    );
}

/// A well-formed payload of one bus, `D` on physical channels 0 and 1.
fn good() -> Vec<u8> {
    vec![1, 1, 1, b'D', 0, 0, 0, 0, 2, 2, 0, 0, 0, 1, 0, 1]
}

#[test]
fn hostile_payloads_are_refused_without_panic() {
    assert!(matches!(decode(&good()).unwrap(), Decoded::Buses(b) if b.len() == 1));
    // Truncated at every byte.
    let whole = good();
    for end in 0..whole.len() {
        assert!(decode(&whole[..end]).is_err(), "cut at {end}");
    }
    let change = |at: usize, value: u8| {
        let mut bytes = good();
        bytes[at] = value;
        bytes
    };
    for (what, bad) in [
        ("no bus", vec![1, 0]),
        ("an overlong count", vec![1, 0x81, 0x00]),
        ("reserved flags", change(4, 0b100)),
        ("width 0", change(8, 0)),
        ("width 33", change(8, 33)),
        ("one line", change(9, 1)),
        ("more lines than bits", change(9, 3)),
        ("a bit at the width", change(13, 2)),
        ("bits not increasing", change(13, 0)),
        ("an unknown kind", change(14, 2)),
        ("a channel twice", change(15, 0)),
        ("a physical channel past 255", {
            let mut bytes = good();
            bytes.splice(15..16, [0x80, 0x02]);
            bytes
        }),
        ("bytes after the end", {
            let mut bytes = good();
            bytes.push(0);
            bytes
        }),
        ("a name with a dot", {
            let mut bytes = good();
            bytes.splice(2..4, [2, b'D', b'.']);
            bytes
        }),
        ("a name not sanitized", {
            let mut bytes = good();
            bytes.splice(2..4, [2, b' ', b'D']);
            bytes
        }),
        ("a name over 256 bytes", {
            let mut bytes = vec![1, 1, 0x81, 0x02];
            bytes.extend(std::iter::repeat_n(b'a', 257));
            bytes.extend_from_slice(&good()[4..]);
            bytes
        }),
        ("an unknown colour tag", {
            let mut bytes = good();
            bytes[4] = 0b10;
            bytes.splice(6..6, [2, 0]);
            bytes
        }),
        ("palette 16", {
            let mut bytes = good();
            bytes[4] = 0b10;
            bytes.splice(6..6, [0, 16]);
            bytes
        }),
        ("a height under the least", change(6, 23)),
        ("a virtual channel 32", {
            let mut bytes = good();
            bytes.splice(14..16, [1, 7, 32]);
            bytes
        }),
    ] {
        assert!(decode(&bad).is_err(), "{what}: {bad:?}");
    }
    // A channel in two buses.
    let mut two = vec![1, 2];
    two.extend_from_slice(&good()[2..]);
    two.extend_from_slice(&good()[2..]);
    assert!(decode(&two).is_err(), "a channel in two buses");
    // 65 buses.
    let mut many = vec![1, 65];
    for n in 0..65_u8 {
        many.extend_from_slice(&[
            0,
            0,
            0,
            0,
            0,
            2,
            2,
            0,
            0,
            n.wrapping_mul(2),
            1,
            0,
            n * 2 + 1,
        ]);
    }
    assert!(decode(&many).is_err(), "65 buses");
    // A newer version is not read.
    assert_eq!(decode(&[2]).unwrap(), Decoded::Newer);
    assert_eq!(decode(&[0xff, 1, 2]).unwrap(), Decoded::Newer);
    assert!(decode(&[0, 1]).is_err());
}

#[test]
fn random_bytes_never_panic_and_what_is_accepted_is_canonical() {
    let mut random = Lcg(28);
    let mut accepted = 0;
    for round in 0..20_000_u32 {
        let mut payload: Vec<u8> = if round % 3 == 0 {
            let length = random.below(24) as usize;
            let mut bytes: Vec<u8> = (0..length).map(|_| random.below(256) as u8).collect();
            if let Some(first) = bytes.first_mut() {
                if random.below(4) != 0 {
                    *first = 1;
                }
            }
            bytes
        } else {
            // A well-formed payload that may then be damaged by one change.
            let count = 1 + random.below(3);
            let mut bytes = vec![1, count as u8];
            let mut channel = 0_u64;
            for _ in 0..count {
                let name_length = random.below(3) as u8;
                bytes.push(name_length);
                bytes.extend((0..name_length).map(|_| b'a' + random.below(26) as u8));
                let custom = random.below(2) == 1;
                bytes.push(random.below(2) as u8 | if custom { 2 } else { 0 });
                bytes.push(random.below(4) as u8);
                if custom {
                    if random.below(2) == 0 {
                        bytes.extend_from_slice(&[0, random.below(16) as u8]);
                    } else {
                        bytes.push(1);
                        bytes.extend((0..3).map(|_| random.below(256) as u8));
                    }
                }
                bytes.push(if random.below(2) == 0 {
                    0
                } else {
                    24 + random.below(100) as u8
                });
                bytes.push(random.below(100) as u8);
                let width = 2 + random.below(8) as u8;
                bytes.push(width);
                let lines: Vec<u8> = (0..width).filter(|_| random.below(2) == 0).collect();
                let lines = if lines.len() < 2 {
                    vec![0, width - 1]
                } else {
                    lines
                };
                bytes.push(lines.len() as u8);
                for bit in lines {
                    bytes.push(bit);
                    if random.below(4) == 0 {
                        bytes.extend_from_slice(&[1, 1 + random.below(5) as u8, channel as u8]);
                    } else {
                        bytes.extend_from_slice(&[0, channel as u8]);
                    }
                    channel += 1;
                }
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
        if let Ok(Decoded::Buses(buses)) = decode(&payload) {
            accepted += 1;
            let mut presentation = Presentation::default();
            presentation.buses = buses;
            assert_eq!(encode(&presentation), Some(payload));
        }
    }
    assert!(accepted > 3_000, "{accepted}");
}

/// The payload of the `BUSS` section of a file, if it has one.
fn buss(path: &std::path::Path) -> Option<Vec<u8>> {
    let session = la_session::load_blocking(path, &LoadLimits::default(), &Control::new()).unwrap();
    session
        .extras()
        .iter()
        .find(|s| s.tag.as_str() == "BUSS")
        .map(|s| s.payload.clone())
}

/// Writes a file like `source` with this `BUSS` payload instead of its own.
fn with_buss(source: &std::path::Path, target: &std::path::Path, payload: Vec<u8>) {
    let session =
        la_session::load_blocking(source, &LoadLimits::default(), &Control::new()).unwrap();
    let mut data = SessionData::new(session.description().clone(), session.snapshot());
    for section in session.extras() {
        if section.tag.as_str() != "BUSS" {
            data = data.with_section(section.clone()).unwrap();
        }
    }
    data = data
        .with_section(Section {
            tag: SectionTag::new("BUSS").unwrap(),
            critical: false,
            payload,
        })
        .unwrap();
    la_session::save_blocking(target, &data, &Control::new()).unwrap();
}

#[test]
fn a_damaged_section_opens_the_file_without_buses_and_says_so() {
    let dir = TempDir::new("buss-damaged");
    let mut shell = finished_shell(&dir, 0b1111, 2_000, 4);
    done(
        &mut shell,
        Command::MakeBus {
            from: BusFrom::Run(ChannelRef::Physical(0)),
        },
    );
    let path = dir.path().join("bus.lasession");
    done(&mut shell, Command::SaveSessionAs(path.clone()));
    wait_operation(&mut shell);
    let saved = buss(&path).unwrap();
    for (n, payload) in [vec![], vec![1], saved[..saved.len() - 1].to_vec()]
        .into_iter()
        .enumerate()
    {
        let bad = dir.path().join(format!("bad{n}.lasession"));
        with_buss(&path, &bad, payload);
        let other = dir.path().join(format!("open{n}"));
        std::fs::create_dir_all(&other).unwrap();
        let mut shell = Shell::new(ShellConfig::for_tests(&other));
        done(&mut shell, Command::OpenSession(bad.clone()));
        wait_operation(&mut shell);
        let state = shell.state();
        assert!(state.capture.is_some(), "the capture opens");
        assert!(state.presentation.buses.is_empty());
        assert!(
            state.notices.iter().any(|n| matches!(
                &n.content,
                NoticeContent::Error { code, .. } if code == "host.buses_invalid"
            )),
            "{n}"
        );
        // Not written back.
        let again = dir.path().join(format!("again{n}.lasession"));
        done(&mut shell, Command::SaveSessionAs(again.clone()));
        wait_operation(&mut shell);
        assert_eq!(buss(&again), None);
    }
}

fn done(shell: &mut Shell, command: Command) {
    let outcome = shell.apply(command);
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
}
