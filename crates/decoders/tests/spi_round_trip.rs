//! Generate, decode and compare for the SPI decoder (spec 019, user story 3, constitution
//! Principle XI). For many seeds and every combination of the settings the generator makes a
//! signal, the decoder reads it back and the items must be exactly what `expected()` says.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::spi::{CLK, EN, MISO, MOSI, Mode, decode_with, setup};
use la_decoders::generators::spi::{Params, PlantedError, expected, expected_errors, source};
use la_decoders::model::{Annotation, Kind, Target, Text};
use la_decoders::run::ChunkLimits;
use la_decoders::setup::Setup;
use la_devices::SignalSource;

fn seeds() -> u64 {
    std::env::var("LA_ROUND_TRIP_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000)
}

/// Every combination of the settings the spec names: 4 modes, 2 orders, 2 enable polarities, 6 word
/// sizes and 3 choices of data lines.
fn combinations() -> Vec<Mode> {
    let mut all = Vec::new();
    for cpol in [false, true] {
        for cpha in [false, true] {
            for msb in [true, false] {
                for enable_high in [false, true] {
                    for bits in [1_u8, 7, 8, 12, 32, 64] {
                        for (mosi, miso) in [(true, true), (true, false), (false, true)] {
                            all.push(Mode {
                                cpol,
                                cpha,
                                msb,
                                bits,
                                enable_high,
                                mosi,
                                miso,
                            });
                        }
                    }
                }
            }
        }
    }
    all
}

/// An SPI setup of a mode with these generator options.
fn setup_with(mode: &Mode, generator: &[(&str, i64)]) -> Setup {
    let mut setup = setup(mode);
    for (key, value) in generator {
        setup.generator.insert((*key).to_owned(), *value);
    }
    setup
}

/// `length` samples from the generator, asked for in pieces of `chunk`.
fn generate(setup: &Setup, seed: u64, length: usize, chunk: usize) -> Vec<u32> {
    let mut source = source(setup, seed).expect("a source");
    let mut words = vec![0_u32; length];
    let mut start = 0;
    for piece in words.chunks_mut(chunk) {
        source.fill(start as u64, piece);
        start += piece.len();
    }
    words
}

fn frames(setup: &Setup, count: u64) -> usize {
    let params = Params::from_setup(setup, 0).unwrap();
    usize::try_from(params.frame_length() * count).unwrap()
}

#[test]
fn the_decoder_reads_back_what_the_generator_wrote_for_many_seeds_and_every_setting() {
    let combinations = combinations();
    assert_eq!(combinations.len(), 288);
    // Every combination gets at least three seeds, and in all at least `seeds()` runs are made.
    let runs = seeds().max(combinations.len() as u64 * 3);
    for seed in 0..runs {
        let mode = combinations[(seed % combinations.len() as u64) as usize];
        let setup = setup_with(&mode, &[("max_words", 1 + (seed % 4) as i64)]);
        let length = frames(&setup, 6);
        let words = generate(&setup, seed, length, 4_096);
        let decoded = decode_with(&words, &mode, &ChunkLimits::default());
        let items = expected(&setup, seed, length as u64);
        assert!(items.len() >= 6, "seed {seed}: too little traffic to test");
        assert_eq!(decoded.items, items, "seed {seed} {mode:?}");
        assert!(
            decoded.all.iter().all(|a| !a.error),
            "seed {seed}: an error without errors planted"
        );
        assert_eq!(decoded.refused, 0, "seed {seed}");
    }
}

#[test]
fn the_signal_does_not_depend_on_how_it_is_asked_for_and_follows_the_seed() {
    let mode = Mode::default_mode();
    for seed in [0_u64, 1, 77, u64::MAX] {
        let setup = setup_with(&mode, &[]);
        let length = frames(&setup, 3);
        let reference = generate(&setup, seed, length, length);
        for chunk in [1, 7, 4_096] {
            assert_eq!(
                generate(&setup, seed, length, chunk),
                reference,
                "seed {seed} chunk {chunk}"
            );
        }
        assert_eq!(generate(&setup, seed, length, 100), reference);
        assert_ne!(
            generate(&setup, seed.wrapping_add(1), length, 100),
            reference
        );
    }
}

#[test]
fn only_the_channels_of_the_signals_carry_the_signal_and_a_frame_begins_idle() {
    let mode = Mode {
        miso: false,
        ..Mode::default_mode()
    };
    let setup = setup_with(&mode, &[]);
    let length = frames(&setup, 4);
    let words = generate(&setup, 5, length, 512);
    let mask = (1_u32 << MOSI) | (1_u32 << CLK) | (1_u32 << EN);
    assert!(words.iter().all(|w| w & !mask == 0));
    assert!(words.iter().any(|w| w & (1 << CLK) != 0));
    assert!(words.iter().any(|w| w & (1 << EN) == 0));
    // Enable inactive is the high level for an active-low line, and the clock idles low.
    let frame = Params::from_setup(&setup, 5).unwrap().frame_length() as usize;
    for k in 0..4 {
        assert_eq!(
            words[k * frame] & ((1 << CLK) | (1 << EN)),
            1 << EN,
            "frame {k} does not begin idle"
        );
    }
    // MISO is not driven.
    assert!(words.iter().all(|w| w & (1 << MISO) == 0));
}

#[test]
fn a_mode_that_is_not_the_one_the_signal_was_made_in_gives_other_words() {
    for seed in 0..20_u64 {
        let made = Mode::default_mode();
        let setup = setup_with(&made, &[]);
        let length = frames(&setup, 6);
        let words = generate(&setup, seed, length, 4_096);
        let right = decode_with(&words, &made, &ChunkLimits::default());
        let items = expected(&setup, seed, length as u64);
        assert_eq!(right.items, items);
        for other in [
            Mode { cpha: true, ..made },
            Mode { cpol: true, ..made },
            Mode { msb: false, ..made },
            Mode {
                enable_high: true,
                ..made
            },
        ] {
            let wrong = decode_with(&words, &other, &ChunkLimits::default());
            assert_ne!(wrong.items, items, "seed {seed} read as {other:?}");
        }
    }
}

/// The planted errors the decoder reported, as the generator names them.
fn reported(all: &[Annotation]) -> Vec<PlantedError> {
    let mut found = Vec::new();
    for a in all.iter().filter(|a| a.error && a.target == Target::Lane) {
        let Text::Message { key, .. } = &a.text else {
            continue;
        };
        match (*key, a.kind) {
            ("ann-spi-word-incomplete", Kind::Range { start, end }) => {
                found.push(PlantedError::WordCut { start, end });
            }
            (k, Kind::Point { at }) if k.starts_with("ann-spi-error-clock-not-idle") => {
                found.push(PlantedError::ClockNotIdle { at });
            }
            _ => {}
        }
    }
    found.sort_by_key(PlantedError::position);
    found
}

#[test]
fn each_planted_error_is_reported_once_at_its_place_and_nothing_else() {
    let mut planted = 0;
    for (seed, mode) in combinations().into_iter().cycle().take(600).enumerate() {
        let seed = seed as u64;
        let setup = setup_with(&mode, &[("errors", 1), ("error_rate", 2), ("max_words", 4)]);
        let length = frames(&setup, 8);
        let words = generate(&setup, seed, length, 4_096);
        let decoded = decode_with(&words, &mode, &ChunkLimits::default());
        let errors = expected_errors(&setup, seed, length as u64);
        planted += errors.len();
        assert_eq!(reported(&decoded.all), errors, "seed {seed} {mode:?}");
        assert_eq!(
            decoded.items,
            expected(&setup, seed, length as u64),
            "seed {seed}"
        );
        // A frame with an error is a red block, one without is green: as many red blocks as errors.
        let red_frames = decoded
            .lane()
            .iter()
            .filter(|a| {
                a.error && matches!(&a.text, Text::Message { key, .. } if *key == "ann-spi-frame")
            })
            .count();
        assert_eq!(red_frames, errors.len(), "seed {seed}");
        assert_eq!(decoded.refused, 0);
    }
    assert!(planted > 300, "errors were planted: {planted}");
}

#[test]
fn without_the_errors_option_nothing_is_planted() {
    let mode = Mode::default_mode();
    let setup = setup_with(&mode, &[("error_rate", 2)]);
    for seed in 0..50 {
        assert!(expected_errors(&setup, seed, frames(&setup, 8) as u64).is_empty());
    }
}
