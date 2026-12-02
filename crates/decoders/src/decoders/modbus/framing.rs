//! Cutting the bytes of one input into messages at the silences (`specs/021-modbus-rtu-decoder/research.md`,
//! R7 and R9).
//!
//! One [`Builder`] for each input collects the frames of the message in progress. A new frame starts a
//! new message when it begins at least one silence after the end of the last one; a break or an incomplete
//! frame of the UART decoder ends the message; the most bytes of a message are 256.

use super::items::{INCOMPLETE, LINE_ERROR, NOT_BYTES, TOO_LONG};

/// The most bytes of a message.
pub const MAX_BYTES: usize = 256;
/// The silence above 19200 baud, in microseconds.
const FIXED_SILENCE_US: u64 = 1_750;
/// A character shorter than this many microseconds is one of a baud rate above 19200: the fixed silence.
const FAST_CHARACTER_US: u64 = 400;

/// What the UART decoder said about one thing on the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// A frame.
    Frame {
        /// The first sample.
        start: u64,
        /// One past the last sample.
        end: u64,
        /// The value.
        value: u16,
        /// The data bits of the frame.
        bits: u8,
        /// The parity bit did not match.
        parity: bool,
        /// The stop bit was not at the stop level.
        framing: bool,
        /// The capture ended inside the frame.
        incomplete: bool,
    },
    /// A break.
    Break {
        /// The first sample.
        start: u64,
    },
}

/// A message cut from the line, as the bytes it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// The index of the input it came from.
    pub role: u8,
    /// The first sample of the first byte.
    pub start: u64,
    /// One past the last sample of the last byte.
    pub end: u64,
    /// The bytes (at most [`MAX_BYTES`]).
    pub bytes: Vec<u8>,
    /// The first sample of each byte.
    pub starts: Vec<u64>,
    /// `LINE_ERROR`, `INCOMPLETE`, `NOT_BYTES`, `TOO_LONG` as they apply.
    pub flags: u16,
    /// Where the first damaged byte (or the break) is.
    pub line_at: Option<u64>,
    /// Where the first frame that is not 8 bits wide is.
    pub not_bytes_at: Option<u64>,
    /// The silence that applies to this input, in samples.
    pub silence: u64,
    /// The samples of a character of this input.
    pub character: u64,
}

/// The silence that cuts messages, in samples: the setting in microseconds when it is not 0, else three and a
/// half characters, or 1750 microseconds when a character is shorter than 400 microseconds.
#[must_use]
pub fn silence_samples(character: u64, rate: u64, silence_us: u64) -> u64 {
    let micro = |us: u64| -> u64 {
        let wide = u128::from(us)
            .saturating_mul(u128::from(rate))
            .div_ceil(1_000_000);
        u64::try_from(wide).unwrap_or(u64::MAX)
    };
    if silence_us > 0 {
        return micro(silence_us);
    }
    let fast = u128::from(character).saturating_mul(1_000_000)
        < u128::from(FAST_CHARACTER_US).saturating_mul(u128::from(rate));
    if fast {
        micro(FIXED_SILENCE_US)
    } else {
        character.saturating_mul(7) / 2
    }
}

/// The message in progress on one input.
#[derive(Debug, Clone)]
pub struct Builder {
    role: u8,
    bytes: Vec<u8>,
    starts: Vec<u64>,
    start: u64,
    last_end: u64,
    character: u64,
    flags: u16,
    line_at: Option<u64>,
    not_bytes_at: Option<u64>,
}

impl Builder {
    /// An empty builder for the input with this index.
    #[must_use]
    pub fn new(role: u8) -> Self {
        Self {
            role,
            bytes: Vec::new(),
            starts: Vec::new(),
            start: 0,
            last_end: 0,
            character: 0,
            flags: 0,
            line_at: None,
            not_bytes_at: None,
        }
    }

    /// Whether no message is in progress.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The first sample of the message in progress.
    #[must_use]
    pub fn start(&self) -> u64 {
        self.start
    }

    /// The end of the last byte of the message in progress.
    #[must_use]
    pub fn last_end(&self) -> u64 {
        self.last_end
    }

    /// The index of the input.
    #[must_use]
    pub fn role(&self) -> u8 {
        self.role
    }

    fn silence(&self, rate: u64, silence_us: u64) -> u64 {
        silence_samples(self.character, rate, silence_us)
    }

    /// Takes the message in progress.
    pub fn take(&mut self, rate: u64, silence_us: u64) -> Option<Finished> {
        if self.bytes.is_empty() {
            return None;
        }
        let silence = self.silence(rate, silence_us);
        let finished = Finished {
            role: self.role,
            start: self.start,
            end: self.last_end,
            bytes: std::mem::take(&mut self.bytes),
            starts: std::mem::take(&mut self.starts),
            flags: self.flags,
            line_at: self.line_at.take(),
            not_bytes_at: self.not_bytes_at.take(),
            silence,
            character: self.character,
        };
        self.flags = 0;
        self.character = 0;
        Some(finished)
    }

    /// Takes in what the UART decoder saw; gives the message it finished, if any.
    pub fn push(&mut self, seen: Seen, rate: u64, silence_us: u64) -> Option<Finished> {
        match seen {
            Seen::Break { start } => {
                if self.bytes.is_empty() {
                    return None;
                }
                self.flags |= LINE_ERROR;
                self.line_at.get_or_insert(start);
                self.take(rate, silence_us)
            }
            Seen::Frame {
                start,
                end,
                value,
                bits,
                parity,
                framing,
                incomplete,
            } => {
                let mut done = None;
                if !self.bytes.is_empty() {
                    let silence = self.silence(rate, silence_us);
                    let quiet = start >= self.last_end.saturating_add(silence);
                    if quiet || self.bytes.len() >= MAX_BYTES {
                        if !quiet {
                            self.flags |= TOO_LONG;
                        }
                        done = self.take(rate, silence_us);
                    }
                }
                if incomplete {
                    // The frame has no value: it ends the message in progress and starts nothing.
                    if done.is_none() && !self.bytes.is_empty() {
                        self.flags |= INCOMPLETE;
                        return self.take(rate, silence_us);
                    }
                    return done;
                }
                if self.bytes.is_empty() {
                    self.start = start;
                    self.character = end.saturating_sub(start);
                }
                self.bytes.push(u8::try_from(value & 0xFF).unwrap_or(0));
                self.starts.push(start);
                self.last_end = end;
                if parity || framing {
                    self.flags |= LINE_ERROR;
                    self.line_at.get_or_insert(start);
                }
                if bits != 8 {
                    self.flags |= NOT_BYTES;
                    self.not_bytes_at.get_or_insert(start);
                }
                done
            }
        }
    }

    /// Takes the message in progress when the watermark has passed its silence (and a character more, since a
    /// frame that began just before the watermark has not been delivered yet).
    pub fn flush_if_quiet(&mut self, covered: u64, rate: u64, silence_us: u64) -> Option<Finished> {
        if self.bytes.is_empty() {
            return None;
        }
        let quiet = self
            .last_end
            .saturating_add(self.silence(rate, silence_us))
            .saturating_add(self.character);
        if covered >= quiet {
            self.take(rate, silence_us)
        } else {
            None
        }
    }
}
