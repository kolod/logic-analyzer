//! Stacking: how an upper decoder reads what a lower one produced (`data-model.md`, "Output item").
//!
//! The lower instance writes its items into an [`ItemStream`] as it decodes, together with a
//! **watermark**: the position up to which it has finished. An item is only handed to the upper
//! decoder when its end is at or below the watermark, so the upper decoder never sees an item before
//! the lower one is sure of it, and a growing capture is followed in step. When the lower pass ends
//! the stream says whether it ended whole; if it did not, the upper results are marked incomplete
//! (a fault below never makes the one above fail).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use la_diagnostics::lock_recover;

use crate::model::Item;
use crate::setup::{InstanceId, Setup};

#[derive(Debug, Default)]
struct Inner {
    items: Vec<Item>,
    covered: u64,
    /// `Some(true)` when the pass ended whole, `Some(false)` when it was cut or failed.
    ended: Option<bool>,
}

/// What a reader got from a stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamRead {
    /// The new items, in order.
    pub items: Vec<Item>,
    /// The watermark: everything before it is final.
    pub covered: u64,
    /// How the lower pass ended, once it has.
    pub ended: Option<bool>,
}

/// The items of one instance, shared with the instances stacked on it.
#[derive(Debug, Clone, Default)]
pub struct ItemStream {
    inner: Arc<Mutex<Inner>>,
}

impl ItemStream {
    /// An empty stream.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an item (its end never goes backwards: the sink checks that).
    pub fn push(&self, item: Item) {
        lock_recover(&self.inner).items.push(item);
    }

    /// Moves the watermark forward.
    pub fn set_covered(&self, covered: u64) {
        let mut inner = lock_recover(&self.inner);
        inner.covered = inner.covered.max(covered);
    }

    /// The lower pass ended (`complete`: all of the capture was processed).
    pub fn end(&self, complete: bool) {
        let mut inner = lock_recover(&self.inner);
        if inner.ended.is_none() {
            inner.ended = Some(complete);
        }
    }

    /// The number of items so far.
    #[must_use]
    pub fn len(&self) -> usize {
        lock_recover(&self.inner).items.len()
    }

    /// Whether there are no items yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// All items so far.
    #[must_use]
    pub fn items(&self) -> Vec<Item> {
        lock_recover(&self.inner).items.clone()
    }

    /// Up to `max` items from index `from` whose end is at or below the watermark (all of them
    /// once the lower pass has ended), with the watermark and how the pass ended.
    #[must_use]
    pub fn read(&self, from: usize, max: usize) -> StreamRead {
        let inner = lock_recover(&self.inner);
        let ended = inner.ended;
        let mut covered = inner.covered;
        let items: Vec<Item> = inner
            .items
            .iter()
            .skip(from)
            .take_while(|item| ended.is_some() || item.end <= inner.covered)
            .take(max.max(1))
            .cloned()
            .collect();
        if let Some(last) = items.last() {
            if ended.is_some() {
                covered = covered.max(last.end);
            }
        }
        StreamRead {
            items,
            covered,
            ended,
        }
    }
}

/// The instances in stack order: every instance after the one it reads from.
#[must_use]
pub fn stack_order(setups: &[Setup]) -> Vec<InstanceId> {
    let mut order: Vec<InstanceId> = Vec::new();
    let mut remaining: Vec<&Setup> = setups.iter().collect();
    while !remaining.is_empty() {
        let before = remaining.len();
        remaining.retain(|setup| {
            let ready = setup
                .below()
                .iter()
                .all(|below| order.contains(below) || !setups.iter().any(|s| s.instance == *below));
            if ready {
                order.push(setup.instance);
            }
            !ready
        });
        if remaining.len() == before {
            // A cycle cannot be built through validation; do not loop on one that was.
            order.extend(remaining.iter().map(|s| s.instance));
            break;
        }
    }
    order
}

/// The instances that read, directly or through others, from `id` (not `id` itself), lower first.
#[must_use]
pub fn dependants(setups: &[Setup], id: InstanceId) -> Vec<InstanceId> {
    let mut found: Vec<InstanceId> = Vec::new();
    let mut frontier = vec![id];
    while let Some(current) = frontier.pop() {
        for setup in setups {
            if setup.below().contains(&current) && !found.contains(&setup.instance) {
                found.push(setup.instance);
                frontier.push(setup.instance);
            }
        }
    }
    let order = stack_order(setups);
    found.sort_by_key(|i| order.iter().position(|o| o == i));
    found
}

/// What a merged read of several streams got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputRead {
    /// The new items, in order of `(end, start, role index)`.
    pub items: Vec<Item>,
    /// For each item, the index given for the stream it came from.
    pub from: Vec<u8>,
    /// The watermark: everything before it is final in every stream (a stream that has ended no
    /// longer holds it back).
    pub covered: u64,
    /// How the lower passes ended, once all of them have and nothing is held back any more:
    /// `Some(true)` when all ended whole.
    pub ended: Option<bool>,
}

#[derive(Debug)]
struct Lane {
    role: u8,
    stream: ItemStream,
    /// How many items of the stream have been taken into `pending`.
    next: usize,
    /// Items taken from the stream and not yet given out.
    pending: VecDeque<Item>,
    covered: u64,
    ended: Option<bool>,
    /// Every item the stream will ever give has been taken (it has ended and `read` came back short).
    drained: bool,
}

/// The items of up to four streams merged into one ordered sequence (decoder API 1.4): the input of a
/// decoder that reads several instances.
///
/// An item is given out only when its end is at or below the lowest watermark of the streams that
/// are still going; a stream that has ended and been read to the end does not hold the others back.
#[derive(Debug)]
pub struct ItemInput {
    lanes: Vec<Lane>,
}

/// How many items are taken from a stream in one go.
const TAKE: usize = 4_096;

impl ItemInput {
    /// An input over `(role index, stream)` pairs.
    #[must_use]
    pub fn new(streams: Vec<(u8, ItemStream)>) -> Self {
        Self {
            lanes: streams
                .into_iter()
                .map(|(role, stream)| Lane {
                    role,
                    stream,
                    next: 0,
                    pending: VecDeque::new(),
                    covered: 0,
                    ended: None,
                    drained: false,
                })
                .collect(),
        }
    }

    /// Takes what the streams have and gives out up to `max` items that are final.
    pub fn read(&mut self, max: usize) -> InputRead {
        for lane in &mut self.lanes {
            if lane.drained {
                continue;
            }
            loop {
                let read = lane.stream.read(lane.next, TAKE);
                lane.covered = lane.covered.max(read.covered);
                lane.ended = read.ended;
                let count = read.items.len();
                lane.next = lane.next.saturating_add(count);
                lane.pending.extend(read.items);
                if count < TAKE {
                    // An ended stream gives every item, so a short read is the last.
                    lane.drained = lane.ended.is_some();
                    break;
                }
            }
        }
        // The lowest watermark of the streams that are still going.
        let mut watermark: Option<u64> = None;
        for lane in &self.lanes {
            if !lane.drained {
                watermark = Some(watermark.map_or(lane.covered, |w| w.min(lane.covered)));
            }
        }
        let mut items = Vec::new();
        let mut from = Vec::new();
        while items.len() < max.max(1) {
            let mut best: Option<usize> = None;
            for (index, lane) in self.lanes.iter().enumerate() {
                let Some(head) = lane.pending.front() else {
                    continue;
                };
                if watermark.is_some_and(|w| head.end > w) {
                    continue;
                }
                let better = best.is_none_or(|b| {
                    let other = self.lanes.get(b).and_then(|l| l.pending.front());
                    other.is_none_or(|o| {
                        (head.end, head.start, lane.role)
                            < (o.end, o.start, self.lanes.get(b).map_or(0, |l| l.role))
                    })
                });
                if better {
                    best = Some(index);
                }
            }
            let Some(index) = best else { break };
            let Some(lane) = self.lanes.get_mut(index) else {
                break;
            };
            if let Some(item) = lane.pending.pop_front() {
                items.push(item);
                from.push(lane.role);
            }
        }
        let held = self.lanes.iter().any(|l| !l.pending.is_empty());
        let all_ended = self.lanes.iter().all(|l| l.drained);
        let mut covered =
            watermark.unwrap_or_else(|| self.lanes.iter().map(|l| l.covered).max().unwrap_or(0));
        let truncated = self.lanes.iter().any(|l| {
            l.pending
                .front()
                .is_some_and(|head| watermark.is_none_or(|w| head.end <= w))
        });
        if truncated {
            // Truncated: the watermark does not run ahead of what was given out.
            covered = covered.min(items.last().map_or(covered, |i| i.end));
        } else if all_ended {
            if let Some(last) = items.last() {
                covered = covered.max(last.end);
            }
        }
        let ended = (all_ended && !held).then(|| self.lanes.iter().all(|l| l.ended == Some(true)));
        InputRead {
            items,
            from,
            covered,
            ended,
        }
    }
}
