//! Faults in the SPI signal: reported where they are, and the decoding goes on (spec 019, user
//! story 4), and random signals that must never break the decoder.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::spi::{
    Bus, CLK, EN, FrameInfo, LEAD, MISO, MOSI, Mode, SLOT, arrow, decode, decode_capture, dot,
    expected_frame, hex, incomplete_blocks, sorted, word_blocks,
};
use common::{Lcg, Part, capture_from_parts};
use la_decoders::model::{Annotation, Kind, Shape, Target, Text};
use la_decoders::run::ChunkLimits;

fn keyed(a: &Annotation, key: &str) -> bool {
    matches!(&a.text, Text::Message { key: k, .. } if *k == key)
}

fn is_word(a: &Annotation) -> bool {
    matches!(&a.text, Text::Message { key, .. } if key.starts_with("ann-spi-word"))
}

/// The bits of `value` (8 bits, most significant first).
fn bits8(value: u8) -> Vec<bool> {
    (0..8).map(|i| value >> (7 - i) & 1 != 0).collect()
}

#[test]
fn a_frame_that_ends_inside_a_word_gives_the_whole_words_and_the_bits_read() {
    for (cpol, cpha) in [(false, false), (false, true), (true, false), (true, true)] {
        let mode = Mode {
            cpol,
            cpha,
            mosi: true,
            miso: false,
            ..Mode::default_mode()
        };
        // 20 clock pulses: two words and the first four bits of a third.
        let mut mosi = bits8(0xA5);
        mosi.extend(bits8(0x3C));
        mosi.extend([true, false, true, true]);
        let miso = vec![false; mosi.len()];
        let mut bus = Bus::new(mode);
        bus.idle(48);
        let info: FrameInfo = bus.frame_bits(&mosi, &miso);
        bus.idle(48);
        let decoded = decode(&bus.words(), &mode);

        assert_eq!(info.words.len(), 3);
        let mut expected = vec![dot(info.start, true), dot(info.end, false)];
        expected.extend(word_blocks(&mode, &info.words[0]));
        expected.extend(word_blocks(&mode, &info.words[1]));
        // The word cut short runs to the end of the frame: 4 of 8 bits, value 0xB, an error.
        expected.extend(incomplete_blocks(
            &mode,
            info.words[2].start,
            info.end,
            4,
            "0xB",
            "",
            true,
        ));
        expected.extend(info.sampling.iter().map(|(at, r)| arrow(*at, *r)));
        assert_eq!(decoded.all, sorted(expected), "cpol {cpol} cpha {cpha}");
        assert_eq!(decoded.refused, 0);
    }
}

#[test]
fn a_clock_that_is_not_idle_when_the_frame_begins_is_reported_and_decoding_continues() {
    for cpol in [false, true] {
        let mode = Mode {
            cpol,
            ..Mode::default_mode()
        };
        let mut bus = Bus::new(mode);
        bus.idle(48);
        let info = bus.frame(&[0x42, 0x24], &[0x11, 0x22]);
        bus.idle(48);
        // The clock sits at the other level for the sample before the frame begins.
        bus.patch_clock(info.start - 1, !cpol);
        let decoded = decode(&bus.words(), &mode);
        let error: Vec<&Annotation> = decoded.all.iter().filter(|a| a.error).collect();
        let key = if cpol {
            "ann-spi-error-clock-not-idle-high"
        } else {
            "ann-spi-error-clock-not-idle-low"
        };
        assert_eq!(error.len(), 1, "cpol {cpol}: the mark");
        assert!(
            keyed(error[0], key)
                && error[0].kind == Kind::Point { at: info.start }
                && error[0].target == Target::Lane
        );
        // The words after it are all there: two words on each of the two lines.
        let words = decoded.lane().iter().filter(|a| is_word(a)).count();
        assert_eq!(words, 4, "cpol {cpol}");
    }
}

#[test]
fn a_capture_that_ends_inside_a_frame_shows_the_word_incomplete_and_no_error() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(48);
    let info = bus.frame(&[0xFF, 0x00], &[0x00, 0xFF]);
    // Cut before the leading edge of the third bit: two bits have been read.
    let cut = info.start + LEAD + SLOT * 2 + 2;
    let words: Vec<u32> = bus.words()[..cut as usize].to_vec();
    let decoded = decode(&words, &mode);
    assert!(decoded.all.iter().all(|a| !a.error));
    let mut expected = vec![dot(info.start, true)];
    // The word begins half a slot before its first reading edge, not at the start of the frame.
    let first = info.sampling[0].0 - SLOT / 2;
    expected.extend(incomplete_blocks(&mode, first, cut, 2, "0x3", "0x0", false));
    expected.push(arrow(info.sampling[0].0, true));
    expected.push(arrow(info.sampling[1].0, true));
    assert_eq!(decoded.all, sorted(expected));
}

#[test]
fn a_frame_without_a_clock_pulse_has_its_dots_and_no_word_and_no_error() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(32);
    let info = bus.frame_bits(&[], &[]);
    bus.idle(32);
    let decoded = decode(&bus.words(), &mode);
    assert_eq!(decoded.all, sorted(expected_frame(&mode, &info)));
    assert!(decoded.lane().is_empty());
    assert!(decoded.all.iter().all(|a| !a.error));
}

#[test]
fn a_glitch_of_the_enable_line_shorter_than_a_pulse_is_a_frame_with_no_words() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(40);
    bus.frame_bits(&[], &[]);
    bus.idle(40);
    let decoded = decode(&bus.words(), &mode);
    assert!(decoded.lane().is_empty());
    assert_eq!(decoded.overlay(EN).len(), 2);
    assert!(decoded.overlay(CLK).is_empty());
    assert!(decoded.all.iter().all(|a| !a.error));
}

#[test]
fn a_frame_active_at_the_first_sample_begins_there_without_a_start_dot() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    let info = bus.frame(&[0x5A], &[0xA5]);
    bus.idle(48);
    let decoded = decode(&bus.words(), &mode);
    assert_eq!(info.start, 0);
    let mut expected = expected_frame(&mode, &info);
    expected.retain(|a| a != &dot(0, true));
    assert_eq!(decoded.all, sorted(expected));
    assert!(
        decoded
            .overlay(EN)
            .iter()
            .all(|a| keyed(a, "ann-spi-enable-end"))
    );
}

#[test]
fn a_gap_in_a_frame_ends_it_and_the_decoding_goes_on_after_it() {
    let mode = Mode::default_mode();
    let mut bus = Bus::new(mode);
    bus.idle(48);
    let first = bus.frame(&[0x12, 0x34], &[0x56, 0x78]);
    let cut = (first.start + LEAD + SLOT * 8 + 8) as usize;
    let before: Vec<u32> = bus.words()[..cut].to_vec();
    let mut after = Bus::new(mode);
    after.idle(48);
    let second = after.frame(&[0xCA, 0xFE], &[0x01, 0x02]);
    after.idle(48);
    let gap = 100_u64;
    let mut capture = capture_from_parts(
        4,
        1_000_000,
        &[
            Part::Samples(before),
            Part::Gap(gap),
            Part::Samples(after.words()),
        ],
    );
    capture.close().unwrap();
    let decoded = decode_capture(&capture, &mode, &ChunkLimits::default());
    let gap_start = cut as u64;
    // The loss is the only error, over the lost positions.
    let errors: Vec<&Annotation> = decoded.all.iter().filter(|a| a.error).collect();
    assert_eq!(errors.len(), 1);
    assert!(
        keyed(errors[0], "ann-spi-error-gap")
            && errors[0].kind
                == Kind::Range {
                    start: gap_start,
                    end: gap_start + gap
                }
    );
    // The frame after the gap is read whole: its words are there, shifted by the gap.
    let shift = gap_start + gap;
    for word in &second.words {
        let shifted = common::spi::WordInfo {
            start: word.start + shift,
            end: word.end + shift,
            ..word.clone()
        };
        for block in word_blocks(&mode, &shifted) {
            assert!(decoded.all.contains(&block), "{block:?}");
        }
    }
    assert_eq!(decoded.refused, 0);
}

#[test]
fn the_values_of_an_incomplete_word_use_the_data_line_that_is_given() {
    let mode = Mode {
        mosi: false,
        miso: true,
        ..Mode::default_mode()
    };
    let mut bus = Bus::new(mode);
    bus.idle(48);
    let mosi = vec![false; 5];
    let miso = [true, true, false, true, false];
    let info = bus.frame_bits(&mosi, &miso);
    bus.idle(48);
    let decoded = decode(&bus.words(), &mode);
    let value = hex(0b11010, 5);
    let first = info.sampling[0].0 - SLOT / 2;
    let expected = incomplete_blocks(&mode, first, info.end, 5, "", &value, true);
    assert_eq!(expected.len(), 1);
    assert!(decoded.all.contains(&expected[0]));
    assert!(
        decoded
            .lane()
            .iter()
            .all(|a| a.style.shape == Shape::Whole || !is_word(a)),
        "only the MISO row has a word"
    );
}

#[test]
fn random_signals_never_break_the_decoder() {
    let mut random = Lcg(2026);
    let limits = ChunkLimits {
        max_edges: 1,
        max_span: 1 << 20,
    };
    let mut with_words = 0_u32;
    for round in 0..3_000_u32 {
        let length = 200 + random.below(1_200) as usize;
        let mut words = Vec::with_capacity(length);
        let mut level = [false; 4];
        let clocked = round % 2 == 0;
        let period = 4 + random.below(24);
        while words.len() < length {
            if clocked {
                level[usize::from(CLK)] = (words.len() as u64 / (period / 2).max(1)) % 2 == 1;
                for line in [MOSI, MISO] {
                    if random.below(5) == 0 {
                        level[usize::from(line)] = !level[usize::from(line)];
                    }
                }
                if random.below(97) == 0 {
                    level[usize::from(EN)] = !level[usize::from(EN)];
                }
            } else {
                for line in [MOSI, MISO, CLK, EN] {
                    if random.below(6) == 0 {
                        level[usize::from(line)] = !level[usize::from(line)];
                    }
                }
            }
            words.push(
                level
                    .iter()
                    .enumerate()
                    .fold(0_u32, |w, (i, l)| w | (u32::from(*l) << i)),
            );
        }
        let mut parts = vec![Part::Samples(words[..length / 2].to_vec())];
        if round % 7 == 0 {
            parts.push(Part::Gap(1 + random.below(40)));
        }
        parts.push(Part::Samples(words[length / 2..].to_vec()));
        let mut capture = capture_from_parts(4, 1_000_000, &parts);
        capture.close().unwrap();
        let mode = Mode {
            cpol: round % 3 == 0,
            cpha: round % 5 == 0,
            msb: round % 4 != 0,
            bits: [1, 3, 8, 13, 32, 64][(round % 6) as usize],
            enable_high: round % 11 == 0,
            enable: round % 17 != 0,
            mosi: round % 13 != 0,
            miso: true,
        };
        let decoded = decode_capture(&capture, &mode, &limits);
        assert_eq!(decoded.refused, 0, "round {round}");
        if decoded.lane().iter().any(is_word) {
            with_words += 1;
        }
    }
    assert!(with_words > 50, "the signals reach the words: {with_words}");
}
