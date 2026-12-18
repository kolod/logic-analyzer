//! The SPI state machine: frames, words and their errors (`specs/019-spi-decoder/data-model.md`).
//!
//! It reads the edges of the enable line and the clock from where the last call stopped and keeps a
//! few counters and two 64-bit accumulators, so the result does not depend on how the capture is
//! cut into chunks. A frame is the time the enable line is active; in it a word is the configured
//! number of bits, read at the sampling edge of the clock: the data lines are read at the last sample
//! before the edge. A block of a word runs from the clock edge before its first bit to the clock edge
//! after its last one (the start and the end of the frame at the ends).
//!
//! All arithmetic is checked or saturating and nothing is indexed.

use la_storage::Gap;

use super::items::{self, Event};
use super::text;
use crate::ChannelRef;
use crate::input::{Edge, Level, SignalReader};
use crate::model::{Annotation, Kind, Style, Target, Text};
use crate::run::{DecodeError, Sink};

/// The most edges one call looks at, so that a call takes milliseconds.
pub const WORK_EDGES: usize = 65_536;

/// How the bus is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The most significant bit comes first.
    pub msb_first: bool,
    /// The bits of a word, 1 to 64.
    pub bits: u8,
    /// The clock idles high (CPOL = 1).
    pub cpol_high: bool,
    /// The data is read at the second edge of a pulse (CPHA = 1).
    pub cpha_second: bool,
    /// The enable line is active when it is high.
    pub enable_high: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            msb_first: true,
            bits: 8,
            cpol_high: false,
            cpha_second: false,
            enable_high: false,
        }
    }
}

impl Settings {
    /// Whether the edge at which the data is read is a rising edge: in modes 0 and 3 it is.
    #[must_use]
    pub fn sampling_rising(self) -> bool {
        self.cpol_high == self.cpha_second
    }
}

/// The channels and the lines of an instance.
#[derive(Debug, Clone, Copy)]
pub struct Lines {
    /// The channel of the clock.
    pub clk: ChannelRef,
    /// The channel of the enable line.
    /// The channel of the enable line, if there is one. Without it the whole capture is one frame.
    pub enable: Option<ChannelRef>,
    /// MOSI is given.
    pub mosi: bool,
    /// MISO is given.
    pub miso: bool,
}

/// The word being read.
#[derive(Debug, Clone, Copy)]
struct Word {
    /// The clock edge before its first bit (or the start of the frame): where the block would begin if
    /// the clock never paused.
    cell_start: u64,
    /// The first and the last edge at which a bit of it was read.
    first_edge: u64,
    last_edge: u64,
    /// The width of the clock pulse of the first bit: from the clock edge before it to the reading
    /// edge when that is the second edge of the pulse, from the reading edge to the edge after it when
    /// it is the first. A block reaches no further than that before its first reading edge and after
    /// its last, so a pause of the clock is not drawn as part of a word.
    width: Option<u64>,
    /// Bits read so far.
    read: u8,
    mosi: u64,
    miso: u64,
}

/// The frame in progress.
#[derive(Debug, Clone, Copy)]
struct Frame {
    start: u64,
    /// Something was wrong in it.
    errored: bool,
    /// The last clock edge inside the frame.
    last_clock_edge: Option<u64>,
    word: Option<Word>,
}

/// How a frame ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Close {
    /// The enable line went inactive.
    Enable,
    /// The capture ended or samples were lost: the frame is shown as incomplete.
    Cut,
}

/// The state machine.
#[derive(Debug, Clone)]
pub struct Machine {
    settings: Settings,
    lines: Lines,
    /// Everything before this position has been processed.
    cursor: u64,
    started: bool,
    in_gap_until: Option<u64>,
    /// The number of positions of the capture (blocks are cut at its end).
    length: u64,
    frame: Option<Frame>,
}

fn put(
    sink: &mut Sink,
    kind: Kind,
    target: Target,
    (text, style): (Text, Style),
    error: bool,
) -> Result<(), DecodeError> {
    sink.annotate(Annotation {
        kind,
        target,
        style,
        text,
        error,
    })?;
    Ok(())
}

impl Machine {
    /// A machine for these lines that has seen nothing.
    #[must_use]
    pub fn new(settings: Settings, lines: Lines) -> Self {
        Self {
            settings,
            lines,
            cursor: 0,
            started: false,
            in_gap_until: None,
            length: u64::MAX,
            frame: None,
        }
    }

    /// Everything before this position has been processed and its results are final.
    #[must_use]
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    /// Processes the edges from the cursor up to `target`, at most [`WORK_EDGES`] at a time.
    ///
    /// # Errors
    ///
    /// Only a limit of the sink, which the caller returns at once.
    pub fn advance(
        &mut self,
        reader: &SignalReader,
        target: u64,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        self.length = reader.length();
        if self.cursor >= target {
            return Ok(());
        }
        let mut end = target;
        if let Some(edge) = reader.edges(self.cursor, target).nth(WORK_EDGES) {
            if edge.position > self.cursor {
                end = edge.position;
            }
        }
        self.slice(reader, self.cursor, end, sink)?;
        self.cursor = end;
        Ok(())
    }

    /// Shows what is in progress, as incomplete, at `at`.
    ///
    /// # Errors
    ///
    /// Only a limit of the sink.
    pub fn flush(&mut self, at: u64, sink: &mut Sink) -> Result<(), DecodeError> {
        self.close_frame(at.min(self.length), Close::Cut, sink)
    }

    /// Reads the level of the enable line at `at` and opens a frame if it is active (its start is
    /// not known: it began before `at`).
    fn resync(
        &mut self,
        reader: &SignalReader,
        at: u64,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        self.started = true;
        let active = if self.lines.enable.is_none() {
            // Without an enable line the bus is always active: the frame is the capture.
            Some(true)
        } else {
            match reader.level("enable", at) {
                Level::High => Some(self.settings.enable_high),
                Level::Low => Some(!self.settings.enable_high),
                Level::Missing => None,
            }
        };
        if active == Some(true) && self.frame.is_none() {
            // Its start is not known: it began before `at`.
            sink.emit(
                Event {
                    tag: items::FRAME_START,
                    bits: 0,
                    flags: items::START_UNKNOWN,
                    mosi: 0,
                    miso: 0,
                }
                .item(at, at, false),
            )?;
            self.frame = Some(Frame {
                start: at,
                errored: false,
                last_clock_edge: None,
                word: None,
            });
        }
        Ok(())
    }

    fn slice(
        &mut self,
        reader: &SignalReader,
        from: u64,
        to: u64,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let mut position = from;
        if let Some(until) = self.in_gap_until {
            if to <= until {
                return Ok(());
            }
            self.in_gap_until = None;
            self.resync(reader, until, sink)?;
            position = until;
        } else if !self.started {
            self.resync(reader, from, sink)?;
        }
        let gaps: Vec<Gap> = reader.gaps_in(from, to);
        for gap in &gaps {
            let gap_end = gap.end().unwrap_or(u64::MAX);
            if gap_end <= position {
                continue;
            }
            if gap.start >= to {
                break;
            }
            if gap.start > position {
                self.edges(reader, position, gap.start, sink)?;
            }
            self.gap_begins(gap.start, gap_end.min(self.length), sink)?;
            if gap_end >= to {
                self.in_gap_until = Some(gap_end);
                return Ok(());
            }
            self.resync(reader, gap_end, sink)?;
            position = gap_end;
        }
        if position < to {
            self.edges(reader, position, to, sink)?;
        }
        Ok(())
    }

    /// Samples were lost: the frame in progress is shown as incomplete, and the loss as an error.
    fn gap_begins(&mut self, start: u64, end: u64, sink: &mut Sink) -> Result<(), DecodeError> {
        self.close_frame(start, Close::Cut, sink)?;
        if start < end {
            put(
                sink,
                Kind::Range { start, end },
                Target::Lane,
                text::gap(),
                true,
            )?;
        }
        Ok(())
    }

    /// The edges of `[from, to)`, those at one position together, the enable line first.
    fn edges(
        &mut self,
        reader: &SignalReader,
        from: u64,
        to: u64,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let mut group: Vec<Edge> = Vec::new();
        for edge in reader.edges(from, to) {
            if group.first().is_some_and(|g| g.position != edge.position) {
                self.group(reader, &mut group, sink)?;
            }
            if edge.role == "enable" || edge.role == "clk" {
                group.push(edge);
            }
        }
        self.group(reader, &mut group, sink)
    }

    fn group(
        &mut self,
        reader: &SignalReader,
        group: &mut Vec<Edge>,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        for edge in group.iter().filter(|e| e.role == "enable") {
            self.enable_edge(reader, *edge, sink)?;
        }
        for edge in group.iter().filter(|e| e.role == "clk") {
            self.clock_edge(reader, *edge, sink)?;
        }
        group.clear();
        Ok(())
    }

    fn enable_edge(
        &mut self,
        reader: &SignalReader,
        edge: Edge,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let active = edge.rising == self.settings.enable_high;
        if active {
            if self.frame.is_none() {
                self.open_frame(reader, edge.position, sink)?;
            }
        } else {
            self.close_frame(edge.position, Close::Enable, sink)?;
        }
        Ok(())
    }

    /// A frame begins at `at`: its dot, and the check that the clock was idle.
    fn open_frame(
        &mut self,
        reader: &SignalReader,
        at: u64,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let mut frame = Frame {
            start: at,
            errored: false,
            last_clock_edge: None,
            word: None,
        };
        if let Some(enable) = self.lines.enable {
            put(
                sink,
                Kind::Point { at },
                Target::Channel(enable),
                text::enable_start(),
                false,
            )?;
        }
        sink.emit(
            Event {
                tag: items::FRAME_START,
                bits: 0,
                flags: 0,
                mosi: 0,
                miso: 0,
            }
            .item(at, at, false),
        )?;
        let before = reader.level("clk", at.saturating_sub(1));
        let idle_wrong = match before {
            Level::High => !self.settings.cpol_high,
            Level::Low => self.settings.cpol_high,
            Level::Missing => false,
        };
        if idle_wrong {
            frame.errored = true;
            put(
                sink,
                Kind::Point { at },
                Target::Lane,
                text::clock_not_idle(self.settings.cpol_high),
                true,
            )?;
        }
        self.frame = Some(frame);
        Ok(())
    }

    fn clock_edge(
        &mut self,
        reader: &SignalReader,
        edge: Edge,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let at = edge.position;
        let sampling = edge.rising == self.settings.sampling_rising();
        let Some(mut frame) = self.frame else {
            return Ok(());
        };
        if !sampling {
            // The edge after the first reading edge of a word (data read at the first edge of a pulse)
            // gives the width of the pulse.
            if let Some(word) = frame.word.as_mut() {
                if word.width.is_none() && !self.settings.cpha_second && at > word.first_edge {
                    word.width = Some(at.saturating_sub(word.first_edge));
                }
            }
        }
        if frame.word.is_some_and(|w| w.read >= self.settings.bits) {
            // A complete word ends at the clock edge after its last bit.
            self.emit_word(&mut frame, at, false, sink)?;
        }
        if sampling {
            let word = frame.word.get_or_insert(Word {
                cell_start: frame.last_clock_edge.unwrap_or(frame.start),
                first_edge: at,
                last_edge: at,
                // Data read at the second edge of a pulse: the pulse began at the edge before.
                width: frame
                    .last_clock_edge
                    .filter(|_| self.settings.cpha_second)
                    .map(|previous| at.saturating_sub(previous)),
                read: 0,
                mosi: 0,
                miso: 0,
            });
            word.last_edge = at;
            let before = at.saturating_sub(1);
            let bit = |role: &str| matches!(reader.level(role, before), Level::High);
            let index = word.read;
            if self.lines.mosi {
                word.mosi = self.push_bit(word.mosi, bit("mosi"), index);
            }
            if self.lines.miso {
                word.miso = self.push_bit(word.miso, bit("miso"), index);
            }
            word.read = word.read.saturating_add(1);
            put(
                sink,
                Kind::Edge {
                    at,
                    rising: edge.rising,
                },
                Target::Channel(self.lines.clk),
                text::clock_sample(),
                false,
            )?;
        }
        frame.last_clock_edge = Some(at);
        self.frame = Some(frame);
        Ok(())
    }

    /// Adds the bit number `index` (counted from 0) of a word to its value.
    fn push_bit(&self, value: u64, bit: bool, index: u8) -> u64 {
        if self.settings.msb_first {
            value.checked_shl(1).unwrap_or(0) | u64::from(bit)
        } else {
            value | u64::from(bit).checked_shl(u32::from(index)).unwrap_or(0)
        }
    }

    /// Writes the word of `frame` that ends at `end` and takes it out of the frame. `cut` is set
    /// when the frame ends inside it.
    fn emit_word(
        &self,
        frame: &mut Frame,
        end: u64,
        cut: bool,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let Some(word) = frame.word.take() else {
            return Ok(());
        };
        let bits = self.settings.bits;
        let complete = word.read >= bits;
        let shown = |value: u64, read: u8| text::hex(value, read.max(1));
        if !complete {
            frame.errored |= cut;
        }
        let error = !complete && cut;
        // The block of a word reaches one pulse width before its first reading edge and after its last
        // at most: a pause of the clock is not part of it.
        let start = match word.width {
            Some(width) => word.cell_start.max(word.first_edge.saturating_sub(width)),
            None => word.cell_start,
        };
        let end = match word.width {
            Some(width) if complete => end.min(word.last_edge.saturating_add(width)),
            _ => end,
        };
        let end = end.min(self.length);
        if start < end {
            // One block in the row of each data line that is given, over the same time.
            for (given, line, value) in [
                (self.lines.mosi, text::Line::Mosi, word.mosi),
                (self.lines.miso, text::Line::Miso, word.miso),
            ] {
                if !given {
                    continue;
                }
                let block = if complete {
                    text::word(line, shown(value, bits), text::hex_digits(value, bits))
                } else {
                    text::word_incomplete(line, word.read, bits, shown(value, word.read), cut)
                };
                put(sink, Kind::Range { start, end }, Target::Lane, block, error)?;
            }
            let flags = (if self.lines.mosi {
                items::MOSI_GIVEN
            } else {
                0
            }) | (if self.lines.miso {
                items::MISO_GIVEN
            } else {
                0
            }) | (if complete { 0 } else { items::INCOMPLETE });
            sink.emit(
                Event {
                    tag: items::WORD,
                    bits: word.read.min(bits),
                    flags,
                    mosi: word.mosi,
                    miso: word.miso,
                }
                .item(start, end, error),
            )?;
        }
        Ok(())
    }

    /// Ends the frame in progress at `at`.
    fn close_frame(&mut self, at: u64, how: Close, sink: &mut Sink) -> Result<(), DecodeError> {
        let Some(mut frame) = self.frame.take() else {
            return Ok(());
        };
        // A word that the frame ends in: complete (it ends here) or cut short (an error when the
        // enable line ended the frame, plain when the capture did).
        self.emit_word(&mut frame, at, how == Close::Enable, sink)?;
        let end = at.min(self.length);
        sink.emit(
            Event {
                tag: items::FRAME_END,
                bits: 0,
                flags: if how == Close::Cut {
                    items::INCOMPLETE
                } else {
                    0
                },
                mosi: 0,
                miso: 0,
            }
            .item(end, end, how == Close::Enable && frame.errored),
        )?;
        if let (Close::Enable, Some(enable), true) = (how, self.lines.enable, at < self.length) {
            put(
                sink,
                Kind::Point { at },
                Target::Channel(enable),
                text::enable_end(),
                false,
            )?;
        }
        Ok(())
    }
}
