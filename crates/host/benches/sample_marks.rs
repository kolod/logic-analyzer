//! Sample-marks benchmark (constitution Principle VIII, `specs/018-sample-point-marks`).
//!
//! Dependency-free harness (`harness = false`). Run with `cargo bench -p la-host --bench sample_marks`.
//!
//! The dots must cost time in the dots drawn and never in the length of the capture: a view of
//! 2^40 samples (dots hidden) answers at once, and a full-width view of 16 channels with the dots
//! shown stays within a few milliseconds, far inside a frame. Both limits are generous; a run fails
//! when one is exceeded.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::print_stdout
)]

use std::hint::black_box;
use std::time::Instant;

use la_host::axis::AxisPlan;
use la_host::plan::{ChannelPlan, FramePlan, FrameState, PlanStats, Segment};
use la_host::presentation::Colour;
use la_host::sample_marks::sample_marks;
use la_host::window::ViewWindow;

/// The time of a call with the dots hidden must stay under this, in microseconds.
const HIDDEN_LIMIT_MICROS: f64 = 200.0;
/// The time of a call with the dots shown on 16 channels must stay under this, in microseconds.
const SHOWN_LIMIT_MICROS: f64 = 5_000.0;

/// A plan of `length` samples over 2000 columns whose channels toggle about a hundred times.
fn plan(length: u64, channels: usize) -> FramePlan {
    let pixels = 2000_u32;
    let per_sample = f64::from(pixels) / length as f64;
    let mut segments = Vec::new();
    let mut high = false;
    let mut column = 0_u32;
    let step = (length / 100).max(4);
    let mut sample = step;
    while column < pixels {
        let edge_x = sample as f64 * per_sample;
        let edge_column = (edge_x.floor() as u32).min(pixels - 1);
        if edge_column > column {
            segments.push(Segment::Level {
                from: column,
                to: edge_column,
                high,
            });
        }
        high = !high;
        segments.push(Segment::Edge {
            column: edge_column,
            x: edge_x,
            rising: high,
        });
        column = edge_column + 1;
        sample += step;
    }
    let channel = ChannelPlan {
        channel: 0,
        name: String::new(),
        colour: Colour::Palette(0),
        height: 0,
        edge_before: false,
        edge_after: false,
        edge_at_start: false,
        segments,
    };
    FramePlan {
        state: FrameState::Ok,
        window: ViewWindow { start: 0, length },
        pixels,
        sample_rate_hz: 100_000_000,
        capture_length: u64::MAX,
        channels: vec![channel; channels],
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

fn micros(plan: &FramePlan, area: f32, repeat: u32) -> (f64, usize) {
    let started = Instant::now();
    let mut dots = 0;
    for _ in 0..repeat {
        dots = black_box(sample_marks(black_box(plan), area))
            .iter()
            .map(Vec::len)
            .sum();
    }
    (
        started.elapsed().as_secs_f64() * 1e6 / f64::from(repeat),
        dots,
    )
}

fn main() {
    let hidden = plan(1 << 40, 16);
    let (hidden_micros, hidden_dots) = micros(&hidden, 2000.0, 1000);
    // 2000 px over 100 samples: 20 px per sample, all dots of 16 channels.
    let shown = plan(100, 16);
    let (shown_micros, shown_dots) = micros(&shown, 2000.0, 200);
    println!("hidden (2^40 samples): {hidden_micros:8.2} us, {hidden_dots} dots");
    println!("shown  (100 samples):  {shown_micros:8.2} us, {shown_dots} dots");
    assert_eq!(hidden_dots, 0);
    assert!(shown_dots > 0);
    assert!(hidden_micros < HIDDEN_LIMIT_MICROS, "hidden call too slow");
    assert!(shown_micros < SHOWN_LIMIT_MICROS, "shown call too slow");
}
