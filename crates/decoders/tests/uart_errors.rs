//! Faults in the UART signal: reported where they are, and the decoding goes on (spec 020, user story
//! 4), and random signals that must never break the decoder.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::uart::{
    Cfg, Faults, FrameInfo, Line, arrow, break_block, byte_block, decode, decode_capture,
    decode_with, dot, expected_byte, flag, incomplete_block, setup, sorted,
};
use common::{Lcg, Part, capture_from_parts};
use la_decoders::model::{Annotation, Kind, Shape, Style, Target, Text};
use la_decoders::run::ChunkLimits;

/// What the decoder must show of a frame with errors: a red block, the marks, the flags.
fn expected_bad(cfg: &Cfg, info: &FrameInfo, parity: bool, framing: bool) -> Vec<Annotation> {
    let mut all = vec![
        byte_block(info.start, info.end, info.value, cfg.data_bits, true),
        dot(info.start),
    ];
    all.extend(info.instants.iter().map(|at| arrow(*at)));
    if parity {
        all.push(flag(info.parity_instant, true));
    }
    if framing {
        all.push(flag(info.stop_instant, false));
    }
    all
}

#[test]
fn a_stop_bit_at_the_start_level_is_a_framing_error_and_the_next_frames_are_read() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 16_000);
    let bad = line.frame(
        2_000,
        0x48,
        Faults {
            bad_stop: true,
            ..Faults::default()
        },
    );
    let good = line.frame(6_000, 0x69, Faults::default());
    let mut wanted = expected_bad(&cfg, &bad, false, true);
    wanted.extend(expected_byte(&cfg, &good));
    let decoded = decode(&line.words(), &cfg);
    assert_eq!(decoded.all, sorted(wanted));
    // The red block and the mark at the stop bit.
    assert_eq!(decoded.errors().len(), 2);
}

#[test]
fn a_wrong_parity_is_a_parity_error_with_the_value_shown() {
    for parity in [1_u8, 2, 3, 4] {
        let cfg = Cfg {
            parity,
            ..Cfg::default_cfg()
        };
        let mut line = Line::new(cfg, 16_000);
        let bad = line.frame(
            2_000,
            0x48,
            Faults {
                bad_parity: true,
                ..Faults::default()
            },
        );
        let good = line.frame(6_000, 0x69, Faults::default());
        let mut wanted = expected_bad(&cfg, &bad, true, false);
        wanted.extend(expected_byte(&cfg, &good));
        let decoded = decode(&line.words(), &cfg);
        assert_eq!(decoded.all, sorted(wanted), "parity {parity}");
    }
}

#[test]
fn a_frame_with_both_errors_shows_both() {
    let cfg = Cfg {
        parity: 1,
        ..Cfg::default_cfg()
    };
    let mut line = Line::new(cfg, 10_000);
    let bad = line.frame(
        2_000,
        0x3C,
        Faults {
            bad_parity: true,
            bad_stop: true,
        },
    );
    let decoded = decode(&line.words(), &cfg);
    assert_eq!(decoded.all, sorted(expected_bad(&cfg, &bad, true, true)));
}

#[test]
fn a_line_held_at_the_start_level_for_a_whole_frame_is_one_break_and_the_next_frame_is_read() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 16_000);
    // Twenty bit times at the start level.
    line.hold_start_level(2_000, 4_100);
    let good = line.frame(8_000, 0x69, Faults::default());
    let mut wanted = vec![break_block(2_000, 4_100), dot(2_000)];
    wanted.extend(expected_byte(&cfg, &good));
    let decoded = decode(&line.words(), &cfg);
    assert_eq!(decoded.all, sorted(wanted));
    // No byte is read from it.
    assert_eq!(decoded.lane().len(), 2);
}

#[test]
fn a_dip_of_the_idle_line_shorter_than_half_a_bit_is_ignored_without_a_mark() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 12_000);
    line.hold_start_level(2_000, 2_030);
    let good = line.frame(6_000, 0x69, Faults::default());
    let decoded = decode(&line.words(), &cfg);
    assert_eq!(decoded.all, sorted(expected_byte(&cfg, &good)));
}

#[test]
fn a_capture_that_ends_inside_a_frame_shows_it_incomplete_and_no_error() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 12_000);
    line.frame(2_000, 0x48, Faults::default());
    let words: Vec<u32> = line.words()[..2_500].to_vec();
    let decoded = decode(&words, &cfg);
    assert_eq!(
        decoded.all,
        sorted(vec![incomplete_block(2_000, 2_500), dot(2_000)])
    );
    assert!(decoded.errors().is_empty());
}

#[test]
fn a_line_that_is_low_when_the_capture_begins_is_not_read_until_it_has_been_idle_for_a_bit() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 16_000);
    // Low from the first sample, idle from 3,000: a frame 50 samples after (less than a bit time of
    // 104) is not read; one 400 samples after is.
    line.hold_start_level(0, 3_000);
    // (A frame of zeros has no edge in it for the decoder to take for a start.)
    line.frame(3_050, 0x00, Faults::default());
    let decoded = decode(&line.words(), &cfg);
    assert!(decoded.all.is_empty(), "{:?}", decoded.all);
    let mut line = Line::new(cfg, 16_000);
    line.hold_start_level(0, 3_000);
    let good = line.frame(3_400, 0x11, Faults::default());
    assert_eq!(
        decode(&line.words(), &cfg).all,
        sorted(expected_byte(&cfg, &good))
    );
}

#[test]
fn a_gap_inside_a_frame_ends_it_incomplete_and_the_decoding_goes_on_after_it() {
    let cfg = Cfg::default_cfg();
    let mut first = Line::new(cfg, 12_000);
    first.frame(2_000, 0x48, Faults::default());
    let before: Vec<u32> = first.words()[..2_400].to_vec();
    let mut second = Line::new(cfg, 12_000);
    let good = second.frame(5_000, 0x69, Faults::default());
    let gap = 300_u64;
    let mut capture = capture_from_parts(
        1,
        cfg.rate,
        &[
            Part::Samples(before),
            Part::Gap(gap),
            Part::Samples(second.words()),
        ],
    );
    capture.close().unwrap();
    let decoded = decode_capture(&capture, &setup(&cfg), &ChunkLimits::default());
    let shift = 2_400 + gap;
    let shifted = FrameInfo {
        start: good.start + shift,
        end: good.end + shift,
        instants: good.instants.iter().map(|i| i + shift).collect(),
        parity_instant: good.parity_instant + shift,
        stop_instant: good.stop_instant + shift,
        value: good.value,
    };
    let mut wanted = vec![
        incomplete_block(2_000, 2_400),
        dot(2_000),
        Annotation {
            kind: Kind::Range {
                start: 2_400,
                end: 2_400 + gap,
            },
            target: Target::Lane,
            style: Style {
                colour: Some(common::uart::RED),
                shape: Shape::Part,
            },
            text: Text::Message {
                key: "ann-uart-error-gap",
                args: Vec::new(),
            },
            error: true,
        },
    ];
    wanted.extend(expected_byte(&cfg, &shifted));
    assert_eq!(decoded.all, sorted(wanted));
    assert_eq!(decoded.refused, 0);
}

#[test]
fn a_baud_rate_too_high_for_the_sample_rate_reads_nothing_and_says_so_once() {
    // 9600 baud at 20 kHz is two samples to a bit.
    let cfg = Cfg {
        rate: 20_000,
        ..Cfg::default_cfg()
    };
    let mut line = Line::new(cfg, 6_000);
    line.frame(1_000, 0x48, Faults::default());
    line.frame(2_000, 0x49, Faults::default());
    let decoded = decode(&line.words(), &cfg);
    assert_eq!(
        decoded.all,
        vec![Annotation {
            kind: Kind::Point { at: 0 },
            target: Target::Lane,
            style: Style {
                colour: None,
                shape: Shape::Flag,
            },
            text: Text::Message {
                key: "ann-uart-error-baud-too-high",
                args: Vec::new(),
            },
            error: true,
        }]
    );
    assert!(decoded.items.is_empty());
    // Three samples to a bit is the least that is read.
    let ok = Cfg {
        rate: 28_800,
        ..Cfg::default_cfg()
    };
    let mut line = Line::new(ok, 6_000);
    line.frame(1_000, 0x48, Faults::default());
    assert!(decode(&line.words(), &ok).lane().iter().all(|a| !a.error));
    assert_eq!(decode(&line.words(), &ok).items.len(), 1);
}

#[test]
fn random_signals_never_break_the_decoder() {
    let mut random = Lcg(2026);
    let limits = ChunkLimits {
        max_edges: 1,
        max_span: 1 << 20,
    };
    let mut with_frames = 0_u32;
    for round in 0..3_000_u32 {
        let length = 300 + random.below(2_500) as usize;
        let mut words = Vec::with_capacity(length);
        let mut level = random.below(2) == 1;
        let period = 3 + random.below(40);
        let mut left = 0_u64;
        while words.len() < length {
            if left == 0 {
                if random.below(3) == 0 {
                    level = !level;
                }
                left = 1 + random.below(period * 3);
            }
            words.push(u32::from(level));
            left -= 1;
        }
        let mut parts = vec![Part::Samples(words[..length / 2].to_vec())];
        if round % 7 == 0 {
            parts.push(Part::Gap(1 + random.below(60)));
        }
        parts.push(Part::Samples(words[length / 2..].to_vec()));
        let mut capture = capture_from_parts(1, 1_000_000, &parts);
        capture.close().unwrap();
        let cfg = Cfg {
            baud: [9_600, 115_200, 250_000, 333_000][(round % 4) as usize],
            data_bits: [5, 7, 8, 9][(round % 4) as usize],
            parity: (round % 5) as u8,
            stop_halves: [2, 3, 4][(round % 3) as usize],
            msb: round % 2 == 0,
            invert: round % 3 == 0,
            mode: (round % 3) as u8,
            ..Cfg::default_cfg()
        };
        let decoded = decode_capture(&capture, &setup(&cfg), &limits);
        assert_eq!(decoded.refused, 0, "round {round}");
        if !decoded.items.is_empty() {
            with_frames += 1;
        }
    }
    assert!(with_frames > 100, "the signals reach frames: {with_frames}");
    let _ = decode_with;
}
