//! The UART state machine: frames, breaks and their errors (`specs/020-uart-decoder/data-model.md`).
//!
//! It reads the edges of the line from where the last call stopped and keeps a few counters, so the
//! result does not depend on how the capture is cut into chunks. A start edge begins a frame; the bits
//! are read at their middle instants, worked out exactly from the start edge, the baud rate and the
//! sample rate ([`Timing`]); a frame is read only when all of it is in the snapshot, else the call
//! waits (and at the end of a complete capture the frame is shown incomplete).
//!
//! All arithmetic is checked or saturating and nothing is indexed.

use super::items::{self, Event};
use super::text;
use super::timing::Timing;
use crate::ChannelRef;
use crate::input::{Level, SignalReader};
use crate::model::{Annotation, Kind, Style, Target, Text};
use crate::run::{DecodeError, Sink};

/// The most edges one call looks at, so that a call takes milliseconds.
pub const WORK_EDGES: usize = 65_536;

/// The parity of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parity {
    /// No parity bit.
    None,
    /// The ones of the data and the parity bit are even in number.
    Even,
    /// The ones of the data and the parity bit are odd in number.
    Odd,
    /// The parity bit is always 1.
    Mark,
    /// The parity bit is always 0.
    Space,
}

/// What the most significant bit of a frame means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Nothing: every frame is a byte.
    Normal,
    /// A frame whose most significant bit is 0 is an address.
    AddressMsb0,
    /// A frame whose most significant bit is 1 is an address.
    AddressMsb1,
}

/// How the line is set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Bits per second.
    pub baud: u64,
    /// Data bits in a frame, 5 to 9.
    pub data_bits: u8,
    /// The parity.
    pub parity: Parity,
    /// The stop bits in half bits: 2, 3 or 4.
    pub stop_halves: u8,
    /// The most significant bit is sent first.
    pub msb_first: bool,
    /// The line idles low and the start bit is high.
    pub invert: bool,
    /// The meaning of the most significant bit.
    pub mode: Mode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            baud: 9600,
            data_bits: 8,
            parity: Parity::None,
            stop_halves: 2,
            msb_first: false,
            invert: false,
            mode: Mode::Normal,
        }
    }
}

impl Settings {
    fn parity_bits(self) -> u64 {
        u64::from(self.parity != Parity::None)
    }

    /// The half bits of a whole frame: the start bit, the data, the parity and the stop bits.
    #[must_use]
    pub fn frame_halves(self) -> u64 {
        2_u64
            .saturating_add(2 * u64::from(self.data_bits))
            .saturating_add(self.parity_bits().saturating_mul(2))
            .saturating_add(u64::from(self.stop_halves))
    }

    /// The number (from the start bit, which is 0) of the first stop bit.
    #[must_use]
    pub fn stop_index(self) -> u64 {
        1_u64
            .saturating_add(u64::from(self.data_bits))
            .saturating_add(self.parity_bits())
    }
}

/// What came of trying to read a frame at a start edge.
enum Tried {
    /// It was read (or refused) and the cursor says where to go on.
    Done,
    /// It is not all in the snapshot yet: wait.
    Deferred,
}

/// The state machine.
#[derive(Debug, Clone)]
pub struct Machine {
    settings: Settings,
    channel: ChannelRef,
    /// `None` until the sample rate is known, or when the baud rate is too high for it.
    timing: Option<Timing>,
    checked: bool,
    /// Everything before this position has been processed.
    cursor: u64,
    started: bool,
    in_gap_until: Option<u64>,
    /// The line has been at its idle level since this position; `None` when it is not known to be.
    idle_since: Option<u64>,
    /// The number of positions of the capture.
    length: u64,
    /// The capture is complete: a frame that does not fit is shown incomplete, not waited for.
    finishing: bool,
    deferred: bool,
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
    /// A machine for this line that has seen nothing.
    #[must_use]
    pub fn new(settings: Settings, channel: ChannelRef) -> Self {
        Self {
            settings,
            channel,
            timing: None,
            checked: false,
            cursor: 0,
            started: false,
            in_gap_until: None,
            idle_since: None,
            length: u64::MAX,
            finishing: false,
            deferred: false,
        }
    }

    /// Everything before this position has been processed and its results are final.
    #[must_use]
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    /// The capture is complete: from now on a frame that does not fit is shown incomplete.
    pub fn finish_up(&mut self) {
        self.finishing = true;
    }

    /// The physical level of the line at the start of a frame.
    fn start_level(&self) -> Level {
        if self.settings.invert {
            Level::High
        } else {
            Level::Low
        }
    }

    /// The logical value of the line at `position` (idle is 1, the start bit 0).
    fn logical(&self, reader: &SignalReader, position: u64) -> Option<bool> {
        match reader.level("line", position) {
            Level::High => Some(!self.settings.invert),
            Level::Low => Some(self.settings.invert),
            Level::Missing => None,
        }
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
        if !self.checked {
            self.checked = true;
            self.timing = Timing::new(reader.snapshot().sample_rate_hz(), self.settings.baud);
            if self.timing.is_none() && self.length > 0 {
                put(
                    sink,
                    Kind::Point { at: 0 },
                    Target::Lane,
                    text::baud_too_high(),
                    true,
                )?;
            }
        }
        let Some(timing) = self.timing else {
            self.cursor = target;
            return Ok(());
        };
        let mut end = target;
        if let Some(edge) = reader.edges(self.cursor, target).nth(WORK_EDGES) {
            if edge.position > self.cursor {
                end = edge.position;
            }
        }
        self.deferred = false;
        self.slice(reader, timing, end, sink)?;
        if !self.deferred {
            self.cursor = self.cursor.max(end);
        }
        Ok(())
    }

    /// Reads the level of the line at `at`: idle since then, or not known to be.
    fn resync(&mut self, reader: &SignalReader, at: u64) {
        self.started = true;
        self.idle_since = (self.logical(reader, at) == Some(true)).then_some(at);
    }

    fn slice(
        &mut self,
        reader: &SignalReader,
        timing: Timing,
        to: u64,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let mut position = self.cursor;
        if let Some(until) = self.in_gap_until {
            if to <= until {
                self.cursor = self.cursor.max(to);
                return Ok(());
            }
            self.in_gap_until = None;
            self.resync(reader, until);
            position = until;
            self.cursor = until;
        } else if !self.started {
            self.resync(reader, position);
        }
        for gap in reader.gaps_in(position, to) {
            let gap_end = gap.end().unwrap_or(u64::MAX);
            if gap_end <= position {
                continue;
            }
            if gap.start >= to {
                break;
            }
            if gap.start > position {
                self.edges(reader, timing, position, gap.start, sink)?;
                if self.deferred {
                    return Ok(());
                }
            }
            self.gap_begins(gap.start, gap_end.min(self.length), sink)?;
            if gap_end >= to {
                self.in_gap_until = Some(gap_end);
                self.cursor = self.cursor.max(to);
                return Ok(());
            }
            self.resync(reader, gap_end);
            position = gap_end;
            self.cursor = self.cursor.max(position);
        }
        if position < to {
            self.edges(reader, timing, position.max(self.cursor), to, sink)?;
        }
        Ok(())
    }

    /// Samples were lost: the loss as an error, and the line is not known to be idle.
    fn gap_begins(&mut self, start: u64, end: u64, sink: &mut Sink) -> Result<(), DecodeError> {
        self.idle_since = None;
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

    /// The edges of `[from, to)`: each to the start level that the line was idle for a bit time before
    /// begins a frame.
    fn edges(
        &mut self,
        reader: &SignalReader,
        timing: Timing,
        from: u64,
        to: u64,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        for edge in reader.edges(from, to) {
            let at = edge.position;
            if at < self.cursor {
                // Inside a frame that was already read.
                continue;
            }
            // `rising` is a change of the physical level; the line goes idle when it rises, or when it
            // falls if it is inverted.
            if edge.rising != self.settings.invert {
                self.idle_since = Some(at);
                continue;
            }
            let accepted = self
                .idle_since
                .is_some_and(|since| at.saturating_sub(since) >= timing.idle_needed());
            if !accepted {
                self.idle_since = None;
                continue;
            }
            if let Tried::Deferred = self.try_frame(reader, timing, at, sink)? {
                // Wait at this edge: everything before it is done, and it is looked at again when
                // there is more of the capture.
                self.deferred = true;
                self.cursor = at;
                return Ok(());
            }
        }
        Ok(())
    }

    /// Writes a frame that could not be read to its end as incomplete, up to `upto`.
    fn incomplete(&mut self, edge: u64, upto: u64, sink: &mut Sink) -> Result<(), DecodeError> {
        let upto = upto.min(self.length);
        if edge < upto {
            put(
                sink,
                Kind::Range {
                    start: edge,
                    end: upto,
                },
                Target::Lane,
                text::incomplete(),
                false,
            )?;
            put(
                sink,
                Kind::Point { at: edge },
                Target::Channel(self.channel),
                text::start(),
                false,
            )?;
            sink.emit(
                Event {
                    tag: items::FRAME,
                    kind: items::BYTE,
                    flags: items::INCOMPLETE,
                    bits: 0,
                    value: 0,
                }
                .item(edge, upto),
            )?;
        }
        self.cursor = self.cursor.max(upto).max(edge.saturating_add(1));
        self.idle_since = None;
        Ok(())
    }

    /// Reads the frame whose start edge is `edge`.
    fn try_frame(
        &mut self,
        reader: &SignalReader,
        timing: Timing,
        edge: u64,
        sink: &mut Sink,
    ) -> Result<Tried, DecodeError> {
        let settings = self.settings;
        // The line must still be at the start level in the middle of the start bit; if that is not in
        // the snapshot yet, wait for it (a capture that ends here has a frame that is incomplete).
        let middle = timing.bit_instant(edge, 0);
        if middle >= self.length {
            if !self.finishing {
                return Ok(Tried::Deferred);
            }
            self.incomplete(edge, self.length, sink)?;
            return Ok(Tried::Done);
        }
        if reader.level("line", middle) != self.start_level() {
            self.idle_since = None;
            return Ok(Tried::Done);
        }
        let end = timing.frame_end(edge, settings.frame_halves());
        if let Some(gap) = reader.gaps_in(edge, end).first() {
            self.incomplete(edge, gap.start.max(edge.saturating_add(1)), sink)?;
            return Ok(Tried::Done);
        }
        if end > self.length {
            if !self.finishing {
                return Ok(Tried::Deferred);
            }
            self.incomplete(edge, self.length, sink)?;
            return Ok(Tried::Done);
        }
        // The bits, in the order they were sent.
        let mut value: u16 = 0;
        let mut ones = 0_u32;
        let mut all_start_level = true;
        for i in 0..u64::from(settings.data_bits) {
            let bit = self
                .logical(reader, timing.bit_instant(edge, 1_u64.saturating_add(i)))
                .unwrap_or(false);
            all_start_level &= !bit;
            if bit {
                ones = ones.saturating_add(1);
                let place = if settings.msb_first {
                    u64::from(settings.data_bits)
                        .saturating_sub(1)
                        .saturating_sub(i)
                } else {
                    i
                };
                value |= 1_u16
                    .checked_shl(u32::try_from(place).unwrap_or(0))
                    .unwrap_or(0);
            }
        }
        let parity_instant =
            timing.bit_instant(edge, 1_u64.saturating_add(u64::from(settings.data_bits)));
        let parity_bit = (settings.parity != Parity::None)
            .then(|| self.logical(reader, parity_instant).unwrap_or(false));
        if let Some(bit) = parity_bit {
            all_start_level &= !bit;
        }
        let stop_instant = timing.bit_instant(edge, settings.stop_index());
        let stop_bit = self.logical(reader, stop_instant).unwrap_or(false);
        all_start_level &= !stop_bit;
        let last_level = self.logical(reader, end.saturating_sub(1)).unwrap_or(false);
        if all_start_level && !last_level {
            return self.break_at(reader, edge, end, sink);
        }
        let parity_error = parity_bit.is_some_and(|bit| {
            let expected = match settings.parity {
                Parity::Even => ones % 2 == 1,
                Parity::Odd => ones % 2 == 0,
                Parity::Mark => true,
                Parity::Space | Parity::None => false,
            };
            bit != expected
        });
        let framing_error = !stop_bit;
        self.emit_frame(
            edge,
            end,
            value,
            (parity_error, framing_error),
            (parity_instant, stop_instant),
            sink,
        )?;
        // After a good frame the line has been idle since its stop bit began (so that a start edge at
        // the end of it is accepted); after a bad one, only if it is idle now.
        self.idle_since = if !framing_error {
            Some(timing.frame_end(edge, settings.stop_index().saturating_mul(2)))
        } else if last_level {
            Some(end)
        } else {
            None
        };
        self.cursor = end;
        Ok(Tried::Done)
    }

    /// Writes a frame that was read.
    fn emit_frame(
        &mut self,
        edge: u64,
        end: u64,
        value: u16,
        (parity_error, framing_error): (bool, bool),
        (parity_instant, stop_instant): (u64, u64),
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let settings = self.settings;
        let data = settings.data_bits;
        let (kind, shown, bits) = match settings.mode {
            Mode::Normal => (items::BYTE, value, data),
            Mode::AddressMsb0 | Mode::AddressMsb1 => {
                let flag_place = u32::from(data.saturating_sub(1));
                let flag = value.checked_shr(flag_place).unwrap_or(0) & 1 == 1;
                let address_flag = settings.mode == Mode::AddressMsb1;
                let mask = 1_u16.checked_shl(flag_place).unwrap_or(1).saturating_sub(1);
                (
                    if flag == address_flag {
                        items::ADDRESS
                    } else {
                        items::DATA
                    },
                    value & mask,
                    data.saturating_sub(1),
                )
            }
        };
        let error = parity_error || framing_error;
        put(
            sink,
            Kind::Range { start: edge, end },
            Target::Lane,
            text::frame(kind, shown, bits, error),
            error,
        )?;
        put(
            sink,
            Kind::Point { at: edge },
            Target::Channel(self.channel),
            text::start(),
            false,
        )?;
        let Some(timing) = self.timing else {
            return Ok(());
        };
        let last = settings.stop_index();
        for n in 0..=last {
            put(
                sink,
                Kind::Point {
                    at: timing.bit_instant(edge, n),
                },
                Target::Channel(self.channel),
                text::bit_read(),
                false,
            )?;
        }
        if parity_error {
            put(
                sink,
                Kind::Point { at: parity_instant },
                Target::Lane,
                text::parity_error(),
                true,
            )?;
        }
        if framing_error {
            put(
                sink,
                Kind::Point { at: stop_instant },
                Target::Lane,
                text::framing_error(),
                true,
            )?;
        }
        let mut flags = 0;
        if parity_error {
            flags |= items::PARITY_ERROR;
        }
        if framing_error {
            flags |= items::FRAMING_ERROR;
        }
        sink.emit(
            Event {
                tag: items::FRAME,
                kind,
                flags,
                bits,
                value: shown,
            }
            .item(edge, end),
        )?;
        Ok(())
    }

    /// The line was held at the start level for a whole frame: a break, to the next edge to idle.
    fn break_at(
        &mut self,
        reader: &SignalReader,
        edge: u64,
        frame_end: u64,
        sink: &mut Sink,
    ) -> Result<Tried, DecodeError> {
        // How far the line can be followed: to the next gap, or to the end of the capture.
        let limit = reader
            .gaps_in(frame_end, self.length)
            .first()
            .map_or(self.length, |gap| gap.start.max(frame_end));
        let idle_edge = reader
            .edges(frame_end, limit)
            .find(|e| e.rising != self.settings.invert)
            .map(|e| e.position);
        let (end, complete) = match idle_edge {
            Some(position) => (position, true),
            None if limit < self.length || self.finishing => (limit, false),
            None => return Ok(Tried::Deferred),
        };
        put(
            sink,
            Kind::Range { start: edge, end },
            Target::Lane,
            if complete {
                text::break_block()
            } else {
                text::incomplete()
            },
            complete,
        )?;
        put(
            sink,
            Kind::Point { at: edge },
            Target::Channel(self.channel),
            text::start(),
            false,
        )?;
        sink.emit(
            Event {
                tag: items::BREAK,
                kind: items::BYTE,
                flags: if complete { 0 } else { items::INCOMPLETE },
                bits: 0,
                value: 0,
            }
            .item(edge, end),
        )?;
        self.idle_since = complete.then_some(end);
        self.cursor = end.max(edge.saturating_add(1));
        Ok(Tried::Done)
    }
}
