//! The result does not depend on how the capture is cut into chunks or on how it grows
//! (spec 019, FR-009 and SC-005).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::atomic::AtomicBool;

use common::spi::{Bus, Decoded, Mode, collect, decode_with, new_pass, setup};
use common::{Lcg, Part, append_parts, capture_from_parts};
use la_decoders::run::{ChunkLimits, End};

/// A capture of a few frames in a mode that depends on the seed, with random words.
fn generated(seed: u64) -> (Mode, Vec<u32>) {
    let mut random = Lcg(seed.wrapping_mul(7919).wrapping_add(13));
    let mode = Mode {
        cpol: seed % 2 == 1,
        cpha: seed / 2 % 2 == 1,
        msb: seed / 4 % 2 == 0,
        bits: [8, 5, 12, 1, 32, 64][(seed % 6) as usize],
        enable_high: seed / 3 % 2 == 1,
        enable: true,
        mosi: true,
        miso: seed % 5 != 0,
    };
    let mask = if mode.bits == 64 {
        u64::MAX
    } else {
        (1_u64 << mode.bits) - 1
    };
    let mut bus = Bus::new(mode);
    bus.idle(30);
    for _ in 0..4 {
        let count = 1 + random.below(3) as usize;
        let mosi: Vec<u64> = (0..count).map(|_| random.next() & mask).collect();
        let miso: Vec<u64> = (0..count).map(|_| random.next() & mask).collect();
        bus.frame(&mosi, &miso);
        bus.idle(20 + random.below(40));
    }
    (mode, bus.words())
}

fn same(a: &Decoded, b: &Decoded, what: &str) {
    assert_eq!(a.all, b.all, "{what}: annotations");
    assert_eq!(a.items, b.items, "{what}: items");
}

#[test]
fn every_chunk_size_gives_the_same_result() {
    for seed in 0..36 {
        let (mode, words) = generated(seed);
        let reference = decode_with(&words, &mode, &ChunkLimits::default());
        assert!(!reference.all.is_empty(), "seed {seed}");
        for (max_edges, max_span) in [(1, 1), (1, 1 << 20), (7, 64), (100, 1 << 20), (65_536, 100)]
        {
            let limits = ChunkLimits {
                max_edges,
                max_span,
            };
            let decoded = decode_with(&words, &mode, &limits);
            same(
                &decoded,
                &reference,
                &format!("seed {seed} edges {max_edges} span {max_span}"),
            );
        }
    }
}

/// Feeds the signal to a growing capture in pieces and decodes after every piece.
fn grown(words: &[u32], mode: &Mode, piece: usize) -> Decoded {
    let mut capture = capture_from_parts(4, 1_000_000, &[]);
    let setup = setup(mode);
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
        let (mode, words) = generated(seed);
        let reference = decode_with(&words, &mode, &ChunkLimits::default());
        for piece in [7, 100, 1_000, 100_000] {
            same(
                &grown(&words, &mode, piece),
                &reference,
                &format!("seed {seed} piece {piece}"),
            );
        }
    }
    // Pieces of one sample, for a short capture.
    let (mode, words) = generated(3);
    let short = &words[..words.len().min(300)];
    let reference = decode_with(short, &mode, &ChunkLimits::default());
    same(&grown(short, &mode, 1), &reference, "pieces of one sample");
}
