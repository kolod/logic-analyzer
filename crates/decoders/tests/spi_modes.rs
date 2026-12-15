//! The four SPI modes, the bit orders, the word sizes and the polarity of the enable line
//! (spec 019, user story 2).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::spi::{Bus, CLK, Mode, decode, expected_frame, sorted};
use la_decoders::ChannelRef;
use la_decoders::model::{Kind, Shape, Target};

const MODES: [(bool, bool); 4] = [(false, false), (false, true), (true, false), (true, true)];

fn mode_of(cpol: bool, cpha: bool) -> Mode {
    Mode {
        cpol,
        cpha,
        ..Mode::default_mode()
    }
}

fn build(mode: Mode, mosi: &[u64], miso: &[u64]) -> (Bus, common::spi::FrameInfo) {
    let mut bus = Bus::new(mode);
    bus.idle(48);
    let info = bus.frame(mosi, miso);
    bus.idle(48);
    (bus, info)
}

#[test]
fn each_mode_reads_at_its_sampling_edge_and_gives_the_expected_words() {
    for (cpol, cpha) in MODES {
        let mode = mode_of(cpol, cpha);
        let (bus, info) = build(mode, &[0x9F, 0x01, 0xC3], &[0x5A, 0xA5, 0x3C]);
        let decoded = decode(&bus.words(), &mode);
        assert_eq!(
            decoded.all,
            sorted(expected_frame(&mode, &info)),
            "cpol {cpol} cpha {cpha}"
        );
        // The sampling edge rises when CPOL equals CPHA (modes 0 and 3), falls otherwise.
        let rising = cpol == cpha;
        let marks = decoded.overlay(CLK);
        assert_eq!(marks.len(), 24);
        for mark in marks {
            assert!(
                matches!(mark.kind, Kind::Edge { rising: r, .. } if r == rising),
                "cpol {cpol} cpha {cpha}: {mark:?}"
            );
            assert_eq!(mark.target, Target::Channel(ChannelRef::Physical(CLK)));
            assert_eq!(mark.style.shape, Shape::Arrow);
        }
    }
}

#[test]
fn a_setting_that_does_not_match_the_signal_gives_other_words() {
    let sent: &[u64] = &[0x9F, 0x01, 0xC3, 0x7E];
    let back: &[u64] = &[0x5A, 0xA5, 0x3C, 0x81];
    for (cpol, cpha) in MODES {
        let made = mode_of(cpol, cpha);
        let (bus, info) = build(made, sent, back);
        let right = decode(&bus.words(), &made);
        assert_eq!(right.all, sorted(expected_frame(&made, &info)));
        for (other_cpol, other_cpha) in MODES {
            if (other_cpol, other_cpha) == (cpol, cpha) {
                continue;
            }
            let wrong_mode = mode_of(other_cpol, other_cpha);
            let wrong = decode(&bus.words(), &wrong_mode);
            assert_ne!(
                wrong.lane(),
                right.lane(),
                "made in {cpol}/{cpha}, read as {other_cpol}/{other_cpha}"
            );
        }
        // The other bit order and the other enable polarity differ too.
        let lsb = Mode { msb: false, ..made };
        assert_ne!(decode(&bus.words(), &lsb).lane(), right.lane());
        let high = Mode {
            enable_high: true,
            ..made
        };
        assert_ne!(decode(&bus.words(), &high).lane(), right.lane());
    }
}

#[test]
fn the_least_significant_bit_first_reads_the_reversed_value() {
    for (cpol, cpha) in MODES {
        let lsb = Mode {
            msb: false,
            ..mode_of(cpol, cpha)
        };
        let (bus, info) = build(lsb, &[0x01, 0x80, 0xB2], &[0x12, 0x34, 0x56]);
        let decoded = decode(&bus.words(), &lsb);
        assert_eq!(decoded.all, sorted(expected_frame(&lsb, &info)));
        // The same capture read most significant bit first gives the byte-reversed values.
        let msb = Mode { msb: true, ..lsb };
        let reversed = decode(&bus.words(), &msb);
        let texts = |d: &common::spi::Decoded| -> Vec<String> {
            d.lane()
                .iter()
                .filter(|a| a.style.shape == Shape::Part)
                .map(|a| format!("{:?}", a.text))
                .collect()
        };
        let mut expected = Vec::new();
        for mosi in [0x01_u8, 0x80, 0xB2] {
            expected.push(format!(
                "Message {{ key: \"ann-spi-word-mosi-full\", args: [\"0x{:02X}\", \"{:02X}\"] }}",
                mosi.reverse_bits(),
                mosi.reverse_bits()
            ));
        }
        assert_eq!(texts(&reversed), expected, "cpol {cpol} cpha {cpha}");
    }
}

#[test]
fn words_of_one_to_sixty_four_bits_read_exactly() {
    let patterns: [u64; 3] = [
        0xFFFF_FFFF_FFFF_FFFF,
        0x8000_0000_0000_0001,
        0x0123_4567_89AB_CDEF,
    ];
    for bits in [1_u8, 2, 7, 8, 12, 16, 31, 32, 33, 63, 64] {
        let mask = if bits == 64 {
            u64::MAX
        } else {
            (1_u64 << bits) - 1
        };
        for msb in [true, false] {
            for (cpol, cpha) in [(false, false), (true, true)] {
                let mode = Mode {
                    bits,
                    msb,
                    ..mode_of(cpol, cpha)
                };
                let mosi: Vec<u64> = patterns.iter().map(|p| p & mask).collect();
                let miso: Vec<u64> = patterns.iter().rev().map(|p| !p & mask).collect();
                let (bus, info) = build(mode, &mosi, &miso);
                let decoded = decode(&bus.words(), &mode);
                assert_eq!(
                    decoded.all,
                    sorted(expected_frame(&mode, &info)),
                    "bits {bits} msb {msb} cpol {cpol} cpha {cpha}"
                );
                // Each pulse is a bit: bits * words sampling edges.
                assert_eq!(decoded.overlay(CLK).len(), usize::from(bits) * 3);
            }
        }
    }
}

#[test]
fn an_active_high_enable_line_makes_frames_of_the_high_times() {
    for (cpol, cpha) in MODES {
        let mode = Mode {
            enable_high: true,
            ..mode_of(cpol, cpha)
        };
        let (bus, info) = build(mode, &[0xDE, 0xAD], &[0xBE, 0xEF]);
        let decoded = decode(&bus.words(), &mode);
        assert_eq!(decoded.all, sorted(expected_frame(&mode, &info)));
        // With the wrong polarity the frames are the times between: the one frame becomes the
        // idle before and after it, which hold no clock pulse, so no word is read.
        let wrong = Mode {
            enable_high: false,
            ..mode
        };
        let misread = decode(&bus.words(), &wrong);
        assert!(
            misread.lane().iter().all(|a| !matches!(&a.text, la_decoders::model::Text::Message { key, .. } if key.starts_with("ann-spi-word"))),
            "cpol {cpol} cpha {cpha}"
        );
    }
}
