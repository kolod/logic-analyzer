//! Queries on a snapshot: levels, transitions and viewports.
//!
//! The per-channel work is done by free functions over a [`ChannelData`] and a [`Mask`] that
//! says where the levels are missing, so recorded channels ([`Snapshot`]) and derived channels
//! ([`crate::DerivedSnapshot`]) share one implementation and one cost bound (Principle VIII).

use la_core::Result;

use crate::channel::{ChannelData, RankCursor, TransitionIter};
use crate::error;
use crate::math::pixel_boundary;
use crate::published::Snapshot;
use crate::types::{
    Activity, Edge, Gap, LevelState, MAX_REPORTED_TRANSITIONS, PixelSummary, QueryStats,
    ViewportResult,
};

/// Where the levels of one channel are missing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mask<'a> {
    /// The capture length: columns at or beyond it are `beyond_end`.
    pub(crate) length: u64,
    /// Levels at or beyond this position are missing (the capture length for a recorded
    /// channel; `min(watermark, length)` for a derived one).
    pub(crate) known_until: u64,
    /// The gaps of the capture, sorted.
    pub(crate) gaps: &'a [Gap],
    /// The not-known ranges of the channel, sorted and disjoint (empty for a recorded one).
    pub(crate) unknown: &'a [Gap],
    /// Transitions at or beyond this position are not visible (`u64::MAX` for a recorded
    /// channel, the watermark for a derived one).
    pub(crate) clip: u64,
}

/// The range of `ranges` that contains `position`, if any.
fn containing(ranges: &[Gap], position: u64) -> Option<&Gap> {
    let index = ranges.partition_point(|g| g.end().unwrap_or(u64::MAX) <= position);
    ranges.get(index).filter(|g| g.start <= position)
}

/// Whether the closed range `[a, b]` touches one of `ranges`.
fn touches(ranges: &[Gap], a: u64, b: u64) -> bool {
    let first = ranges.partition_point(|g| g.end().unwrap_or(u64::MAX) <= a);
    ranges.get(first).is_some_and(|g| g.start <= b)
}

impl Mask<'_> {
    /// Whether the level at `x` is missing.
    fn missing_at(&self, x: u64) -> bool {
        x >= self.known_until
            || containing(self.gaps, x).is_some()
            || containing(self.unknown, x).is_some()
    }

    /// Whether the closed range `[a, b]` touches a missing position before the capture end.
    fn touches_missing(&self, a: u64, b: u64) -> bool {
        touches(self.gaps, a, b)
            || touches(self.unknown, a, b)
            || (b >= self.known_until && self.known_until < self.length)
    }

    /// The last position whose transitions are visible, for a non-decreasing walk.
    fn clipped(&self, x: u64) -> u64 {
        x.min(self.clip.saturating_sub(1))
    }

    /// The level at sample `x` given `rank(x)`.
    fn level_with_rank(&self, data: &ChannelData, x: u64, rank: u64) -> LevelState {
        if self.missing_at(x) {
            LevelState::Missing
        } else if data.high_at_rank(rank) {
            LevelState::High
        } else {
            LevelState::Low
        }
    }
}

/// The level of `data` at `position`. Cost O(log N).
pub(crate) fn level_at(data: &ChannelData, mask: &Mask<'_>, position: u64) -> LevelState {
    if mask.missing_at(position) {
        return LevelState::Missing;
    }
    let mut probes = 0;
    let point = RankCursor::new(data).advance_to(mask.clipped(position), &mut probes);
    mask.level_with_rank(data, position, point.rank)
}

/// Summarizes `pixels` columns of `data` over `[start, end)`; see [`Snapshot::viewport`].
pub(crate) fn viewport(
    data: &ChannelData,
    mask: &Mask<'_>,
    start: u64,
    end: u64,
    pixels: u32,
    max_pixels: u32,
) -> Result<ViewportResult> {
    let length = end
        .checked_sub(start)
        .filter(|l| *l > 0)
        .ok_or_else(|| error::invalid_window(start, end))?;
    if pixels == 0 || pixels > max_pixels {
        return Err(error::invalid_pixels(pixels, max_pixels));
    }

    let mut probes = 0_u64;
    let mut cursor = RankCursor::new(data);
    // `pixels` is validated against the limit, so this allocation is bounded.
    let mut out = Vec::with_capacity(usize::try_from(pixels).unwrap_or(0));

    let mut left_bound = start;
    let mut left = cursor.advance_to(mask.clipped(start), &mut probes);
    for i in 0..pixels {
        let right_bound = pixel_boundary(start, length, i.saturating_add(1), pixels)
            .ok_or_else(|| error::internal("pixel boundary out of range"))?;
        let right = cursor.advance_to(mask.clipped(right_bound), &mut probes);
        let count = right.rank.saturating_sub(left.rank);
        let activity = match count {
            0 => Activity::None,
            1 => {
                let position = cursor
                    .next_transition(&left, &mut probes)
                    .ok_or_else(|| error::internal("missing transition"))?;
                Activity::One(Edge {
                    position,
                    rising: data.high_after(left.rank),
                })
            }
            n => Activity::Many {
                count: u32::try_from(n).unwrap_or(MAX_REPORTED_TRANSITIONS),
            },
        };
        out.push(PixelSummary {
            start_level: mask.level_with_rank(data, left_bound, left.rank),
            end_level: mask.level_with_rank(data, right_bound, right.rank),
            activity,
            missing_data: mask.touches_missing(left_bound, right_bound),
            beyond_end: left_bound >= mask.length,
        });
        left_bound = right_bound;
        left = right;
    }
    Ok(ViewportResult {
        pixels: out,
        stats: QueryStats { probes },
    })
}

/// The number of visible transitions of `data`. O(1) when nothing is clipped, else O(log N).
pub(crate) fn transition_count(data: &ChannelData, mask: &Mask<'_>) -> u64 {
    if mask.clip == u64::MAX {
        let Some(last) = data.block_count().checked_sub(1) else {
            return 0;
        };
        return data.block(last).map_or(0, |view| {
            view.first_rank
                .saturating_add(u64::try_from(view.len()).unwrap_or(0))
        });
    }
    if mask.clip == 0 {
        return 0;
    }
    let mut probes = 0;
    RankCursor::new(data)
        .advance_to(mask.clipped(u64::MAX), &mut probes)
        .rank
}

/// The first visible transition with a position greater than `from`. O(log N).
pub(crate) fn next_transition(data: &ChannelData, mask: &Mask<'_>, from: u64) -> Option<Edge> {
    let mut probes = 0;
    let mut cursor = RankCursor::new(data);
    let point = cursor.advance_to(from, &mut probes);
    cursor
        .next_transition(&point, &mut probes)
        .filter(|position| *position < mask.clip)
        .map(|position| Edge {
            position,
            rising: data.high_after(point.rank),
        })
}

/// The last visible transition with a position smaller than `before`. O(log N).
pub(crate) fn previous_transition(
    data: &ChannelData,
    mask: &Mask<'_>,
    before: u64,
) -> Option<Edge> {
    let last = before.min(mask.clip).checked_sub(1)?;
    let mut probes = 0;
    let point = RankCursor::new(data).advance_to(last, &mut probes);
    let index = point.rank.checked_sub(1)?;
    let position = point.block.and_then(|k| {
        if let Some(i) = point.count_in_block.checked_sub(1) {
            data.block(k)?.position(i)
        } else {
            let view = data.block(k.checked_sub(1)?)?;
            view.position(view.len().checked_sub(1)?)
        }
    });
    position.map(|position| Edge {
        position,
        rising: data.high_after(index),
    })
}

/// The visible transitions with `start < position <= end`.
pub(crate) fn transitions<'a>(
    data: &'a ChannelData,
    mask: &Mask<'_>,
    start: u64,
    end: u64,
) -> TransitionIter<'a> {
    TransitionIter::new(data, start, mask.clipped(end))
}

impl Snapshot {
    /// The data of `channel`, or `storage.channel_out_of_range`.
    pub(crate) fn channel_data(&self, channel: u8) -> Result<&ChannelData> {
        self.inner
            .channels
            .get(usize::from(channel))
            .ok_or_else(|| error::channel_out_of_range(channel, self.channels()))
    }

    /// The mask of a recorded channel: the gaps and the capture end.
    pub(crate) fn mask(&self) -> Mask<'_> {
        Mask {
            length: self.inner.length,
            known_until: self.inner.length,
            gaps: &self.inner.gaps,
            unknown: &[],
            clip: u64::MAX,
        }
    }

    /// The largest pixel count a viewport query accepts.
    pub(crate) fn max_pixels(&self) -> u32 {
        self.inner.limits.max_pixels
    }

    /// The level of `channel` at `position`: [`LevelState::Missing`] inside a gap and at
    /// or beyond the capture length. Cost O(log N).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn level_at(&self, channel: u8, position: u64) -> Result<LevelState> {
        let data = self.channel_data(channel)?;
        Ok(level_at(data, &self.mask(), position))
    }

    /// Summarizes `pixels` columns of `channel` over the window `[start, end)`.
    ///
    /// Column `i` covers samples `[a_i, a_{i+1})` with `a_i = start + floor(i * len /
    /// pixels)`. The result follows `contracts/viewport-semantics.md`: start and end
    /// level, none/one/many transitions (transitions with `a_i < p <= a_{i+1}`), a
    /// missing-data flag for gaps, and a flag for columns beyond the capture end.
    ///
    /// Cost: `O(log N + W * (1 + log(1 + N_w / W)))` probes (reported in
    /// [`ViewportResult::stats`]), never proportional to the capture size.
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range`, `storage.invalid_window` (`start >= end`) or
    /// `storage.invalid_pixels` (zero or above the configured maximum).
    pub fn viewport(
        &self,
        channel: u8,
        start: u64,
        end: u64,
        pixels: u32,
    ) -> Result<ViewportResult> {
        let data = self.channel_data(channel)?;
        viewport(data, &self.mask(), start, end, pixels, self.max_pixels())
    }

    /// The level of the first stored sample of `channel` (`false` for a capture that has no
    /// stored sample). Together with the transitions it describes the channel completely.
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn initial_high(&self, channel: u8) -> Result<bool> {
        Ok(self.channel_data(channel)?.initial_high)
    }

    /// The number of transitions stored for `channel`. Cost O(1).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn transition_count(&self, channel: u8) -> Result<u64> {
        let data = self.channel_data(channel)?;
        Ok(transition_count(data, &self.mask()))
    }

    /// The first transition of `channel` with a position greater than `from`, if any. Cost
    /// O(log N) (a binary search of the block, then of the position inside it).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn next_transition(&self, channel: u8, from: u64) -> Result<Option<Edge>> {
        let data = self.channel_data(channel)?;
        Ok(next_transition(data, &self.mask(), from))
    }

    /// The last transition of `channel` with a position smaller than `before`, if any. Cost
    /// O(log N).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn previous_transition(&self, channel: u8, before: u64) -> Result<Option<Edge>> {
        let data = self.channel_data(channel)?;
        Ok(previous_transition(data, &self.mask(), before))
    }

    /// Iterates over the transitions of `channel` with `start < position <= end`, in
    /// increasing order, each exactly once. Finding the first one costs O(log N); every
    /// further one is O(1).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range`, or `storage.invalid_window` if `start >= end`.
    pub fn transitions(&self, channel: u8, start: u64, end: u64) -> Result<TransitionIter<'_>> {
        let data = self.channel_data(channel)?;
        if start >= end {
            return Err(error::invalid_window(start, end));
        }
        Ok(transitions(data, &self.mask(), start, end))
    }
}
