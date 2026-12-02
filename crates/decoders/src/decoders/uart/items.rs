//! The items of the UART decoder for a decoder stacked on it (`specs/020-uart-decoder/data-model.md`).
//!
//! One kind, [`ITEM`], whose payload is six bytes: the tag (a frame or a break), the kind of a frame
//! (a byte, an address, data), a flags byte, the number of bits of the value, and the value as two bytes,
//! little endian.

use crate::model::{Item, Payload};

use super::ITEM;

/// A frame.
pub const FRAME: u8 = 0;
/// A break.
pub const BREAK: u8 = 1;

/// A byte of a link with no address flag.
pub const BYTE: u8 = 0;
/// An address frame.
pub const ADDRESS: u8 = 1;
/// A data frame of a link with an address flag.
pub const DATA: u8 = 2;

/// The parity bit did not match the data.
pub const PARITY_ERROR: u8 = 1;
/// The stop bit was not at the stop level.
pub const FRAMING_ERROR: u8 = 2;
/// The capture ended inside the frame (or samples were lost in it).
pub const INCOMPLETE: u8 = 4;

/// The size of the payload.
pub const PAYLOAD_BYTES: usize = 6;

/// What happened on the line, as an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// [`FRAME`] or [`BREAK`].
    pub tag: u8,
    /// [`BYTE`], [`ADDRESS`] or [`DATA`] (0 for a break).
    pub kind: u8,
    /// The flags: [`PARITY_ERROR`], [`FRAMING_ERROR`], [`INCOMPLETE`].
    pub flags: u8,
    /// The bits of the value (0 for a break).
    pub bits: u8,
    /// The value (0 for a break).
    pub value: u16,
}

impl Event {
    /// The item for the span `[start, end)`; an error flag makes it an erroneous item.
    #[must_use]
    pub fn item(self, start: u64, end: u64) -> Item {
        let [low, high] = self.value.to_le_bytes();
        Item {
            kind: ITEM,
            start,
            end,
            payload: Payload::Bytes(vec![self.tag, self.kind, self.flags, self.bits, low, high]),
            error: self.flags & (PARITY_ERROR | FRAMING_ERROR) != 0 || self.tag == BREAK,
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
        if bytes.len() != PAYLOAD_BYTES {
            return None;
        }
        let low = *bytes.get(4)?;
        let high = *bytes.get(5)?;
        Some(Self {
            tag: *bytes.first()?,
            kind: *bytes.get(1)?,
            flags: *bytes.get(2)?,
            bits: *bytes.get(3)?,
            value: u16::from_le_bytes([low, high]),
        })
    }
}
