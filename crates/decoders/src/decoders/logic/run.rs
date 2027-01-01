//! The pass: the formulas evaluated at each edge of the input lines (`contracts/logic-decoder.md`, run).
//!
//! The pass keeps the level of each input line and the value of each output. At each position where a line
//! changes (an edge, the start or the end of a gap) it evaluates, in order, the outputs that read a changed line,
//! and writes those whose value changed, at that position: every output edge lies on an input edge, and lines
//! that change in the same sample give one evaluation, so no glitch.

use super::compile::{Program, Tri};
use crate::input::{Chunk, Level, SignalReader};
use crate::run::{DecodeError, End, Run, Sink};

/// The state of a pass.
pub(super) struct Logic {
    program: Program,
    /// The level of each slot now.
    levels: Vec<Tri>,
    /// The value of each output now (not known before the first write).
    values: Vec<Tri>,
    /// For each slot, the outputs that read it, in order.
    dependants: Vec<Vec<usize>>,
    /// For each free line of the reader (by its index), its slot; set at the first chunk.
    slots: Option<Vec<Option<u8>>>,
    /// The prefix `{name}.` and the line of each slot.
    lines: Vec<(String, u8)>,
    stack: Vec<Tri>,
}

impl Logic {
    pub(super) fn new(program: Program) -> Self {
        let slots = program.slots();
        let mut dependants = vec![Vec::new(); slots];
        for (index, output) in program.outputs.iter().enumerate() {
            for slot in &output.depends {
                if let Some(readers) = dependants.get_mut(usize::from(*slot)) {
                    readers.push(index);
                }
            }
        }
        let lines = (0..slots)
            .filter_map(|slot| {
                let (input, line) = program.slot(u8::try_from(slot).ok()?)?;
                Some((format!("{}.", input.name), line))
            })
            .collect();
        Self {
            levels: vec![Tri::Unknown; slots],
            values: vec![Tri::Unknown; program.outputs.len()],
            dependants,
            slots: None,
            lines,
            stack: Vec::new(),
            program,
        }
    }

    /// The level of a slot at `position`, read from the reader.
    fn read(&self, reader: &SignalReader, slot: usize, position: u64) -> Tri {
        self.lines.get(slot).map_or(Tri::Unknown, |(prefix, line)| {
            match reader.line_level(prefix, *line, position) {
                Level::High => Tri::One,
                Level::Low => Tri::Zero,
                Level::Missing => Tri::Unknown,
            }
        })
    }

    /// Evaluates the outputs marked in `dirty`, in order, and writes those that changed at `position`.
    fn evaluate(
        &mut self,
        dirty: &[bool],
        position: u64,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        for index in 0..self.values.len() {
            if !dirty.get(index).copied().unwrap_or(false) {
                continue;
            }
            let value = self
                .program
                .evaluate(index, &self.levels, &self.values, &mut self.stack);
            let Some(slot) = self.values.get_mut(index) else {
                continue;
            };
            if *slot == value {
                continue;
            }
            *slot = value;
            let channel = u8::try_from(index).unwrap_or(u8::MAX);
            match value {
                Tri::One => sink.set_level(channel, position, true)?,
                Tri::Zero => sink.set_level(channel, position, false)?,
                Tri::Unknown => sink.set_unknown(channel, position)?,
            }
        }
        Ok(())
    }

    /// Marks the outputs that read `slot`.
    fn mark(&self, slot: usize, dirty: &mut [bool]) {
        for index in self.dependants.get(slot).into_iter().flatten() {
            if let Some(d) = dirty.get_mut(*index) {
                *d = true;
            }
        }
    }

    /// Sets the level of `slot`; marks its readers when it changed.
    fn set(&mut self, slot: usize, level: Tri, dirty: &mut [bool]) {
        let changed = self.levels.get(slot).is_some_and(|l| *l != level);
        if changed {
            if let Some(l) = self.levels.get_mut(slot) {
                *l = level;
            }
            self.mark(slot, dirty);
        }
    }
}

impl Run for Logic {
    fn process(
        &mut self,
        chunk: &Chunk,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let outputs = self.values.len();
        let slots = self.levels.len();
        if self.slots.is_none() {
            let map = (0..reader.free_lines())
                .map(|free| {
                    let (name, line) = reader.free_line(u8::try_from(free).ok()?)?;
                    let input = self.program.inputs.iter().find(|i| i.name == name)?;
                    (line < input.width).then(|| input.first.saturating_add(line))
                })
                .collect();
            self.slots = Some(map);
        }
        if chunk.start == 0 {
            // The first values: every output, at position 0.
            for slot in 0..slots {
                let level = self.read(reader, slot, 0);
                if let Some(l) = self.levels.get_mut(slot) {
                    *l = level;
                }
            }
            self.evaluate(&vec![true; outputs], 0, sink)?;
        }
        // Where every line is read again: the start and the end of each gap in the chunk, and of each range
        // where a line on the channel of another instance is not known (no edge there).
        let mut again: Vec<u64> = Vec::new();
        let unknown = reader.not_known_in(chunk.start, chunk.end);
        for gap in chunk.gaps.iter().chain(&unknown) {
            again.push(gap.start);
            if let Some(end) = gap.end() {
                again.push(end);
            }
        }
        again.retain(|p| *p > 0 && (chunk.start..chunk.end).contains(p));
        again.sort_unstable();
        again.dedup();
        let map = self.slots.clone().unwrap_or_default();
        let mut edges = reader.edges(chunk.start, chunk.end).peekable();
        let mut again = again.into_iter().peekable();
        let mut dirty = vec![false; outputs];
        loop {
            let next_edge = edges.peek().map(|e| e.position);
            let next_again = again.peek().copied();
            let position = match (next_edge, next_again) {
                (Some(e), Some(a)) => e.min(a),
                (Some(e), None) => e,
                (None, Some(a)) => a,
                (None, None) => break,
            };
            dirty.fill(false);
            let whole = next_again == Some(position);
            if whole {
                again.next();
            }
            while let Some(edge) = edges.next_if(|e| e.position == position) {
                if !edge.role.is_empty() {
                    continue;
                }
                if let Some(Some(slot)) = map.get(usize::from(edge.line)) {
                    self.set(usize::from(*slot), Tri::of(edge.rising), &mut dirty);
                }
            }
            // After a gap or a line not known yet, the levels come from the reader.
            for slot in 0..slots {
                if whole || self.levels.get(slot) == Some(&Tri::Unknown) {
                    let level = self.read(reader, slot, position);
                    self.set(slot, level, &mut dirty);
                }
            }
            self.evaluate(&dirty, position, sink)?;
        }
        Ok(())
    }

    fn finish(
        &mut self,
        end: End,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let _ = (end, reader, sink);
        Ok(())
    }
}
