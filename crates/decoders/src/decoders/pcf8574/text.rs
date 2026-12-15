//! The texts of the I2C port expander decoder: one block per state of the pins and a mark for a
//! byte not acknowledged. A text is a message key of its longest form and arguments that are
//! numbers: the host finds the shorter forms from the key (`-full` → the key without it and with
//! `-bare`; `-long` → the key without it).

use crate::model::{Annotation, Kind, Shape, Style, Target, Text};

/// The colour of a state written.
pub const WRITTEN: u8 = 4;
/// The colour of a state read back.
pub const READ: u8 = 2;
/// The colour of a byte not acknowledged.
pub const ERROR: u8 = 0;

/// The shorter forms of the texts, found from the long keys by the host: listed here so the tests
/// of the resources know the code uses them.
pub const FORM_KEYS: &[&str] = &[
    "ann-pcf8574-write",
    "ann-pcf8574-write-bare",
    "ann-pcf8574-read",
    "ann-pcf8574-nak",
];

/// The arguments of a state: the byte in hexadecimal (`A5`) and its bits P7 to P0 (`1010 0101`).
#[must_use]
pub fn arguments(state: u8) -> Vec<String> {
    let bits = format!("{state:08b}");
    let (high, low) = bits.split_at(4);
    vec![format!("{state:02X}"), format!("{high} {low}")]
}

fn block(start: u64, end: u64, key: &'static str, args: Vec<String>, colour: u8) -> Annotation {
    Annotation {
        kind: Kind::Range { start, end },
        target: Target::Lane,
        style: Style {
            colour: Some(colour),
            shape: Shape::Part,
        },
        text: Text::Message { key, args },
        error: colour == ERROR,
    }
}

/// The block of a state written over the byte `[start, end)`.
#[must_use]
pub fn written(start: u64, end: u64, state: u8) -> Annotation {
    block(
        start,
        end,
        "ann-pcf8574-write-full",
        arguments(state),
        WRITTEN,
    )
}

/// The block of a state read back over the byte `[start, end)`.
#[must_use]
pub fn read(start: u64, end: u64, state: u8) -> Annotation {
    block(start, end, "ann-pcf8574-read-long", arguments(state), READ)
}

/// The mark of a byte written that the chip did not acknowledge.
#[must_use]
pub fn not_acknowledged(start: u64, end: u64) -> Annotation {
    block(start, end, "ann-pcf8574-nak-long", Vec::new(), ERROR)
}
