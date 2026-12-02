//! The exact instants of a UART frame (spec 020, FR-003 and FR-004) and the tolerance of the reading
//! (SC-004).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::uart::{Cfg, Faults, Line, decode, expected_byte, sorted};
use la_decoders::decoders::uart::timing::{MIN_SAMPLES_PER_BIT, Timing};

#[test]
fn a_bit_is_read_in_the_middle_of_its_bit_time_with_no_rounding_of_the_bit_time() {
    // 115200 baud at 1 MHz: 8.68 samples to a bit.
    let t = Timing::new(1_000_000, 115_200).unwrap();
    assert_eq!(t.offset(1), 4); // half a bit: 4.34
    assert_eq!(t.bit_instant(100, 0), 104); // the middle of the start bit
    assert_eq!(t.bit_instant(100, 1), 100 + 13); // 13.02
    assert_eq!(t.bit_instant(100, 9), 100 + 82); // 82.55 from the start edge: the stop bit
    // The end of a frame of ten bits: 86.8 samples.
    assert_eq!(t.frame_end(0, 20), 86);
    // One bit time, rounded down, is what the idle line must have lasted.
    assert_eq!(t.idle_needed(), 8);
}

#[test]
fn there_is_no_drift_over_ten_thousand_frames() {
    // The instant of the stop bit of the n-th of frames laid end to end is where the exact bit time
    // puts it: n frames of ten bits are 10n bit times, never a rounded number of samples more.
    let t = Timing::new(1_000_000, 115_200).unwrap();
    for n in [1_u64, 10, 100, 10_000] {
        let exact = (n * 20) as u128 * 1_000_000 / (2 * 115_200);
        assert_eq!(u128::from(t.frame_end(0, n * 20)), exact);
    }
}

#[test]
fn the_arithmetic_holds_at_the_largest_rates() {
    let t = Timing::new(u64::MAX / 4, 100_000_000).unwrap();
    assert!(t.bit_instant(0, 9) > 0);
    let t = Timing::new(4_000_000_000, 1_333_333_333).unwrap();
    assert_eq!(t.frame_end(5, 0), 5);
    assert!(t.offset(1) >= 1);
    // A start edge near the end of the positions saturates and never wraps.
    assert_eq!(
        Timing::new(1_000_000, 9_600)
            .unwrap()
            .frame_end(u64::MAX - 1, 20),
        u64::MAX
    );
}

#[test]
fn a_baud_rate_the_sample_rate_cannot_resolve_has_no_timing() {
    assert!(Timing::new(1_000_000, 0).is_none());
    assert!(Timing::new(1_000_000, 333_334).is_none());
    assert!(Timing::new(1_000_000, 333_333).is_some());
    assert_eq!(MIN_SAMPLES_PER_BIT, 3);
}

#[test]
fn frames_of_one_one_and_a_half_and_two_stop_bits_end_at_the_right_sample() {
    for (stop_halves, wanted_halves) in [(2_u8, 20_u64), (3, 21), (4, 22)] {
        let cfg = Cfg {
            stop_halves,
            ..Cfg::default_cfg()
        };
        assert_eq!(cfg.halves(), wanted_halves);
        let mut line = Line::new(cfg, 6_000);
        let info = line.frame(1_000, 0xA5, Faults::default());
        assert_eq!(info.end, 1_000 + cfg.after_halves(wanted_halves));
        let decoded = decode(&line.words(), &cfg);
        assert_eq!(
            decoded.all,
            sorted(expected_byte(&cfg, &info)),
            "{stop_halves}"
        );
    }
}

#[test]
fn rates_that_do_not_divide_the_sample_rate_are_read_exactly_over_long_bursts() {
    for (rate, baud) in [
        (1_000_000, 115_200),
        (24_000_000, 3_000_000),
        (24_000_000, 921_600),
        (100_000_000, 9_600),
        (8_000_000, 1_000_000),
        (1_000_000, 250_000),
        (48_000_000, 460_800),
    ] {
        let cfg = Cfg {
            rate,
            baud,
            ..Cfg::default_cfg()
        };
        let frame = cfg.after_halves_up(cfg.halves());
        let count = 200_u64;
        let mut line = Line::new(cfg, 2 * frame + count * frame + 4 * frame);
        let mut expected = Vec::new();
        let mut start = 2 * frame;
        for n in 0..count {
            let info = line.frame(start, (n * 7 % 256) as u16, Faults::default());
            expected.extend(expected_byte(&cfg, &info));
            start = line.next_start(start);
        }
        let decoded = decode(&line.words(), &cfg);
        assert_eq!(decoded.all, sorted(expected), "{baud} baud at {rate}");
    }
}

/// A burst of ten frames from a sender whose bit time is `skew` thousandths of the set one.
fn read_with_skew(cfg: Cfg, skew: u64) -> usize {
    let frame = cfg.after_halves_up(cfg.halves()) * 2;
    let mut line = Line::new(cfg, 14 * frame);
    line.skew_permille = skew;
    let mut wanted = Vec::new();
    for n in 0..10_u64 {
        let start = (2 + n) * frame;
        let value = (0x33 + n * 17) % 256;
        line.frame(start, value as u16, Faults::default());
        wanted.push(value as u16);
    }
    let decoded = decode(&line.words(), &cfg);
    let items: Vec<u16> = decoded
        .items
        .iter()
        .filter_map(la_decoders::decoders::uart::items::Event::from_item)
        .filter(|e| e.flags == 0)
        .map(|e| e.value)
        .collect();
    items.iter().zip(&wanted).filter(|(a, b)| a == b).count()
}

#[test]
fn a_sender_up_to_two_percent_fast_or_slow_is_read_correctly() {
    let configs = [
        Cfg::default_cfg(),
        Cfg {
            data_bits: 8,
            parity: 1,
            stop_halves: 4,
            ..Cfg::default_cfg()
        },
        Cfg {
            rate: 24_000_000,
            baud: 921_600,
            ..Cfg::default_cfg()
        },
        Cfg {
            rate: 1_000_000,
            baud: 115_200,
            data_bits: 9,
            ..Cfg::default_cfg()
        },
    ];
    for cfg in configs {
        for skew in [980, 990, 1000, 1010, 1020] {
            assert_eq!(read_with_skew(cfg, skew), 10, "{cfg:?} skew {skew}");
        }
    }
}

#[test]
fn a_sender_far_off_is_not_read_right_so_the_tolerance_is_what_the_middle_of_the_bit_gives() {
    // The middle of the last bit of a ten-bit frame is 9.5 bit times in: a sender 6% slow puts the bit
    // there (9.5 / 1.06 = 8.96 bit times) past the middle of the stop bit's neighbour: bytes go wrong.
    let cfg = Cfg::default_cfg();
    assert!(read_with_skew(cfg, 1_060) < 10);
    assert!(read_with_skew(cfg, 940) < 10);
}
