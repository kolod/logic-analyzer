//! The text of a cycle in the lane, from long to short (research R9). A text is the message key of the
//! longest form (`-max`) and three arguments; the host finds the shorter forms from the key (`-full`, none,
//! `-bare`). Values are not translated; the letters of the direction are in the messages.

use crate::model::{Annotation, Kind, Shape, Style, Target, Text};

/// The colour of a write.
pub const WRITE: u8 = 4;
/// The colour of a read.
pub const READ: u8 = 2;
/// The colour of a cycle whose direction is not known.
pub const UNKNOWN: u8 = 7;

/// The shorter forms of the texts, found from the long keys by the host: listed here so the tests of the
/// resources know the code uses them.
pub const FORM_KEYS: &[&str] = &[
    "ann-parallel-write-full",
    "ann-parallel-write",
    "ann-parallel-write-bare",
    "ann-parallel-read-full",
    "ann-parallel-read",
    "ann-parallel-read-bare",
    "ann-parallel-cycle-full",
    "ann-parallel-cycle",
    "ann-parallel-cycle-bare",
];

/// A value of `width` bits in hexadecimal with `0x` and a digit for every four bits; `?` when not known.
#[must_use]
pub fn hex(value: Option<u32>, width: u8) -> String {
    match value {
        Some(value) => {
            let digits = usize::from(width).div_ceil(4).max(1);
            format!("0x{value:0digits$X}")
        }
        None => "?".to_owned(),
    }
}

/// What the text of a cycle shows.
pub struct Shown<'a> {
    /// `Some(true)` read, `Some(false)` write, `None` not known.
    pub read: Option<bool>,
    /// `IO` or `PRG` for those spaces, before the address.
    pub space: Option<&'static str>,
    /// The address in hexadecimal, when the cycle has one.
    pub address: Option<String>,
    /// The data in hexadecimal.
    pub data: String,
    /// The levels of RS and CS when assigned (`RS=1`).
    pub controls: &'a [String],
}

/// The block of a cycle over its strobe pulse `[start, end)`.
#[must_use]
pub fn block(start: u64, end: u64, shown: &Shown<'_>) -> Annotation {
    let (key, colour) = match shown.read {
        Some(false) => ("ann-parallel-write-max", WRITE),
        Some(true) => ("ann-parallel-read-max", READ),
        None => ("ann-parallel-cycle-max", UNKNOWN),
    };
    let mut middle = String::with_capacity(32);
    for part in [shown.space, shown.address.as_deref()]
        .into_iter()
        .flatten()
    {
        middle.push_str(part);
        middle.push(' ');
    }
    middle.push_str(&shown.data);
    let mut long = middle.clone();
    for control in shown.controls {
        long.push(' ');
        long.push_str(control);
    }
    Annotation {
        kind: Kind::Range { start, end },
        target: Target::Lane,
        style: Style {
            colour: Some(colour),
            shape: Shape::Part,
        },
        text: Text::Message {
            key,
            args: vec![long, middle, shown.data.clone()],
        },
        error: false,
    }
}
