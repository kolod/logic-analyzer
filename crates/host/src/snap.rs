//! Snapping of a marker to the transitions of a signal (`specs/015-markers-rework`, research R3
//! and R4).
//!
//! Everything here asks the storage's indexed `next_transition` / `previous_transition` a fixed
//! number of times, so the cost of a pointer move is O(log N) and does not grow with the distance
//! between the pointer and the answer or with the number of transitions in the snapping zone.
//! Edges next to a gap (lost samples) are not measured edges and are skipped.

use std::collections::BTreeMap;

use la_decoders::ChannelRef;
use la_decoders::run::DerivedSource;
use la_storage::Snapshot;

use crate::plan::{EdgeSource, real_edge_after, real_edge_before};

/// Runs `f` over the edges of `lane`: a channel of `capture`, or a virtual channel that an instance
/// publishes through `channels` (what it published last). `None` for a constant, a channel that does
/// not exist, or an instance that published nothing.
pub(crate) fn with_lane<R>(
    capture: &Snapshot,
    channels: &BTreeMap<u32, DerivedSource>,
    lane: ChannelRef,
    f: impl FnOnce(EdgeSource<'_>) -> R,
) -> Option<R> {
    match lane {
        ChannelRef::Physical(channel) => (channel < capture.channels()).then(|| {
            f(EdgeSource::Capture {
                snapshot: capture,
                channel,
            })
        }),
        ChannelRef::Virtual { instance, channel } => {
            let published = channels.get(&instance)?.latest()?;
            (channel < published.channels()).then(|| {
                f(EdgeSource::Derived {
                    capture,
                    channels: &published,
                    channel,
                })
            })
        }
        ChannelRef::Constant(_) => None,
    }
}

/// What lies within the snapping distance of a sample on a channel or the lines of a bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Zone {
    /// The nearest edge within the distance (the earlier one on a tie).
    pub nearest: Option<u64>,
    /// Whether a second edge lies within the distance too.
    pub crowded: bool,
}

/// Up to four measured edges around `sample`, in order: the two before it and the two at or after
/// it.
pub(crate) fn nearest_four(source: EdgeSource<'_>, sample: u64) -> Vec<u64> {
    let after = real_edge_after(source, sample.saturating_sub(1));
    let before = real_edge_before(source, sample);
    let after_second = after.and_then(|a| real_edge_after(source, a));
    let before_second = before.and_then(|b| real_edge_before(source, b));
    [before_second, before, after, after_second]
        .into_iter()
        .flatten()
        .collect()
}

/// The snapping zone over several lanes, the lines of a bus (spec 028, research R6): the nearest
/// edge within `radius` over all of them and the lane it is on, and whether the zone holds two
/// different positions. `None` when no lane has edges to ask (as [`with_lane`]).
pub(crate) fn zone_over(
    capture: &Snapshot,
    channels: &BTreeMap<u32, DerivedSource>,
    lanes: &[ChannelRef],
    sample: u64,
    radius: u64,
) -> Option<(Zone, Option<ChannelRef>)> {
    let mut asked = false;
    // (distance, position, lane): the smallest is the nearest, the earlier one on a tie.
    let mut best: Option<(u64, u64, ChannelRef)> = None;
    let mut positions = std::collections::BTreeSet::new();
    for lane in lanes {
        let Some(edges) = with_lane(capture, channels, *lane, |source| {
            nearest_four(source, sample)
        }) else {
            continue;
        };
        asked = true;
        for position in edges {
            let distance = position.abs_diff(sample);
            if distance > radius {
                continue;
            }
            positions.insert(position);
            let nearer = match best {
                Some((d, p, _)) => (distance, position) < (d, p),
                None => true,
            };
            if nearer {
                best = Some((distance, position, *lane));
            }
        }
    }
    asked.then(|| {
        (
            Zone {
                nearest: best.map(|(_, position, _)| position),
                crowded: positions.len() >= 2,
            },
            best.map(|(_, _, lane)| lane),
        )
    })
}

/// Up to four measured edges around `sample` over several lanes, in order: the two before it and
/// the two at or after it, a position counted once. `None` when no lane has edges to ask.
pub(crate) fn nearest_four_over(
    capture: &Snapshot,
    channels: &BTreeMap<u32, DerivedSource>,
    lanes: &[ChannelRef],
    sample: u64,
) -> Option<Vec<u64>> {
    let mut asked = false;
    let mut edges = std::collections::BTreeSet::new();
    for lane in lanes {
        if let Some(found) = with_lane(capture, channels, *lane, |source| {
            nearest_four(source, sample)
        }) {
            asked = true;
            edges.extend(found);
        }
    }
    if !asked {
        return None;
    }
    let before: Vec<u64> = edges.range(..sample).rev().take(2).copied().collect();
    let after = edges.range(sample..).take(2).copied();
    Some(before.into_iter().rev().chain(after).collect())
}
