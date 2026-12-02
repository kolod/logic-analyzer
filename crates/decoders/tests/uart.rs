//! Decoding UART frames with the default settings (spec 020, user story 1).
//!
//! Every expectation is written by hand from the instants the line builder reports: a frame is a block
//! from its start edge to the end of its last stop bit, a dot is at the start edge, an arrow at the
//! instant each bit is read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::uart::{Cfg, Faults, Line, decode, expected_byte, sorted};
use la_decoders::model::Shape;

#[test]
fn four_frames_give_four_blocks_with_their_bytes_marks_and_texts() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 24_000);
    let mut expected = Vec::new();
    for (start, value) in [(2_000, 0x48), (6_000, 0x69), (10_000, 0x0D), (14_000, 0x0A)] {
        let info = line.frame(start, value, Faults::default());
        expected.extend(expected_byte(&cfg, &info));
    }
    let decoded = decode(&line.words(), &cfg);
    assert_eq!(decoded.all, sorted(expected));
    assert_eq!(decoded.refused, 0);
    assert!(decoded.errors().is_empty());
    // Ten bits are read in a frame: the start bit, eight data bits and the stop bit.
    assert_eq!(decoded.overlay().len(), 4 * (1 + 10));
    assert_eq!(decoded.lane().len(), 4);
}

#[test]
fn the_text_of_a_block_has_the_character_of_a_printable_byte_only() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 12_000);
    line.frame(2_000, 0x48, Faults::default());
    line.frame(6_000, 0x0A, Faults::default());
    let decoded = decode(&line.words(), &cfg);
    let keys: Vec<String> = decoded
        .lane()
        .iter()
        .map(|a| match &a.text {
            la_decoders::model::Text::Message { key, .. } => (*key).to_owned(),
            la_decoders::model::Text::Literal(t) => t.clone(),
        })
        .collect();
    assert_eq!(keys, ["ann-uart-char-full", "ann-uart-byte-full"]);
}

#[test]
fn frames_sent_back_to_back_and_with_pauses_are_all_read() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 30_000);
    let mut expected = Vec::new();
    // Four frames with no pause between them, then two after a pause.
    let mut start = 2_000;
    for value in [0x01, 0xFE, 0x55, 0xAA] {
        let info = line.frame(start, value, Faults::default());
        expected.extend(expected_byte(&cfg, &info));
        start = line.next_start(start);
    }
    for (at, value) in [(start + 5_000, 0x31), (start + 9_000, 0x32)] {
        let info = line.frame(at, value, Faults::default());
        expected.extend(expected_byte(&cfg, &info));
    }
    let decoded = decode(&line.words(), &cfg);
    assert_eq!(decoded.all, sorted(expected));
    assert!(decoded.errors().is_empty());
}

#[test]
fn a_wrong_baud_rate_does_not_give_the_same_bytes() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 24_000);
    let mut expected = Vec::new();
    for (start, value) in [(2_000, 0x48), (6_000, 0x69), (10_000, 0x0D), (14_000, 0x0A)] {
        let info = line.frame(start, value, Faults::default());
        expected.extend(expected_byte(&cfg, &info));
    }
    let right = decode(&line.words(), &cfg);
    assert_eq!(right.all, sorted(expected));
    for baud in [4_800, 19_200, 115_200] {
        let wrong = decode(&line.words(), &Cfg { baud, ..cfg });
        assert_ne!(wrong.lane(), right.lane(), "read at {baud}");
    }
}

#[test]
fn the_marks_name_no_colour_and_have_the_shapes_of_the_decoder() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 8_000);
    line.frame(2_000, 0x5A, Faults::default());
    let decoded = decode(&line.words(), &cfg);
    let marks = decoded.overlay();
    assert!(!marks.is_empty());
    for mark in &marks {
        assert_eq!(mark.style.colour, None);
        assert!(matches!(mark.style.shape, Shape::Dot | Shape::Arrow));
    }
    assert_eq!(
        marks.iter().filter(|m| m.style.shape == Shape::Dot).count(),
        1
    );
}

#[test]
fn the_arrows_sit_in_the_middle_of_the_bits() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 8_000);
    let info = line.frame(2_000, 0x5A, Faults::default());
    // 104.17 samples to a bit: bit n is read 52.08 + n * 104.17 samples after the start edge.
    for (n, at) in info.instants.iter().enumerate() {
        let wanted = 2_000.0 + 104.1667 * (n as f64 + 0.5);
        assert!(
            (*at as f64 - wanted).abs() <= 1.0,
            "bit {n}: {at} against {wanted}"
        );
    }
    let decoded = decode(&line.words(), &cfg);
    let arrows: Vec<u64> = decoded
        .overlay()
        .iter()
        .filter(|a| a.style.shape == Shape::Arrow)
        .map(|a| a.span().0)
        .collect();
    let mut wanted = info.instants.clone();
    wanted.sort_unstable();
    let mut got = arrows;
    got.sort_unstable();
    assert_eq!(got, wanted);
}
