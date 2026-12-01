//! The items of the SPI decoder for a decoder stacked on it (`specs/019-spi-decoder/data-model.md`).
//!
//! One kind, [`ITEM`], whose payload is 19 bytes: the tag (a frame start, a word, a frame end), the
//! number of bits of the word, a flags byte, and the values on MOSI and MISO as little-endian `u64`.

use crate::model::{Item, Payload};

use super::ITEM;

/// The start of a frame.
pub const FRAME_START: u8 = 0;
/// A word.
pub const WORD: u8 = 1;
/// The end of a frame.
pub const FRAME_END: u8 = 2;

/// MOSI is given: its value is in the item.
pub const MOSI_GIVEN: u8 = 1;
/// MISO is given: its value is in the item.
pub const MISO_GIVEN: u8 = 2;
/// A word cut short, or a frame the capture ended in or lost samples in.
pub const INCOMPLETE: u8 = 4;
/// A frame that began before the capture, or before a gap: its start is not known.
pub const START_UNKNOWN: u8 = 8;

/// The size of the payload.
pub const PAYLOAD_BYTES: usize = 19;

/// What happened on the bus, as an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// [`FRAME_START`], [`WORD`] or [`FRAME_END`].
    pub tag: u8,
    /// The bits in the word (the number read, for one cut short); 0 for the other tags.
    pub bits: u8,
    /// The flags: [`MOSI_GIVEN`], [`MISO_GIVEN`], [`INCOMPLETE`], [`START_UNKNOWN`].
    pub flags: u8,
    /// The value on MOSI (0 if it is not given).
    pub mosi: u64,
    /// The value on MISO (0 if it is not given).
    pub miso: u64,
}

impl Event {
    /// The item for the span `[start, end)`.
    #[must_use]
    pub fn item(self, start: u64, end: u64, error: bool) -> Item {
        let mut bytes = Vec::with_capacity(PAYLOAD_BYTES);
        bytes.push(self.tag);
        bytes.push(self.bits);
        bytes.push(self.flags);
        bytes.extend_from_slice(&self.mosi.to_le_bytes());
        bytes.extend_from_slice(&self.miso.to_le_bytes());
        Item {
            kind: ITEM,
            start,
            end,
            payload: Payload::Bytes(bytes),
            error,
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
        let mosi: [u8; 8] = bytes.get(3..11)?.try_into().ok()?;
        let miso: [u8; 8] = bytes.get(11..19)?.try_into().ok()?;
        Some(Self {
            tag: *bytes.first()?,
            bits: *bytes.get(1)?,
            flags: *bytes.get(2)?,
            mosi: u64::from_le_bytes(mosi),
            miso: u64::from_le_bytes(miso),
        })
    }
}
