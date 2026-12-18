//! Generate, decode and compare for the UART decoder (spec 020, user story 3, constitution Principle
//! XI). For many seeds and every combination of the settings the generator makes a signal, the decoder
//! reads it back and the items must be exactly what `expected()` says.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::uart::{Cfg, decode_with, setup};
use la_decoders::ChannelRef;
use la_decoders::generators::uart::{
    PlantedError, claims, expected, expected_errors, slot_length, source,
};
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

/// Every combination of the settings the spec names: 5 word sizes, 5 parities, 3 stop bits, 2 orders,
/// 2 polarities and 3 modes; the baud rates alternate between ones that divide the sample rate and ones
/// that do not.
fn combinations() -> Vec<Cfg> {
    let mut all = Vec::new();
    for data_bits in 5_u8..=9 {
        for parity in 0_u8..5 {
            for stop_halves in [2_u8, 3, 4] {
                for msb in [false, true] {
                    for invert in [false, true] {
                        for mode in 0_u8..3 {
                            let n = all.len();
                            all.push(Cfg {
                                baud: [9_600, 10_000, 115_200, 250_000, 333_333][n % 5],
                                data_bits,
                                parity,
                                stop_halves,
                                msb,
                                invert,
                                mode,
                                ..Cfg::default_cfg()
                            });
                        }
                    }
                }
            }
        }
    }
    all
}

fn setup_with(cfg: &Cfg, generator: &[(&str, i64)]) -> Setup {
    let mut setup = setup(cfg);
    for (key, value) in generator {
        setup.generator.insert((*key).to_owned(), *value);
    }
    setup
}

/// `length` samples from the generator, asked for in pieces of `chunk`.
fn generate(setup: &Setup, cfg: &Cfg, seed: u64, length: usize, chunk: usize) -> Vec<u32> {
    let mut source = source(setup, seed, cfg.rate).expect("a source");
    let mut words = vec![0_u32; length];
    let mut start = 0;
    for piece in words.chunks_mut(chunk) {
        source.fill(start as u64, piece);
        start += piece.len();
    }
    words
}

fn slots(setup: &Setup, cfg: &Cfg, count: u64) -> usize {
    usize::try_from(slot_length(setup, cfg.rate).unwrap() * count).unwrap()
}

#[test]
fn the_decoder_reads_back_what_the_generator_wrote_for_many_seeds_and_every_setting() {
    let combinations = combinations();
    assert_eq!(combinations.len(), 900);
    let runs = seeds().max(combinations.len() as u64 * 2);
    for seed in 0..runs {
        let cfg = combinations[(seed % combinations.len() as u64) as usize];
        let setup = setup_with(&cfg, &[]);
        let length = slots(&setup, &cfg, 5);
        let words = generate(&setup, &cfg, seed, length, 4_096);
        let decoded = decode_with(&words, &cfg, &ChunkLimits::default());
        let items = expected(&setup, seed, cfg.rate, length as u64);
        assert!(items.len() >= 5, "seed {seed}: too little traffic to test");
        assert_eq!(decoded.items, items, "seed {seed} {cfg:?}");
        assert!(
            decoded.all.iter().all(|a| !a.error),
            "seed {seed}: an error without errors planted"
        );
        assert_eq!(decoded.refused, 0, "seed {seed}");
    }
}

#[test]
fn the_signal_does_not_depend_on_how_it_is_asked_for_and_follows_the_seed() {
    let cfg = Cfg::default_cfg();
    for seed in [0_u64, 1, 77, u64::MAX] {
        let setup = setup_with(&cfg, &[]);
        let length = slots(&setup, &cfg, 3);
        let reference = generate(&setup, &cfg, seed, length, length);
        for chunk in [1, 7, 4_096] {
            assert_eq!(
                generate(&setup, &cfg, seed, length, chunk),
                reference,
                "seed {seed} chunk {chunk}"
            );
        }
        assert_ne!(
            generate(&setup, &cfg, seed.wrapping_add(1), length, 100),
            reference
        );
    }
}

#[test]
fn only_the_channel_of_the_line_carries_the_signal_and_a_slot_begins_idle() {
    let cfg = Cfg::default_cfg();
    let setup = setup_with(&cfg, &[]);
    let length = slots(&setup, &cfg, 4);
    let words = generate(&setup, &cfg, 5, length, 512);
    assert!(words.iter().all(|w| w & !1 == 0));
    assert!(words.iter().any(|w| w & 1 == 0));
    let slot = slots(&setup, &cfg, 1);
    for k in 0..4 {
        assert_eq!(words[k * slot] & 1, 1, "slot {k} does not begin idle");
    }
    // Inverted, idle is low.
    let inverted = Cfg {
        invert: true,
        ..cfg
    };
    let setup = setup_with(&inverted, &[]);
    let words = generate(&setup, &inverted, 5, length, 512);
    assert_eq!(words[0] & 1, 0);
}

#[test]
fn a_rate_too_low_for_the_baud_rate_gives_no_source() {
    let cfg = Cfg::default_cfg();
    let setup = setup_with(&cfg, &[]);
    assert!(source(&setup, 1, 28_799).is_none());
    assert!(source(&setup, 1, 28_800).is_some());
}

/// The planted errors the decoder reported, as the generator names them.
fn reported(all: &[Annotation]) -> Vec<PlantedError> {
    let mut found = Vec::new();
    for a in all.iter().filter(|a| a.error && a.target == Target::Lane) {
        let Text::Message { key, .. } = &a.text else {
            continue;
        };
        match (*key, a.kind) {
            ("ann-uart-error-parity", Kind::Point { at }) => {
                found.push(PlantedError::BadParity { at });
            }
            ("ann-uart-error-framing", Kind::Point { at }) => {
                found.push(PlantedError::BadStop { at });
            }
            ("ann-uart-break", Kind::Range { start, end }) => {
                found.push(PlantedError::Break { start, end });
            }
            _ => {}
        }
    }
    found.sort_by_key(PlantedError::position);
    found.dedup();
    found
}

#[test]
fn each_planted_error_is_reported_once_at_its_place_and_nothing_else() {
    let mut planted = 0;
    for (seed, cfg) in combinations().into_iter().cycle().take(900).enumerate() {
        let seed = seed as u64;
        let setup = setup_with(&cfg, &[("errors", 1), ("error_rate", 2)]);
        let length = slots(&setup, &cfg, 6);
        let words = generate(&setup, &cfg, seed, length, 4_096);
        let decoded = decode_with(&words, &cfg, &ChunkLimits::default());
        let errors = expected_errors(&setup, seed, cfg.rate, length as u64);
        planted += errors.len();
        assert_eq!(reported(&decoded.all), errors, "seed {seed} {cfg:?}");
        assert_eq!(
            decoded.items,
            expected(&setup, seed, cfg.rate, length as u64),
            "seed {seed} {cfg:?}"
        );
        assert_eq!(decoded.refused, 0);
    }
    assert!(planted > 500, "errors were planted: {planted}");
}

#[test]
fn without_the_errors_option_nothing_is_planted() {
    let cfg = Cfg::default_cfg();
    let setup = setup_with(&cfg, &[("error_rate", 2)]);
    for seed in 0..50 {
        assert!(expected_errors(&setup, seed, cfg.rate, slots(&setup, &cfg, 8) as u64).is_empty());
    }
}

#[test]
fn a_claim_is_made_for_each_channel_from_its_first_setup() {
    let cfg = Cfg::default_cfg();
    let first = setup(&cfg);
    let mut second = setup(&cfg);
    second.instance = 2;
    second
        .options
        .insert("baud".into(), la_decoders::setup::Value::Integer(115_200));
    let mut other = setup(&cfg);
    other.instance = 3;
    other
        .channels
        .insert("line".into(), ChannelRef::Physical(2));
    let made = claims(&[first.clone(), second, other]);
    assert_eq!(made.len(), 2);
    assert_eq!(made[0].channels, 1);
    assert_eq!(made[1].channels, 4);
    // The claim of the shared channel is the first setup's signal.
    let mut from_claim = (made[0].make)(9, cfg.rate).unwrap();
    let mut direct = source(&first, 9, cfg.rate).unwrap();
    let (mut a, mut b) = (vec![0_u32; 3_000], vec![0_u32; 3_000]);
    from_claim.fill(100, &mut a);
    direct.fill(100, &mut b);
    assert_eq!(a, b);
    // Nothing is claimed without a line or with a bad option.
    let mut bad = setup(&cfg);
    bad.options
        .insert("baud".into(), la_decoders::setup::Value::Integer(0));
    assert!(claims(&[bad]).is_empty());
    assert!((made[0].make)(9, 1_000).is_none());
}
