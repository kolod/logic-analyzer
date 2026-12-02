//! The texts and styles of the annotations of the UART decoder (research R6, R10).
//!
//! Message keys are string literals in this file (the localization parity check finds them here); the
//! values shown (bytes, characters) are arguments and are not translated. The text of a frame has
//! three forms, longest first, made from one key: `K-full`, `K`, `K-bare` (see
//! `la_host::decoders::annotation_text_fallbacks`). All three take the value with its `0x`, the digits
//! alone and, for a printable character, the quoted character.

use super::items;
use crate::model::{Shape, Style, Text};

const MSG_CHAR: &str = "ann-uart-char-full";
const MSG_BYTE: &str = "ann-uart-byte-full";
const MSG_ADDRESS: &str = "ann-uart-address-full";
const MSG_DATA: &str = "ann-uart-data-full";
const MSG_BREAK: &str = "ann-uart-break";
const MSG_INCOMPLETE: &str = "ann-uart-incomplete";
const MSG_PARITY: &str = "ann-uart-error-parity";
const MSG_FRAMING: &str = "ann-uart-error-framing";
const MSG_BAUD: &str = "ann-uart-error-baud-too-high";
const MSG_GAP: &str = "ann-uart-error-gap";
const MSG_START: &str = "ann-uart-start";
const MSG_BIT: &str = "ann-uart-bit-read";

/// Every message key of the forms of the text of a frame, the shorter ones included (they are made from
/// the keys above, so they are named here too).
pub const FRAME_KEYS: [&str; 12] = [
    "ann-uart-char-full",
    "ann-uart-char",
    "ann-uart-char-bare",
    "ann-uart-byte-full",
    "ann-uart-byte",
    "ann-uart-byte-bare",
    "ann-uart-address-full",
    "ann-uart-address",
    "ann-uart-address-bare",
    "ann-uart-data-full",
    "ann-uart-data",
    "ann-uart-data-bare",
];

/// The colours of the blocks (indexes of the palette of eight annotation colours, as for I2C and SPI).
const RED: u8 = 0;
const YELLOW: u8 = 1;
const BLUE: u8 = 4;
const GREY: u8 = 7;

fn message(key: &'static str, args: Vec<String>) -> Text {
    Text::Message { key, args }
}

fn part(colour: u8) -> Style {
    Style {
        colour: Some(colour),
        shape: Shape::Part,
    }
}

/// A style that leaves the colour to the signal the mark is on.
fn signal(shape: Shape) -> Style {
    Style {
        colour: None,
        shape,
    }
}

/// The digits of a value of `bits` bits in hexadecimal, a digit for each four bits, `9F`.
#[must_use]
pub fn hex_digits(value: u16, bits: u8) -> String {
    let digits = usize::from(bits).div_ceil(4).max(1);
    format!("{value:0digits$X}")
}

/// A value of `bits` bits as hexadecimal with its `0x`, `0x9F`.
#[must_use]
pub fn hex(value: u16, bits: u8) -> String {
    format!("0x{}", hex_digits(value, bits))
}

/// The quoted character of a value that is a printable ASCII character, `'H'`.
#[must_use]
pub fn quoted_char(value: u16) -> Option<String> {
    let byte = u8::try_from(value)
        .ok()
        .filter(|b| (0x20..=0x7E).contains(b))?;
    Some(format!("'{}'", char::from(byte)))
}

/// A frame that was read: its block. `error` is set for a parity or a framing error (the block is red).
#[must_use]
pub fn frame(kind: u8, value: u16, bits: u8, error: bool) -> (Text, Style) {
    let mut args = vec![hex(value, bits), hex_digits(value, bits)];
    let (key, colour) = match kind {
        items::ADDRESS => (MSG_ADDRESS, BLUE),
        items::DATA => (MSG_DATA, YELLOW),
        _ => match quoted_char(value) {
            Some(shown) => {
                args.push(shown);
                (MSG_CHAR, YELLOW)
            }
            None => (MSG_BYTE, YELLOW),
        },
    };
    (message(key, args), part(if error { RED } else { colour }))
}

/// A frame the capture ended inside, or that lost samples: grey, with no value.
#[must_use]
pub fn incomplete() -> (Text, Style) {
    (message(MSG_INCOMPLETE, Vec::new()), part(GREY))
}

/// The block of a break: red.
#[must_use]
pub fn break_block() -> (Text, Style) {
    (message(MSG_BREAK, Vec::new()), part(RED))
}

/// The mark at a parity bit that does not match.
#[must_use]
pub fn parity_error() -> (Text, Style) {
    (message(MSG_PARITY, Vec::new()), signal(Shape::Flag))
}

/// The mark at a stop bit that is not at the stop level.
#[must_use]
pub fn framing_error() -> (Text, Style) {
    (message(MSG_FRAMING, Vec::new()), signal(Shape::Flag))
}

/// The baud rate is too high for the sample rate of the capture.
#[must_use]
pub fn baud_too_high() -> (Text, Style) {
    (message(MSG_BAUD, Vec::new()), signal(Shape::Flag))
}

/// Samples were lost here.
#[must_use]
pub fn gap() -> (Text, Style) {
    (message(MSG_GAP, Vec::new()), part(RED))
}

/// The dot on the line where a frame begins.
#[must_use]
pub fn start() -> (Text, Style) {
    (message(MSG_START, Vec::new()), signal(Shape::Dot))
}

/// The arrow on the line at the instant a bit is read.
#[must_use]
pub fn bit_read() -> (Text, Style) {
    (message(MSG_BIT, Vec::new()), signal(Shape::Arrow))
}
