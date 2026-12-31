//! The levels read with cursors (`SignalReader::levels`, decoder API 2.1) are the levels of
//! `SignalReader::level` and `line_level`, whatever the order of the positions, with gaps or without.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::{Lcg, Part, capture_from_parts};
use la_decoders::ChannelRef;
use la_decoders::decoders::parallel::{DESCRIPTOR, ID};
use la_decoders::input::SignalReader;
use la_decoders::setup::Setup;

fn words(seed: u64, length: usize) -> Vec<u32> {
    let mut rng = Lcg(seed);
    let mut word = 0_u32;
    (0..length)
        .map(|_| {
            for channel in 0_u32..8 {
                if rng.below(3 + u64::from(channel)) == 0 {
                    word ^= 1 << channel;
                }
            }
            word
        })
        .collect()
}

/// `d0` .. `d3` on 0 .. 3, `a0` and `a1` on 4 and 5, `rd` on 6, `wr` on 7.
fn reader(parts: &[Part]) -> SignalReader {
    let mut capture = capture_from_parts(8, 1_000_000, parts);
    capture.close().unwrap();
    let mut setup = Setup::new(1, ID);
    for line in 0..4_u8 {
        setup
            .channels
            .insert(format!("d{line}"), ChannelRef::Physical(line));
    }
    for line in 0..2_u8 {
        setup
            .channels
            .insert(format!("a{line}"), ChannelRef::Physical(4 + line));
    }
    setup.channels.insert("rd".into(), ChannelRef::Physical(6));
    setup.channels.insert("wr".into(), ChannelRef::Physical(7));
    SignalReader::from_setup(capture.reader().snapshot(), &DESCRIPTOR, &setup, &|_| None)
}

/// Positions mostly increasing, with steps back, repeats and some past the end.
fn positions(seed: u64, length: u64) -> Vec<u64> {
    let mut rng = Lcg(seed);
    let mut position = 0_u64;
    (0..4_000)
        .map(|_| {
            position = match rng.below(10) {
                0 => position.saturating_sub(rng.below(50)),
                1 => position,
                2 => length + rng.below(5),
                _ => (position + rng.below(4)).min(length + 3),
            };
            position
        })
        .collect()
}

fn check(reader: &SignalReader, seed: u64) {
    let length = reader.length();
    let mut levels = reader.levels();
    let mut rng = Lcg(seed ^ 0x55);
    for position in positions(seed, length) {
        match rng.below(4) {
            0 => {
                let role = ["rd", "wr", "cs", "d2", "a1"][rng.below(5) as usize];
                assert_eq!(
                    levels.level(role, position),
                    reader.level(role, position),
                    "{role} at {position}"
                );
            }
            1 => {
                let (prefix, width) = if rng.below(2) == 0 {
                    ("d", 5)
                } else {
                    ("a", 3)
                };
                let line = rng.below(width) as u8;
                assert_eq!(
                    levels.line_around(prefix, line, position),
                    (
                        reader.line_level(prefix, line, position.saturating_sub(1)),
                        reader.line_level(prefix, line, position),
                    ),
                    "{prefix}{line} around {position}"
                );
            }
            _ => {
                let (prefix, width) = if rng.below(2) == 0 {
                    ("d", 5)
                } else {
                    ("a", 3)
                };
                let line = rng.below(width) as u8;
                assert_eq!(
                    levels.line_level(prefix, line, position),
                    reader.line_level(prefix, line, position),
                    "{prefix}{line} at {position}"
                );
            }
        }
    }
    for role in ["rd", "d0", "a1"] {
        assert!(levels.assigned(role), "{role}");
    }
    for role in ["cs", "d4", "a2", "x"] {
        assert!(!levels.assigned(role), "{role}");
    }
}

#[test]
fn the_levels_are_those_of_the_reader() {
    for seed in 1..=8 {
        check(&reader(&[Part::Samples(words(seed, 3_000))]), seed);
    }
}

#[test]
fn with_gaps_the_levels_are_those_of_the_reader() {
    for seed in 1..=4 {
        let parts = [
            Part::Samples(words(seed, 1_000)),
            Part::Gap(40),
            Part::Samples(words(seed + 100, 1_000)),
        ];
        check(&reader(&parts), seed);
    }
}
