//! The `VLAN` section of a session file: the virtual channels shown as lanes
//! (`specs/027-virtual-channels/contracts/vlan-section.md`).
//!
//! The reader treats every byte as untrusted and accepts only the canonical form, so an accepted
//! payload always re-encodes to the same bytes. Rejection never fails the opening of a file: the
//! caller opens the capture without the lanes and with a warning. Whether an entry's instance and
//! channel exist is checked by the caller, against the instances `DECO` restored.

use la_core::Result;
use la_decoders::ChannelRef;

use crate::error;
use crate::presentation::{
    Colour, MAX_HEIGHT, MIN_HEIGHT, PALETTE_SIZE, Presentation, VirtualLane,
};
use crate::sanitize::{MAX_NAME_CHARS, sanitize_text};

/// The section tag.
pub const TAG: &str = "VLAN";
/// The version of the payload this code reads and writes.
pub const VERSION: u8 = 1;
/// The most lanes a payload can describe.
pub const MAX_LANES: u64 = 256;
/// The most virtual channels a decoder declares.
pub const MAX_CHANNEL: u64 = 32;
/// The longest name in bytes.
pub const MAX_NAME_BYTES: u64 = 256;

const FLAG_VISIBLE: u8 = 0b01;
const FLAG_CUSTOM_COLOUR: u8 = 0b10;

/// What a payload holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decoded {
    /// The lanes, in the order of `Presentation::virtual_lanes`.
    Lanes(Vec<VirtualLane>),
    /// A newer version of the section: kept as it is, not interpreted.
    Newer,
}

fn put_varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let byte = u8::try_from(value & 0x7f).unwrap_or(0);
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// The payload for the virtual lanes of `presentation`, or `None` when there is none (the section
/// is then not written). Deterministic: the same lanes give the same bytes.
#[must_use]
pub fn encode(presentation: &Presentation) -> Option<Vec<u8>> {
    let lanes: Vec<(u32, u8, &VirtualLane)> = presentation
        .virtual_lanes
        .iter()
        .filter_map(|lane| match lane.channel {
            ChannelRef::Virtual { instance, channel } if u64::from(channel) < MAX_CHANNEL => {
                Some((instance, channel, lane))
            }
            _ => None,
        })
        .take(usize::try_from(MAX_LANES).unwrap_or(0))
        .collect();
    if lanes.is_empty() {
        return None;
    }
    let mut out = vec![VERSION];
    put_varint(lanes.len() as u64, &mut out);
    for (instance, channel, lane) in lanes {
        put_varint(u64::from(instance), &mut out);
        put_varint(u64::from(channel), &mut out);
        let mut flags = 0;
        if lane.visible {
            flags |= FLAG_VISIBLE;
        }
        if matches!(lane.colour, Colour::Rgb(..)) {
            flags |= FLAG_CUSTOM_COLOUR;
        }
        out.push(flags);
        match lane.colour {
            Colour::Palette(index) => out.push(index % PALETTE_SIZE),
            Colour::Rgb(r, g, b) => out.extend_from_slice(&[r, g, b]),
        }
        let name = sanitize_text(&lane.name, MAX_NAME_CHARS);
        put_varint(name.len() as u64, &mut out);
        out.extend_from_slice(name.as_bytes());
        let height = if lane.height == 0 {
            0
        } else {
            lane.height.clamp(MIN_HEIGHT, MAX_HEIGHT)
        };
        put_varint(u64::from(height), &mut out);
        put_varint(u64::from(lane.slot), &mut out);
    }
    Some(out)
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

fn invalid<T>(detail: &str) -> Result<T> {
    Err(error::virtual_lanes_invalid(detail))
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8> {
        let Some(&b) = self.data.get(self.at) else {
            return invalid("the section ends too early");
        };
        self.at = self.at.saturating_add(1);
        Ok(b)
    }

    fn bytes(&mut self, len: u64) -> Result<&[u8]> {
        let Ok(len) = usize::try_from(len) else {
            return invalid("a length is too large");
        };
        let Some(end) = self.at.checked_add(len) else {
            return invalid("a length is too large");
        };
        let Some(slice) = self.data.get(self.at..end) else {
            return invalid("the section ends too early");
        };
        self.at = end;
        Ok(slice)
    }

    /// A canonical varint: no more bytes than needed, no overlong zero padding.
    fn varint(&mut self) -> Result<u64> {
        let mut value = 0_u64;
        for index in 0..10_u32 {
            let byte = self.byte()?;
            let bits = u64::from(byte & 0x7f);
            let Some(shifted) = bits.checked_shl(index.saturating_mul(7)) else {
                return invalid("a number is too large");
            };
            if index > 0 && byte == 0 {
                return invalid("a number is not in canonical form");
            }
            if shifted >> index.saturating_mul(7) != bits {
                return invalid("a number is too large");
            }
            value |= shifted;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        invalid("a number is too long")
    }

    fn name(&mut self) -> Result<String> {
        let len = self.varint()?;
        if len > MAX_NAME_BYTES {
            return invalid("a name is too long");
        }
        let raw = self.bytes(len)?;
        let Ok(text) = std::str::from_utf8(raw) else {
            return invalid("a name is not valid UTF-8");
        };
        if sanitize_text(text, MAX_NAME_CHARS) != text {
            return invalid("a name is not in its sanitized form");
        }
        Ok(text.to_owned())
    }
}

/// Reads a payload.
///
/// # Errors
///
/// `host.virtual_lanes_invalid` for a payload that does not follow the contract.
pub fn decode(payload: &[u8]) -> Result<Decoded> {
    let mut reader = Reader {
        data: payload,
        at: 0,
    };
    let version = reader.byte()?;
    if version > VERSION {
        return Ok(Decoded::Newer);
    }
    if version != VERSION {
        return invalid("the version is not known");
    }
    let count = reader.varint()?;
    if count == 0 || count > MAX_LANES {
        return invalid("the number of lanes is out of range");
    }
    let mut lanes: Vec<VirtualLane> = Vec::new();
    for _ in 0..count {
        let instance = reader.varint()?;
        let channel = reader.varint()?;
        if channel >= MAX_CHANNEL {
            return invalid("a channel is out of range");
        }
        let (Ok(instance), Ok(channel)) = (u32::try_from(instance), u8::try_from(channel)) else {
            return invalid("a number is too large");
        };
        let channel = ChannelRef::Virtual { instance, channel };
        if lanes.iter().any(|l| l.channel == channel) {
            return invalid("a lane is repeated");
        }
        let flags = reader.byte()?;
        if flags & !(FLAG_VISIBLE | FLAG_CUSTOM_COLOUR) != 0 {
            return invalid("unknown flags are set");
        }
        let colour = if flags & FLAG_CUSTOM_COLOUR == 0 {
            let index = reader.byte()?;
            if index >= PALETTE_SIZE {
                return invalid("a palette colour is out of range");
            }
            Colour::Palette(index)
        } else {
            Colour::Rgb(reader.byte()?, reader.byte()?, reader.byte()?)
        };
        let name = reader.name()?;
        let height = reader.varint()?;
        if height != 0 && (height < u64::from(MIN_HEIGHT) || height > u64::from(MAX_HEIGHT)) {
            return invalid("a height is out of range");
        }
        let slot = reader.varint()?;
        let (Ok(height), Ok(slot)) = (u16::try_from(height), u16::try_from(slot)) else {
            return invalid("a number is too large");
        };
        lanes.push(VirtualLane {
            channel,
            name,
            colour,
            visible: flags & FLAG_VISIBLE != 0,
            height,
            slot,
        });
    }
    if reader.at != payload.len() {
        return invalid("bytes remain after the last lane");
    }
    Ok(Decoded::Lanes(lanes))
}
