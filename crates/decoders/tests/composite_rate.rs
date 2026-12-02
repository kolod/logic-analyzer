//! The claim of a generator is given the sample rate of the capture (spec 020, task T004): the bit
//! times of a UART depend on it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use la_decoders::generators::composite::{Claim, CompositeFactory};
use la_devices::{ChannelSet, SignalSourceFactory};

#[test]
fn the_claim_of_a_generator_receives_the_seed_and_the_sample_rate_of_the_capture() {
    let seed_seen = Arc::new(AtomicU64::new(0));
    let rate_seen = Arc::new(AtomicU64::new(0));
    let (seed_cell, rate_cell) = (Arc::clone(&seed_seen), Arc::clone(&rate_seen));
    let claim = Claim {
        channels: 0b1,
        make: Arc::new(move |seed, rate| {
            seed_cell.store(seed, Ordering::SeqCst);
            rate_cell.store(rate, Ordering::SeqCst);
            None
        }),
    };
    let factory = CompositeFactory::new(vec![claim], 100);
    let _source = factory.create(ChannelSet::from_u32(0b11), 24_000_000, 4242);
    assert_eq!(seed_seen.load(Ordering::SeqCst), 4242);
    assert_eq!(rate_seen.load(Ordering::SeqCst), 24_000_000);
}
