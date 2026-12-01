//! Decoding SPI frames with the default settings (spec 019, user story 1).
//!
//! Every expectation is written by hand from the positions the bus builder reports: a word is a
//! block from the clock edge before its first bit to the clock edge after its last, the whole frame
//! is a block below, each sampling edge is an arrow on the clock, the start and the end of a frame
//! are dots on the enable line.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::spi::{Bus, CLK, EN, Mode, decode, expected_frame, sorted};
use la_decoders::model::Shape;

#[test]
fn a_frame_of_three_bytes_gives_the_words_the_marks_and_one_frame() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(64);
    // A flash "read ID": 9F, then two bytes back.
    let info = bus.frame(&[0x9F, 0x00, 0x00], &[0x00, 0xEF, 0x40]);
    bus.idle(64);
    let decoded = decode(&bus.words(), &mode);
    assert_eq!(decoded.all, sorted(expected_frame(&mode, &info)));
    assert_eq!(decoded.refused, 0);
    assert_eq!(info.words.len(), 3);
    assert_eq!(decoded.overlay(CLK).len(), 24);
    assert_eq!(decoded.overlay(EN).len(), 2);
    assert!(decoded.all.iter().all(|a| !a.error));
}

#[test]
fn the_marks_name_no_colour_and_have_the_shapes_of_the_decoder() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(32);
    bus.frame(&[0xA5], &[0x5A]);
    bus.idle(32);
    let decoded = decode(&bus.words(), &mode);
    for mark in decoded.overlay(CLK) {
        assert_eq!(mark.style.colour, None);
        assert_eq!(mark.style.shape, Shape::Arrow);
    }
    for mark in decoded.overlay(EN) {
        assert_eq!(mark.style.colour, None);
        assert_eq!(mark.style.shape, Shape::Dot);
    }
}

#[test]
fn two_frames_are_two_frames_and_the_second_does_not_continue_the_first() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(40);
    let first = bus.frame(&[0x12, 0x34], &[0xAB, 0xCD]);
    bus.idle(40);
    let second = bus.frame(&[0x56], &[0xEF]);
    bus.idle(40);
    let decoded = decode(&bus.words(), &mode);
    let mut expected = expected_frame(&mode, &first);
    expected.extend(expected_frame(&mode, &second));
    assert_eq!(decoded.all, sorted(expected));
    assert_eq!(
        decoded
            .lane()
            .iter()
            .filter(|a| a.style.shape == Shape::Whole)
            .count(),
        2
    );
}

#[test]
fn clock_pulses_while_the_enable_line_is_inactive_give_nothing() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(40);
    bus.inactive_pulses(12);
    bus.idle(40);
    let info = bus.frame(&[0x77], &[0x88]);
    bus.idle(40);
    bus.inactive_pulses(5);
    bus.idle(40);
    let decoded = decode(&bus.words(), &mode);
    assert_eq!(decoded.all, sorted(expected_frame(&mode, &info)));
}

#[test]
fn only_one_data_line_shows_one_value() {
    for (mosi, miso, key) in [
        (true, false, "ann-spi-word-mosi"),
        (false, true, "ann-spi-word-miso"),
    ] {
        let mode = Mode {
            mosi,
            miso,
            ..Mode::default_mode()
        };
        let mut bus = Bus::new(mode);
        bus.idle(40);
        let info = bus.frame(&[0x3C], &[0xC3]);
        bus.idle(40);
        let decoded = decode(&bus.words(), &mode);
        assert_eq!(decoded.all, sorted(expected_frame(&mode, &info)));
        assert!(decoded.lane().iter().any(
            |a| matches!(&a.text, la_decoders::model::Text::Message { key: k, .. } if *k == key)
        ));
    }
}
