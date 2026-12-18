//! `Sink::set_level` and `Sink::set_unknown`: publishing virtual channels
//! (`specs/027-virtual-channels`, contracts/decoder-api-2.0.md "Publishing virtual channels" and
//! "Overlays", task T018).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

use std::sync::Arc;

use la_decoders::ChannelRef;
use la_decoders::model::{Annotation, Bounds, Kind, Shape, Style, Target, Text};
use la_decoders::run::{Limit, Sink};
use la_decoders::store::{Budget, Full, Limits};
use la_storage::{Capture, CaptureConfig, DerivedSnapshot, LevelState, Snapshot};

const LENGTH: u64 = 1_000;

/// A sink of a decoder that publishes `channels` channels, with a chunk `[0, LENGTH]`.
fn sink_with(channels: u8, limits: Limits, budget: Arc<Budget>) -> Sink {
    let mut sink = Sink::new(limits, budget);
    sink.set_bounds(Bounds {
        length: LENGTH,
        channels: 8,
    });
    sink.set_virtual_channels(channels);
    sink.set_window(0, LENGTH);
    sink
}

fn sink(channels: u8) -> Sink {
    sink_with(channels, Limits::default(), Budget::new(1 << 30))
}

/// A capture of `LENGTH` samples, to read published levels against.
fn capture() -> Snapshot {
    let mut c = Capture::new(CaptureConfig {
        channels: 1,
        sample_rate_hz: 1_000_000,
        limits: la_storage::Limits::default(),
    })
    .unwrap();
    c.append(0, &vec![0; LENGTH as usize]).unwrap();
    c.reader().snapshot()
}

fn published(sink: &mut Sink, covered: u64) -> DerivedSnapshot {
    sink.set_coverage(covered, false);
    sink.results()
        .channels
        .expect("the sink publishes channels")
}

fn level(d: &DerivedSnapshot, channel: u8, position: u64) -> LevelState {
    d.level_at(&capture(), channel, position).unwrap()
}

fn mark(at: u64, target: Target) -> Annotation {
    Annotation {
        kind: Kind::Point { at },
        target,
        style: Style {
            colour: Some(0),
            shape: Shape::Dot,
        },
        text: Text::Literal("x".into()),
        error: false,
    }
}

#[test]
fn every_channel_starts_not_known_and_follows_the_writes() {
    let mut s = sink(2);
    s.set_level(0, 10, false).unwrap();
    s.set_level(0, 20, true).unwrap();
    s.set_unknown(0, 30).unwrap();
    s.set_level(0, 40, true).unwrap();
    let d = published(&mut s, 100);
    assert_eq!(level(&d, 0, 5), LevelState::Missing);
    assert_eq!(level(&d, 0, 10), LevelState::Low);
    assert_eq!(level(&d, 0, 25), LevelState::High);
    assert_eq!(level(&d, 0, 35), LevelState::Missing);
    // After `set_unknown` the next level is stored even if it equals the one before.
    assert_eq!(level(&d, 0, 40), LevelState::High);
    // Never written.
    assert_eq!(level(&d, 1, 50), LevelState::Missing);
    // The coverage is the watermark.
    assert_eq!(d.watermark(), 100);
    assert_eq!(level(&d, 0, 100), LevelState::Missing);
    assert_eq!(s.refused().total(), 0);
}

#[test]
fn an_equal_level_stores_nothing() {
    let mut s = sink(1);
    s.set_level(0, 1, true).unwrap();
    let before = published(&mut s, 2).memory_used();
    for p in 2..200 {
        s.set_level(0, p, true).unwrap();
    }
    let d = published(&mut s, 200);
    assert_eq!(d.transition_count(0).unwrap(), 0);
    assert_eq!(d.memory_used(), before);
    assert_eq!(s.refused().total(), 0);
}

#[test]
fn writes_that_go_back_or_leave_the_chunk_are_refused_and_counted() {
    let mut s = sink(1);
    s.set_window(100, 200);
    s.set_level(0, 99, true).unwrap();
    s.set_level(0, 201, true).unwrap();
    assert_eq!(s.refused().by("out_of_chunk"), 2);
    // Both ends of the chunk are allowed.
    s.set_level(0, 100, false).unwrap();
    s.set_level(0, 150, true).unwrap();
    s.set_level(0, 120, false).unwrap();
    s.set_unknown(0, 140).unwrap();
    // A second transition at the same position goes back too.
    s.set_level(0, 150, false).unwrap();
    assert_eq!(s.refused().by("out_of_order"), 3);
    s.set_level(0, 200, false).unwrap();
    let d = published(&mut s, 200);
    assert_eq!(d.transition_count(0).unwrap(), 1);
    assert_eq!(level(&d, 0, 160), LevelState::High);
    assert_eq!(s.refused().total(), 5);
}

#[test]
fn a_channel_the_decoder_does_not_publish_is_refused() {
    let mut s = sink(2);
    s.set_level(2, 10, true).unwrap();
    s.set_unknown(7, 10).unwrap();
    assert_eq!(s.refused().by("virtual_channel"), 2);
    // A decoder that publishes no channels has nothing to write to.
    let mut none = sink(0);
    none.set_level(0, 10, true).unwrap();
    assert_eq!(none.refused().by("virtual_channel"), 1);
    none.set_coverage(10, false);
    assert!(none.results().channels.is_none());
}

#[test]
fn memory_is_charged_to_the_budget_and_released_with_the_sink() {
    let budget = Budget::new(1 << 30);
    let mut s = sink_with(1, Limits::default(), Arc::clone(&budget));
    s.set_level(0, 1, false).unwrap();
    for p in 2..5_000 {
        s.set_level(0, p, p % 2 == 0).unwrap();
    }
    let d = published(&mut s, LENGTH);
    assert!(budget.used() >= d.memory_used());
    assert!(budget.used() > 0);
    drop(d);
    drop(s);
    assert_eq!(budget.used(), 0);
}

#[test]
fn past_the_memory_budget_the_write_returns_limit() {
    let budget = Budget::new(64);
    let mut s = sink_with(1, Limits::default(), budget);
    s.set_window(0, u64::MAX);
    s.set_level(0, 1, false).unwrap();
    let mut stopped = None;
    for p in 2..100_000 {
        if let Err(limit) = s.set_level(0, p, p % 2 == 0) {
            stopped = Some(limit);
            break;
        }
    }
    assert_eq!(stopped, Some(Limit(Full::Memory)));
    assert_eq!(s.full(), Some(Full::Memory));
}

#[test]
fn transitions_count_towards_the_results_limit() {
    let limits = Limits { max_annotations: 5 };
    let mut s = sink_with(1, limits, Budget::new(1 << 30));
    s.set_level(0, 1, false).unwrap();
    for p in 2..5 {
        s.set_level(0, p, p % 2 == 0).unwrap();
    }
    s.annotate(mark(10, Target::Lane)).unwrap();
    s.annotate(mark(11, Target::Lane)).unwrap();
    // Three transitions and two annotations: the limit is reached.
    assert_eq!(s.set_level(0, 20, true), Err(Limit(Full::Count)));
    assert_eq!(s.annotate(mark(12, Target::Lane)), Err(Limit(Full::Count)));
}

#[test]
fn overlays_target_the_channels_the_setup_reads() {
    let mut s = sink(0);
    let virt = ChannelRef::Virtual {
        instance: 3,
        channel: 1,
    };
    s.set_targets([ChannelRef::Physical(2), ChannelRef::Constant(true), virt]);
    s.annotate(mark(5, Target::Channel(ChannelRef::Physical(2))))
        .unwrap();
    s.annotate(mark(5, Target::Channel(ChannelRef::Constant(true))))
        .unwrap();
    s.annotate(mark(5, Target::Channel(virt))).unwrap();
    // Not read by the setup.
    s.annotate(mark(5, Target::Channel(ChannelRef::Physical(3))))
        .unwrap();
    s.annotate(mark(5, Target::Channel(ChannelRef::Constant(false))))
        .unwrap();
    assert_eq!(s.refused().by("target"), 2);
    // The overlay on a constant is stored and counted, though never drawn.
    assert_eq!(s.annotation_count(), 3);
    let results = s.results();
    assert_eq!(
        results.overlays.keys().copied().collect::<Vec<_>>(),
        vec![ChannelRef::Physical(2), ChannelRef::Constant(true), virt]
    );
}
