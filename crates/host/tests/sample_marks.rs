//! The dots of the sample marks (spec 018): the grid, the transitions, the all-or-nothing rule.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic
)]

mod common;

use common::{Lcg, snapshot_with_edges};
use la_host::axis::AxisPlan;
use la_host::plan::{
    ChannelPlan, ChannelView, FramePlan, FrameState, PlanStats, Segment, build_plan,
    build_plan_for_marks,
};
use la_host::presentation::Colour;
use la_host::sample_marks::{DOT_DIAMETER, MIN_SPACING, SIGNAL_WIDTH, SampleMark, sample_marks};
use la_host::window::ViewWindow;

fn channel(segments: Vec<Segment>) -> ChannelPlan {
    ChannelPlan {
        channel: 0,
        name: String::new(),
        colour: Colour::Palette(0),
        height: 0,
        edge_before: false,
        edge_at_start: false,
        edge_after: false,
        segments,
    }
}

/// A plan of `length` samples from `start` over `pixels` columns.
fn plan(
    start: u64,
    length: u64,
    pixels: u32,
    capture: u64,
    channels: Vec<ChannelPlan>,
) -> FramePlan {
    FramePlan {
        state: FrameState::Ok,
        window: ViewWindow { start, length },
        pixels,
        sample_rate_hz: 1_000_000,
        capture_length: capture,
        channels,
        axis: AxisPlan::empty(),
        markers: Vec::new(),
        lanes: Vec::new(),
        overlays: Vec::new(),
        virtual_lanes: Vec::new(),
        buses: Vec::new(),
        picking: false,
        stats: PlanStats::default(),
    }
}

fn level(from: u32, to: u32, high: bool) -> Segment {
    Segment::Level { from, to, high }
}

fn columns(marks: &[SampleMark]) -> Vec<f64> {
    marks.iter().map(|m| m.column).collect()
}

fn every_ten(count: u32) -> Vec<f64> {
    (0..count).map(|i| f64::from(i) * 10.0).collect()
}

/// Ten samples over 100 columns on an area of 200 px: 20 px per sample.
const WIDE: f32 = 200.0;

#[test]
fn the_spacing_limit_is_three_dot_diameters() {
    assert!((DOT_DIAMETER - 3.0 * SIGNAL_WIDTH).abs() < 1e-6);
    assert!((MIN_SPACING - 3.0 * DOT_DIAMETER).abs() < 1e-6);
    assert!((MIN_SPACING - 9.0 * SIGNAL_WIDTH).abs() < 1e-4);
}

#[test]
fn a_flat_signal_has_a_dot_at_every_sample() {
    let p = plan(0, 10, 100, 100, vec![channel(vec![level(0, 100, true)])]);
    let marks = sample_marks(&p, WIDE);
    assert_eq!(marks.len(), 1);
    assert_eq!(columns(&marks[0]), every_ten(10));
    assert!(marks[0].iter().all(|m| m.high));
}

#[test]
fn the_places_follow_the_window_start_and_the_end_of_the_capture() {
    // Samples 5..15 of a capture of 12 samples: 5..12 are real, the rest is beyond the end.
    let p = plan(
        5,
        10,
        100,
        12,
        vec![channel(vec![
            level(0, 70, false),
            Segment::Beyond { from: 70, to: 100 },
        ])],
    );
    let marks = sample_marks(&p, WIDE);
    assert_eq!(columns(&marks[0]), every_ten(7));
}

#[test]
fn there_is_one_vector_per_channel_in_plan_order() {
    let p = plan(
        0,
        10,
        100,
        100,
        vec![
            channel(vec![level(0, 100, true)]),
            channel(vec![level(0, 100, false)]),
        ],
    );
    let marks = sample_marks(&p, WIDE);
    assert_eq!(marks.len(), 2);
    assert!(marks[0].iter().all(|m| m.high));
    assert!(marks[1].iter().all(|m| !m.high));
}

#[test]
fn a_plan_without_data_or_size_has_no_dots_and_does_not_panic() {
    for state in [
        FrameState::NoCapture,
        FrameState::Empty,
        FrameState::CannotDraw("x"),
    ] {
        let mut p = plan(0, 10, 100, 100, vec![channel(vec![level(0, 100, true)])]);
        p.state = state;
        assert!(sample_marks(&p, WIDE)[0].is_empty());
    }
    let p = plan(0, 0, 100, 0, vec![channel(vec![])]);
    assert!(sample_marks(&p, WIDE)[0].is_empty());
    let p = plan(0, 10, 0, 10, vec![channel(vec![])]);
    assert!(sample_marks(&p, WIDE)[0].is_empty());
    let p = plan(
        u64::MAX - 3,
        u64::MAX,
        100,
        u64::MAX,
        vec![channel(vec![level(0, 100, true)])],
    );
    assert!(sample_marks(&p, WIDE)[0].is_empty());
    let p = plan(0, 10, 100, 100, vec![channel(vec![level(0, 100, true)])]);
    assert!(sample_marks(&p, f32::NAN)[0].is_empty());
    assert!(sample_marks(&p, -5.0)[0].is_empty());
}

#[test]
fn the_sample_at_a_rising_edge_has_no_dot_and_the_one_before_it_has() {
    // Low before sample 4, high from sample 4 (x = 40).
    let p = plan(
        0,
        10,
        100,
        100,
        vec![channel(vec![
            level(0, 40, false),
            Segment::Edge {
                column: 40,
                x: 40.0,
                rising: true,
            },
            level(41, 100, true),
        ])],
    );
    let marks = sample_marks(&p, WIDE);
    assert_eq!(
        columns(&marks[0]),
        vec![0.0, 10.0, 20.0, 30.0, 50.0, 60.0, 70.0, 80.0, 90.0]
    );
    assert!(!marks[0][3].high, "the sample before the edge is low");
    assert!(marks[0][4].high);
}

#[test]
fn a_falling_edge_gives_the_levels_on_either_side() {
    // The edge is at sample 5 (x = 50): sample 4 is still high, sample 5 has no dot.
    let p = plan(
        0,
        10,
        100,
        100,
        vec![channel(vec![
            level(0, 50, true),
            Segment::Edge {
                column: 50,
                x: 50.0,
                rising: false,
            },
            level(51, 100, false),
        ])],
    );
    let marks = sample_marks(&p, WIDE);
    let high: Vec<bool> = marks[0].iter().map(|m| m.high).collect();
    assert_eq!(
        high,
        vec![true, true, true, true, true, false, false, false, false]
    );
}

#[test]
fn a_signal_that_changes_at_every_sample_has_no_dots_while_a_flat_one_keeps_all() {
    let mut toggling = Vec::new();
    for i in 0..10_u32 {
        toggling.push(Segment::Edge {
            column: i * 10,
            x: f64::from(i * 10),
            rising: i % 2 == 0,
        });
        if i < 9 {
            toggling.push(level(i * 10 + 1, i * 10 + 10, i % 2 == 0));
        }
    }
    let p = plan(
        0,
        10,
        100,
        100,
        vec![channel(toggling), channel(vec![level(0, 100, true)])],
    );
    let marks = sample_marks(&p, WIDE);
    assert!(marks[0].is_empty());
    assert_eq!(marks[1].len(), 10);
}

#[test]
fn dense_gap_and_beyond_columns_have_no_dots() {
    let p = plan(
        0,
        10,
        100,
        100,
        vec![channel(vec![
            level(0, 20, true),
            Segment::Dense {
                column: 20,
                count: 3,
            },
            Segment::Gap { from: 21, to: 50 },
            Segment::Beyond { from: 50, to: 100 },
        ])],
    );
    let marks = sample_marks(&p, WIDE);
    assert_eq!(columns(&marks[0]), vec![0.0, 10.0]);
}

#[test]
fn the_limit_is_inclusive_and_the_decision_is_the_same_for_every_channel() {
    // Sixteen samples, a power of two, so that the division by the length is exact.
    let p = plan(
        0,
        16,
        160,
        160,
        vec![
            channel(vec![level(0, 160, true)]),
            channel(vec![level(0, 160, false)]),
        ],
    );
    let at = MIN_SPACING * 16.0;
    let shown = sample_marks(&p, at);
    assert_eq!(shown[0].len(), 16);
    assert_eq!(shown[1].len(), 16);
    let hidden = sample_marks(&p, at - 0.01);
    assert!(hidden.iter().all(Vec::is_empty));
}

#[test]
fn sweeping_the_zoom_never_gives_a_partial_picture() {
    let mut hidden_before = false;
    // Zooming out: more samples over the same width.
    for length in (10..=400_u64).step_by(5) {
        let p = plan(
            0,
            length,
            100,
            1_000_000,
            vec![
                channel(vec![level(0, 100, true)]),
                channel(vec![level(0, 100, false)]),
            ],
        );
        let marks = sample_marks(&p, 200.0);
        let shown: Vec<bool> = marks.iter().map(|m| !m.is_empty()).collect();
        assert!(shown.iter().all(|s| *s == shown[0]), "length {length}");
        // Once hidden by zooming out, it stays hidden.
        if hidden_before {
            assert!(!shown[0], "length {length}");
        }
        hidden_before |= !shown[0];
    }
    assert!(hidden_before, "the sweep reaches the limit");
}

#[test]
fn a_huge_view_costs_nothing() {
    let p = plan(
        0,
        1 << 40,
        100,
        1 << 40,
        vec![channel(vec![level(0, 100, true)])],
    );
    assert!(sample_marks(&p, 2000.0)[0].is_empty());
}

/// Marks from a real plan of stored data agree with the levels in storage: a dot at every sample
/// whose level equals the level before it, at the level of the sample, none at a change.
#[test]
fn the_dots_of_a_real_plan_agree_with_the_stored_levels() {
    let length = 400_u64;
    let mut rng = Lcg(7);
    for round in 0..40_u64 {
        let mut flips = vec![Vec::new(); 2];
        for flip in &mut flips {
            let mut at = rng.below(6);
            while at < length {
                flip.push(at);
                at += 1 + rng.below(if round % 2 == 0 { 3 } else { 25 });
            }
        }
        let snapshot = snapshot_with_edges(&[false, true], &flips, length);
        let window_length = 20 + rng.below(30);
        // Windows that start on, just before and just after an edge, and at the very start.
        let start = if round % 4 == 0 {
            0
        } else {
            flips[0][1 + rng.below(flips[0].len() as u64 - 1) as usize].saturating_sub(rng.below(3))
        };
        let window = ViewWindow {
            start,
            length: window_length,
        };
        let views: Vec<ChannelView> = (0..2)
            .map(|c| ChannelView {
                channel: c,
                name: String::new(),
                colour: Colour::Palette(0),
                height: 0,
            })
            .collect();
        let pixels = 1000;
        let plan = build_plan_for_marks(Some(&snapshot), &window, pixels, &views, true);
        let marks = sample_marks(&plan, 1000.0);
        for (channel, got) in marks.iter().enumerate() {
            let channel_number = u8::try_from(channel).unwrap();
            let high_at = |i: u64| {
                matches!(
                    snapshot.level_at(channel_number, i).unwrap(),
                    la_storage::LevelState::High
                )
            };
            let mut expected: Vec<(f64, bool)> = Vec::new();
            for i in start..(start + window_length).min(length) {
                // The edge at the window start itself is judged against the sample before it.
                if i > 0 && high_at(i) != high_at(i - 1) {
                    continue;
                }
                expected.push((
                    (i - start) as f64 * f64::from(pixels) / window_length as f64,
                    high_at(i),
                ));
            }
            let found: Vec<(f64, bool)> = got.iter().map(|m| (m.column, m.high)).collect();
            let context = format!("round {round} channel {channel} start {start}");
            assert_eq!(
                found.len(),
                expected.len(),
                "{context}
found {found:?}
expected {expected:?}
segments {:?}
flips {:?}",
                plan.channels[channel].segments,
                flips[channel]
            );
            for (f, e) in found.iter().zip(&expected) {
                assert!(
                    (f.0 - e.0).abs() < 1e-6 && f.1 == e.1,
                    "{context}: {f:?} vs {e:?}"
                );
            }
        }
    }
}

/// The change at the left edge of the window is looked up only when the marks are wanted.
#[test]
fn the_edge_at_the_window_start_is_looked_up_only_for_the_marks() {
    let snapshot = snapshot_with_edges(&[false], &[vec![5]], 40);
    let views = vec![ChannelView {
        channel: 0,
        name: String::new(),
        colour: Colour::Palette(0),
        height: 0,
    }];
    let at_edge = ViewWindow {
        start: 5,
        length: 10,
    };
    let away = ViewWindow {
        start: 6,
        length: 10,
    };
    let with = |window: &ViewWindow| {
        build_plan_for_marks(Some(&snapshot), window, 100, &views, true).channels[0].edge_at_start
    };
    assert!(with(&at_edge));
    assert!(!with(&away));
    assert!(!build_plan(Some(&snapshot), &at_edge, 100, &views).channels[0].edge_at_start);
}
