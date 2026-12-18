//! SPI bit-banged through a PCF8574 decodes to the same bytes as on physical channels
//! (`specs/027-virtual-channels`, SC-001, US1 scenario 3, task T036).
//!
//! The capture holds the I2C bus of the writes to the expander (SCL, SDA) and, on three more
//! channels, the same SPI waveform recorded directly: each line changes at the acknowledge edge of
//! the byte that changes the pin. I2C → pcf8574 → SPI on `pcf8574_1.P0/P1/P2` runs as workers, the
//! way the host wires them, and its lane, items and overlays equal those of SPI on the physical
//! channels.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::i2c::Bus;
use common::{Lcg, Part, capture_from_parts};
use la_decoders::ChannelRef;
use la_decoders::model::{Annotation, Item, Target};
use la_decoders::registry::Registry;
use la_decoders::run::{
    ChunkLimits, Deadlines, DerivedSource, Ended, Job, JobEnd, JobSpec, Outcome, Results,
};
use la_decoders::setup::{InstanceId, Setup, Source, Value};
use la_decoders::stack::ItemStream;
use la_decoders::store::{Budget, Limits};
use la_storage::Capture;

/// The physical channels of the recorded SPI waveform.
const SCK: u8 = 2;
const MOSI: u8 = 3;
const CS: u8 = 4;
/// The pins of the expander that carry it.
const P_SCK: u8 = 0;
const P_MOSI: u8 = 1;
const P_CS: u8 = 2;

const I2C: InstanceId = 1;
const EXPANDER: InstanceId = 2;
const SPI: InstanceId = 3;

/// The expander state of SCK, MOSI and CS (the other pins stay high, as after power-up).
fn state(sck: bool, mosi: bool, cs: bool) -> u8 {
    0xF8 | u8::from(sck) << P_SCK | u8::from(mosi) << P_MOSI | u8::from(cs) << P_CS
}

/// The states that bit-bang `bytes` in SPI mode 0, MSB first, one frame per byte.
fn states_for(bytes: &[u8]) -> Vec<u8> {
    let mut states = vec![state(false, false, true)];
    for byte in bytes {
        states.push(state(false, false, false));
        for i in (0..8).rev() {
            let bit = byte >> i & 1 != 0;
            states.push(state(false, bit, false));
            states.push(state(true, bit, false));
        }
        states.push(state(false, false, false));
        states.push(state(false, false, true));
    }
    states
}

/// The capture: the I2C writes of `states` to address 0x20 on channels 0 and 1, several states to
/// a transaction, and the SPI lines they set, recorded on [`SCK`], [`MOSI`] and [`CS`] from the
/// acknowledge edge of each byte. Before the first state the recorded lines hold its levels.
fn capture(states: &[u8], per_transaction: usize) -> Capture {
    let mut bus = Bus::new();
    bus.idle(40);
    let mut acks = Vec::new();
    for chunk in states.chunks(per_transaction) {
        bus.start();
        bus.byte(0x20 << 1, true);
        for s in chunk {
            acks.push((bus.byte(*s, true).ack, *s));
        }
        bus.stop();
        bus.idle(30);
    }
    let words = bus.words();
    let mut current = states[0];
    let mut next = acks.iter().peekable();
    let words: Vec<u32> = words
        .iter()
        .enumerate()
        .map(|(position, word)| {
            while let Some((at, s)) = next.peek() {
                if *at > position as u64 {
                    break;
                }
                current = *s;
                next.next();
            }
            let line = |pin: u8, channel: u8| u32::from(current >> pin & 1) << channel;
            word | line(P_SCK, SCK) | line(P_MOSI, MOSI) | line(P_CS, CS)
        })
        .collect();
    let mut capture = capture_from_parts(5, 1_000_000, &[Part::Samples(words)]);
    capture.close().unwrap();
    capture
}

fn i2c_setup() -> Setup {
    let mut setup = Setup::new(I2C, "i2c");
    setup.channels.insert("scl".into(), ChannelRef::Physical(0));
    setup.channels.insert("sda".into(), ChannelRef::Physical(1));
    setup
}

fn expander_setup() -> Setup {
    let mut setup = Setup::new(EXPANDER, "pcf8574");
    setup.source = Source::Instance(I2C);
    setup
        .options
        .insert("chip".into(), Value::Choice("pcf8574".into()));
    setup.options.insert("address".into(), Value::Integer(0));
    setup
}

fn pin(channel: u8) -> ChannelRef {
    ChannelRef::Virtual {
        instance: EXPANDER,
        channel,
    }
}

fn spi_setup(clk: ChannelRef, mosi: ChannelRef, enable: ChannelRef) -> Setup {
    let mut setup = Setup::new(SPI, "spi");
    setup.channels.insert("clk".into(), clk);
    setup.channels.insert("mosi".into(), mosi);
    setup.channels.insert("enable".into(), enable);
    setup
}

struct Wiring {
    inputs: Vec<(u8, ItemStream)>,
    output: ItemStream,
    channel_sources: Vec<(InstanceId, DerivedSource)>,
    channel_output: Option<DerivedSource>,
}

impl Wiring {
    fn plain() -> Self {
        Self {
            inputs: Vec::new(),
            output: ItemStream::new(),
            channel_sources: Vec::new(),
            channel_output: None,
        }
    }
}

fn spawn(capture: &Capture, setup: Setup, wiring: Wiring, limits: ChunkLimits) -> Job {
    let registry = Registry::builtin();
    let descriptor = registry.get(&setup.decoder).unwrap();
    Job::spawn(JobSpec {
        descriptor,
        run: registry.create(&setup).unwrap(),
        setup,
        capture: Arc::new(capture.reader()),
        chunk_limits: limits,
        limits: Limits::default(),
        budget: Budget::new(1 << 30),
        deadlines: Deadlines::default(),
        output: wiring.output,
        inputs: wiring.inputs,
        channel_sources: wiring.channel_sources,
        channel_output: wiring.channel_output,
    })
}

fn wait(job: &mut Job) -> JobEnd {
    let started = Instant::now();
    loop {
        if let Some(ended) = job.poll() {
            return match ended {
                Ended::Done(end) => end,
                Ended::Panicked { failure, .. } => panic!("{failure}"),
            };
        }
        assert!(started.elapsed() < Duration::from_secs(60), "did not end");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn lane(results: &Results) -> Vec<Annotation> {
    results
        .lane
        .window(0, u64::MAX)
        .iter()
        .map(|e| e.annotation.clone())
        .collect()
}

fn overlays(results: &Results) -> BTreeMap<ChannelRef, Vec<Annotation>> {
    results
        .overlays
        .iter()
        .map(|(target, snapshot)| {
            let marks = snapshot
                .window(0, u64::MAX)
                .iter()
                .map(|e| e.annotation.clone())
                .collect();
            (*target, marks)
        })
        .collect()
}

/// The items an SPI job wrote to its output.
fn items(stream: &ItemStream) -> Vec<Item> {
    stream.items()
}

/// The values of the word items (type 1; the payload holds the MOSI value at byte 3 for 8 bits).
fn words(items: &[Item]) -> Vec<u8> {
    items
        .iter()
        .filter_map(|item| match &item.payload {
            la_decoders::model::Payload::Bytes(bytes) if bytes[0] == 1 => Some(bytes[3]),
            _ => None,
        })
        .collect()
}

/// SPI on the physical channels.
fn direct(capture: &Capture, limits: ChunkLimits) -> (JobEnd, Vec<Item>) {
    let output = ItemStream::new();
    let wiring = Wiring {
        output: output.clone(),
        ..Wiring::plain()
    };
    let setup = spi_setup(
        ChannelRef::Physical(SCK),
        ChannelRef::Physical(MOSI),
        ChannelRef::Physical(CS),
    );
    let mut job = spawn(capture, setup, wiring, limits);
    (wait(&mut job), items(&output))
}

/// I2C → pcf8574 → SPI on the expander's pins, all three running at once.
fn through(capture: &Capture, limits: ChunkLimits) -> (JobEnd, Vec<Item>, JobEnd) {
    let i2c_items = ItemStream::new();
    let pins = DerivedSource::new();
    let spi_items = ItemStream::new();
    // Started readers first, so that they wait for their sources.
    let mut spi = spawn(
        capture,
        spi_setup(pin(P_SCK), pin(P_MOSI), pin(P_CS)),
        Wiring {
            output: spi_items.clone(),
            channel_sources: vec![(EXPANDER, pins.clone())],
            ..Wiring::plain()
        },
        limits,
    );
    let mut expander = spawn(
        capture,
        expander_setup(),
        Wiring {
            inputs: vec![(0, i2c_items.clone())],
            channel_output: Some(pins),
            ..Wiring::plain()
        },
        limits,
    );
    let mut i2c = spawn(
        capture,
        i2c_setup(),
        Wiring {
            output: i2c_items,
            ..Wiring::plain()
        },
        limits,
    );
    assert_eq!(wait(&mut i2c).outcome.unwrap(), Outcome::Complete);
    let expander = wait(&mut expander);
    let spi = wait(&mut spi);
    (spi, items(&spi_items), expander)
}

/// The overlays of the direct decode, with each physical line renamed to the pin that carries it.
fn as_pins(
    overlays: BTreeMap<ChannelRef, Vec<Annotation>>,
) -> BTreeMap<ChannelRef, Vec<Annotation>> {
    overlays
        .into_iter()
        .map(|(target, marks)| {
            let rename = |target: ChannelRef| match target {
                ChannelRef::Physical(SCK) => pin(P_SCK),
                ChannelRef::Physical(MOSI) => pin(P_MOSI),
                ChannelRef::Physical(CS) => pin(P_CS),
                other => panic!("an overlay on {other:?}"),
            };
            let marks = marks
                .into_iter()
                .map(|mut mark| {
                    mark.target = Target::Channel(rename(target));
                    mark
                })
                .collect();
            (rename(target), marks)
        })
        .collect()
}

fn check(bytes: &[u8], per_transaction: usize, limits: ChunkLimits) {
    let capture = capture(&states_for(bytes), per_transaction);
    let (direct, direct_items) = direct(&capture, limits);
    let (through, through_items, expander) = through(&capture, limits);
    assert_eq!(direct.outcome.unwrap(), Outcome::Complete);
    assert_eq!(expander.outcome.unwrap(), Outcome::Complete);
    assert_eq!(through.outcome.unwrap(), Outcome::Complete);
    assert!(!through.results.coverage.incomplete);
    assert_eq!(expander.results.channels.unwrap().ended(), Some(true));
    // The bytes are those that were sent.
    assert_eq!(words(&direct_items), bytes, "{direct_items:?}");
    let expected_lane = lane(&direct.results);
    assert!(!expected_lane.is_empty());
    assert_eq!(lane(&through.results), expected_lane);
    assert_eq!(through_items, direct_items);
    assert_eq!(
        overlays(&through.results),
        as_pins(overlays(&direct.results))
    );
}

#[test]
fn spi_through_the_expander_equals_spi_on_physical_channels() {
    let limits = ChunkLimits {
        max_edges: 64,
        max_span: 2_048,
    };
    check(&[0xA5, 0x00, 0xFF, 0x3C], 4, limits);
}

#[test]
fn the_result_does_not_depend_on_transactions_or_chunks() {
    let mut rng = Lcg(27);
    for (per_transaction, max_edges, max_span) in [
        (1, 16, 512),
        (3, 64, 4_096),
        (7, 1_000, 1 << 20),
        (40, 8, 300),
    ] {
        let bytes: Vec<u8> = (0..6).map(|_| rng.below(256) as u8).collect();
        check(
            &bytes,
            per_transaction,
            ChunkLimits {
                max_edges,
                max_span,
            },
        );
    }
}

/// The states that bit-bang `bytes` in SPI mode 0 with CS held active (low) all along.
fn states_held(bytes: &[u8]) -> Vec<u8> {
    let mut states = vec![state(false, false, false)];
    for byte in bytes {
        for i in (0..8).rev() {
            let bit = byte >> i & 1 != 0;
            states.push(state(false, bit, false));
            states.push(state(true, bit, false));
        }
        states.push(state(false, false, false));
    }
    states
}

/// SPI on the physical clock and data, with `enable` as its chip select.
fn direct_with(capture: &Capture, enable: ChannelRef, limits: ChunkLimits) -> (JobEnd, Vec<Item>) {
    let output = ItemStream::new();
    let wiring = Wiring {
        output: output.clone(),
        ..Wiring::plain()
    };
    let setup = spi_setup(
        ChannelRef::Physical(SCK),
        ChannelRef::Physical(MOSI),
        enable,
    );
    let mut job = spawn(capture, setup, wiring, limits);
    (wait(&mut job), items(&output))
}

/// US4: CS tied to its active level (`0`) decodes as CS held active on a channel.
#[test]
fn spi_with_its_select_on_the_constant_0_equals_a_select_held_active() {
    let bytes = [0xA5, 0x00, 0xFF, 0x3C];
    let capture = capture(&states_held(&bytes), 4);
    let limits = ChunkLimits {
        max_edges: 64,
        max_span: 2_048,
    };
    let (held, held_items) = direct_with(&capture, ChannelRef::Physical(CS), limits);
    let (tied, tied_items) = direct_with(&capture, ChannelRef::Constant(false), limits);
    assert_eq!(held.outcome.unwrap(), Outcome::Complete);
    assert_eq!(tied.outcome.unwrap(), Outcome::Complete);
    assert_eq!(words(&held_items), bytes, "{held_items:?}");
    assert_eq!(tied_items, held_items);
    assert_eq!(lane(&tied.results), lane(&held.results));
}
