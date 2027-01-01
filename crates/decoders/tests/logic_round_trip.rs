//! The generator of Logic expressions (`specs/030-logic-expressions/contracts/logic-decoder.md`, "Generator",
//! task T038): it drives only the physical inputs no other generator claims, one seed gives one signal, and the
//! outputs decoded from what it generates equal the reference.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;

use common::logic_reference::Reference;
use common::{Part, capture_from_parts};
use la_decoders::ChannelRef;
use la_decoders::decoders::logic::{DESCRIPTOR, create};
use la_decoders::generators::composite::Claim;
use la_decoders::generators::logic::{MAX_HOLD, MIN_HOLD};
use la_decoders::registry::Registry;
use la_decoders::run::{ChunkLimits, Pass, Sink, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::store::{Budget, Limits};
use la_storage::LevelState;

const RATE: u64 = 1_000_000;

const FORMULAS: &str = "\
cs <= '1' when a(3 downto 2) = \"10\" else '0';
we <= cs and not e;
x <= a(0) xor a(1);
k <= a(3 downto 0) /= x\"5\" when e = '1' else a(2);
";

fn physical(setup: &mut Setup, role: &str, channel: u8) {
    setup
        .channels
        .insert(role.to_owned(), ChannelRef::Physical(channel));
}

/// `a` on channels 0 to 3, `e` on 4.
fn logic(instance: u32) -> Setup {
    let mut setup = Setup::new(instance, DESCRIPTOR.id);
    for line in 0..4 {
        physical(&mut setup, &format!("a.{line}"), line);
    }
    physical(&mut setup, "e.0", 4);
    setup
        .options
        .insert("formulas".into(), Value::Text(FORMULAS.into()));
    setup
}

/// An HD44780 on D0..D7 = 0..7, E = 8, RS = 9, R/W = 10.
fn parallel() -> Setup {
    let mut setup = Setup::new(1, "parallel");
    for line in 0..8 {
        physical(&mut setup, &format!("d{line}"), line);
    }
    for (role, channel) in [("e", 8), ("rs", 9), ("rw", 10)] {
        physical(&mut setup, role, channel);
    }
    for (option, value) in [("preset", "hd44780"), ("e_level", "high")] {
        setup
            .options
            .insert(option.into(), Value::Choice(value.into()));
    }
    setup
}

/// The samples the claims make for `seed`.
fn generate(claims: &[Claim], seed: u64, length: usize) -> Vec<u32> {
    let mut words = vec![0_u32; length];
    let mut part = vec![0_u32; length];
    for claim in claims {
        let mut source = (claim.make)(seed, RATE).expect("a source");
        part.fill(0);
        // In pieces of different sizes: the source does not depend on how it is called.
        let mut start = 0;
        for size in [1, 7, 4096, 333].iter().cycle() {
            if start >= length {
                break;
            }
            let end = (start + size).min(length);
            source.fill(start as u64, &mut part[start..end]);
            start = end;
        }
        for (word, generated) in words.iter_mut().zip(&part) {
            *word |= generated & claim.channels;
        }
    }
    words
}

#[test]
fn it_claims_only_the_physical_inputs_no_other_generator_takes() {
    let registry = Registry::builtin();
    let alone = registry.claims(&[parallel()]);
    // Logic reads D0..D3 and E of the Parallel instance, and one line of its own on 12.
    let mut shared = logic(2);
    physical(&mut shared, "a.0", 0);
    physical(&mut shared, "a.1", 1);
    physical(&mut shared, "a.2", 2);
    physical(&mut shared, "a.3", 3);
    physical(&mut shared, "e.0", 8);
    physical(&mut shared, "w.0", 12);
    let both = registry.claims(&[parallel(), shared]);
    assert_eq!(both.len(), alone.len() + 1);
    assert_eq!(both.last().unwrap().channels, 1 << 12, "only its own line");
    // The lines of the Parallel instance are the same with the logic instance as without: it keeps its cycles.
    for seed in [1, 2, 3] {
        let a = generate(&alone, seed, 50_000);
        let b = generate(&both, seed, 50_000);
        let parallel_lines = 0x7ff;
        assert!(
            a.iter()
                .zip(&b)
                .all(|(a, b)| a & parallel_lines == b & parallel_lines)
        );
    }
}

#[test]
fn a_virtual_input_or_a_constant_is_not_driven() {
    let registry = Registry::builtin();
    let mut setup = Setup::new(3, DESCRIPTOR.id);
    setup.channels.insert(
        "v.0".into(),
        ChannelRef::Virtual {
            instance: 9,
            channel: 0,
        },
    );
    setup
        .channels
        .insert("k.0".into(), ChannelRef::Constant(true));
    assert!(registry.claims(std::slice::from_ref(&setup)).is_empty());
    physical(&mut setup, "e.0", 5);
    let claims = registry.claims(&[setup]);
    assert_eq!(claims.len(), 1);
    assert_eq!(claims[0].channels, 1 << 5);
}

#[test]
fn one_seed_gives_one_signal_and_every_line_holds_16_to_4096_samples() {
    let registry = Registry::builtin();
    let claims = registry.claims(&[logic(1)]);
    assert_eq!(claims[0].channels, 0b1_1111);
    let one = generate(&claims, 7, 200_000);
    assert_eq!(one, generate(&claims, 7, 200_000));
    assert_ne!(one, generate(&claims, 8, 200_000));
    // Another instance with the same seed differs too.
    assert_ne!(one, generate(&registry.claims(&[logic(2)]), 7, 200_000));
    for line in 0..5 {
        let level = |p: usize| (one[p] >> line) & 1;
        let edges: Vec<usize> = (1..one.len())
            .filter(|p| level(*p) != level(p - 1))
            .collect();
        assert!(edges.len() > 40, "line {line} moves");
        for pair in edges.windows(2) {
            let hold = (pair[1] - pair[0]) as u64;
            assert!((MIN_HOLD..=MAX_HOLD).contains(&hold), "line {line}: {hold}");
        }
        assert!(edges[0] as u64 <= MAX_HOLD);
    }
}

#[test]
fn the_outputs_decoded_from_the_generated_inputs_equal_the_reference_for_100_seeds() {
    const LENGTH: usize = 30_000;
    let registry = Registry::builtin();
    let setup = logic(1);
    setup.validate(&registry, &[], 5).unwrap();
    let claims = registry.claims(std::slice::from_ref(&setup));
    let widths = BTreeMap::from([("a".to_owned(), 4), ("e".to_owned(), 1)]);
    let reference = Reference::new(FORMULAS, &widths);
    for seed in 0..100 {
        let words = generate(&claims, seed, LENGTH);
        let mut capture = capture_from_parts(5, RATE, &[Part::Samples(words.clone())]);
        capture.close().unwrap();
        let mut pass = Pass::new(
            &DESCRIPTOR,
            setup.clone(),
            create(&setup).unwrap(),
            Sink::new(Limits::default(), Budget::new(1 << 30)),
        );
        run_pass(
            &mut pass,
            &capture.reader(),
            &ChunkLimits::default(),
            &AtomicBool::new(false),
            &mut || false,
            &mut |_, _| {},
        )
        .unwrap();
        let channels = pass.sink().results().channels.unwrap();
        let snapshot = capture.reader().snapshot();
        for (position, word) in words.iter().enumerate() {
            let want = reference.eval(&|name, line| {
                let channel = match name {
                    "a" => line,
                    "e" => 4,
                    _ => return None,
                };
                Some((word >> channel) & 1 == 1)
            });
            for (output, want) in want.iter().enumerate() {
                let got = match channels
                    .level_at(&snapshot, output as u8, position as u64)
                    .unwrap()
                {
                    LevelState::High => Some(true),
                    LevelState::Low => Some(false),
                    LevelState::Missing => None,
                };
                assert_eq!(&got, want, "seed {seed}, output {output} at {position}");
            }
        }
    }
}
