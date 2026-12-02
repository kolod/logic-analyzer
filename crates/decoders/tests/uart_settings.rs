//! The settings of the UART decoder and the address modes (spec 020, user stories 2 and 5).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::uart::{
    Cfg, Faults, FrameInfo, Line, arrow, byte_block, decode, dot, flagged_block, sorted,
};
use la_decoders::decoders::uart::items::Event;
use la_decoders::model::Annotation;

/// The values sent: ones that are not their own bit reversal and that touch both ends of the range.
fn values(cfg: &Cfg) -> Vec<u16> {
    let mask = (1_u16 << cfg.data_bits) - 1;
    vec![0b1, 0b10110 & mask, 0, mask, 0x4D & mask, 0x20 & mask]
}

/// The line of the values, one frame every 2,500 samples after 2,000, and the frames' info.
fn build(cfg: Cfg) -> (Line, Vec<FrameInfo>) {
    let gap = cfg.after_halves_up(cfg.halves()) + 1_500;
    let list = values(&cfg);
    let mut line = Line::new(cfg, 2_000 + gap * (list.len() as u64 + 1));
    let mut frames = Vec::new();
    for (n, value) in list.iter().enumerate() {
        frames.push(line.frame(2_000 + gap * n as u64, *value, Faults::default()));
    }
    (line, frames)
}

fn expected(cfg: &Cfg, frames: &[FrameInfo]) -> Vec<Annotation> {
    let mut all = Vec::new();
    for info in frames {
        all.push(byte_block(
            info.start,
            info.end,
            info.value,
            cfg.data_bits,
            false,
        ));
        all.push(dot(info.start));
        all.extend(info.instants.iter().map(|at| arrow(*at)));
    }
    sorted(all)
}

#[test]
fn every_setting_reads_back_and_a_changed_one_does_not() {
    let mut combinations = 0;
    for data_bits in 5..=9_u8 {
        for parity in 0..=4_u8 {
            for stop_halves in [2_u8, 3, 4] {
                for msb in [false, true] {
                    for invert in [false, true] {
                        let cfg = Cfg {
                            data_bits,
                            parity,
                            stop_halves,
                            msb,
                            invert,
                            ..Cfg::default_cfg()
                        };
                        let (line, frames) = build(cfg);
                        let decoded = decode(&line.words(), &cfg);
                        assert_eq!(decoded.all, expected(&cfg, &frames), "{cfg:?}");
                        assert!(decoded.errors().is_empty(), "{cfg:?}");
                        assert_eq!(decoded.refused, 0, "{cfg:?}");
                        combinations += 1;
                        // Each setting changed on its own gives another result.
                        let wrong = [
                            Cfg {
                                data_bits: if data_bits == 9 { 8 } else { data_bits + 1 },
                                ..cfg
                            },
                            Cfg {
                                parity: (parity + 1) % 5,
                                ..cfg
                            },
                            Cfg {
                                stop_halves: if stop_halves == 4 { 2 } else { stop_halves + 1 },
                                ..cfg
                            },
                            Cfg { msb: !msb, ..cfg },
                            Cfg {
                                invert: !invert,
                                ..cfg
                            },
                            Cfg { baud: 4_800, ..cfg },
                        ];
                        for other in wrong {
                            assert_ne!(
                                decode(&line.words(), &other).all,
                                decoded.all,
                                "{cfg:?} read as {other:?}"
                            );
                        }
                    }
                }
            }
        }
    }
    assert_eq!(combinations, 300);
}

#[test]
fn the_msb_first_value_is_the_bit_reversed_value_of_the_lsb_first_reading() {
    for data_bits in [5_u8, 7, 8, 9] {
        let lsb = Cfg {
            data_bits,
            ..Cfg::default_cfg()
        };
        let (line, frames) = build(lsb);
        let msb = Cfg { msb: true, ..lsb };
        let decoded = decode(&line.words(), &msb);
        let read: Vec<u16> = decoded
            .items
            .iter()
            .filter_map(Event::from_item)
            .map(|e| e.value)
            .collect();
        let reverse = |v: u16| -> u16 {
            (0..data_bits).fold(0, |acc, i| acc | ((v >> i & 1) << (data_bits - 1 - i)))
        };
        let wanted: Vec<u16> = frames.iter().map(|f| reverse(f.value)).collect();
        assert_eq!(read, wanted, "{data_bits} bits");
    }
}

#[test]
fn an_inverted_line_reads_as_the_normal_one_only_when_the_setting_is_on() {
    let cfg = Cfg {
        invert: true,
        ..Cfg::default_cfg()
    };
    let (line, frames) = build(cfg);
    assert_eq!(decode(&line.words(), &cfg).all, expected(&cfg, &frames));
    let off = Cfg {
        invert: false,
        ..cfg
    };
    assert_ne!(decode(&line.words(), &off).all, expected(&cfg, &frames));
}

#[test]
fn one_and_a_half_stop_bits_let_the_next_start_follow_at_once() {
    let cfg = Cfg {
        stop_halves: 3,
        ..Cfg::default_cfg()
    };
    let mut line = Line::new(cfg, 20_000);
    let mut start = 2_000;
    let mut frames = Vec::new();
    for value in [0x11, 0x22, 0x33, 0x44, 0x55] {
        frames.push(line.frame(start, value, Faults::default()));
        start = line.next_start(start);
    }
    let decoded = decode(&line.words(), &cfg);
    assert_eq!(
        decoded.all,
        expected(&cfg, &frames[..]).into_iter().collect::<Vec<_>>()
    );
    assert!(decoded.errors().is_empty());
}

// Address modes.

fn address_cfg(mode: u8, data_bits: u8, msb: bool) -> Cfg {
    Cfg {
        mode,
        data_bits,
        msb,
        ..Cfg::default_cfg()
    }
}

/// An address frame and a data frame, as nine bits `1_0000_0101` and `0_0100_0001`.
fn address_line(cfg: Cfg, sent: [u16; 2]) -> (Line, [FrameInfo; 2]) {
    let mut line = Line::new(cfg, 12_000);
    let a = line.frame(2_000, sent[0], Faults::default());
    let b = line.frame(6_000, sent[1], Faults::default());
    (line, [a, b])
}

fn marks_of(frames: &[FrameInfo; 2]) -> Vec<Annotation> {
    let mut all = Vec::new();
    for info in frames {
        all.push(dot(info.start));
        all.extend(info.instants.iter().map(|at| arrow(*at)));
    }
    all
}

#[test]
fn an_address_is_told_from_data_by_the_top_bit_in_both_modes() {
    for msb in [false, true] {
        // Mode 2: the address has the top bit 1.
        let cfg = address_cfg(2, 9, msb);
        let (line, frames) = address_line(cfg, [0x105, 0x041]);
        let mut wanted = marks_of(&frames);
        wanted.push(flagged_block(
            frames[0].start,
            frames[0].end,
            0x05,
            8,
            true,
            false,
        ));
        wanted.push(flagged_block(
            frames[1].start,
            frames[1].end,
            0x41,
            8,
            false,
            false,
        ));
        assert_eq!(decode(&line.words(), &cfg).all, sorted(wanted), "msb {msb}");
        // Mode 1: the roles are exchanged.
        let cfg = address_cfg(1, 9, msb);
        let mut wanted = marks_of(&frames);
        wanted.push(flagged_block(
            frames[0].start,
            frames[0].end,
            0x05,
            8,
            false,
            false,
        ));
        wanted.push(flagged_block(
            frames[1].start,
            frames[1].end,
            0x41,
            8,
            true,
            false,
        ));
        assert_eq!(decode(&line.words(), &cfg).all, sorted(wanted), "msb {msb}");
    }
}

#[test]
fn the_normal_mode_shows_the_whole_value_and_eight_bits_in_an_address_mode_show_seven() {
    let cfg = address_cfg(0, 9, false);
    let (line, frames) = address_line(cfg, [0x105, 0x041]);
    let mut wanted = marks_of(&frames);
    wanted.push(byte_block(frames[0].start, frames[0].end, 0x105, 9, false));
    wanted.push(byte_block(frames[1].start, frames[1].end, 0x041, 9, false));
    assert_eq!(decode(&line.words(), &cfg).all, sorted(wanted));

    let cfg = address_cfg(2, 8, false);
    let (line, frames) = address_line(cfg, [0x85, 0x41]);
    let mut wanted = marks_of(&frames);
    wanted.push(flagged_block(
        frames[0].start,
        frames[0].end,
        0x05,
        7,
        true,
        false,
    ));
    wanted.push(flagged_block(
        frames[1].start,
        frames[1].end,
        0x41,
        7,
        false,
        false,
    ));
    assert_eq!(decode(&line.words(), &cfg).all, sorted(wanted));
}

#[test]
fn the_parity_of_an_address_mode_covers_the_flag_too() {
    for parity in [1_u8, 2] {
        let cfg = Cfg {
            parity,
            ..address_cfg(2, 9, false)
        };
        let (line, frames) = address_line(cfg, [0x105, 0x041]);
        let decoded = decode(&line.words(), &cfg);
        assert!(decoded.errors().is_empty(), "parity {parity}");
        let mut wanted = marks_of(&frames);
        wanted.push(flagged_block(
            frames[0].start,
            frames[0].end,
            0x05,
            8,
            true,
            false,
        ));
        wanted.push(flagged_block(
            frames[1].start,
            frames[1].end,
            0x41,
            8,
            false,
            false,
        ));
        assert_eq!(decoded.all, sorted(wanted));
    }
}
