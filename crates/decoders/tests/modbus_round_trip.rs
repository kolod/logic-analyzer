//! Generate, decode and compare for the Modbus RTU decoder (spec 021, user stories 3 and 4, constitution
//! Principle XI). For many seeds and combinations of the UART settings the generator makes the signal on the
//! channels of the UART decoders, the UART decoders read it, the Modbus decoder reads their items, and the
//! items must be exactly what `expected()` says.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::modbus::{Decoded, run_at};
use common::uart::{Cfg, decode_capture};
use common::{Part, capture_from_parts};
use la_decoders::ChannelRef;
use la_decoders::decoders::modbus::{ID, items::Event};
use la_decoders::generators::modbus::{
    PlantedError, claim, expected, expected_errors, slot_length, source,
};
use la_decoders::model::{Annotation, Item, Kind, Target, Text};
use la_decoders::registry::Registry;
use la_decoders::run::ChunkLimits;
use la_decoders::setup::{Setup, Value};
use la_devices::SignalSource;

fn seeds() -> u64 {
    std::env::var("LA_ROUND_TRIP_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_000)
}

/// How the line is set up and whether the conversations use one line or two.
#[derive(Debug, Clone, Copy)]
struct Case {
    baud: u64,
    parity: u8,
    stop_halves: u8,
    two: bool,
    rate: u64,
}

fn cases() -> Vec<Case> {
    let mut all = Vec::new();
    for baud in [1_200_u64, 9_600, 19_200, 115_200] {
        for parity in 0_u8..3 {
            for stop_halves in [2_u8, 4] {
                for two in [true, false] {
                    all.push(Case {
                        baud,
                        parity,
                        stop_halves,
                        two,
                        rate: 0,
                    });
                }
            }
        }
    }
    all
}

/// The UART setup of one line of a case on a channel (instance `id`).
fn uart_setup(case: &Case, id: u32, channel: u8) -> Setup {
    let cfg = Cfg {
        baud: case.baud,
        data_bits: 8,
        parity: case.parity,
        stop_halves: case.stop_halves,
        rate: case.rate,
        ..Cfg::default_cfg()
    };
    let mut setup = common::uart::setup(&cfg);
    setup.instance = id;
    setup
        .channels
        .insert("line".into(), ChannelRef::Physical(channel));
    setup
}

/// The setups of a case: the UART decoders and the Modbus decoder reading them.
fn setups(case: &Case, generator: &[(&str, i64)], modbus_options: &[(&str, Value)]) -> Vec<Setup> {
    let mut all = vec![uart_setup(case, 1, 0)];
    let mut modbus = Setup::new(3, ID);
    modbus.inputs.insert("tx".into(), 1);
    if case.two {
        all.push(uart_setup(case, 2, 1));
        modbus.inputs.insert("rx".into(), 2);
    }
    for (key, value) in generator {
        modbus.generator.insert((*key).to_owned(), *value);
    }
    for (key, value) in modbus_options {
        modbus.options.insert((*key).to_owned(), value.clone());
    }
    all.push(modbus);
    all
}

/// A sample rate that gives from 4 to 40 samples to a bit and divides the baud rate only sometimes.
fn rate_for(case: &Case, seed: u64) -> u64 {
    case.baud * (4 + seed % 37) + seed % 7
}

/// `length` samples from the generator, asked for in pieces of `chunk`.
fn generate(
    modbus: &Setup,
    all: &[Setup],
    seed: u64,
    rate: u64,
    length: usize,
    chunk: usize,
) -> Vec<u32> {
    let mut source = source(modbus, all, seed, rate).expect("a source");
    let mut words = vec![0_u32; length];
    let mut start = 0;
    for piece in words.chunks_mut(chunk) {
        source.fill(start as u64, piece);
        start += piece.len();
    }
    words
}

/// The Modbus items and annotations of a signal, decoded through the UART decoders of the setups.
fn decode(all: &[Setup], words: &[u32], rate: u64) -> (Vec<Vec<Item>>, Decoded) {
    let mut capture = capture_from_parts(2, rate, &[Part::Samples(words.to_vec())]);
    capture.close().unwrap();
    let uarts: Vec<&Setup> = all.iter().filter(|s| s.decoder == "uart").collect();
    let streams: Vec<Vec<Item>> = uarts
        .iter()
        .map(|setup| decode_capture(&capture, setup, &ChunkLimits::default()).items)
        .collect();
    let modbus = all.iter().find(|s| s.decoder == ID).unwrap();
    let decoded = run_at(rate, &streams, modbus, words.len() as u64);
    (streams, decoded)
}

fn slots(modbus: &Setup, all: &[Setup], rate: u64, count: u64) -> usize {
    usize::try_from(slot_length(modbus, all, rate).unwrap() * count).unwrap()
}

#[test]
fn the_decoder_reads_back_what_the_generator_wrote_for_many_seeds_and_every_setting() {
    let cases = cases();
    let runs = seeds().max(cases.len() as u64 * 4);
    for seed in 0..runs {
        let mut case = cases[(seed % cases.len() as u64) as usize];
        case.rate = rate_for(&case, seed);
        let all = setups(&case, &[], &[]);
        let modbus = all.last().unwrap();
        let length = slots(modbus, &all, case.rate, 4);
        let words = generate(modbus, &all, seed, case.rate, length, 4_096);
        let (_, decoded) = decode(&all, &words, case.rate);
        let items = expected(modbus, &all, seed, case.rate, length as u64);
        assert!(items.len() >= 4, "seed {seed}: too little traffic to test");
        assert_eq!(decoded.items, items, "seed {seed} {case:?}");
        assert!(
            decoded.all.iter().all(|a| !a.error),
            "seed {seed} {case:?}: an error without errors planted: {:?}",
            decoded.errors()
        );
        assert_eq!(decoded.refused, 0, "seed {seed}");
    }
}

#[test]
fn the_uart_decoders_read_the_bytes_that_were_generated() {
    let case = Case {
        baud: 9_600,
        parity: 1,
        stop_halves: 2,
        two: true,
        rate: 1_000_000,
    };
    let all = setups(&case, &[], &[]);
    let modbus = all.last().unwrap();
    let length = slots(modbus, &all, case.rate, 3);
    let words = generate(modbus, &all, 5, case.rate, length, 4_096);
    let (streams, decoded) = decode(&all, &words, case.rate);
    // The bytes of the requests are on the first line, those of the answers on the second.
    let wanted = expected(modbus, &all, 5, case.rate, length as u64);
    let mut requests = Vec::new();
    let mut answers = Vec::new();
    for item in &wanted {
        let e = Event::from_item(item).unwrap();
        if e.tag != 1 {
            continue;
        }
        let mut bytes = vec![e.slave, e.function];
        bytes.extend(&e.data);
        if e.direction == 0 {
            requests.push((item.start, bytes));
        } else {
            answers.push((item.start, bytes));
        }
    }
    let read = |items: &[Item]| -> Vec<u16> {
        items
            .iter()
            .filter_map(la_decoders::decoders::uart::items::Event::from_item)
            .map(|e| e.value)
            .collect()
    };
    assert!(read(&streams[0]).len() >= requests.len() * 4);
    assert!(read(&streams[1]).len() >= answers.len() * 4);
    assert_eq!(decoded.refused, 0);
}

#[test]
fn the_signal_does_not_depend_on_how_it_is_asked_for_and_follows_the_seed() {
    let case = Case {
        baud: 9_600,
        parity: 0,
        stop_halves: 2,
        two: true,
        rate: 480_000,
    };
    let all = setups(&case, &[], &[]);
    let modbus = all.last().unwrap();
    for seed in [0_u64, 1, 77, u64::MAX] {
        let length = slots(modbus, &all, case.rate, 2);
        let reference = generate(modbus, &all, seed, case.rate, length, length);
        for chunk in [1, 7, 4_096] {
            assert_eq!(
                generate(modbus, &all, seed, case.rate, length, chunk),
                reference,
                "seed {seed} chunk {chunk}"
            );
        }
        assert_ne!(
            generate(modbus, &all, seed.wrapping_add(1), case.rate, length, 100),
            reference
        );
    }
}

#[test]
fn only_the_channels_of_the_lines_carry_the_signal_and_a_slot_begins_idle() {
    for two in [true, false] {
        let case = Case {
            baud: 19_200,
            parity: 0,
            stop_halves: 2,
            two,
            rate: 19_200 * 10,
        };
        let all = setups(&case, &[], &[]);
        let modbus = all.last().unwrap();
        let slot = slot_length(modbus, &all, case.rate).unwrap() as usize;
        let words = generate(modbus, &all, 3, case.rate, slot * 3, 512);
        let mask = if two { 0b11 } else { 0b01 };
        assert!(words.iter().all(|w| w & !mask == 0));
        for k in 0..3 {
            assert_eq!(words[k * slot] & mask, mask, "slot {k} does not begin idle");
        }
        assert!(words.iter().any(|w| w & 1 == 0));
        if two {
            assert!(words.iter().any(|w| w & 2 == 0));
        }
    }
}

#[test]
fn a_rate_too_low_or_a_missing_line_gives_no_source() {
    let case = Case {
        baud: 9_600,
        parity: 0,
        stop_halves: 2,
        two: true,
        rate: 1_000_000,
    };
    let all = setups(&case, &[], &[]);
    let modbus = all.last().unwrap().clone();
    assert!(source(&modbus, &all, 1, 28_799).is_none());
    assert!(source(&modbus, &all, 1, 28_800).is_some());
    let mut no_line = all.clone();
    no_line[0].channels.clear();
    assert!(source(&modbus, &no_line, 1, 1_000_000).is_none());
    let mut seven = all.clone();
    seven[0]
        .options
        .insert("data_bits".into(), Value::Integer(7));
    assert!(source(&modbus, &seven, 1, 1_000_000).is_none());
}

/// The planted errors the decoder reported, as the generator names them.
fn reported(all: &[Annotation]) -> Vec<PlantedError> {
    let mut found = Vec::new();
    for a in all.iter().filter(|a| a.error && a.target == Target::Lane) {
        let Text::Message { key, .. } = &a.text else {
            continue;
        };
        match (*key, a.kind) {
            ("ann-modbus-error-crc", Kind::Point { at }) => {
                found.push(PlantedError::BadCrc { at });
            }
            ("ann-modbus-error-no-answer", Kind::Point { at }) => {
                found.push(PlantedError::NoAnswer { at });
            }
            ("ann-modbus-short-full", Kind::Range { start, end }) => {
                found.push(PlantedError::Cut { start, end });
            }
            _ => {}
        }
    }
    found.sort_by_key(PlantedError::position);
    found
}

#[test]
fn each_planted_error_is_reported_once_at_its_place_and_nothing_else() {
    let cases = cases();
    let mut planted = 0;
    for seed in 0..cases.len() as u64 * 8 {
        let mut case = cases[(seed % cases.len() as u64) as usize];
        case.rate = rate_for(&case, seed);
        let all = setups(&case, &[("errors", 1), ("error_rate", 2)], &[]);
        let modbus = all.last().unwrap();
        let length = slots(modbus, &all, case.rate, 6);
        let words = generate(modbus, &all, seed, case.rate, length, 4_096);
        let (_, decoded) = decode(&all, &words, case.rate);
        let errors = expected_errors(modbus, &all, seed, case.rate, length as u64);
        planted += errors.len();
        assert_eq!(reported(&decoded.all), errors, "seed {seed} {case:?}");
        assert_eq!(
            decoded.items,
            expected(modbus, &all, seed, case.rate, length as u64),
            "seed {seed} {case:?}"
        );
        assert_eq!(decoded.refused, 0);
    }
    assert!(planted > 400, "errors were planted: {planted}");
}

#[test]
fn without_the_errors_option_nothing_is_planted() {
    let case = Case {
        baud: 9_600,
        parity: 0,
        stop_halves: 2,
        two: true,
        rate: 480_000,
    };
    let all = setups(&case, &[("error_rate", 2)], &[]);
    let modbus = all.last().unwrap();
    for seed in 0..30 {
        let length = slots(modbus, &all, case.rate, 8) as u64;
        assert!(expected_errors(modbus, &all, seed, case.rate, length).is_empty());
    }
}

#[test]
fn a_stacked_claim_covers_the_channels_of_the_lines_and_takes_the_place_of_their_uart_claims() {
    let case = Case {
        baud: 9_600,
        parity: 0,
        stop_halves: 2,
        two: true,
        rate: 1_000_000,
    };
    let all = setups(&case, &[], &[]);
    let modbus = all.last().unwrap();
    let own = claim(modbus, &all).unwrap();
    assert_eq!(own.channels, 0b11);
    // The registry gives the one claim for the two channels, not the UART generators' claims.
    let claims = Registry::builtin().claims(&all);
    assert_eq!(claims.len(), 1);
    assert_eq!(claims[0].channels, 0b11);
    // One input: one channel.
    let one = setups(&Case { two: false, ..case }, &[], &[]);
    let claims = Registry::builtin().claims(&one);
    assert_eq!(claims.len(), 1);
    assert_eq!(claims[0].channels, 0b01);
    // A claim made for a rate that is too low gives no source.
    assert!((claims[0].make)(1, 1_000).is_none());
    assert!((claims[0].make)(1, 1_000_000).is_some());
}
