//! The dots that mark the places where the signals were measured (spec 018).
//!
//! The rule lives here, free of any user interface: which samples get a dot and whether the layer is
//! shown at all. It reads only the frame plan the signal view already has, so it costs time in the
//! number of dots (at most the view width over [`MIN_SPACING`] per channel), never in the length of
//! the capture.
//!
//! A sample is taken at the instant its cell begins, and the edge of a signal is drawn at the first
//! sample with the new level. The sample "at a transition" is therefore the one whose level differs
//! from the level of the sample before it; it gets no dot, the sample before it does.

use crate::plan::{FramePlan, FrameState, Segment};

/// The width of the line of a signal in logical pixels.
pub const SIGNAL_WIDTH: f32 = 1.6;

/// The diameter of a dot: three line widths.
pub const DOT_DIAMETER: f32 = 3.0 * SIGNAL_WIDTH;

/// The least distance between neighbouring samples, in logical pixels, at which the dots are shown:
/// four dot diameters, that is twelve line widths.
pub const MIN_SPACING: f32 = 4.0 * DOT_DIAMETER;

/// The place of one measurement of one channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleMark {
    /// The position in plan columns from the left of the signal area.
    pub column: f64,
    /// The level of the signal at the sample.
    pub high: bool,
}

/// The dots of every channel of `plan`, in the order of `plan.channels`, for a signal area
/// `area_width_px` logical pixels wide.
///
/// All vectors are empty when the average distance between neighbouring samples is under
/// [`MIN_SPACING`], so the dots are either all there or none are. Total: any plan gives an answer.
#[must_use]
pub fn sample_marks(plan: &FramePlan, area_width_px: f32) -> Vec<Vec<SampleMark>> {
    let mut result: Vec<Vec<SampleMark>> = plan.channels.iter().map(|_| Vec::new()).collect();
    let length = plan.window.length;
    if plan.state != FrameState::Ok || length == 0 || plan.pixels == 0 {
        return result;
    }
    // One sample rate for the whole capture: this is the average distance between samples.
    let spacing = area_width_px / length as f32;
    // Written so that NaN hides the layer.
    if spacing
        .partial_cmp(&MIN_SPACING)
        .is_none_or(|order| order.is_lt())
    {
        return result;
    }
    let first = plan.window.start;
    let end = first.saturating_add(length).min(plan.capture_length);
    let per_sample = f64::from(plan.pixels) / length as f64;
    for (channel, marks) in plan.channels.iter().zip(result.iter_mut()) {
        // The samples at which the level changes, from the exact positions of the edges. They are
        // found apart from the columns: the column of an edge and the column of its sample can
        // differ in the last bit of a float.
        let edges: Vec<u64> = channel
            .segments
            .iter()
            .filter_map(|segment| match *segment {
                Segment::Edge { x, .. } => {
                    Some(first.saturating_add((x / per_sample).round() as u64))
                }
                _ => None,
            })
            .collect();
        let mut next_edge = 0_usize;
        let start_is_edge = channel.edge_at_start;
        let mut at = 0_usize;
        for index in first..end {
            while edges.get(next_edge).is_some_and(|e| *e < index) {
                next_edge = next_edge.saturating_add(1);
            }
            if (index == first && start_is_edge) || edges.get(next_edge) == Some(&index) {
                continue;
            }
            let column_x = index.saturating_sub(first) as f64 * per_sample;
            let column = column_x.floor() as u32;
            while channel
                .segments
                .get(at)
                .is_some_and(|s| s.range().1 <= column)
            {
                at = at.saturating_add(1);
            }
            let Some(segment) = channel.segments.get(at) else {
                break;
            };
            if segment.range().0 > column {
                continue;
            }
            let high = match *segment {
                Segment::Level { high, .. } => high,
                Segment::Edge { x, rising, .. } => {
                    let edge = first.saturating_add((x / per_sample).round() as u64);
                    if index < edge { !rising } else { rising }
                }
                Segment::Dense { .. } | Segment::Gap { .. } | Segment::Beyond { .. } => continue,
            };
            marks.push(SampleMark {
                column: column_x,
                high,
            });
        }
    }
    result
}
