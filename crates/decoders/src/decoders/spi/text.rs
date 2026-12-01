//! The texts and styles of the annotations of the SPI decoder (research R5, R9).
//!
//! Message keys are string literals in this file (the localization parity check finds them here);
//! the values shown (words) are arguments, formatted as hexadecimal, and are not translated.

use crate::model::{Shape, Style, Text};

/// The forms of the text of a word, longest first: `MOSI: 0x9F`, `0x9F`, `9F`. A block shows the first
/// that fits (the `-full` ending of a key says there are shorter forms: see
/// `la_host::decoders::annotation_text_fallbacks`). All three take the value with its `0x` and then
/// the digits alone.
const MSG_WORD_MOSI: &str = "ann-spi-word-mosi-full";
const MSG_WORD_MISO: &str = "ann-spi-word-miso-full";

/// Every message key of the forms of a word, the shorter ones included (they are made from the key
/// above, so they are named here too).
pub const WORD_KEYS: [&str; 6] = [
    "ann-spi-word-mosi-full",
    "ann-spi-word-mosi",
    "ann-spi-word-mosi-bare",
    "ann-spi-word-miso-full",
    "ann-spi-word-miso",
    "ann-spi-word-miso-bare",
];
const MSG_WORD_INCOMPLETE: &str = "ann-spi-word-incomplete";
const MSG_CLOCK_NOT_IDLE_LOW: &str = "ann-spi-error-clock-not-idle-low";
const MSG_CLOCK_NOT_IDLE_HIGH: &str = "ann-spi-error-clock-not-idle-high";
const MSG_GAP: &str = "ann-spi-error-gap";
const MSG_ENABLE_START: &str = "ann-spi-enable-start";
const MSG_ENABLE_END: &str = "ann-spi-enable-end";
const MSG_CLOCK_SAMPLE: &str = "ann-spi-clock-sample";

/// The colours of the blocks (indexes of the palette of eight annotation colours, as for I2C).
const YELLOW: u8 = 1;
const ORANGE: u8 = 6;
const RED: u8 = 0;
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

fn whole(colour: u8) -> Style {
    Style {
        colour: Some(colour),
        shape: Shape::Whole,
    }
}

/// A style that leaves the colour to the signal the mark is on.
fn signal(shape: Shape) -> Style {
    Style {
        colour: None,
        shape,
    }
}

/// A value of `bits` bits as hexadecimal with a digit for each four bits, `0x9F`.
#[must_use]
pub fn hex(value: u64, bits: u8) -> String {
    format!("0x{}", hex_digits(value, bits))
}

/// The same without the `0x`, `9F`.
#[must_use]
pub fn hex_digits(value: u64, bits: u8) -> String {
    let digits = usize::from(bits).div_ceil(4).max(1);
    format!("{value:0digits$X}")
}

/// The data line a row of the lane stands for: MOSI is the upper band, MISO the lower one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// Data out: the upper band, orange as a write is for I2C.
    Mosi,
    /// Data in: the lower band, yellow as a read is for I2C.
    Miso,
}

impl Line {
    /// The style of a block of this line: its band and the colour of the line.
    fn block(self, colour: Option<u8>) -> Style {
        match self {
            Self::Mosi => part(colour.unwrap_or(ORANGE)),
            Self::Miso => whole(colour.unwrap_or(YELLOW)),
        }
    }
}

/// A word that was read on a data line: `value` is hexadecimal with its `0x`, `digits` the same
/// without it.
pub fn word(line: Line, value: String, digits: String) -> (Text, Style) {
    let key = match line {
        Line::Mosi => MSG_WORD_MOSI,
        Line::Miso => MSG_WORD_MISO,
    };
    (message(key, vec![value, digits]), line.block(None))
}

/// A word that the frame ended in the middle of (red, an error) or the capture did (grey): `read` of
/// `bits` bits.
pub fn word_incomplete(
    line: Line,
    read: u8,
    bits: u8,
    value: String,
    error: bool,
) -> (Text, Style) {
    (
        message(MSG_WORD_INCOMPLETE, vec![value, format!("{read}/{bits}")]),
        line.block(Some(if error { RED } else { GREY })),
    )
}

/// The error that the clock was not at its idle level when the frame began.
pub fn clock_not_idle(idle_high: bool) -> (Text, Style) {
    (
        message(
            if idle_high {
                MSG_CLOCK_NOT_IDLE_HIGH
            } else {
                MSG_CLOCK_NOT_IDLE_LOW
            },
            Vec::new(),
        ),
        signal(Shape::Flag),
    )
}

/// Samples were lost here.
pub fn gap() -> (Text, Style) {
    (message(MSG_GAP, Vec::new()), part(RED))
}

/// The dot on the enable line where a frame begins.
pub fn enable_start() -> (Text, Style) {
    (message(MSG_ENABLE_START, Vec::new()), signal(Shape::Dot))
}

/// The dot on the enable line where a frame ends.
pub fn enable_end() -> (Text, Style) {
    (message(MSG_ENABLE_END, Vec::new()), signal(Shape::Dot))
}

/// The arrow on the clock at an edge at which the data lines are read.
pub fn clock_sample() -> (Text, Style) {
    (message(MSG_CLOCK_SAMPLE, Vec::new()), signal(Shape::Arrow))
}
