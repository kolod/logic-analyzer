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
use la_decoders::ChannelRef;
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
                                enable: true,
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
            // One block for each data line that is given, over the same time.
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
    found.dedup();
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

#[test]
fn without_an_enable_line_the_decoder_reads_back_what_the_generator_wrote() {
    for seed in 0..400_u64 {
        let mode = Mode {
            cpol: seed % 2 == 1,
            cpha: seed / 2 % 2 == 1,
            msb: seed / 4 % 2 == 0,
            bits: [1, 7, 8, 12, 32, 64][(seed / 8 % 6) as usize],
            mosi: seed % 3 != 1,
            miso: seed % 3 != 2,
            enable: false,
            ..Mode::default_mode()
        };
        // Errors cannot be planted without frames: asking for them changes nothing.
        let setup = setup_with(&mode, &[("errors", 1), ("error_rate", 2)]);
        let length = frames(&setup, 6);
        let words = generate(&setup, seed, length, 4_096);
        // No sample drives the enable channel.
        assert!(words.iter().all(|w| w & (1 << EN) == 0));
        let decoded = decode_with(&words, &mode, &ChunkLimits::default());
        let items = expected(&setup, seed, length as u64);
        assert!(items.len() >= 5, "seed {seed}: too little traffic to test");
        assert_eq!(decoded.items, items, "seed {seed} {mode:?}");
        assert!(expected_errors(&setup, seed, length as u64).is_empty());
        assert!(decoded.all.iter().all(|a| !a.error), "seed {seed}");
        assert_eq!(decoded.refused, 0, "seed {seed}");
    }
}

// ---------------------------------------------------------------------------------------------
// Several decoders on one bus: the same clock and data lines, an enable line of each. The master
// addresses the devices in turn, each with its own mode and word size.
// ---------------------------------------------------------------------------------------------

use common::spi::decode_setup_words;
use la_decoders::generators::spi::{bus_source, claims, expected_errors_in, expected_in};
use la_decoders::registry::Registry;

/// The first enable channel of the devices on a shared bus.
const FIRST_ENABLE: u8 = 3;

/// The setups of `devices` decoders on one bus: the clock and the data lines are shared, device `i`
/// has instance `i + 1`, its own enable channel and the mode of `modes[i % modes.len()]`.
fn shared_bus(devices: usize, modes: &[Mode], generator: &[(&str, i64)]) -> Vec<Setup> {
    (0..devices)
        .map(|i| {
            let mode = modes[i % modes.len()];
            let mut setup = setup_with(&mode, generator);
            setup.instance = u32::try_from(i + 1).unwrap();
            setup.channels.insert(
                "enable".into(),
                ChannelRef::Physical(FIRST_ENABLE + u8::try_from(i).unwrap()),
            );
            setup
        })
        .collect()
}

fn modes() -> Vec<Mode> {
    vec![
        Mode::default_mode(),
        Mode {
            cpol: true,
            cpha: true,
            bits: 12,
            msb: false,
            ..Mode::default_mode()
        },
        Mode {
            cpha: true,
            bits: 16,
            enable_high: true,
            ..Mode::default_mode()
        },
        Mode {
            cpol: true,
            bits: 5,
            miso: false,
            ..Mode::default_mode()
        },
    ]
}

fn longest_frame(setups: &[Setup]) -> u64 {
    setups
        .iter()
        .map(|s| Params::from_setup(s, 0).unwrap().frame_length())
        .max()
        .unwrap()
}

/// The samples of the shared bus, `slots` slots long.
fn bus_samples(setups: &[Setup], seed: u64, slots: u64) -> Vec<u32> {
    let mut source = bus_source(setups, CLK, seed).expect("a source");
    let slot = longest_frame(setups);
    let mut words = vec![0_u32; usize::try_from(slot * slots).unwrap()];
    for (index, piece) in words.chunks_mut(4_096).enumerate() {
        source.fill((index * 4_096) as u64, piece);
    }
    words
}

#[test]
fn only_one_device_is_selected_at_a_time_and_each_is_addressed() {
    let modes = modes();
    for seed in 0..60_u64 {
        let devices = 2 + (seed % 3) as usize;
        let setups = shared_bus(devices, &modes, &[]);
        let words = bus_samples(&setups, seed, 40);
        let mut frames = vec![0_u32; devices];
        let mut was_active = vec![false; devices];
        for word in &words {
            let mut active_now = 0;
            for i in 0..devices {
                let enable = FIRST_ENABLE + u8::try_from(i).unwrap();
                let high = word >> enable & 1 == 1;
                let active = high == modes[i % modes.len()].enable_high;
                if active {
                    active_now += 1;
                    if !was_active[i] {
                        frames[i] += 1;
                    }
                }
                was_active[i] = active;
            }
            assert!(active_now <= 1, "seed {seed}: two devices selected at once");
        }
        // Over forty slots every device was addressed, and the frames add up to the slots.
        assert!(frames.iter().all(|f| *f > 0), "seed {seed}: {frames:?}");
        assert_eq!(frames.iter().sum::<u32>(), 40, "seed {seed}: {frames:?}");
    }
}

#[test]
fn each_decoder_on_a_shared_bus_reads_back_the_frames_the_master_sent_to_its_device() {
    let modes = modes();
    for seed in 0..120_u64 {
        let devices = 2 + (seed % 3) as usize;
        let setups = shared_bus(devices, &modes, &[("max_words", 1 + (seed % 3) as i64)]);
        let words = bus_samples(&setups, seed, 24);
        let length = words.len() as u64;
        let mut total = 0;
        for (i, setup) in setups.iter().enumerate() {
            let channels = FIRST_ENABLE + u8::try_from(devices).unwrap();
            let decoded = decode_setup_words(&words, channels, setup, &ChunkLimits::default());
            let items = expected_in(&setups, i, seed, length);
            assert_eq!(decoded.items, items, "seed {seed} device {i}");
            assert!(
                decoded.all.iter().all(|a| !a.error),
                "seed {seed} device {i}"
            );
            assert_eq!(decoded.refused, 0, "seed {seed} device {i}");
            total += items.len();
        }
        assert!(total > 0, "seed {seed}: no traffic");
    }
}

#[test]
fn errors_planted_on_a_shared_bus_are_reported_by_the_decoder_of_the_device_they_were_sent_to() {
    let modes = modes();
    let mut planted = 0;
    for seed in 0..120_u64 {
        let setups = shared_bus(
            3,
            &modes,
            &[("errors", 1), ("error_rate", 2), ("max_words", 3)],
        );
        let words = bus_samples(&setups, seed, 30);
        let length = words.len() as u64;
        for (i, setup) in setups.iter().enumerate() {
            let decoded = decode_setup_words(&words, 6, setup, &ChunkLimits::default());
            let errors = expected_errors_in(&setups, i, seed, length);
            planted += errors.len();
            assert_eq!(reported(&decoded.all), errors, "seed {seed} device {i}");
            assert_eq!(decoded.items, expected_in(&setups, i, seed, length));
        }
    }
    assert!(planted > 100, "errors were planted: {planted}");
}

#[test]
fn the_signal_of_a_shared_bus_follows_the_seed_and_not_the_way_it_is_asked_for() {
    let setups = shared_bus(3, &modes(), &[]);
    let slot = longest_frame(&setups);
    let length = usize::try_from(slot * 10).unwrap();
    let ask = |seed: u64, chunk: usize| {
        let mut source = bus_source(&setups, CLK, seed).unwrap();
        let mut words = vec![0_u32; length];
        let mut start = 0;
        for piece in words.chunks_mut(chunk) {
            source.fill(start as u64, piece);
            start += piece.len();
        }
        words
    };
    let reference = ask(9, length);
    for chunk in [1, 7, 4_096] {
        assert_eq!(ask(9, chunk), reference, "chunk {chunk}");
    }
    assert_ne!(ask(10, 4_096), reference);
}

#[test]
fn a_device_alone_on_its_bus_is_the_plain_generator() {
    let mode = Mode::default_mode();
    let setup = setup_with(&mode, &[]);
    let length = frames(&setup, 4);
    let plain = generate(&setup, 5, length, 4_096);
    let mut source = bus_source(std::slice::from_ref(&setup), CLK, 5).unwrap();
    let mut words = vec![0_u32; length];
    source.fill(0, &mut words);
    assert_eq!(words, plain);
    assert_eq!(
        expected_in(std::slice::from_ref(&setup), 0, 5, length as u64),
        expected(&setup, 5, length as u64)
    );
}

#[test]
fn the_registry_makes_one_claim_for_each_bus_with_the_channels_of_all_its_devices() {
    let registry = Registry::builtin();
    let shared = shared_bus(3, &modes(), &[]);
    let claims_of = registry.claims(&shared);
    assert_eq!(claims_of.len(), 1);
    // The clock, MOSI, MISO and the three enable lines.
    let wanted = (1_u32 << CLK) | (1 << MOSI) | (1 << MISO) | (0b111 << FIRST_ENABLE);
    assert_eq!(claims_of[0].channels, wanted);
    // Another bus, on another clock channel, is another claim.
    let mut other = shared_bus(1, &modes(), &[]);
    other[0].instance = 9;
    other[0]
        .channels
        .insert("clk".into(), ChannelRef::Physical(6));
    other[0]
        .channels
        .insert("mosi".into(), ChannelRef::Physical(7));
    other[0]
        .channels
        .insert("miso".into(), ChannelRef::Physical(8));
    other[0]
        .channels
        .insert("enable".into(), ChannelRef::Physical(9));
    let mut both = shared.clone();
    both.extend(other);
    assert_eq!(registry.claims(&both).len(), 2);
    assert_eq!(claims(&both).len(), 2);
    // A setup that cannot be generated yet (no data line) gives no claim.
    let mut incomplete = shared_bus(1, &modes(), &[]);
    incomplete[0].channels.remove("mosi");
    incomplete[0].channels.remove("miso");
    assert!(registry.claims(&incomplete).is_empty());
}
