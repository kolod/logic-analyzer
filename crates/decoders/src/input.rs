//! What a decoder is given to read: chunks of positions and a read-only reader of the assigned
//! channels over one snapshot of the capture (`contracts/decoder-api.md`).
//!
//! The reader holds a snapshot, so every answer is consistent with the moment the chunk was cut
//! and nothing can be written through it.

use std::iter::Peekable;

use la_storage::{CaptureReader, DerivedSnapshot, Gap, LevelState, Snapshot, TransitionIter};

use crate::ChannelRef;
use crate::descriptor::Descriptor;
use crate::model::Item;
use crate::setup::{InstanceId, Setup};

/// The level of a channel at a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Low.
    Low,
    /// High.
    High,
    /// No data: inside a gap, at or beyond the snapshot length, or the role has no channel.
    Missing,
}

/// One edge of a signal: the change between `position - 1` and `position`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    /// The first position with the new level.
    pub position: u64,
    /// The signal role whose channel changed, or the prefix of the bus for a bus line.
    pub role: &'static str,
    /// The number of the bus line; 0 for a single role (decoder API 2.0).
    pub line: u8,
    /// `true` for a change from low to high.
    pub rising: bool,
}

/// Where the level of one role comes from (decoder API 2.0).
#[derive(Debug, Clone)]
pub enum ChannelSource {
    /// A channel of the capture.
    Recorded(u8),
    /// A channel another instance publishes, as published so far.
    Derived(DerivedSnapshot, u8),
    /// A fixed level.
    Constant(bool),
}

/// One assigned role or bus line of a reader.
#[derive(Debug, Clone)]
struct Input {
    /// The role as the setup names it (`clk`, `d3`).
    role: String,
    /// The role, or the bus prefix for a bus line.
    name: &'static str,
    /// The bus line; 0 for a single role.
    line: u8,
    /// Whether it is a bus line.
    bus: bool,
    source: ChannelSource,
}

/// A range of positions to process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// The first position (equal to the end of the previous chunk).
    pub start: u64,
    /// One past the last position.
    pub end: u64,
    /// The length of the capture at the snapshot the chunk was cut from.
    pub capture_length: u64,
    /// The gaps (lost samples) that intersect the chunk, sorted by position.
    pub gaps: Vec<Gap>,
}

/// What a decoder that reads the output of another instance is given instead of edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemChunk {
    /// The items of the kind it reads whose end lies in the chunk, in order.
    pub items: Vec<Item>,
    /// For each item, the index of the input role it came from (all 0 for a decoder with one
    /// input); the same length as `items`.
    pub from: Vec<u8>,
    /// The position up to which the source has finished (its watermark).
    pub covered: u64,
    /// The sample rate of the capture in hertz.
    pub sample_rate_hz: u64,
    /// The gaps of the capture (lost samples) that start in this chunk, from where the last chunk
    /// ended to `covered`, sorted: each gap is given once (decoder API 2.0).
    pub gaps: Vec<Gap>,
}

/// Read-only access to the channels assigned to the roles of one instance.
#[derive(Debug, Clone)]
pub struct SignalReader {
    snapshot: Snapshot,
    inputs: Vec<Input>,
    /// The lines the setup assigns to each bus, from line 0.
    buses: Vec<(&'static str, u8)>,
}

impl SignalReader {
    /// A reader of `snapshot` for the given `(role, channel)` pairs of the capture; the order of
    /// the pairs is the order in which simultaneous edges are reported.
    #[must_use]
    pub fn new(snapshot: Snapshot, roles: Vec<(&'static str, u8)>) -> Self {
        let inputs = roles
            .into_iter()
            .map(|(role, channel)| Input {
                role: role.to_owned(),
                name: role,
                line: 0,
                bus: false,
                source: ChannelSource::Recorded(channel),
            })
            .collect();
        Self {
            snapshot,
            inputs,
            buses: Vec::new(),
        }
    }

    /// A reader for the roles and bus lines of `descriptor` that `setup` assigns, in the order of
    /// the signals, then of the buses and their lines. `derived` gives the channels an instance
    /// publishes, as published so far; a role whose source it does not know reads as unassigned.
    #[must_use]
    pub fn from_setup(
        snapshot: Snapshot,
        descriptor: &Descriptor,
        setup: &Setup,
        derived: &dyn Fn(InstanceId) -> Option<DerivedSnapshot>,
    ) -> Self {
        let source = |c: ChannelRef| match c {
            ChannelRef::Physical(channel) => Some(ChannelSource::Recorded(channel)),
            ChannelRef::Constant(level) => Some(ChannelSource::Constant(level)),
            ChannelRef::Virtual { instance, channel } => {
                derived(instance).map(|d| ChannelSource::Derived(d, channel))
            }
        };
        let mut inputs = Vec::new();
        for signal in descriptor.signals {
            if let Some(source) = setup.channels.get(signal.role).and_then(|c| source(*c)) {
                inputs.push(Input {
                    role: signal.role.to_owned(),
                    name: signal.role,
                    line: 0,
                    bus: false,
                    source,
                });
            }
        }
        let mut buses = Vec::new();
        for bus in descriptor.buses {
            let mut length = 0;
            for line in 0..bus.max {
                let role = bus.line_role(line);
                let Some(c) = setup.channels.get(&role) else {
                    break;
                };
                length = line.saturating_add(1);
                if let Some(source) = source(*c) {
                    inputs.push(Input {
                        role,
                        name: bus.prefix,
                        line,
                        bus: true,
                        source,
                    });
                }
            }
            buses.push((bus.prefix, length));
        }
        Self {
            snapshot,
            inputs,
            buses,
        }
    }

    /// The number of positions of the snapshot.
    #[must_use]
    pub fn length(&self) -> u64 {
        self.snapshot.length()
    }

    /// The snapshot this reader reads.
    #[must_use]
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// Whether the role has a channel.
    #[must_use]
    pub fn role_assigned(&self, role: &str) -> bool {
        self.inputs.iter().any(|i| i.role == role)
    }

    /// The level of the channel of `role` at `position`. Cost O(log N).
    #[must_use]
    pub fn level(&self, role: &str, position: u64) -> Level {
        self.inputs
            .iter()
            .find(|i| i.role == role)
            .map_or(Level::Missing, |i| self.level_of(&i.source, position))
    }

    /// The number of lines the setup assigns to the bus `prefix`, counted from line 0 (decoder
    /// API 2.0); a line whose source is not known counts and reads as missing.
    #[must_use]
    pub fn bus_len(&self, prefix: &str) -> u8 {
        self.buses
            .iter()
            .find(|(p, _)| *p == prefix)
            .map_or(0, |(_, length)| *length)
    }

    /// The level of line `line` of the bus `prefix`, as [`SignalReader::level`] of its role.
    #[must_use]
    pub fn line_level(&self, prefix: &str, line: u8, position: u64) -> Level {
        self.inputs
            .iter()
            .find(|i| i.bus && i.name == prefix && i.line == line)
            .map_or(Level::Missing, |i| self.level_of(&i.source, position))
    }

    fn level_of(&self, source: &ChannelSource, position: u64) -> Level {
        let state = match source {
            ChannelSource::Recorded(channel) => self.snapshot.level_at(*channel, position),
            ChannelSource::Derived(derived, channel) => {
                derived.level_at(&self.snapshot, *channel, position)
            }
            ChannelSource::Constant(level) => {
                return if position >= self.snapshot.length() {
                    Level::Missing
                } else if *level {
                    Level::High
                } else {
                    Level::Low
                };
            }
        };
        match state {
            Ok(LevelState::High) => Level::High,
            Ok(LevelState::Low) => Level::Low,
            Ok(LevelState::Missing) | Err(_) => Level::Missing,
        }
    }

    /// The edges of the assigned channels at positions in `[start, end)`, merged in position
    /// order (simultaneous edges in the order of the roles, then of the lines). An edge belongs
    /// to exactly one range of any partition of the positions. A constant has none.
    #[must_use]
    pub fn edges(&self, start: u64, end: u64) -> Edges<'_> {
        self.edges_where(start, end, |_| true)
    }

    /// As [`SignalReader::edges`], for the roles of `roles` only (decoder API 2.1): a decoder that samples
    /// many lines at the edges of a few walks those few.
    #[must_use]
    pub fn edges_of(&self, roles: &[&str], start: u64, end: u64) -> Edges<'_> {
        self.edges_where(start, end, |role| roles.contains(&role))
    }

    fn edges_where(&self, start: u64, end: u64, wanted: impl Fn(&str) -> bool) -> Edges<'_> {
        // The storage reports transitions with `from < position <= to`; position 0 has none.
        let from = start.saturating_sub(1);
        let to = end.saturating_sub(1);
        let mut sources = Vec::new();
        if from < to {
            for input in self.inputs.iter().filter(|i| wanted(&i.role)) {
                let iter = match &input.source {
                    ChannelSource::Recorded(channel) => {
                        self.snapshot.transitions(*channel, from, to)
                    }
                    ChannelSource::Derived(derived, channel) => {
                        derived.transitions(*channel, from, to)
                    }
                    ChannelSource::Constant(_) => continue,
                };
                if let Ok(iter) = iter {
                    sources.push((input.name, input.line, iter.peekable()));
                }
            }
        }
        Edges { sources, start }
    }

    /// The gaps that intersect `[start, end)`, sorted.
    #[must_use]
    pub fn gaps_in(&self, start: u64, end: u64) -> Vec<Gap> {
        self.snapshot
            .gaps()
            .iter()
            .filter(|g| g.start < end && g.end().is_none_or(|e| e > start))
            .copied()
            .collect()
    }
}

/// The merged edges of a [`SignalReader`] over a range.
pub struct Edges<'a> {
    sources: Vec<(&'static str, u8, Peekable<TransitionIter<'a>>)>,
    start: u64,
}

impl Iterator for Edges<'_> {
    type Item = Edge;

    fn next(&mut self) -> Option<Edge> {
        loop {
            let mut best: Option<(usize, u64)> = None;
            for (index, (_, _, source)) in self.sources.iter_mut().enumerate() {
                if let Some(edge) = source.peek() {
                    if best.is_none_or(|(_, position)| edge.position < position) {
                        best = Some((index, edge.position));
                    }
                }
            }
            let (index, _) = best?;
            let (role, line, source) = self.sources.get_mut(index)?;
            let edge = source.next()?;
            if edge.position < self.start {
                continue;
            }
            return Some(Edge {
                position: edge.position,
                role,
                line: *line,
                rising: edge.rising,
            });
        }
    }
}

/// Where a pass takes its snapshots from: a capture that may still be growing (a new snapshot every
/// round) or a finished one (always the same).
pub trait SnapshotSource: Send + Sync {
    /// A snapshot of everything published so far.
    fn snapshot(&self) -> Snapshot;
}

impl SnapshotSource for CaptureReader {
    fn snapshot(&self) -> Snapshot {
        CaptureReader::snapshot(self)
    }
}

impl SnapshotSource for Snapshot {
    fn snapshot(&self) -> Snapshot {
        self.clone()
    }
}
