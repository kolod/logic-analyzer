//! The result does not depend on how the capture is cut into chunks or on how it grows (spec 020,
//! FR-004 and SC-006), including frames that straddle the end of a chunk.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::atomic::AtomicBool;

use common::uart::{Cfg, Decoded, Faults, Line, collect, decode_with, new_pass, setup};
use common::{Lcg, Part, append_parts, capture_from_parts};
use la_decoders::run::{ChunkLimits, End};

/// A capture of a few frames, some back to back, with errors, in a setup that depends on the seed.
fn generated(seed: u64) -> (Cfg, Vec<u32>) {
    let mut random = Lcg(seed.wrapping_mul(7919).wrapping_add(13));
    let cfg = Cfg {
        baud: [9_600, 115_200, 250_000][(seed % 3) as usize],
        data_bits: [8, 5, 9, 7][(seed % 4) as usize],
        parity: (seed % 5) as u8,
        stop_halves: [2, 3, 4][(seed % 3) as usize],
        msb: seed % 2 == 1,
        invert: seed % 7 == 3,
        ..Cfg::default_cfg()
    };
    let frame = cfg.after_halves_up(cfg.halves());
    let mut line = Line::new(cfg, 40 * frame);
    let mut start = 2 * frame;
    let mask = (1_u64 << cfg.data_bits) - 1;
    for n in 0..10_u64 {
        let faults = Faults {
            bad_parity: n % 5 == 2,
            bad_stop: n % 7 == 4,
        };
        line.frame(start, (random.next() & mask) as u16, faults);
        start = if n % 3 == 0 {
            line.next_start(start)
        } else {
            start + frame + random.below(2 * frame)
        };
    }
    (cfg, line.words())
}

fn same(a: &Decoded, b: &Decoded, what: &str) {
    assert_eq!(a.all, b.all, "{what}: annotations");
    assert_eq!(a.items, b.items, "{what}: items");
}

#[test]
fn every_chunk_size_gives_the_same_result() {
    for seed in 0..36 {
        let (cfg, words) = generated(seed);
        let reference = decode_with(&words, &cfg, &ChunkLimits::default());
        assert!(!reference.items.is_empty(), "seed {seed}");
        for (max_edges, max_span) in [(1, 1), (1, 1 << 20), (7, 64), (100, 1 << 20), (65_536, 100)]
        {
            let limits = ChunkLimits {
                max_edges,
                max_span,
            };
            let decoded = decode_with(&words, &cfg, &limits);
            same(
                &decoded,
                &reference,
                &format!("seed {seed} edges {max_edges} span {max_span}"),
            );
        }
    }
}

/// Feeds the signal to a growing capture in pieces and decodes after every piece.
fn grown(words: &[u32], cfg: &Cfg, piece: usize) -> Decoded {
    let mut capture = capture_from_parts(1, cfg.rate, &[]);
    let setup = setup(cfg);
    let mut pass = new_pass(&setup);
    let limits = ChunkLimits::default();
    let cancel = AtomicBool::new(false);
    for part in words.chunks(piece) {
        append_parts(&mut capture, &[Part::Samples(part.to_vec())]);
        pass.advance(
            &capture.reader().snapshot(),
            &limits,
            &cancel,
            &mut |_, _| {},
        )
        .unwrap();
    }
    capture.close().unwrap();
    let snapshot = capture.reader().snapshot();
    pass.advance(&snapshot, &limits, &cancel, &mut |_, _| {})
        .unwrap();
    pass.finish(&snapshot, End::Complete).unwrap();
    collect(&mut pass)
}

#[test]
fn a_capture_that_grows_gives_the_result_of_the_whole_capture() {
    for seed in 0..12 {
        let (cfg, words) = generated(seed);
        let reference = decode_with(&words, &cfg, &ChunkLimits::default());
        // Pieces of a fraction of a frame, of a frame, and larger: frames straddle the ends.
        for piece in [7, 100, 1_000, 5_000, 100_000] {
            same(
                &grown(&words, &cfg, piece),
                &reference,
                &format!("seed {seed} piece {piece}"),
            );
        }
    }
}

#[test]
fn a_capture_cut_inside_a_frame_and_then_grown_gives_that_frame_whole() {
    let cfg = Cfg::default_cfg();
    let mut line = Line::new(cfg, 12_000);
    line.frame(2_000, 0x48, Faults::default());
    let words = line.words();
    let reference = decode_with(&words, &cfg, &ChunkLimits::default());
    // Cut at every point inside the frame and grown to the end.
    for cut in (2_000..3_200).step_by(37) {
        let mut capture = capture_from_parts(1, cfg.rate, &[Part::Samples(words[..cut].to_vec())]);
        let setup = setup(&cfg);
        let mut pass = new_pass(&setup);
        let cancel = AtomicBool::new(false);
        let limits = ChunkLimits::default();
        pass.advance(
            &capture.reader().snapshot(),
            &limits,
            &cancel,
            &mut |_, _| {},
        )
        .unwrap();
        append_parts(&mut capture, &[Part::Samples(words[cut..].to_vec())]);
        capture.close().unwrap();
        let snapshot = capture.reader().snapshot();
        pass.advance(&snapshot, &limits, &cancel, &mut |_, _| {})
            .unwrap();
        pass.finish(&snapshot, End::Complete).unwrap();
        same(&collect(&mut pass), &reference, &format!("cut {cut}"));
    }
}
