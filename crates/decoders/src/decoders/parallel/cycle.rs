//! The pass of the Parallel decoder: bus cycles from the sampling edges of the strobes (research R6, R7).
//!
//! The pass walks the edges of the strobe roles only and, at each sampling edge of a complete pulse, reads
//! the level of every other line by indexed lookup: at an end edge the levels just before it, at a start
//! edge the levels from it on (FR-009a).

use crate::ChannelRef;
use crate::input::{Chunk, Level, Levels, SignalReader};
use crate::model::{Annotation, Item, Kind, Payload, Shape, Style, Target};
use crate::run::{DecodeError, End, Run, Sink};

use super::ITEM;
use super::text::{Shown, block, hex};

/// The strobe roles and their codes in the item (byte 2).
pub(super) const STROBES: [(&str, u8); 6] = [
    ("rd", 1),
    ("wr", 2),
    ("iord", 3),
    ("iowr", 4),
    ("e", 5),
    ("psen", 6),
];

/// The control roles and their bits in the item (bytes 14 and 15).
pub(super) const CONTROLS: [(&str, u8); 5] =
    [("cs", 1), ("io_m", 2), ("rs", 4), ("ready", 8), ("rw", 16)];

/// Byte 0 of an item.
const WRITE: u8 = 0;
const READ: u8 = 1;
const DIRECTION_UNKNOWN: u8 = 2;

/// Byte 1 of an item.
const MEMORY: u8 = 0;
const IO: u8 = 1;
const PROGRAM: u8 = 2;

/// Bits of byte 3 of an item.
const ADDRESS_KNOWN: u8 = 1;
const DATA_KNOWN: u8 = 2;
const ERROR: u8 = 4;
const TRUNCATED: u8 = 8;

/// The colour of an error in row 1.
const ERROR_COLOUR: u8 = 0;

/// The direction a strobe gives by itself: `Some(true)` read, `Some(false)` write, `None` (E) by R/W.
fn strobe_reads(role: &str) -> Option<bool> {
    match role {
        "rd" | "iord" | "psen" => Some(true),
        "wr" | "iowr" => Some(false),
        _ => None,
    }
}

/// A strobe role that has a channel.
pub(super) struct Strobe {
    pub(super) role: &'static str,
    pub(super) code: u8,
    pub(super) channel: ChannelRef,
    /// The active level is high.
    pub(super) active_high: bool,
    /// The edge that samples is the start of the pulse.
    pub(super) at_start: bool,
    /// Where the pulse in progress began.
    pub(super) pulse: Option<u64>,
    /// The pulse in progress met a strobe of the other direction (`overlap`).
    pub(super) overlapped: bool,
}

/// The pass.
pub(super) struct Parallel {
    pub(super) strobes: Vec<Strobe>,
    /// The level of R/W that means a read is high.
    pub(super) rw_read_high: bool,
    /// The level of IO/M that means I/O is high.
    pub(super) io_m_io_high: bool,
    /// The active level of CS is high.
    pub(super) cs_active_high: bool,
    /// Strobes of both directions are active now; the overlap has been reported.
    pub(super) overlap: bool,
    /// ALE, when it has a channel.
    pub(super) ale: Option<Ale>,
    /// Items made and not emitted yet: a pulse in progress may still make one that ends before them
    /// (a strobe that samples at its start, with another pulse inside it).
    pub(super) pending: Vec<Item>,
    /// The control roles that have a channel, as the bits of [`CONTROLS`].
    pub(super) controls: u8,
    /// Without a strobe: changes closer together than this many samples make one cycle.
    pub(super) settle: u64,
    /// Without a strobe: the first and the last change of the cycle waiting for the lines to settle.
    pub(super) change: Option<(u64, u64)>,
}

/// The address latch enable (research R7).
pub(super) struct Ale {
    /// The active level is high.
    pub(super) active_high: bool,
    /// Where the pulse in progress began.
    pub(super) pulse: Option<u64>,
    /// The address the last pulse latched, until a cycle spends it.
    pub(super) latch: Option<Latch>,
}

/// The low address an ALE pulse latched from the data lines.
pub(super) struct Latch {
    /// `None` when a line was not known.
    value: Option<u32>,
    /// A line changed in the same sample as the end of the pulse.
    unstable: bool,
}

/// Where a cycle is and what sampled it.
struct Sampled {
    /// The strobe; `None` without a strobe (a change of the lines).
    strobe: Option<usize>,
    /// The strobe pulse: its first active sample and its end edge (without a strobe: the first change
    /// and the sample after the last).
    pulse: (u64, u64),
    /// The position whose levels are taken.
    at: u64,
    /// The sampling edge.
    edge: u64,
    edge_rising: bool,
    /// The pulse met a strobe of the other direction.
    overlapped: bool,
}

fn high(level: Level) -> Option<bool> {
    match level {
        Level::High => Some(true),
        Level::Low => Some(false),
        Level::Missing => None,
    }
}

/// The value of the bus `prefix` at `at`, bit 0 on line 0; `None` when a line is not known.
fn bus_value(levels: &mut Levels<'_>, prefix: &str, width: u8, at: u64) -> Option<u32> {
    let mut value = 0_u32;
    for line in 0..width.min(32) {
        if high(levels.line_level(prefix, line, at))? {
            value |= 1_u32.checked_shl(u32::from(line)).unwrap_or(0);
        }
    }
    Some(value)
}

impl Parallel {
    fn on_edge(
        &mut self,
        index: usize,
        position: u64,
        rising: bool,
        levels: &mut Levels<'_>,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let sampled = self.update(index, position, rising, levels);
        self.check_overlap(position, levels, sink)?;
        match sampled {
            Some(sampled) => self.cycle(&sampled, levels, sink),
            None => Ok(()),
        }
    }

    /// Follows the ALE pulse; its end latches the data lines as the low address (FR-011, research R7).
    fn on_ale(
        &mut self,
        position: u64,
        rising: bool,
        levels: &mut Levels<'_>,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let Some(ale) = &mut self.ale else {
            return Ok(());
        };
        if position == 0
            || levels.level("ale", position.saturating_sub(1)) == Level::Missing
            || levels.level("ale", position) == Level::Missing
        {
            ale.pulse = None;
            ale.latch = None;
            return Ok(());
        }
        if rising == ale.active_high {
            // A new address phase: the address latched before it is gone.
            ale.pulse = Some(position);
            ale.latch = None;
            return Ok(());
        }
        let Some(start) = ale.pulse.take() else {
            return Ok(());
        };
        if !levels
            .reader()
            .gaps_in(start, position.saturating_add(1))
            .is_empty()
        {
            return Ok(());
        }
        let width = levels.reader().bus_len("d").min(32);
        let mut unstable = Vec::new();
        let value = sample_bus(levels, ("d", "D", width), position, false, &mut unstable);
        ale.latch = Some(Latch {
            value,
            unstable: !unstable.is_empty(),
        });
        if !unstable.is_empty() {
            sink.annotate(error_mark(
                position,
                "ann-parallel-unstable",
                vec![unstable.join(", ")],
            ))?;
        }
        Ok(())
    }

    /// Follows the pulse of strobe `index` at its edge; at the end of a complete pulse, what to sample.
    fn update(
        &mut self,
        index: usize,
        position: u64,
        rising: bool,
        levels: &mut Levels<'_>,
    ) -> Option<Sampled> {
        let strobe = self.strobes.get_mut(index)?;
        // An edge next to a gap is not an edge: one side of it is not known, and so is the pulse.
        if position == 0
            || levels.level(strobe.role, position.saturating_sub(1)) == Level::Missing
            || levels.level(strobe.role, position) == Level::Missing
        {
            strobe.pulse = None;
            return None;
        }
        if rising == strobe.active_high {
            strobe.pulse = Some(position);
            strobe.overlapped = false;
            return None;
        }
        let start = strobe.pulse.take()?;
        if !levels
            .reader()
            .gaps_in(start, position.saturating_add(1))
            .is_empty()
        {
            return None;
        }
        let overlapped = std::mem::take(&mut strobe.overlapped);
        Some(if strobe.at_start {
            Sampled {
                strobe: Some(index),
                pulse: (start, position),
                at: start,
                edge: start,
                edge_rising: strobe.active_high,
                overlapped,
            }
        } else {
            Sampled {
                strobe: Some(index),
                pulse: (start, position),
                at: position.saturating_sub(1),
                edge: position,
                edge_rising: !strobe.active_high,
                overlapped,
            }
        })
    }

    /// Strobes of both directions active at `position`: an `overlap` at the start of each overlap, and
    /// every pulse in it marked (FR-014, research R7).
    fn check_overlap(
        &mut self,
        position: u64,
        levels: &mut Levels<'_>,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let reads = |r: bool| self.strobes.iter().any(|s| strobe_reads(s.role) == Some(r));
        if !(reads(true) && reads(false)) {
            return Ok(());
        }
        let active: Vec<bool> = self
            .strobes
            .iter()
            .map(|s| high(levels.level(s.role, position)) == Some(s.active_high))
            .collect();
        let side = |reads: bool| {
            self.strobes
                .iter()
                .zip(&active)
                .any(|(s, a)| *a && strobe_reads(s.role) == Some(reads))
        };
        if !(side(true) && side(false)) {
            self.overlap = false;
            return Ok(());
        }
        for (strobe, active) in self.strobes.iter_mut().zip(&active) {
            if *active && strobe_reads(strobe.role).is_some() {
                strobe.overlapped = true;
            }
        }
        if self.overlap {
            return Ok(());
        }
        self.overlap = true;
        sink.annotate(error_mark(position, "ann-parallel-overlap", Vec::new()))?;
        Ok(())
    }

    /// Makes the cycle of a complete pulse, unless CS is assigned and not active.
    fn cycle(
        &mut self,
        sampled: &Sampled,
        levels: &mut Levels<'_>,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let strobe = match sampled.strobe {
            Some(index) => match self.strobes.get(index) {
                Some(strobe) => Some(strobe),
                None => return Ok(()),
            },
            None => None,
        };
        let at = sampled.at;
        let controls_assigned = self.controls;
        let bit_of = |role: &str| {
            CONTROLS
                .iter()
                .find(|(r, _)| *r == role)
                .map_or(0, |(_, b)| *b)
        };
        // A control role without a channel is not known, and not read.
        let level = |levels: &mut Levels<'_>, role: &str| {
            if controls_assigned & bit_of(role) == 0 {
                None
            } else {
                high(levels.level(role, at))
            }
        };
        // With ALE the latch is spent by the cycle of a strobe, made or not.
        let latch = if strobe.is_some() {
            self.ale.as_mut().map(|ale| ale.latch.take())
        } else {
            None
        };
        if level(levels, "cs").is_some_and(|cs| cs != self.cs_active_high) {
            return Ok(());
        }
        let direction = match strobe.map(|s| strobe_reads(s.role)) {
            _ if sampled.overlapped => DIRECTION_UNKNOWN,
            None => DIRECTION_UNKNOWN,
            Some(Some(true)) => READ,
            Some(Some(false)) => WRITE,
            Some(None) => match level(levels, "rw") {
                Some(rw) if rw == self.rw_read_high => READ,
                Some(_) => WRITE,
                None => DIRECTION_UNKNOWN,
            },
        };
        let space = match strobe.map(|s| s.role) {
            Some("iord" | "iowr") => IO,
            Some("psen") => PROGRAM,
            _ => match level(levels, "io_m") {
                Some(io_m) if io_m == self.io_m_io_high => IO,
                _ => MEMORY,
            },
        };
        let data_width = levels.reader().bus_len("d").min(32);
        let address_lines = levels.reader().bus_len("a").min(32);
        // The lines that change in the same sample as the sampling edge (FR-014); without a strobe a
        // change is what makes the cycle.
        let mut unstable = Vec::new();
        let (data, high_part) = if strobe.is_some() {
            let after = at >= sampled.edge;
            let data = sample_bus(
                levels,
                ("d", "D", data_width),
                sampled.edge,
                after,
                &mut unstable,
            );
            let high = if address_lines > 0 {
                sample_bus(
                    levels,
                    ("a", "A", address_lines),
                    sampled.edge,
                    after,
                    &mut unstable,
                )
            } else {
                Some(0)
            };
            (data, high)
        } else {
            let high = if address_lines > 0 {
                bus_value(levels, "a", address_lines, at)
            } else {
                Some(0)
            };
            (bus_value(levels, "d", data_width, at), high)
        };
        // The width the address has, or would have, and whether it is cut to 32 bits.
        let (lines, truncated, address, latch_unstable) = match &latch {
            None => (
                address_lines,
                false,
                if address_lines > 0 { high_part } else { None },
                false,
            ),
            Some(latch) => {
                let full = u16::from(data_width).saturating_add(u16::from(address_lines));
                let value = latch.as_ref().and_then(|l| l.value).and_then(|low| {
                    let high = high_part?;
                    Some(low | high.checked_shl(u32::from(data_width)).unwrap_or(0))
                });
                (
                    u8::try_from(full.min(32)).unwrap_or(32),
                    full > 32,
                    value,
                    latch.as_ref().is_some_and(|l| l.unstable),
                )
            }
        };
        let address_width = if address.is_some() { lines } else { 0 };
        let error = sampled.overlapped || !unstable.is_empty() || latch_unstable;
        let mut assigned = 0_u8;
        let mut control_levels = 0_u8;
        for (role, bit) in CONTROLS {
            if controls_assigned & bit != 0 {
                assigned |= bit;
                if level(levels, role) == Some(true) {
                    control_levels |= bit;
                }
            }
        }
        let mut flags = 0_u8;
        if address.is_some() {
            flags |= ADDRESS_KNOWN;
            if truncated {
                flags |= TRUNCATED;
            }
        }
        if data.is_some() {
            flags |= DATA_KNOWN;
        }
        if error {
            flags |= ERROR;
        }
        let mut payload = vec![direction, space, strobe.map_or(0, |s| s.code), flags];
        payload.extend_from_slice(&address.unwrap_or(0).to_be_bytes());
        payload.push(address_width);
        payload.extend_from_slice(&data.unwrap_or(0).to_be_bytes());
        payload.push(data_width);
        payload.push(assigned);
        payload.push(control_levels);

        let mut controls = Vec::new();
        for (role, name) in [("rs", "RS"), ("cs", "CS")] {
            if controls_assigned & bit_of(role) != 0 {
                let value = match level(levels, role) {
                    Some(true) => "1",
                    Some(false) => "0",
                    None => "?",
                };
                controls.push(format!("{name}={value}"));
            }
        }
        let shown = Shown {
            read: match direction {
                READ => Some(true),
                WRITE => Some(false),
                _ => None,
            },
            space: match space {
                IO => Some("IO"),
                PROGRAM => Some("PRG"),
                _ => None,
            },
            address: (lines > 0).then(|| hex(address, lines)),
            data: hex(data, data_width),
            controls: &controls,
        };
        let (start, end) = sampled.pulse;
        let mut lane = block(start, end, &shown);
        lane.error = error;
        // The arrow shows the data the edge sampled, as Clocked bits shows its bit.
        let text = crate::model::Text::Literal(shown.data.clone());
        sink.annotate(lane)?;
        if !unstable.is_empty() {
            sink.annotate(error_mark(
                sampled.edge,
                "ann-parallel-unstable",
                vec![unstable.join(", ")],
            ))?;
        }
        if let Some(strobe) = strobe {
            sink.annotate(Annotation {
                kind: Kind::Edge {
                    at: sampled.edge,
                    rising: sampled.edge_rising,
                },
                target: Target::Channel(strobe.channel),
                style: Style {
                    colour: None,
                    shape: Shape::Arrow,
                },
                text,
                error: false,
            })?;
        }
        self.pending.push(Item {
            kind: ITEM,
            start,
            end: sampled.edge.saturating_add(1),
            payload: Payload::Bytes(payload),
            error,
        });
        Ok(())
    }

    /// Without a strobe: follows the changes of every line in a chunk; a cycle is made once the lines
    /// have not changed for more than `settle` samples (FR-012, research R6).
    fn changes(
        &mut self,
        chunk: &Chunk,
        levels: &mut Levels<'_>,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        for edge in levels.reader().edges(chunk.start, chunk.end) {
            let position = edge.position;
            match self.change {
                Some((first, last)) if position <= last.saturating_add(self.settle) => {
                    self.change = Some((first, position));
                }
                Some(_) => {
                    self.settled(levels, sink)?;
                    self.change = Some((position, position));
                }
                None => self.change = Some((position, position)),
            }
        }
        // No change can come within the settle time of the last one any more.
        if self
            .change
            .is_some_and(|(_, last)| chunk.end > last.saturating_add(self.settle))
        {
            self.settled(levels, sink)?;
        }
        Ok(())
    }

    /// The cycle of the changes that settled, with the levels after the last one; none over a gap.
    fn settled(&mut self, levels: &mut Levels<'_>, sink: &mut Sink) -> Result<(), DecodeError> {
        let Some((first, last)) = self.change.take() else {
            return Ok(());
        };
        let after = last.saturating_add(self.settle).saturating_add(1);
        if !levels.reader().gaps_in(first, after).is_empty() {
            return Ok(());
        }
        let sampled = Sampled {
            strobe: None,
            pulse: (first, last.saturating_add(1)),
            at: last,
            edge: last,
            edge_rising: false,
            overlapped: false,
        };
        self.cycle(&sampled, levels, sink)
    }

    /// Emits, in the order of their ends, the items no pulse in progress can come before: all of them
    /// when `all`.
    fn release(&mut self, all: bool, sink: &mut Sink) -> Result<(), DecodeError> {
        let limit = if all {
            None
        } else {
            self.strobes
                .iter()
                .filter_map(|s| s.pulse)
                .min()
                .map(|start| start.saturating_add(1))
        };
        if self.pending.len() > 1 {
            self.pending.sort_by_key(|item| (item.end, item.start));
        }
        let ready = match limit {
            None => self.pending.len(),
            Some(limit) => self.pending.partition_point(|item| item.end <= limit),
        };
        for item in self.pending.drain(..ready) {
            sink.emit(item)?;
        }
        Ok(())
    }
}

/// The value of the bus `prefix` at a sampling edge, bit 0 on line 0 (`None` when a line is not known): the
/// levels just before the edge, or from it on with `after`. The names of the lines that change in the
/// sample of the edge (`D3`) are added to `unstable`.
fn sample_bus(
    levels: &mut Levels<'_>,
    (prefix, name, width): (&str, &str, u8),
    edge: u64,
    after: bool,
    unstable: &mut Vec<String>,
) -> Option<u32> {
    let mut value = Some(0_u32);
    for line in 0..width.min(32) {
        let (before, at) = levels.line_around(prefix, line, edge);
        let (before, at) = (high(before), high(at));
        if before.is_some() && at.is_some() && before != at {
            unstable.push(format!("{name}{line}"));
        }
        match if after { at } else { before } {
            Some(true) => {
                value = value.map(|v| v | 1_u32.checked_shl(u32::from(line)).unwrap_or(0));
            }
            Some(false) => {}
            None => value = None,
        }
    }
    value
}

/// An error in row 1 at the sample `at`.
fn error_mark(at: u64, key: &'static str, args: Vec<String>) -> Annotation {
    Annotation {
        kind: Kind::Range {
            start: at,
            end: at.saturating_add(1),
        },
        target: Target::Lane,
        style: Style {
            colour: Some(ERROR_COLOUR),
            shape: Shape::Whole,
        },
        text: crate::model::Text::Message { key, args },
        error: true,
    }
}

impl Run for Parallel {
    fn process(
        &mut self,
        chunk: &Chunk,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        if self.strobes.is_empty() {
            self.changes(chunk, &mut reader.levels(), sink)?;
            return self.release(true, sink);
        }
        let mut roles: Vec<&'static str> = self.strobes.iter().map(|s| s.role).collect();
        if self.ale.is_some() {
            roles.push("ale");
        }
        let mut levels = reader.levels();
        for edge in reader.edges_of(&roles, chunk.start, chunk.end) {
            if edge.role == "ale" {
                self.on_ale(edge.position, edge.rising, &mut levels, sink)?;
                continue;
            }
            let Some(index) = self.strobes.iter().position(|s| s.role == edge.role) else {
                continue;
            };
            self.on_edge(index, edge.position, edge.rising, &mut levels, sink)?;
            self.release(false, sink)?;
        }
        Ok(())
    }

    fn final_through(&self) -> Option<u64> {
        let ale = self.ale.as_ref().and_then(|a| a.pulse);
        let held = self
            .pending
            .iter()
            .map(|item| item.start)
            .chain(self.change.map(|(first, _)| first));
        self.strobes
            .iter()
            .filter_map(|s| s.pulse)
            .chain(ale)
            .chain(held)
            .min()
    }

    fn finish(
        &mut self,
        _end: End,
        _reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        // A pulse the capture ends inside makes no cycle.
        for strobe in &mut self.strobes {
            strobe.pulse = None;
        }
        if let Some(ale) = &mut self.ale {
            ale.pulse = None;
        }
        // Changes the capture ends within the settle time of make no cycle.
        self.change = None;
        self.release(true, sink)?;
        Ok(())
    }
}
