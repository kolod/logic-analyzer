//! Cutting the bytes of a line into messages at the silences (spec 021, research R7).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::modbus::{Delivery, Wire, answer3, one, read3, run, run_at, run_with, setup, two};
use la_decoders::decoders::modbus::items::{MESSAGE, TOO_LONG};

/// How many messages (not the items of unanswered requests) a decode holds.
fn count(decoded: &common::modbus::Decoded) -> usize {
    decoded
        .events()
        .iter()
        .filter(|(e, _, _)| e.tag == MESSAGE)
        .count()
}
use la_decoders::setup::Value;

/// Two requests with `gap` samples between the last byte of the first and the first byte of the second,
/// characters of `character` samples, one input; the number of messages read.
fn messages(character: u64, gap: u64, options: &[(&str, Value)]) -> usize {
    let wire = Wire::new(character);
    let mut line = wire.bytes(&read3(1, 0, 1), 100_000);
    let end = Wire::end_of(&line);
    line.extend(wire.bytes(&read3(1, 0, 1), end + gap));
    let length = Wire::end_of(&line) + 100_000;
    let setup = setup(&[("tx", 1)], options);
    count(&run(std::slice::from_ref(&line), &setup, length))
}

#[test]
fn below_19200_baud_the_silence_is_three_and_a_half_characters() {
    // 9600 baud, 11 bits: 1146 samples at 1 MHz; 3.5 characters are 4011.
    assert_eq!(messages(1_146, 4_010, &[]), 1);
    assert_eq!(messages(1_146, 4_011, &[]), 2);
    // 19200 baud: 572 samples; 3.5 characters are 2002.
    assert_eq!(messages(572, 2_001, &[]), 1);
    assert_eq!(messages(572, 2_002, &[]), 2);
    // Characters of 1000 samples: 3500.
    assert_eq!(messages(1_000, 3_499, &[]), 1);
    assert_eq!(messages(1_000, 3_500, &[]), 2);
}

#[test]
fn above_19200_baud_the_silence_is_1750_microseconds() {
    // 38400 baud (286 samples) and 115200 baud (95 samples) at 1 MHz.
    for character in [286, 95] {
        assert_eq!(messages(character, 1_749, &[]), 1, "{character}");
        assert_eq!(messages(character, 1_750, &[]), 2, "{character}");
    }
}

#[test]
fn the_silence_setting_replaces_the_automatic_silence() {
    let five_hundred = [("silence_us", Value::Integer(500))];
    assert_eq!(messages(1_000, 499, &five_hundred), 1);
    assert_eq!(messages(1_000, 500, &five_hundred), 2);
    // A longer one joins what the automatic one would split.
    let long = [("silence_us", Value::Integer(20_000))];
    assert_eq!(messages(1_000, 10_000, &long), 1);
}

#[test]
fn the_microseconds_follow_the_sample_rate_of_the_capture() {
    // The silence is converted with the rate of the capture, rounded up: 1750 µs at 4 MHz is 7000
    // samples (a character of 100 samples is 25 µs there, so the fixed silence applies).
    let wire = Wire::new(100);
    let length = 400_000;
    for (gap, wanted) in [(7_000, 2), (6_999, 1)] {
        let mut line = wire.bytes(&read3(1, 0, 1), 100_000);
        let end = Wire::end_of(&line);
        line.extend(wire.bytes(&read3(1, 0, 1), end + gap));
        let decoded = run_at(
            4_000_000,
            std::slice::from_ref(&line),
            &setup(&[("tx", 1)], &[]),
            length,
        );
        assert_eq!(count(&decoded), wanted, "gap {gap}");
    }
}

#[test]
fn more_than_256_bytes_are_a_message_that_is_too_long_and_the_rest_starts_another() {
    let wire = Wire::new(100);
    let bytes = vec![0x55; 300];
    let line = wire.bytes(&bytes, 50_000);
    let decoded = run(&[line], &setup(&[("tx", 1)], &[]), 150_000);
    let events = decoded.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].0.flags & TOO_LONG, TOO_LONG);
    assert_eq!((events[0].1, events[0].2), (50_000, 50_000 + 256 * 100));
    assert_eq!(
        (events[1].1, events[1].2),
        (50_000 + 256 * 100, 50_000 + 300 * 100)
    );
    assert_eq!(events[0].0.data.len(), 252);
}

#[test]
fn the_result_is_the_same_whole_and_as_the_capture_grows() {
    let wire = Wire::new(1_000);
    let tx = wire.bytes(&read3(17, 107, 3), 10_000);
    let rx = wire.bytes(&answer3(17, &[1, 2, 3]), 22_000);
    let reference = run(&[tx.clone(), rx.clone()], &two(), 50_000);
    assert_eq!(reference.items.len(), 2);
    for step in [1, 7, 1_000, 3_333, 60_000] {
        let grown = run_with(
            &[tx.clone(), rx.clone()],
            &two(),
            50_000,
            Delivery::Growing(step),
            true,
        );
        assert_eq!(grown.all, reference.all, "step {step}");
        assert_eq!(grown.items, reference.items, "step {step}");
    }
}

#[test]
fn a_cut_pass_shows_the_message_it_has_and_is_incomplete() {
    let wire = Wire::new(1_000);
    let line = wire.bytes(&read3(17, 107, 3), 10_000);
    // The message ends at 18,000; the silence is 3,500 and a character 1,000 more: 22,500.
    for length in [22_000, 23_000] {
        let cut = run_with(
            std::slice::from_ref(&line),
            &one(),
            length,
            Delivery::Whole,
            false,
        );
        assert_eq!(count(&cut), 1, "length {length}");
        assert!(cut.incomplete, "length {length}");
        // Its check value is right: it is not shown as incomplete.
        assert_eq!(cut.events()[0].0.flags, 0, "length {length}");
    }
}
