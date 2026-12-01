//! The texts and styles of the annotations of the SPI decoder (research R5, R9).
//!
//! Message keys are string literals in this file (the localization parity check finds them here);
//! the values shown (words) are arguments, formatted as hexadecimal, and are not translated.

use crate::model::{Shape, Style, Text};

const MSG_WORD_BOTH: &str = "ann-spi-word-both";
const MSG_WORD_MOSI: &str = "ann-spi-word-mosi";
const MSG_WORD_MISO: &str = "ann-spi-word-miso";
const MSG_FRAME: &str = "ann-spi-frame";
const MSG_FRAME_INCOMPLETE: &str = "ann-spi-frame-incomplete";
const MSG_WORD_INCOMPLETE: &str = "ann-spi-word-incomplete";
const MSG_CLOCK_NOT_IDLE_LOW: &str = "ann-spi-error-clock-not-idle-low";
const MSG_CLOCK_NOT_IDLE_HIGH: &str = "ann-spi-error-clock-not-idle-high";
const MSG_GAP: &str = "ann-spi-error-gap";
const MSG_ENABLE_START: &str = "ann-spi-enable-start";
const MSG_ENABLE_END: &str = "ann-spi-enable-end";
const MSG_CLOCK_SAMPLE: &str = "ann-spi-clock-sample";

/// The colours of the blocks (indexes of the palette of eight annotation colours, as for I2C).
const YELLOW: u8 = 1;
const GREEN: u8 = 2;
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
    let digits = usize::from(bits).div_ceil(4).max(1);
    format!("0x{value:0digits$X}")
}

/// A word that was read on the lines that are given (`None` for a line that is not).
pub fn word(mosi: Option<String>, miso: Option<String>) -> (Text, Style) {
    let text = match (mosi, miso) {
        (Some(mosi), Some(miso)) => message(MSG_WORD_BOTH, vec![mosi, miso]),
        (Some(value), None) => message(MSG_WORD_MOSI, vec![value]),
        (None, Some(value)) => message(MSG_WORD_MISO, vec![value]),
        (None, None) => message(MSG_WORD_MOSI, vec![String::new()]),
    };
    (text, part(YELLOW))
}

/// A word that the frame ended in the middle of (red, an error) or the capture did (grey): `read` of
/// `bits` bits.
pub fn word_incomplete(read: u8, bits: u8, value: String, error: bool) -> (Text, Style) {
    (
        message(MSG_WORD_INCOMPLETE, vec![value, format!("{read}/{bits}")]),
        part(if error { RED } else { GREY }),
    )
}

/// The block of a whole frame: green when it is whole, red when something was wrong in it.
pub fn frame(words: u32, errored: bool) -> (Text, Style) {
    (
        message(MSG_FRAME, vec![words.to_string()]),
        whole(if errored { RED } else { GREEN }),
    )
}

/// The block of a frame that the capture ended inside, or that lost samples.
pub fn frame_incomplete() -> (Text, Style) {
    (message(MSG_FRAME_INCOMPLETE, Vec::new()), whole(GREY))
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
