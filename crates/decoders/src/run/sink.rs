//! What a decoder writes to: validation, counting and the limits.
//!
//! Everything a decoder emits passes through here: text is sanitized, the record is checked
//! against the capture (`Annotation::validate`, `Item::validate`) and a refused record is counted
//! and never stored. Past the annotation count or the memory budget, `annotate`, `emit` and the
//! level writes return [`Limit`] and the decoder is expected to return at once.
//!
//! A decoder that publishes channels (decoder API 2.0) writes their levels here; the levels go
//! into a [`DerivedChannels`] that is published with the coverage.

use std::collections::BTreeMap;
use std::sync::Arc;

use la_storage::{DerivedChannels, DerivedSnapshot};

use crate::ChannelRef;
use crate::model::{Annotation, Bounds, Item, Refusal, Target};
use crate::stack::ItemStream;
use crate::store::{Budget, Coverage, Full, Limits, Snapshot, Store};

/// A limit was reached; nothing more can be stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit(pub Full);

/// How many records were refused, by reason.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refused {
    by_reason: BTreeMap<&'static str, u64>,
}

impl Refused {
    /// All refused records.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.by_reason.values().sum()
    }

    /// The refused records with this reason (`Refusal::name`).
    #[must_use]
    pub fn by(&self, reason: &str) -> u64 {
        self.by_reason.get(reason).copied().unwrap_or(0)
    }

    fn note(&mut self, refusal: Refusal) {
        let slot = self.by_reason.entry(refusal.name()).or_insert(0);
        *slot = slot.saturating_add(1);
    }
}

/// The results of an instance at one moment, for the interface.
#[derive(Debug, Clone)]
pub struct Results {
    /// The annotations of the lane.
    pub lane: Arc<Snapshot>,
    /// The overlay annotations of each channel that has any.
    pub overlays: BTreeMap<ChannelRef, Arc<Snapshot>>,
    /// How far the pass has got and whether the results are whole.
    pub coverage: Coverage,
    /// The channels the instance publishes, final before the coverage; `None` for a decoder that
    /// publishes none.
    pub channels: Option<DerivedSnapshot>,
    /// Why the results are incomplete when it is not the pass itself (an error code, such as
    /// `decoder.source_incomplete`).
    pub incomplete_reason: Option<&'static str>,
}

/// The output of one pass.
#[derive(Debug)]
pub struct Sink {
    bounds: Bounds,
    limits: Limits,
    budget: Arc<Budget>,
    lane: Store,
    overlays: BTreeMap<ChannelRef, Store>,
    /// The channels an overlay may target (those the setup reads); `None` checks the bounds only.
    targets: Option<Vec<ChannelRef>>,
    /// The channels the decoder publishes.
    channels_out: Option<DerivedChannels>,
    /// The memory charged for them.
    channel_bytes: u64,
    /// Where a level may be written: the chunk, from the coverage already reported.
    window: (u64, u64),
    incomplete_reason: Option<&'static str>,
    stream: ItemStream,
    item_bytes: u64,
    last_item_end: u64,
    refused: Refused,
    covered: u64,
    incomplete: bool,
    full: Option<Full>,
}

impl Sink {
    /// An empty sink with the instance limits, drawing memory from the shared `budget`.
    #[must_use]
    pub fn new(limits: Limits, budget: Arc<Budget>) -> Self {
        Self::with_stream(limits, budget, ItemStream::new())
    }

    /// An empty sink whose items go into `stream`, which the instances stacked on this one read.
    #[must_use]
    pub fn with_stream(limits: Limits, budget: Arc<Budget>, stream: ItemStream) -> Self {
        // The store limits are not used for the count: the instance total is checked here.
        let store_limits = Limits {
            max_annotations: usize::MAX,
        };
        Self {
            bounds: Bounds {
                length: 0,
                channels: 0,
            },
            limits,
            lane: Store::new(store_limits, Arc::clone(&budget)),
            overlays: BTreeMap::new(),
            targets: None,
            channels_out: None,
            channel_bytes: 0,
            window: (0, u64::MAX),
            incomplete_reason: None,
            budget,
            stream,
            item_bytes: 0,
            last_item_end: 0,
            refused: Refused::default(),
            covered: 0,
            incomplete: false,
            full: None,
        }
    }

    /// Sets what records are checked against (the snapshot the chunk was cut from).
    pub fn set_bounds(&mut self, bounds: Bounds) {
        self.bounds = bounds;
    }

    /// Makes the sink keep `count` published channels (none when 0), each not known from 0.
    pub fn set_virtual_channels(&mut self, count: u8) {
        self.channels_out = (count > 0).then(|| DerivedChannels::new(count));
    }

    /// Restricts overlays to these channels (the channels the setup reads).
    pub fn set_targets(&mut self, targets: impl IntoIterator<Item = ChannelRef>) {
        self.targets = Some(targets.into_iter().collect());
    }

    /// Sets where levels may be written: `[start, end]`, both inclusive.
    pub fn set_window(&mut self, start: u64, end: u64) {
        self.window = (start, end);
    }

    /// Records why the results are incomplete (an error code).
    pub fn set_incomplete_reason(&mut self, code: &'static str) {
        self.incomplete_reason = Some(code);
    }

    /// Publishes the channels the decoder writes, final before the coverage; `None` for a decoder
    /// that publishes none.
    pub fn publish_channels(&mut self) -> Option<DerivedSnapshot> {
        let covered = self.covered;
        self.channels_out.as_mut().map(|c| c.publish(covered))
    }

    /// Marks the published channels as ended, whole or not.
    pub fn end_channels(&mut self, whole: bool) {
        if let Some(channels) = &mut self.channels_out {
            channels.end(whole);
        }
    }

    /// Publishes a level of channel `channel` (an index into the descriptor's
    /// `virtual_channels`) from `position` on. A write that goes back, lies outside the chunk or
    /// names a channel the decoder does not publish is refused and counted; a level equal to the
    /// current one stores nothing.
    ///
    /// # Errors
    ///
    /// [`Limit`] as for [`Sink::annotate`].
    pub fn set_level(&mut self, channel: u8, position: u64, high: bool) -> Result<(), Limit> {
        self.write_level(channel, position, Some(high))
    }

    /// Marks channel `channel` as not known from `position` on, under the rules of
    /// [`Sink::set_level`].
    ///
    /// # Errors
    ///
    /// [`Limit`] as for [`Sink::annotate`].
    pub fn set_unknown(&mut self, channel: u8, position: u64) -> Result<(), Limit> {
        self.write_level(channel, position, None)
    }

    fn write_level(
        &mut self,
        channel: u8,
        position: u64,
        level: Option<bool>,
    ) -> Result<(), Limit> {
        let refusal = match &self.channels_out {
            Some(c) if channel < c.channels() => {
                if position < self.window.0 || position > self.window.1 {
                    Some(Refusal::OutOfChunk)
                } else if c.last_write(channel).is_some_and(|last| position < last) {
                    Some(Refusal::OutOfOrder)
                } else {
                    None
                }
            }
            _ => Some(Refusal::VirtualChannel),
        };
        if let Some(refusal) = refusal {
            self.refused.note(refusal);
            return Ok(());
        }
        if self.stored_count() >= self.limits.max_annotations {
            return Err(self.stop(Full::Count));
        }
        let Some(channels) = &mut self.channels_out else {
            return Ok(());
        };
        let written = match level {
            Some(high) => channels.set_level(channel, position, high),
            None => channels.set_unknown(channel, position),
        };
        let used = channels.memory_used();
        if written.is_err() {
            // Two transitions at one position: the second goes back.
            self.refused.note(Refusal::OutOfOrder);
            return Ok(());
        }
        let more = used.saturating_sub(self.channel_bytes);
        if more > 0 {
            if !self.budget.reserve(more) {
                return Err(self.stop(Full::Memory));
            }
            self.channel_bytes = used;
        }
        Ok(())
    }

    /// The annotations and published transitions, which share the count limit.
    fn stored_count(&self) -> usize {
        let transitions = self.channels_out.as_ref().map_or(0, |c| {
            usize::try_from(c.transitions()).unwrap_or(usize::MAX)
        });
        self.annotation_count().saturating_add(transitions)
    }

    /// The annotations stored (lane and overlays).
    #[must_use]
    pub fn annotation_count(&self) -> usize {
        self.overlays
            .values()
            .fold(self.lane.len(), |sum, s| sum.saturating_add(s.len()))
    }

    /// The items stored.
    #[must_use]
    pub fn items(&self) -> Vec<Item> {
        self.stream.items()
    }

    /// The stream the items go into.
    #[must_use]
    pub fn stream(&self) -> ItemStream {
        self.stream.clone()
    }

    /// The records refused so far.
    #[must_use]
    pub fn refused(&self) -> &Refused {
        &self.refused
    }

    /// The limit that stopped the pass, if one did.
    #[must_use]
    pub fn full(&self) -> Option<Full> {
        self.full
    }

    /// Draws something: sanitized, validated and stored; an invalid annotation is counted and
    /// dropped (and is not an error for the decoder).
    ///
    /// # Errors
    ///
    /// [`Limit`] when the count or memory limit is reached; nothing is stored then and the
    /// decoder must return.
    pub fn annotate(&mut self, annotation: Annotation) -> Result<(), Limit> {
        let annotation = annotation.sanitized();
        if let Err(refusal) = annotation.validate(&self.bounds) {
            self.refused.note(refusal);
            return Ok(());
        }
        if let Target::Channel(target) = annotation.target {
            if self.targets.as_ref().is_some_and(|t| !t.contains(&target)) {
                self.refused.note(Refusal::Target);
                return Ok(());
            }
        }
        if self.stored_count() >= self.limits.max_annotations {
            return Err(self.stop(Full::Count));
        }
        let result = match annotation.target {
            Target::Lane => self.lane.insert(annotation),
            Target::Channel(channel) => {
                let budget = Arc::clone(&self.budget);
                self.overlays
                    .entry(channel)
                    .or_insert_with(|| {
                        Store::new(
                            Limits {
                                max_annotations: usize::MAX,
                            },
                            budget,
                        )
                    })
                    .insert(annotation)
            }
        };
        result.map(|_| ()).map_err(|full| self.stop(full))
    }

    /// Hands data to the decoder above in a stack; refused when invalid, like an annotation.
    ///
    /// # Errors
    ///
    /// [`Limit`] as for [`Sink::annotate`].
    pub fn emit(&mut self, item: Item) -> Result<(), Limit> {
        if let Err(refusal) = item.validate(&self.bounds, self.last_item_end) {
            self.refused.note(refusal);
            return Ok(());
        }
        let cost = u64::try_from(std::mem::size_of::<Item>())
            .unwrap_or(u64::MAX)
            .saturating_add(match &item.payload {
                crate::model::Payload::Integer(_) => 0,
                crate::model::Payload::Bytes(b) => u64::try_from(b.len()).unwrap_or(0),
                crate::model::Payload::Text(t) => u64::try_from(t.len()).unwrap_or(0),
            });
        if !self.budget.reserve(cost) {
            return Err(self.stop(Full::Memory));
        }
        self.item_bytes = self.item_bytes.saturating_add(cost);
        self.last_item_end = item.end;
        self.stream.push(item);
        Ok(())
    }

    fn stop(&mut self, full: Full) -> Limit {
        self.full = Some(full);
        Limit(full)
    }

    /// Records how far the pass has got and whether the results are whole.
    pub fn set_coverage(&mut self, covered: u64, incomplete: bool) {
        self.covered = covered;
        self.incomplete = incomplete;
        self.stream.set_covered(covered);
    }

    /// What the interface may read now.
    #[must_use]
    pub fn results(&mut self) -> Results {
        let coverage = Coverage {
            covered: self.covered,
            incomplete: self.incomplete,
            refused: self.refused.total(),
        };
        self.lane.set_coverage(coverage);
        let mut overlays = BTreeMap::new();
        for (channel, store) in &mut self.overlays {
            store.set_coverage(coverage);
            overlays.insert(*channel, store.snapshot());
        }
        let covered = self.covered;
        Results {
            lane: self.lane.snapshot(),
            overlays,
            coverage,
            channels: self.channels_out.as_mut().map(|c| c.publish(covered)),
            incomplete_reason: self.incomplete_reason,
        }
    }

    /// Merges the stores of a finished pass into compact runs.
    pub fn compact(&mut self) {
        self.lane.compact();
        for store in self.overlays.values_mut() {
            store.compact();
        }
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        self.budget
            .release(self.item_bytes.saturating_add(self.channel_bytes));
    }
}
