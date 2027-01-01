//! Passes that read the channels of another instance: limited by the sources' watermarks, ended
//! by them, and equal to the same signal on physical channels (`specs/027-virtual-channels`,
//! research R7 and R8, task T020).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Lcg, Part, capture_from_parts, words_from_edges};
use la_decoders::ChannelRef;
use la_decoders::descriptor::{BlockOutline, Descriptor, Input, Signal};
use la_decoders::error;
use la_decoders::input::{Chunk, SignalReader};
use la_decoders::model::{Kind, Text};
use la_decoders::run::{
    ChunkLimits, Deadlines, DecodeError, DerivedSource, End, Ended, Job, JobEnd, JobSpec, Outcome,
    Pass, Results, Run, Sink, run_pass,
};
use la_decoders::setup::{InstanceId, Setup};
use la_decoders::stack::ItemStream;
use la_decoders::store::{Budget, Limits};
use la_decoders::testing::{self, BUS_VALUE, COPY};
use la_storage::{Capture, DerivedChannels};

const LENGTH: u64 = 1_000;

static X: [Signal; 2] = [
    Signal {
        role: "a",
        label: "decoder-test-signal",
        required: true,
        may_share: true,
        names: &[],
    },
    Signal {
        role: "b",
        label: "decoder-test-signal",
        required: false,
        may_share: true,
        names: &[],
    },
];

/// Reads `a` and `b` and records, for every chunk, its end and the lowest watermark of the sources
/// at that moment.
static RECORDER: Descriptor = Descriptor {
    id: "test.recorder",
    version: 1,
    name: "decoder-test-name",
    description: "decoder-test-description",
    signals: &X,
    options: &[],
    input: Input::Signals,
    outputs: &[],
    generator: false,
    lane_rows: 1,
    needs_one_of: &[],
    block_outline: BlockOutline::Rectangle,
    buses: &[],
    virtual_channels: &[],
    presets: &[],
    preset_option: None,
    dynamic: None,
};

type Seen = Arc<Mutex<Vec<(u64, u64)>>>;

struct Recorder {
    sources: Vec<DerivedSource>,
    seen: Seen,
}

impl Run for Recorder {
    fn process(
        &mut self,
        chunk: &Chunk,
        _: &SignalReader,
        _: &mut Sink,
    ) -> Result<(), DecodeError> {
        let lowest = self
            .sources
            .iter()
            .map(|s| s.latest().map_or(0, |d| d.watermark()))
            .min()
            .unwrap_or(u64::MAX);
        self.seen.lock().unwrap().push((chunk.end, lowest));
        Ok(())
    }

    fn finish(&mut self, _: End, _: &SignalReader, _: &mut Sink) -> Result<(), DecodeError> {
        Ok(())
    }
}

fn closed_capture(length: u64) -> Capture {
    let mut c = capture_from_parts(
        2,
        1_000_000,
        &[Part::Samples(vec![0; usize::try_from(length).unwrap()])],
    );
    c.close().unwrap();
    c
}

fn virt(instance: InstanceId) -> ChannelRef {
    ChannelRef::Virtual {
        instance,
        channel: 0,
    }
}

/// A recorder pass reading `a` from instance 1 and `b` from instance 2 (when `two`).
fn recorder_pass(sources: &[DerivedSource], two: bool) -> (Pass, Seen) {
    let mut setup = Setup::new(9, RECORDER.id);
    setup.channels.insert("a".into(), virt(1));
    let mut with = vec![(1, sources[0].clone())];
    if two {
        setup.channels.insert("b".into(), virt(2));
        with.push((2, sources[1].clone()));
    }
    let seen = Seen::default();
    let run = Recorder {
        sources: with.iter().map(|(_, s)| s.clone()).collect(),
        seen: Arc::clone(&seen),
    };
    let pass = Pass::new(
        &RECORDER,
        setup,
        Box::new(run),
        Sink::new(Limits::default(), Budget::new(1 << 30)),
    )
    .with_sources(with);
    (pass, seen)
}

fn limits() -> ChunkLimits {
    ChunkLimits {
        max_edges: 16,
        max_span: 64,
    }
}

/// A source whose channel is low from 1 and that publishes up to `watermark`.
struct Grower {
    channels: DerivedChannels,
    source: DerivedSource,
}

impl Grower {
    fn new() -> Self {
        let mut channels = DerivedChannels::new(1);
        channels.set_level(0, 1, false).unwrap();
        Self {
            channels,
            source: DerivedSource::new(),
        }
    }

    fn publish(&mut self, watermark: u64) {
        self.source.publish(self.channels.publish(watermark));
    }

    fn end(&mut self, whole: bool) {
        self.channels.end(whole);
        let watermark = self.source.latest().map_or(0, |d| d.watermark());
        self.publish(watermark);
    }
}

#[test]
fn the_reader_never_goes_beyond_the_watermark_and_catches_up_as_it_grows() {
    let capture = closed_capture(LENGTH);
    let mut grower = Grower::new();
    let (mut pass, seen) = recorder_pass(std::slice::from_ref(&grower.source), false);
    let mut waits = 0;
    let outcome = run_pass(
        &mut pass,
        &capture.reader(),
        &limits(),
        &AtomicBool::new(false),
        &mut || {
            waits += 1;
            let next = (waits * 150).min(LENGTH);
            grower.publish(next);
            if next == LENGTH {
                grower.end(true);
            }
            true
        },
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Complete);
    let seen = seen.lock().unwrap();
    assert!(
        seen.iter().all(|(end, watermark)| end <= watermark),
        "{seen:?}"
    );
    assert_eq!(seen.last().unwrap().0, LENGTH);
    // It waited for every step of the source.
    assert!(waits >= 7, "{waits}");
    let results = pass.sink().results();
    assert!(!results.coverage.incomplete);
    assert_eq!(results.coverage.covered, LENGTH);
}

#[test]
fn with_two_sources_the_reader_follows_the_lower_one() {
    let capture = closed_capture(LENGTH);
    let mut fast = Grower::new();
    let mut slow = Grower::new();
    let sources = [fast.source.clone(), slow.source.clone()];
    let (mut pass, seen) = recorder_pass(&sources, true);
    let mut step = 0;
    let outcome = run_pass(
        &mut pass,
        &capture.reader(),
        &limits(),
        &AtomicBool::new(false),
        &mut || {
            step += 1;
            fast.publish((step * 300).min(LENGTH));
            slow.publish((step * 70).min(LENGTH));
            // Only both ended whole end the reader whole.
            if step * 300 >= LENGTH {
                fast.end(true);
            }
            if step * 70 >= LENGTH {
                slow.end(true);
            }
            true
        },
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Complete);
    let seen = seen.lock().unwrap();
    assert!(seen.iter().all(|(end, lowest)| end <= lowest), "{seen:?}");
    assert!(step >= 15, "{step}");
    assert!(!pass.sink().results().coverage.incomplete);
}

#[test]
fn a_source_at_the_end_but_not_ended_keeps_the_reader_waiting() {
    let capture = closed_capture(LENGTH);
    let mut grower = Grower::new();
    grower.publish(LENGTH);
    let (mut pass, _) = recorder_pass(std::slice::from_ref(&grower.source), false);
    let mut waits = 0;
    let outcome = run_pass(
        &mut pass,
        &capture.reader(),
        &limits(),
        &AtomicBool::new(false),
        &mut || {
            waits += 1;
            if waits == 3 {
                grower.end(true);
            }
            true
        },
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Complete);
    assert_eq!(waits, 3);
}

#[test]
fn a_source_that_is_cut_ends_the_reader_cut_at_its_watermark() {
    let capture = closed_capture(LENGTH);
    let mut grower = Grower::new();
    grower.publish(400);
    grower.end(false);
    let (mut pass, seen) = recorder_pass(std::slice::from_ref(&grower.source), false);
    let outcome = run_pass(
        &mut pass,
        &capture.reader(),
        &limits(),
        &AtomicBool::new(false),
        &mut || panic!("nothing to wait for"),
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Complete);
    assert_eq!(seen.lock().unwrap().last().unwrap().0, 400);
    let results = pass.sink().results();
    assert!(results.coverage.incomplete);
    assert_eq!(results.coverage.covered, 400);
    assert_eq!(results.incomplete_reason, Some(error::SOURCE_INCOMPLETE));
}

#[test]
fn a_source_that_never_publishes_holds_the_reader_at_zero() {
    let capture = closed_capture(LENGTH);
    let source = DerivedSource::new();
    let (mut pass, seen) = recorder_pass(std::slice::from_ref(&source), false);
    let mut waits = 0;
    let outcome = run_pass(
        &mut pass,
        &capture.reader(),
        &limits(),
        &AtomicBool::new(false),
        &mut || {
            waits += 1;
            waits < 5
        },
        &mut |_, _| {},
    )
    .unwrap();
    assert_eq!(outcome, Outcome::Cancelled);
    assert!(seen.lock().unwrap().is_empty());
}

// ---------------------------------------------------------------------------------------------
// The same results as on physical channels, with the decoders running as workers.

/// Channel 0 and 1: random edges, with a gap.
fn random_capture(seed: u64) -> Capture {
    let mut rng = Lcg(seed);
    let mut edges = Vec::new();
    let mut levels = [false; 2];
    let mut position = 1;
    while position < 20_000 {
        let channel = usize::try_from(rng.below(2)).unwrap();
        levels[channel] = !levels[channel];
        edges.push((position, u8::try_from(channel).unwrap(), levels[channel]));
        position += 1 + rng.below(40);
    }
    let words = words_from_edges(20_000, &edges);
    let mut c = capture_from_parts(
        2,
        1_000_000,
        &[
            Part::Samples(words[..8_000].to_vec()),
            Part::Gap(500),
            Part::Samples(words[8_500..].to_vec()),
        ],
    );
    c.close().unwrap();
    c
}

fn spawn(
    capture: &Capture,
    setup: Setup,
    descriptor: &'static Descriptor,
    sources: Vec<(InstanceId, DerivedSource)>,
    output: Option<DerivedSource>,
) -> Job {
    Job::spawn(JobSpec {
        descriptor,
        run: testing::registry().create(&setup).unwrap(),
        setup,
        capture: Arc::new(capture.reader()),
        chunk_limits: ChunkLimits {
            max_edges: 64,
            max_span: 2_048,
        },
        limits: Limits::default(),
        budget: Budget::new(1 << 30),
        deadlines: Deadlines::default(),
        output: ItemStream::new(),
        inputs: Vec::new(),
        channel_sources: sources,
        channel_output: output,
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

fn lane(results: &Results) -> Vec<(Kind, Text)> {
    results
        .lane
        .window(0, u64::MAX)
        .iter()
        .map(|e| (e.annotation.kind, e.annotation.text.clone()))
        .collect()
}

fn bus_setup(d0: ChannelRef) -> Setup {
    let mut s = Setup::new(2, BUS_VALUE.id);
    s.channels.insert("d0".into(), d0);
    s.channels.insert("d1".into(), ChannelRef::Physical(1));
    s
}

#[test]
fn the_results_equal_those_of_the_same_signal_on_physical_channels() {
    for seed in 1..=3 {
        let capture = random_capture(seed);
        // Physical: the bus reads channel 0 directly.
        let mut direct = spawn(
            &capture,
            bus_setup(ChannelRef::Physical(0)),
            &BUS_VALUE,
            Vec::new(),
            None,
        );
        let direct = wait(&mut direct);
        // Virtual: the bus reads the copy of channel 0 that instance 1 publishes, both running
        // at once.
        let mut copy_setup = Setup::new(1, COPY.id);
        copy_setup
            .channels
            .insert("in".into(), ChannelRef::Physical(0));
        let channels = DerivedSource::new();
        let mut reader = spawn(
            &capture,
            bus_setup(virt(1)),
            &BUS_VALUE,
            vec![(1, channels.clone())],
            None,
        );
        let mut copier = spawn(&capture, copy_setup, &COPY, Vec::new(), Some(channels));
        let copied = wait(&mut copier);
        let through = wait(&mut reader);
        assert_eq!(copied.outcome.unwrap(), Outcome::Complete);
        assert_eq!(through.outcome.unwrap(), Outcome::Complete);
        assert_eq!(direct.outcome.unwrap(), Outcome::Complete);
        assert!(!through.results.coverage.incomplete);
        assert_eq!(copied.results.channels.unwrap().ended(), Some(true));
        let expected = lane(&direct.results);
        assert!(expected.len() > 100, "seed {seed}");
        assert_eq!(lane(&through.results), expected, "seed {seed}");
    }
}

#[test]
fn a_source_that_fails_ends_the_reader_incomplete() {
    let capture = random_capture(4);
    let channels = DerivedSource::new();
    let mut reader = spawn(
        &capture,
        bus_setup(virt(1)),
        &BUS_VALUE,
        vec![(1, channels.clone())],
        None,
    );
    // A source that returns an error at its third chunk.
    let mut failing = spawn(
        &capture,
        testing::setup(&testing::RETURNS_ERROR, 1),
        &testing::RETURNS_ERROR,
        Vec::new(),
        Some(channels.clone()),
    );
    assert!(wait(&mut failing).outcome.is_err());
    // A decoder that publishes no channels publishes nothing; end it by hand, as the host would.
    let mut ended = DerivedChannels::new(1);
    ended.end(false);
    channels.publish(ended.publish(0));
    let end = wait(&mut reader);
    assert_eq!(end.outcome.unwrap(), Outcome::Complete);
    assert!(end.results.coverage.incomplete);
    assert_eq!(
        end.results.incomplete_reason,
        Some(error::SOURCE_INCOMPLETE)
    );
}
