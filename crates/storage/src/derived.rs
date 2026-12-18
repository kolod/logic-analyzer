//! Derived channels: levels published by a decoder, stored and queried like recorded channels
//! (`specs/027-virtual-channels`, research R1 and R2).
//!
//! A derived channel keeps its transitions in the same indexed blocks as a recorded one, plus the
//! ranges where its level is not known and a watermark beyond which nothing is known yet. The
//! queries are those of a recorded channel ([`crate::Snapshot`]) and share their code, so a
//! virtual lane costs what a physical one costs (Principle VIII).
//!
//! A level is *missing* inside a gap of the capture, inside a not-known range of the channel and
//! at or beyond the watermark. Transitions at or beyond the watermark are not visible.

use std::sync::Arc;

use la_core::Result;

use crate::capture::ChannelState;
use crate::channel::{ChannelData, TransitionIter};
use crate::error;
use crate::published::Snapshot;
use crate::query::{self, Mask};
use crate::types::{Edge, Gap, LevelState, ViewportResult};

/// Memory accounted for one not-known range.
const RANGE_BYTES: u64 = 16;

/// The writer side of one derived channel.
#[derive(Debug)]
struct Writer {
    blocks: ChannelState,
    /// The level written last, kept across not-known ranges: the next level is compared with it.
    stored: Option<bool>,
    /// Whether a not-known range is open (the channel starts with one at position 0).
    unknown_open: bool,
    /// The not-known ranges; the last one may be open (`length` up to `u64::MAX`).
    unknown: Vec<Gap>,
    /// The position of the last write.
    last_write: Option<u64>,
    /// The position of the last transition.
    last_transition: Option<u64>,
}

impl Writer {
    fn new() -> Self {
        Self {
            blocks: ChannelState::new(),
            stored: None,
            unknown_open: true,
            unknown: vec![Gap {
                start: 0,
                length: u64::MAX,
            }],
            last_write: None,
            last_transition: None,
        }
    }

    fn check_order(&self, position: u64) -> Result<()> {
        if self.last_write.is_some_and(|last| position < last) {
            return Err(error::derived_out_of_order(
                position,
                self.last_write.unwrap_or(0),
            ));
        }
        Ok(())
    }

    /// Closes the open not-known range at `position`; an empty range is removed.
    fn close_unknown(&mut self, position: u64) {
        if !self.unknown_open {
            return;
        }
        self.unknown_open = false;
        if let Some(range) = self.unknown.last_mut() {
            range.length = position.saturating_sub(range.start);
            if range.length == 0 {
                self.unknown.pop();
            }
        }
    }

    fn set_level(&mut self, position: u64, high: bool) -> Result<()> {
        self.check_order(position)?;
        let changes = self.stored == Some(!high);
        if changes && (position == 0 || self.last_transition.is_some_and(|last| position <= last)) {
            return Err(error::derived_out_of_order(
                position,
                self.last_transition.unwrap_or(0),
            ));
        }
        if self.stored.is_none() {
            self.blocks.initial_high = high;
        } else if changes {
            if !self.blocks.push_transition(position) {
                return Err(error::internal("a derived block slot was already written"));
            }
            self.last_transition = Some(position);
        }
        self.stored = Some(high);
        self.close_unknown(position);
        self.last_write = Some(position);
        Ok(())
    }

    fn set_unknown(&mut self, position: u64) -> Result<()> {
        self.check_order(position)?;
        if !self.unknown_open {
            self.unknown_open = true;
            self.unknown.push(Gap {
                start: position,
                length: u64::MAX.saturating_sub(position),
            });
        }
        self.last_write = Some(position);
        Ok(())
    }

    fn bytes(&self) -> u64 {
        let ranges = u64::try_from(self.unknown.len()).unwrap_or(u64::MAX);
        self.blocks
            .bytes()
            .saturating_add(ranges.saturating_mul(RANGE_BYTES))
    }

    fn view(&self) -> PublishedChannel {
        PublishedChannel {
            data: self.blocks.view(),
            unknown: Arc::from(self.unknown.as_slice()),
        }
    }
}

/// One derived channel as a snapshot sees it.
#[derive(Debug)]
struct PublishedChannel {
    data: ChannelData,
    unknown: Arc<[Gap]>,
}

/// The immutable published state of the derived channels of one decoder instance.
#[derive(Debug)]
struct Published {
    channels: Vec<PublishedChannel>,
    watermark: u64,
    ended: Option<bool>,
    used_bytes: u64,
}

/// The levels of the virtual channels of one decoder instance, written in position order.
///
/// Every channel starts *not known* at position 0. [`DerivedChannels::set_level`] adds a
/// transition when the level differs from the last level written, and closes an open not-known
/// range; [`DerivedChannels::set_unknown`] opens one. Positions never go back, per channel.
/// [`DerivedChannels::publish`] makes what was written visible to readers up to a watermark.
#[derive(Debug)]
pub struct DerivedChannels {
    writers: Vec<Writer>,
    watermark: u64,
    ended: Option<bool>,
}

impl DerivedChannels {
    /// `channels` derived channels, all not known.
    #[must_use]
    pub fn new(channels: u8) -> Self {
        Self {
            writers: (0..channels).map(|_| Writer::new()).collect(),
            watermark: 0,
            ended: None,
        }
    }

    /// The number of channels.
    #[must_use]
    pub fn channels(&self) -> u8 {
        u8::try_from(self.writers.len()).unwrap_or(u8::MAX)
    }

    fn writer(&mut self, channel: u8) -> Result<&mut Writer> {
        let count = self.channels();
        self.writers
            .get_mut(usize::from(channel))
            .ok_or_else(|| error::channel_out_of_range(channel, count))
    }

    /// Sets the level of `channel` from `position` on. A level equal to the last one written
    /// stores no transition; the first level after a not-known range always closes it.
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range`; `storage.derived_out_of_order` when `position` is before
    /// the last write of the channel, or a transition would not come after the last one. A
    /// refused write changes nothing.
    pub fn set_level(&mut self, channel: u8, position: u64, high: bool) -> Result<()> {
        self.writer(channel)?.set_level(position, high)
    }

    /// Makes the level of `channel` not known from `position` on, until the next level.
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range`, or `storage.derived_out_of_order` when `position` is
    /// before the last write of the channel. A refused write changes nothing.
    pub fn set_unknown(&mut self, channel: u8, position: u64) -> Result<()> {
        self.writer(channel)?.set_unknown(position)
    }

    /// The position of the last write to `channel`, if any.
    #[must_use]
    pub fn last_write(&self, channel: u8) -> Option<u64> {
        self.writers.get(usize::from(channel))?.last_write
    }

    /// The transitions stored in all the channels.
    #[must_use]
    pub fn transitions(&self) -> u64 {
        self.writers
            .iter()
            .fold(0, |sum, w| sum.saturating_add(w.blocks.transitions))
    }

    /// Memory accounted for the transitions, their indexes and the not-known ranges, in bytes.
    #[must_use]
    pub fn memory_used(&self) -> u64 {
        self.writers
            .iter()
            .fold(0, |sum, w| sum.saturating_add(w.bytes()))
    }

    /// Records how the pass that writes the channels ended: `true` whole, `false` cut or failed.
    /// Published with the next [`DerivedChannels::publish`].
    pub fn end(&mut self, whole: bool) {
        self.ended = Some(whole);
    }

    /// Publishes everything written so far, with the levels before `watermark` final. The
    /// watermark never goes back: a smaller value keeps the previous one.
    #[must_use]
    pub fn publish(&mut self, watermark: u64) -> DerivedSnapshot {
        self.watermark = self.watermark.max(watermark);
        DerivedSnapshot {
            inner: Arc::new(Published {
                channels: self.writers.iter().map(Writer::view).collect(),
                watermark: self.watermark,
                ended: self.ended,
                used_bytes: self.memory_used(),
            }),
        }
    }
}

/// An immutable view of the derived channels of one instance at one moment. Cheap to clone;
/// it never changes. Queries that depend on the capture (levels, viewports) take the capture's
/// [`Snapshot`] for its length and gaps, which apply to every channel.
#[derive(Debug, Clone)]
pub struct DerivedSnapshot {
    inner: Arc<Published>,
}

impl DerivedSnapshot {
    /// The number of channels.
    #[must_use]
    pub fn channels(&self) -> u8 {
        u8::try_from(self.inner.channels.len()).unwrap_or(u8::MAX)
    }

    /// The position before which the levels are final.
    #[must_use]
    pub fn watermark(&self) -> u64 {
        self.inner.watermark
    }

    /// How the pass ended: `None` while it runs, `Some(true)` whole, `Some(false)` cut or failed.
    #[must_use]
    pub fn ended(&self) -> Option<bool> {
        self.inner.ended
    }

    /// Memory accounted when this state was published, in bytes.
    #[must_use]
    pub fn memory_used(&self) -> u64 {
        self.inner.used_bytes
    }

    fn channel(&self, channel: u8) -> Result<&PublishedChannel> {
        self.inner
            .channels
            .get(usize::from(channel))
            .ok_or_else(|| error::channel_out_of_range(channel, self.channels()))
    }

    fn mask<'a>(&self, channel: &'a PublishedChannel, capture: &'a Snapshot) -> Mask<'a> {
        let capture_mask = capture.mask();
        Mask {
            length: capture_mask.length,
            known_until: self.inner.watermark.min(capture_mask.length),
            gaps: capture_mask.gaps,
            unknown: &channel.unknown,
            clip: self.inner.watermark,
        }
    }

    /// The mask of `channel` without a capture: no gaps, an endless capture.
    fn clip_mask<'a>(&self, channel: &'a PublishedChannel) -> Mask<'a> {
        Mask {
            length: u64::MAX,
            known_until: self.inner.watermark,
            gaps: &[],
            unknown: &channel.unknown,
            clip: self.inner.watermark,
        }
    }

    /// The not-known ranges of `channel`, sorted; the last one may run to the end.
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn unknown_ranges(&self, channel: u8) -> Result<&[Gap]> {
        Ok(&self.channel(channel)?.unknown)
    }

    /// The level of `channel` at `position`: [`LevelState::Missing`] in a gap of `capture`, in a
    /// not-known range, and at or beyond the watermark or the capture length. Cost O(log N).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn level_at(&self, capture: &Snapshot, channel: u8, position: u64) -> Result<LevelState> {
        let c = self.channel(channel)?;
        Ok(query::level_at(&c.data, &self.mask(c, capture), position))
    }

    /// Summarizes `pixels` columns of `channel` over `[start, end)`, as
    /// [`Snapshot::viewport`] does; columns that touch a not-known range or the watermark are
    /// flagged `missing_data`. Same cost bound.
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range`, `storage.invalid_window` or `storage.invalid_pixels`.
    pub fn viewport(
        &self,
        capture: &Snapshot,
        channel: u8,
        start: u64,
        end: u64,
        pixels: u32,
    ) -> Result<ViewportResult> {
        let c = self.channel(channel)?;
        query::viewport(
            &c.data,
            &self.mask(c, capture),
            start,
            end,
            pixels,
            capture.max_pixels(),
        )
    }

    /// The number of transitions of `channel` before the watermark. Cost O(log N).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn transition_count(&self, channel: u8) -> Result<u64> {
        let c = self.channel(channel)?;
        Ok(query::transition_count(&c.data, &self.clip_mask(c)))
    }

    /// The first transition of `channel` after `from` and before the watermark. Cost O(log N).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn next_transition(&self, channel: u8, from: u64) -> Result<Option<Edge>> {
        let c = self.channel(channel)?;
        Ok(query::next_transition(&c.data, &self.clip_mask(c), from))
    }

    /// The last transition of `channel` before `before` and before the watermark. Cost
    /// O(log N).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range` if the channel does not exist.
    pub fn previous_transition(&self, channel: u8, before: u64) -> Result<Option<Edge>> {
        let c = self.channel(channel)?;
        Ok(query::previous_transition(
            &c.data,
            &self.clip_mask(c),
            before,
        ))
    }

    /// Iterates over the transitions of `channel` with `start < position <= end` that lie before
    /// the watermark, in increasing order. Finding the first costs O(log N), every further one
    /// O(1).
    ///
    /// # Errors
    ///
    /// `storage.channel_out_of_range`, or `storage.invalid_window` if `start >= end`.
    pub fn transitions(&self, channel: u8, start: u64, end: u64) -> Result<TransitionIter<'_>> {
        let c = self.channel(channel)?;
        if start >= end {
            return Err(error::invalid_window(start, end));
        }
        Ok(query::transitions(&c.data, &self.clip_mask(c), start, end))
    }
}
