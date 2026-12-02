//! The items of the Modbus RTU decoder for a decoder stacked on it
//! (`specs/021-modbus-rtu-decoder/data-model.md`).
//!
//! One kind, [`ITEM`], whose payload is `[tag, direction, flags (2 bytes, little endian), slave,
//! function, data...]`.

use crate::model::{Item, Payload};

use super::ITEM;

/// A message.
pub const MESSAGE: u8 = 1;
/// A request that got no answer.
pub const UNANSWERED: u8 = 2;

/// A request (sent by the master).
pub const REQUEST: u8 = 0;
/// A response (sent by the slave).
pub const RESPONSE: u8 = 1;

/// The check value was wrong (and the check is on).
pub const CRC_BAD: u16 = 0x0001;
/// Fewer than four bytes.
pub const TOO_SHORT: u16 = 0x0002;
/// More than 256 bytes.
pub const TOO_LONG: u16 = 0x0004;
/// A byte had a parity or framing error, or a break ended the message.
pub const LINE_ERROR: u16 = 0x0008;
/// The capture, a gap or an incomplete UART frame ended the message.
pub const INCOMPLETE: u16 = 0x0010;
/// A response whose function has the top bit set.
pub const EXCEPTION: u16 = 0x0020;
/// A request to slave 0.
pub const BROADCAST: u16 = 0x0040;
/// A response that does not fit the open request, or with none open.
pub const MISMATCH: u16 = 0x0080;
/// A slave address above 247.
pub const RESERVED: u16 = 0x0100;
/// A function the table does not read.
pub const UNKNOWN_FUNCTION: u16 = 0x0200;
/// A frame was not 8 bits wide.
pub const NOT_BYTES: u16 = 0x0400;
/// The data does not fit the layout the function fixes.
pub const BAD_LAYOUT: u16 = 0x0800;

/// The flags drawn as errors.
pub const ERRORS: u16 =
    CRC_BAD | TOO_SHORT | TOO_LONG | LINE_ERROR | MISMATCH | NOT_BYTES | BAD_LAYOUT;

/// The most data bytes of a message (256 bytes less the slave, the function and the check value).
pub const MAX_DATA: usize = 252;
/// The size of the payload without the data.
pub const HEADER: usize = 6;

/// What was seen on the bus, as an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// [`MESSAGE`] or [`UNANSWERED`].
    pub tag: u8,
    /// [`REQUEST`] or [`RESPONSE`].
    pub direction: u8,
    /// The flags.
    pub flags: u16,
    /// The slave address (0 when the message has none).
    pub slave: u8,
    /// The function (0 when the message has none).
    pub function: u8,
    /// The data bytes, at most [`MAX_DATA`].
    pub data: Vec<u8>,
}

impl Event {
    /// The item for the span `[start, end)`; a red flag makes it an erroneous item.
    #[must_use]
    pub fn item(&self, start: u64, end: u64) -> Item {
        let [low, high] = self.flags.to_le_bytes();
        let mut bytes = vec![
            self.tag,
            self.direction,
            low,
            high,
            self.slave,
            self.function,
        ];
        bytes.extend(self.data.iter().take(MAX_DATA));
        Item {
            kind: ITEM,
            start,
            end,
            payload: Payload::Bytes(bytes),
            error: self.flags & ERRORS != 0 || self.tag == UNANSWERED,
        }
    }

    /// Reads an item of this decoder; `None` for an item of another kind or a damaged payload.
    #[must_use]
    pub fn from_item(item: &Item) -> Option<Self> {
        if item.kind != ITEM {
            return None;
        }
        let Payload::Bytes(bytes) = &item.payload else {
            return None;
        };
        if bytes.len() < HEADER || bytes.len() > HEADER + MAX_DATA {
            return None;
        }
        let tag = *bytes.first()?;
        let direction = *bytes.get(1)?;
        if !matches!(tag, MESSAGE | UNANSWERED) || direction > RESPONSE {
            return None;
        }
        Some(Self {
            tag,
            direction,
            flags: u16::from_le_bytes([*bytes.get(2)?, *bytes.get(3)?]),
            slave: *bytes.get(4)?,
            function: *bytes.get(5)?,
            data: bytes.get(HEADER..)?.to_vec(),
        })
    }
}
