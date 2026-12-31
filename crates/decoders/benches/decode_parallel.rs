//! Decoding cost of the Parallel decoder per edge, against the I2C decoder at the same number of edges
//! (spec 029, SC-004; constitution Principle VIII).
//!
//! The bus is one million generated cycles, a write or a read each, on 16 data lines, 14 address lines,
//! `/RD` and `/WR`: 32 channels, all the generators can fill (SC-004 asks for an address; 14 lines keep
//! it within the 32). The I2C capture is generated until it has as many edges.
//!
//! Run with `cargo bench -p la-decoders --bench decode_parallel`; add `-- --write-baseline` to record the
//! current machine in `benches/baseline.json`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::print_stdout,
    clippy::cast_precision_loss
)]

mod common;

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use la_decoders::ChannelRef;
use la_decoders::descriptor::Descriptor;
use la_decoders::generators::parallel::FRAME;
use la_decoders::registry::Registry;
use la_decoders::run::{ChunkLimits, Outcome, Pass, Sink, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::store::{Budget, Limits};
use la_devices::SignalSource;
use la_storage::{Capture, CaptureConfig};

const CYCLES: u64 = 1_000_000;
const CHUNK: usize = 1 << 16;

fn parallel_setup() -> Setup {
    let mut setup = Setup::new(1, la_decoders::decoders::parallel::ID);
    for line in 0..16_u8 {
        setup
            .channels
            .insert(format!("d{line}"), ChannelRef::Physical(line));
    }
    for line in 0..14_u8 {
        setup
            .channels
            .insert(format!("a{line}"), ChannelRef::Physical(16 + line));
    }
    setup.channels.insert("rd".into(), ChannelRef::Physical(30));
    setup.channels.insert("wr".into(), ChannelRef::Physical(31));
    for option in ["rd_level", "wr_level"] {
        setup
            .options
            .insert(option.into(), Value::Choice("low".into()));
    }
    setup
}

fn i2c_setup() -> Setup {
    let mut setup = Setup::new(1, la_decoders::decoders::i2c::ID);
    setup.channels.insert("scl".into(), ChannelRef::Physical(0));
    setup.channels.insert("sda".into(), ChannelRef::Physical(1));
    setup
}

/// A closed capture of `channels` channels from a source: `samples` of them, or, with `edges`, as many as
/// it takes to reach that many edges. Gives the capture and its number of edges.
fn capture(
    channels: u8,
    source: &mut dyn SignalSource,
    samples: Option<u64>,
    edges: Option<u64>,
) -> (Capture, u64) {
    let mut capture = Capture::new(CaptureConfig {
        channels,
        sample_rate_hz: 100_000_000,
        limits: la_storage::Limits {
            memory_budget_bytes: 8 << 30,
            ..la_storage::Limits::default()
        },
    })
    .unwrap();
    let mut chunk = vec![0_u32; CHUNK];
    let mut position = 0_u64;
    let mut counted = 0_u64;
    let mut previous: Option<u32> = None;
    loop {
        if samples.is_some_and(|s| position >= s) || edges.is_some_and(|e| counted >= e) {
            break;
        }
        source.fill(position, &mut chunk);
        for word in &chunk {
            if let Some(p) = previous {
                counted += u64::from((p ^ word).count_ones());
            }
            previous = Some(*word);
        }
        capture.append(position, &chunk).unwrap();
        position += chunk.len() as u64;
    }
    capture.close().unwrap();
    (capture, counted)
}

/// Decodes a capture and gives the seconds it took.
fn decode(descriptor: &'static Descriptor, setup: &Setup, capture: &Capture) -> f64 {
    let mut pass = Pass::new(
        descriptor,
        setup.clone(),
        Registry::builtin().create(setup).unwrap(),
        Sink::new(Limits::default(), Budget::new(u64::MAX)),
    );
    let started = Instant::now();
    let outcome = run_pass(
        &mut pass,
        &capture.reader(),
        &ChunkLimits::default(),
        &AtomicBool::new(false),
        &mut || false,
        &mut |_, _| {},
    )
    .unwrap();
    let elapsed = started.elapsed().as_secs_f64();
    assert!(matches!(outcome, Outcome::Complete | Outcome::Limit(_)));
    elapsed
}

fn main() {
    // Fixed seeds: the benchmark is deterministic.
    let parallel = parallel_setup();
    let mut source = la_decoders::generators::parallel::source(&parallel, 3).unwrap();
    let (bus, bus_edges) = capture(32, &mut source, Some(CYCLES * FRAME), None);
    let i2c = i2c_setup();
    let mut source = la_decoders::generators::i2c::source(&i2c, 3).unwrap();
    let (wire, wire_edges) = capture(2, &mut source, None, Some(bus_edges));

    let parallel_s = decode(
        &la_decoders::decoders::parallel::DESCRIPTOR,
        &parallel,
        &bus,
    );
    let i2c_s = decode(&la_decoders::decoders::i2c::DESCRIPTOR, &i2c, &wire);
    let per_edge = |seconds: f64, edges: u64| seconds * 1e6 / (edges as f64 / 1e6);
    let parallel_us = per_edge(parallel_s, bus_edges);
    let i2c_us = per_edge(i2c_s, wire_edges);
    println!(
        "parallel: {CYCLES} cycles, {:.1} M edges in {parallel_s:.2} s: {parallel_us:.0} us per million edges",
        bus_edges as f64 / 1e6
    );
    println!(
        "i2c: {:.1} M edges in {i2c_s:.2} s: {i2c_us:.0} us per million edges",
        wire_edges as f64 / 1e6
    );
    println!(
        "parallel / i2c per edge: {:.2} (SC-004: at most 1.5)",
        parallel_us / i2c_us
    );
    common::finish(
        "decode_parallel",
        &[("microseconds_per_million_edges", parallel_us)],
    );
}
