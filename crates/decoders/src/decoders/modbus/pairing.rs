//! What a finished message is: its fields, its check value, its direction, and the request it answers
//! (`specs/021-modbus-rtu-decoder/research.md`, R10).

use super::crc::crc16;
use super::framing::Finished;
use super::functions::{self, Read};
use super::items::{
    BROADCAST, CRC_BAD, EXCEPTION, INCOMPLETE, MISMATCH, REQUEST, RESERVED, RESPONSE, TOO_LONG,
    TOO_SHORT,
};

/// The most slave address of a device; above it is reserved.
const LAST_SLAVE: u8 = 247;
/// The fewest bytes of a message: the slave, the function and the check value.
const SHORTEST: usize = 4;

/// A message cut from a line and analysed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The index of the input it came from.
    pub role: u8,
    /// The first sample of the first byte.
    pub start: u64,
    /// One past the last sample of the last byte.
    pub end: u64,
    /// The bytes.
    pub bytes: Vec<u8>,
    /// The first sample of each byte.
    pub starts: Vec<u64>,
    /// The flags (item flags).
    pub flags: u16,
    /// The slave address (0 when there is no byte).
    pub slave: u8,
    /// The function (0 when there is no second byte).
    pub function: u8,
    /// The data bytes (between the function and the check value).
    pub data: Vec<u8>,
    /// The check value in the message, and the one computed, when the message is long enough.
    pub check: Option<(u16, u16)>,
    /// Where the first damaged byte is.
    pub line_at: Option<u64>,
    /// Where the first frame that is not 8 bits wide is.
    pub not_bytes_at: Option<u64>,
    /// The silence of the input, in samples.
    pub silence: u64,
}

/// Analyses a message: its fields and its flags. `verify` is the option to verify the check value;
/// `early` says the capture ended before the silence that would have ended the message.
#[must_use]
pub fn analyse(finished: Finished, verify: bool, early: bool) -> Message {
    let Finished {
        role,
        start,
        end,
        bytes,
        starts,
        mut flags,
        line_at,
        not_bytes_at,
        silence,
        ..
    } = finished;
    let slave = bytes.first().copied().unwrap_or(0);
    let function = bytes.get(1).copied().unwrap_or(0);
    let long = bytes.len() >= SHORTEST;
    let data = if long {
        bytes
            .get(2..bytes.len().saturating_sub(2))
            .map(<[u8]>::to_vec)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut check = None;
    // Something that looks wrong at the end of the capture may be a message that was cut.
    let mut wrong = 0_u16;
    if !long {
        wrong |= TOO_SHORT;
    } else if flags & TOO_LONG == 0 {
        let split = bytes.len().saturating_sub(2);
        let found = u16::from_le_bytes([
            bytes.get(split).copied().unwrap_or(0),
            bytes.get(split.saturating_add(1)).copied().unwrap_or(0),
        ]);
        let expected = crc16(bytes.get(..split).unwrap_or(&[]));
        check = Some((found, expected));
        if verify && found != expected {
            wrong |= CRC_BAD;
        }
    }
    if (early || flags & INCOMPLETE != 0) && wrong != 0 {
        flags |= INCOMPLETE;
    } else {
        flags |= wrong;
    }
    if slave > LAST_SLAVE {
        flags |= RESERVED;
    }
    Message {
        role,
        start,
        end,
        bytes,
        starts,
        flags,
        slave,
        function,
        data,
        check,
        line_at,
        not_bytes_at,
        silence,
    }
}

/// A request that is waiting for its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    /// The slave it was sent to.
    pub slave: u8,
    /// Its function.
    pub function: u8,
    /// The data of the request.
    pub data: Vec<u8>,
    /// Where it ended.
    pub end: u64,
    /// The silence of its input, in samples.
    pub silence: u64,
}

/// What pairing decided, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Emit {
    /// A message, with its direction and final flags.
    Message {
        /// The message.
        message: Message,
        /// [`REQUEST`] or [`RESPONSE`].
        direction: u8,
        /// The request it answers, when it is a response that fits one.
        answers: Option<Open>,
    },
    /// A request that got no answer, decided at `at`.
    Unanswered {
        /// The place of the mark.
        at: u64,
        /// The slave of the request.
        slave: u8,
        /// The function of the request.
        function: u8,
    },
}

/// The state of the conversation: the request waiting for its answer.
#[derive(Debug, Clone)]
pub struct Pairing {
    /// One input (or one instance for both): the direction comes from the protocol, not the input.
    single: bool,
    open: Option<Open>,
    /// The end of what was emitted last, so that the ends of items never go back.
    last_end: u64,
    /// How long a request waits for its answer, in samples.
    wait: u64,
}

impl Pairing {
    /// A pairing for one input (`single`) or two, at a sample rate (a request waits one second).
    #[must_use]
    pub fn new(single: bool, rate: u64) -> Self {
        Self {
            single,
            open: None,
            last_end: 0,
            wait: rate.max(1),
        }
    }

    /// The end of the request that waits, plus its silence: where its item would be.
    #[must_use]
    pub fn pending_mark(&self) -> Option<u64> {
        self.open
            .as_ref()
            .map(|o| o.end.saturating_add(o.silence).max(self.last_end))
    }

    /// Whether `message` is from the slave and of the function a request waits for (or an exception to it).
    fn matches(open: &Open, message: &Message) -> bool {
        message.bytes.len() >= 2
            && message.slave == open.slave
            && (message.function == open.function || message.function == open.function | 0x80)
    }

    /// Whether `message` can be the answer to the request: it matches, and its data has the layout of a
    /// response of that function (a request to the same slave with the same function does not).
    fn answers(open: &Open, message: &Message) -> bool {
        if !Self::matches(open, message) {
            return false;
        }
        if message.function & 0x80 != 0 {
            return message.data.len() == 1;
        }
        functions::response(message.function, &message.data, false) != Read::BadLayout
    }

    /// Closes the request that waits as unanswered, at the end of its silence, or earlier when what ends the
    /// wait (`limit`) comes sooner; never before what was emitted last.
    fn close(&mut self, limit: u64, out: &mut Vec<Emit>) {
        if let Some(open) = self.open.take() {
            let at = open
                .end
                .saturating_add(open.silence)
                .min(limit)
                .max(self.last_end);
            self.last_end = at;
            out.push(Emit::Unanswered {
                at,
                slave: open.slave,
                function: open.function,
            });
        }
    }

    /// Takes the next message in order of end.
    pub fn message(&mut self, mut message: Message, out: &mut Vec<Emit>) {
        // A request that waited a second is unanswered whatever comes.
        if self
            .open
            .as_ref()
            .is_some_and(|o| message.start > o.end.saturating_add(self.wait))
        {
            self.close(message.start, out);
        }
        let matched = self
            .open
            .as_ref()
            .is_some_and(|open| Self::matches(open, &message));
        let direction = if self.single {
            let answers = self
                .open
                .as_ref()
                .is_some_and(|open| Self::answers(open, &message));
            if answers { RESPONSE } else { REQUEST }
        } else if message.role == 0 {
            REQUEST
        } else {
            RESPONSE
        };
        let mut answers = None;
        if direction == RESPONSE {
            if message.function & 0x80 != 0 {
                message.flags |= EXCEPTION;
            }
            // A message on the line of the slave that has the layout of a request and not of a response
            // is the request of another sender (the inputs are swapped): it does not answer.
            let request_only = message.function & 0x80 == 0
                && functions::response(message.function, &message.data, false) == Read::BadLayout
                && functions::request(message.function, &message.data, false) != Read::BadLayout;
            if matched && !request_only {
                answers = self.open.take();
            } else {
                message.flags |= MISMATCH;
            }
        } else {
            self.close(message.start, out);
            if message.slave == 0 && message.bytes.len() >= 2 {
                message.flags |= BROADCAST;
            } else if message.bytes.len() >= 2 && message.flags & INCOMPLETE == 0 {
                // (A request that was cut short cannot be said to have got no answer.)
                self.open = Some(Open {
                    slave: message.slave,
                    function: message.function,
                    data: message.data.clone(),
                    end: message.end,
                    silence: message.silence,
                });
            }
        }
        self.last_end = self.last_end.max(message.end);
        out.push(Emit::Message {
            message,
            direction,
            answers,
        });
    }

    /// The watermark has reached `covered`: a request that has waited a second is unanswered.
    pub fn quiet(&mut self, covered: u64, out: &mut Vec<Emit>) {
        if self
            .open
            .as_ref()
            .is_some_and(|o| covered >= o.end.saturating_add(self.wait))
        {
            self.close(covered, out);
        }
    }

    /// The pass is over, the capture is `length` samples long.
    pub fn finish(&mut self, length: u64, out: &mut Vec<Emit>) {
        // A mark is a point, and a point lies inside the capture.
        self.close(length.saturating_sub(1), out);
    }
}
