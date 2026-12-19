//! The `BUSS` section of a session file: the channel buses of a capture
//! (`specs/028-channel-buses/contracts/buss-section.md`).
//!
//! The reader treats every byte as untrusted and accepts only the canonical form, so an accepted
//! payload always re-encodes to the same bytes. Rejection never fails the opening of a file: the
//! caller opens the capture without the buses and with a warning. Whether the lines exist in the
//! capture and the instances, and whether the rule of names still holds, is checked by the caller.

use la_core::Result;
use la_decoders::ChannelRef;

use crate::buses::{Bus, BusLine, BusMode, MAX_BUS_BITS};
use crate::error;
use crate::presentation::{Colour, MAX_HEIGHT, MIN_HEIGHT, PALETTE_SIZE, Presentation};
use crate::sanitize::{MAX_NAME_CHARS, sanitize_text};

/// The section tag.
pub const TAG: &str = "BUSS";
/// The version of the payload this code reads and writes.
pub const VERSION: u8 = 1;
/// The most buses a payload can describe.
pub const MAX_BUSES: u64 = 64;
/// The most virtual channels a decoder declares.
pub const MAX_CHANNEL: u64 = 32;
/// The longest name in bytes.
pub const MAX_NAME_BYTES: u64 = 256;

const FLAG_FOLDED: u8 = 0b01;
const FLAG_CUSTOM_COLOUR: u8 = 0b10;
const KIND_PHYSICAL: u8 = 0;
const KIND_VIRTUAL: u8 = 1;
const COLOUR_PALETTE: u8 = 0;
const COLOUR_RGB: u8 = 1;

/// What a payload holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decoded {
    /// The buses, in the order of `Presentation::buses`, with ids 1, 2, … in that order.
    Buses(Vec<Bus>),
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

/// Whether `bus` can be written: a width of 1 to 32, two lines or more within it in increasing
/// bit, and physical or virtual lines only.
fn writable(bus: &Bus) -> bool {
    let width_ok = bus.width >= 1 && u32::from(bus.width) <= MAX_BUS_BITS;
    let count_ok = bus.lines.len() >= 2 && bus.lines.len() <= usize::from(bus.width);
    let bits_ok = bus.lines.windows(2).all(|w| match w {
        [a, b] => a.bit < b.bit,
        _ => true,
    }) && bus.lines.iter().all(|l| l.bit < bus.width);
    let kinds_ok = bus.lines.iter().all(|l| match l.channel {
        ChannelRef::Physical(_) => true,
        ChannelRef::Virtual { channel, .. } => u64::from(channel) < MAX_CHANNEL,
        ChannelRef::Constant(_) => false,
    });
    width_ok && count_ok && bits_ok && kinds_ok
}

/// The payload for the buses of `presentation`, or `None` when there is none (the section is then
/// not written). Deterministic: the same buses give the same bytes.
#[must_use]
pub fn encode(presentation: &Presentation) -> Option<Vec<u8>> {
    let buses: Vec<&Bus> = presentation
        .buses
        .iter()
        .filter(|b| writable(b))
        .take(usize::try_from(MAX_BUSES).unwrap_or(0))
        .collect();
    if buses.is_empty() {
        return None;
    }
    let mut out = vec![VERSION];
    put_varint(buses.len() as u64, &mut out);
    for bus in buses {
        let name = sanitize_text(&bus.name, MAX_NAME_CHARS);
        put_varint(name.len() as u64, &mut out);
        out.extend_from_slice(name.as_bytes());
        let mut flags = 0;
        if bus.folded {
            flags |= FLAG_FOLDED;
        }
        if bus.colour.is_some() {
            flags |= FLAG_CUSTOM_COLOUR;
        }
        out.push(flags);
        out.push(bus.mode.byte());
        match bus.colour {
            None => {}
            Some(Colour::Palette(index)) => {
                out.extend_from_slice(&[COLOUR_PALETTE, index % PALETTE_SIZE]);
            }
            Some(Colour::Rgb(r, g, b)) => out.extend_from_slice(&[COLOUR_RGB, r, g, b]),
        }
        let height = if bus.height == 0 {
            0
        } else {
            bus.height.clamp(MIN_HEIGHT, MAX_HEIGHT)
        };
        put_varint(u64::from(height), &mut out);
        put_varint(u64::from(bus.low), &mut out);
        out.push(bus.width);
        out.push(u8::try_from(bus.lines.len()).unwrap_or(u8::MAX));
        for line in &bus.lines {
            out.push(line.bit);
            match line.channel {
                ChannelRef::Physical(index) => {
                    out.push(KIND_PHYSICAL);
                    put_varint(u64::from(index), &mut out);
                }
                ChannelRef::Virtual { instance, channel } => {
                    out.push(KIND_VIRTUAL);
                    put_varint(u64::from(instance), &mut out);
                    put_varint(u64::from(channel), &mut out);
                }
                // Left out by `writable`.
                ChannelRef::Constant(_) => {}
            }
        }
    }
    Some(out)
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

fn invalid<T>(detail: &str) -> Result<T> {
    Err(error::buses_invalid(detail))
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
        if text.contains('.') {
            return invalid("a name has a dot");
        }
        Ok(text.to_owned())
    }

    fn colour(&mut self) -> Result<Colour> {
        match self.byte()? {
            COLOUR_PALETTE => {
                let index = self.byte()?;
                if index >= PALETTE_SIZE {
                    return invalid("a palette colour is out of range");
                }
                Ok(Colour::Palette(index))
            }
            COLOUR_RGB => Ok(Colour::Rgb(self.byte()?, self.byte()?, self.byte()?)),
            _ => invalid("a colour has an unknown form"),
        }
    }

    fn line(&mut self) -> Result<BusLine> {
        let bit = self.byte()?;
        let channel = match self.byte()? {
            KIND_PHYSICAL => {
                let Ok(index) = u8::try_from(self.varint()?) else {
                    return invalid("a channel is out of range");
                };
                ChannelRef::Physical(index)
            }
            KIND_VIRTUAL => {
                let instance = self.varint()?;
                let channel = self.varint()?;
                if channel >= MAX_CHANNEL {
                    return invalid("a virtual channel is out of range");
                }
                let (Ok(instance), Ok(channel)) = (u32::try_from(instance), u8::try_from(channel))
                else {
                    return invalid("a number is too large");
                };
                ChannelRef::Virtual { instance, channel }
            }
            _ => return invalid("a line has an unknown kind"),
        };
        Ok(BusLine { bit, channel })
    }

    fn bus(&mut self, id: u32) -> Result<Bus> {
        let name = self.name()?;
        let flags = self.byte()?;
        if flags & !(FLAG_FOLDED | FLAG_CUSTOM_COLOUR) != 0 {
            return invalid("unknown flags are set");
        }
        let mode = BusMode::from_byte(self.byte()?);
        let colour = if flags & FLAG_CUSTOM_COLOUR == 0 {
            None
        } else {
            Some(self.colour()?)
        };
        let height = self.varint()?;
        if height != 0 && (height < u64::from(MIN_HEIGHT) || height > u64::from(MAX_HEIGHT)) {
            return invalid("a height is out of range");
        }
        let Ok(height) = u16::try_from(height) else {
            return invalid("a number is too large");
        };
        let Ok(low) = u32::try_from(self.varint()?) else {
            return invalid("the number of bit 0 is too large");
        };
        let width = self.byte()?;
        if width == 0 || u32::from(width) > MAX_BUS_BITS {
            return invalid("a width is out of range");
        }
        let count = self.byte()?;
        if count < 2 || count > width {
            return invalid("the number of lines is out of range");
        }
        let mut lines: Vec<BusLine> = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let line = self.line()?;
            if line.bit >= width {
                return invalid("a bit is out of range");
            }
            if lines.last().is_some_and(|last| last.bit >= line.bit) {
                return invalid("the bits are not in increasing order");
            }
            lines.push(line);
        }
        Ok(Bus {
            id,
            name,
            low,
            width,
            lines,
            mode,
            folded: flags & FLAG_FOLDED != 0,
            colour,
            height,
        })
    }
}

/// Reads a payload; the buses get the ids 1, 2, … in payload order.
///
/// # Errors
///
/// `host.buses_invalid` for a payload that does not follow the contract.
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
    if count == 0 || count > MAX_BUSES {
        return invalid("the number of buses is out of range");
    }
    let mut buses: Vec<Bus> = Vec::new();
    let mut id = 0_u32;
    for _ in 0..count {
        id = id.saturating_add(1);
        let bus = reader.bus(id)?;
        let repeated = bus.lines.iter().any(|line| {
            buses.iter().any(|b| b.holds(line.channel))
                || bus
                    .lines
                    .iter()
                    .filter(|l| l.channel == line.channel)
                    .count()
                    > 1
        });
        if repeated {
            return invalid("a channel is a line twice");
        }
        buses.push(bus);
    }
    if reader.at != payload.len() {
        return invalid("bytes remain after the last bus");
    }
    Ok(Decoded::Buses(buses))
}
