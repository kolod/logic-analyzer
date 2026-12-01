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
    // Two dots on the enable line for each frame, and two data lines of four words.
    assert_eq!(decoded.overlay(EN).len(), 4);
    assert_eq!(decoded.lane().len(), 6);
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
        (true, false, "ann-spi-word-mosi-full"),
        (false, true, "ann-spi-word-miso-full"),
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

/// The expected blocks of frames read without an enable line: the same words as with one, each block
/// reaching one pulse width before its first reading edge and after its last at most, so the pauses
/// between the frames are not part of any word.
fn without_enable(
    mode: &Mode,
    frames: &[common::spi::FrameInfo],
) -> Vec<la_decoders::model::Annotation> {
    let mut expected = Vec::new();
    for frame in frames {
        for word in &frame.words {
            expected.extend(common::spi::word_blocks(mode, word));
        }
        expected.extend(
            frame
                .sampling
                .iter()
                .map(|(at, rising)| common::spi::arrow(*at, *rising)),
        );
    }
    expected
}

#[test]
fn without_an_enable_line_the_whole_capture_is_one_frame_and_the_words_follow_each_other() {
    for (cpol, cpha) in [(false, false), (false, true), (true, false), (true, true)] {
        let mode = Mode {
            cpol,
            cpha,
            enable: false,
            ..Mode::default_mode()
        };
        let mut bus = Bus::new(mode);
        bus.idle(48);
        let first = bus.frame(&[0x9F, 0x01], &[0x00, 0xEF]);
        bus.idle(64);
        let second = bus.frame(&[0xC3], &[0x40]);
        bus.idle(48);
        let words = bus.words();
        let decoded = decode(&words, &mode);
        let expected = without_enable(&mode, &[first, second]);
        assert_eq!(decoded.all, sorted(expected), "cpol {cpol} cpha {cpha}");
        // There is no enable line, so no dot and no error.
        assert!(decoded.overlay(EN).is_empty());
        assert!(decoded.all.iter().all(|a| !a.error));
        assert_eq!(decoded.refused, 0);
    }
}
