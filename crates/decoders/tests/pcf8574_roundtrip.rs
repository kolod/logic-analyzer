//! The I2C port expander generator: decoding gives back what was generated
//! (`specs/027-virtual-channels/contracts/pcf8574-decoder.md`, SC-007, tasks T067–T068).
//!
//! The generator makes the I2C signal on the channels of the I2C instance below the expander; the
//! I2C decoder reads it, the expander decoder reads its items, and the levels of `P0`–`P7` must be
//! exactly the states `expected()` gives, at the positions it gives, with every pin not known
//! before the first state.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::atomic::AtomicBool;

use common::{Part, capture_from_parts};
use la_decoders::decoders::pcf8574::{DESCRIPTOR, create};
use la_decoders::generators::pcf8574::{
    Kind, PlantedError, claim, complete_until, expected, expected_errors, source,
};
use la_decoders::model::{Annotation, Item, Kind as Span};
use la_decoders::registry::Registry;
use la_decoders::run::{ChunkLimits, Pass, Sink, run_item_pass};
use la_decoders::setup::{Setup, Source, Value};
use la_decoders::stack::{ItemInput, ItemStream};
use la_decoders::store::{Budget, Limits};
use la_devices::SignalSource;
use la_storage::{DerivedSnapshot, Gap, LevelState, Snapshot};

/// Samples generated for one run: some 25 frames.
const LENGTH: usize = 10_000;

fn seeds() -> u64 {
    std::env::var("LA_ROUND_TRIP_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000)
}

/// The I2C instance (1) on channels 0 and 1, and the expander (2) on it, for a chip, its address
/// pins and the generator options of each.
fn setups(chip: &str, address: i64, i2c: &[(&str, i64)], expander: &[(&str, i64)]) -> Vec<Setup> {
    let mut lower = common::i2c::setup(&[]);
    for (key, value) in i2c {
        lower.generator.insert((*key).to_owned(), *value);
    }
    let mut upper = Setup::new(2, DESCRIPTOR.id);
    upper.source = Source::Instance(1);
    upper
        .options
        .insert("chip".into(), Value::Choice(chip.into()));
    upper
        .options
        .insert("address".into(), Value::Integer(address));
    for (key, value) in expander {
        upper.generator.insert((*key).to_owned(), *value);
    }
    vec![lower, upper]
}

/// `length` samples, asked for in pieces of `chunk`.
fn generate(all: &[Setup], seed: u64, length: usize, chunk: usize) -> Vec<u32> {
    let mut source = source(&all[1], all, seed).expect("a source");
    let mut words = vec![0_u32; length];
    let mut start = 0;
    for piece in words.chunks_mut(chunk) {
        source.fill(start as u64, piece);
        start += piece.len();
    }
    words
}

struct Decoded {
    pins: DerivedSnapshot,
    capture: Snapshot,
    annotations: Vec<Annotation>,
}

/// I2C, then the expander over its items.
fn decode(all: &[Setup], words: &[u32]) -> Decoded {
    let items: Vec<Item> = common::i2c::decode_with(words, &[], &ChunkLimits::default()).items;
    let length = words.len() as u64;
    let mut capture = capture_from_parts(2, 1_000_000, &[Part::Samples(words.to_vec())]);
    capture.close().unwrap();
    let setup = &all[1];
    let stream = ItemStream::new();
    for item in items {
        stream.push(item);
    }
    stream.set_covered(length);
    stream.end(true);
    let mut input = ItemInput::new(vec![(0, stream)]);
    let mut pass = Pass::new(
        &DESCRIPTOR,
        setup.clone(),
        create(setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    );
    run_item_pass(
        &mut pass,
        &mut input,
        &capture.reader(),
        &AtomicBool::new(false),
        &mut || true,
        &mut |_, _| {},
    )
    .unwrap();
    let results = pass.sink().results();
    Decoded {
        annotations: results
            .lane
            .window(0, u64::MAX)
            .iter()
            .map(|e| e.annotation.clone())
            .collect(),
        pins: results.channels.expect("the decoder publishes its pins"),
        capture: capture.reader().snapshot(),
    }
}

/// The transitions of pin `pin` before `end`: (position, rising).
fn transitions(decoded: &Decoded, pin: u8, end: u64) -> Vec<(u64, bool)> {
    decoded
        .pins
        .transitions(pin, 0, end)
        .unwrap()
        .map(|e| (e.position, e.rising))
        .collect()
}

/// What `expected` says pin `pin` does before `end`: its transitions, and where it becomes known.
fn expected_pin(states: &[(u64, u8, Kind)], pin: u8, end: u64) -> (Vec<(u64, bool)>, Option<u64>) {
    let mut out = Vec::new();
    let mut level: Option<bool> = None;
    for (position, state, _) in states.iter().filter(|s| s.0 < end) {
        let high = state >> pin & 1 != 0;
        if let Some(was) = level
            && was != high
        {
            out.push((*position, high));
        }
        level = Some(high);
    }
    (out, states.first().map(|s| s.0))
}

/// Generates, decodes and compares: every pin's transitions, the not-known range before the first
/// state, and the levels just before and at every state.
fn round_trip(all: &[Setup], seed: u64) {
    let words = generate(all, seed, LENGTH, 4_096);
    let decoded = decode(all, &words);
    let states = expected(&all[1], all, seed, LENGTH as u64);
    let end = complete_until(&all[1], all, seed, LENGTH as u64);
    assert!(
        states.len() >= 5,
        "seed {seed}: only {} states",
        states.len()
    );
    assert!(states.iter().any(|s| s.2 == Kind::Read), "seed {seed}");
    for pin in 0..8 {
        let (wanted, known_from) = expected_pin(&states, pin, end);
        assert_eq!(
            transitions(&decoded, pin, end),
            wanted,
            "seed {seed} pin {pin}"
        );
        let first = known_from.unwrap();
        assert_eq!(
            decoded.pins.unknown_ranges(pin).unwrap().first(),
            Some(&Gap {
                start: 0,
                length: first
            }),
            "seed {seed} pin {pin}: not known before the first state"
        );
    }
    for (position, state, _) in states.iter().filter(|s| s.0 < end) {
        let mut found = 0_u8;
        for pin in 0..8 {
            match decoded
                .pins
                .level_at(&decoded.capture, pin, *position)
                .unwrap()
            {
                LevelState::High => found |= 1 << pin,
                LevelState::Low => {}
                LevelState::Missing => panic!("seed {seed}: pin {pin} not known at {position}"),
            }
        }
        assert_eq!(found, *state, "seed {seed} at {position}");
    }
}

#[test]
fn decoding_gives_back_every_state_for_many_seeds_and_every_chip_and_address() {
    for chip in ["pcf8574", "pcf8574a"] {
        for address in 0..8 {
            let all = setups(chip, address, &[], &[]);
            for seed in 0..seeds() {
                round_trip(&all, seed);
            }
        }
    }
}

#[test]
fn every_chip_and_address_round_trips_with_startup_and_errors() {
    for chip in ["pcf8574", "pcf8574a"] {
        for address in 0..8 {
            for seed in 0..8 {
                let i2c: &[(&str, i64)] = if seed % 2 == 0 {
                    &[]
                } else {
                    &[("startup", 1)]
                };
                let all = setups(chip, address, i2c, &[("errors", 1), ("error_rate", 3)]);
                round_trip(&all, seed * 977 + address as u64);
            }
        }
    }
}

#[test]
fn the_same_seed_and_settings_give_identical_samples_however_asked() {
    let all = setups("pcf8574a", 5, &[("startup", 1)], &[("errors", 1)]);
    let whole = generate(&all, 77, LENGTH, LENGTH);
    for chunk in [1, 7, 333, 4_096] {
        assert_eq!(generate(&all, 77, LENGTH, chunk), whole, "chunk {chunk}");
    }
    assert_ne!(generate(&all, 78, LENGTH, LENGTH), whole);
    let other = setups("pcf8574a", 6, &[("startup", 1)], &[("errors", 1)]);
    assert_ne!(generate(&other, 77, LENGTH, LENGTH), whole);
}

#[test]
fn planted_errors_are_writes_to_another_address_ignored_and_naks_marked() {
    let mut naks = 0;
    let mut others = 0;
    for seed in 0..40 {
        let all = setups("pcf8574", 3, &[], &[("errors", 1), ("error_rate", 2)]);
        let words = generate(&all, seed, LENGTH, LENGTH);
        let decoded = decode(&all, &words);
        let end = complete_until(&all[1], &all, seed, LENGTH as u64);
        let errors: Vec<PlantedError> = expected_errors(&all[1], &all, seed, LENGTH as u64)
            .into_iter()
            .filter(|e| e.position() < end)
            .collect();
        let marked: Vec<(u64, u64)> = decoded
            .annotations
            .iter()
            .filter(|a| a.error)
            .filter_map(|a| match a.kind {
                Span::Range { start, end } => Some((start, end)),
                _ => None,
            })
            .filter(|(start, _)| *start < end)
            .collect();
        let planted_naks: Vec<u64> = errors
            .iter()
            .filter_map(|e| match e {
                PlantedError::Nak { at } => Some(*at),
                PlantedError::OtherAddress { .. } => None,
            })
            .collect();
        assert_eq!(marked.len(), planted_naks.len(), "seed {seed}: {errors:?}");
        for ((start, stop), at) in marked.iter().zip(&planted_naks) {
            assert!(
                start <= at && at < stop,
                "seed {seed}: {start}..{stop} {at}"
            );
        }
        naks += planted_naks.len();
        others += errors.len() - planted_naks.len();
        // The states are still exactly those expected.
        round_trip(&all, seed);
    }
    assert!(
        naks > 5 && others > 5,
        "{naks} naks, {others} other addresses"
    );
}

#[test]
fn the_stacked_claim_replaces_the_claim_of_the_i2c_generator() {
    let all = setups("pcf8574", 0, &[], &[]);
    assert!(claim(&all[1], &all).is_some());
    let claims = Registry::builtin().claims(&all);
    assert_eq!(claims.len(), 1, "one claim on SCL and SDA");
    assert_eq!(claims[0].channels, 0b11);
    let mut from_claim = (claims[0].make)(42, 1_000_000).unwrap();
    let mut words = vec![0_u32; LENGTH];
    from_claim.fill(0, &mut words);
    assert_eq!(words, generate(&all, 42, LENGTH, LENGTH));
    // Without the I2C instance below there is nothing to claim.
    assert!(claim(&all[1], &all[1..]).is_none());
}
