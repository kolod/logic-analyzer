//! Decoding cost of the Logic expressions decoder per input edge, against the I2C decoder at the same number of
//! edges (spec 030, SC-004; constitution Principle VIII).
//!
//! Sixteen formulas over sixteen input lines: every line a random walk that holds 2 to 40 samples, so edges are
//! dense and often several in one sample. The I2C capture is generated until it has as many edges.
//!
//! Run with `cargo bench -p la-decoders --bench decode_logic`; add `-- --write-baseline` to record the current
//! machine in `benches/baseline.json`.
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

use std::fmt::Write as _;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use la_decoders::ChannelRef;
use la_decoders::descriptor::Descriptor;
use la_decoders::registry::Registry;
use la_decoders::run::{ChunkLimits, Outcome, Pass, Sink, run_pass};
use la_decoders::setup::{Setup, Value};
use la_decoders::store::{Budget, Limits};
use la_devices::SignalSource;
use la_storage::{Capture, CaptureConfig};

const SAMPLES: u64 = 8_000_000;
const CHUNK: usize = 1 << 16;

/// Sixteen formulas of every kind over `a(15 downto 0)`, each reading five lines.
fn formulas() -> String {
    let mut text = String::new();
    for i in 0..16_u32 {
        let l = |k: u32| (i + k) % 16;
        writeln!(
            text,
            "o{i} <= (a({}) xor a({})) or (a({}) and not a({})) when a(15 downto 12) /= x\"F\" else a({});",
            l(0),
            l(1),
            l(2),
            l(3),
            l(5)
        )
        .unwrap();
    }
    text
}

fn logic_setup() -> Setup {
    let mut setup = Setup::new(1, la_decoders::decoders::logic::ID);
    for line in 0..16_u8 {
        setup
            .channels
            .insert(format!("a.{line}"), ChannelRef::Physical(line));
    }
    setup
        .options
        .insert("formulas".into(), Value::Text(formulas()));
    setup
}

fn i2c_setup() -> Setup {
    let mut setup = Setup::new(1, la_decoders::decoders::i2c::ID);
    setup.channels.insert("scl".into(), ChannelRef::Physical(0));
    setup.channels.insert("sda".into(), ChannelRef::Physical(1));
    setup
}

/// Sixteen lines, each holding its level for 2 to 40 samples, then toggling.
struct Walks {
    state: u64,
    left: [u64; 16],
    word: u32,
}

impl Walks {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            left: [0; 16],
            word: 0,
        }
    }

    fn next(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }
}

impl SignalSource for Walks {
    fn fill(&mut self, _start: u64, out: &mut [u32]) {
        for word in out {
            for line in 0..16 {
                if self.left[line] == 0 {
                    self.word ^= 1 << line;
                    self.left[line] = 2 + self.next() % 39;
                }
                self.left[line] -= 1;
            }
            *word = self.word;
        }
    }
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
    let logic = logic_setup();
    logic.validate(&Registry::builtin(), &[], 16).unwrap();
    let (lines, line_edges) = capture(16, &mut Walks::new(3), Some(SAMPLES), None);
    let i2c = i2c_setup();
    let mut source = la_decoders::generators::i2c::source(&i2c, 3).unwrap();
    let (wire, wire_edges) = capture(2, &mut source, None, Some(line_edges));

    let logic_s = decode(&la_decoders::decoders::logic::DESCRIPTOR, &logic, &lines);
    let i2c_s = decode(&la_decoders::decoders::i2c::DESCRIPTOR, &i2c, &wire);
    let per_edge = |seconds: f64, edges: u64| seconds * 1e6 / (edges as f64 / 1e6);
    let logic_us = per_edge(logic_s, line_edges);
    let i2c_us = per_edge(i2c_s, wire_edges);
    println!(
        "logic: 16 formulas, {:.1} M edges in {logic_s:.2} s: {logic_us:.0} us per million edges",
        line_edges as f64 / 1e6
    );
    println!(
        "i2c: {:.1} M edges in {i2c_s:.2} s: {i2c_us:.0} us per million edges",
        wire_edges as f64 / 1e6
    );
    println!(
        "logic / i2c per edge: {:.2} (SC-004: at most 2)",
        logic_us / i2c_us
    );
    common::finish(
        "decode_logic",
        &[("microseconds_per_million_edges", logic_us)],
    );
}
