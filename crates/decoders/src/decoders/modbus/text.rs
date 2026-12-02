//! The annotations of the Modbus RTU decoder: message keys, forms of the text, colours
//! (`specs/021-modbus-rtu-decoder/contracts/messages.md`).
//!
//! A text is a message key of the long form (`-full`; the shorter ones are found from it by the host) and
//! arguments that are numbers or short lists of numbers: every word is in the translation.

use super::functions::{self, Read};
use super::items::{
    BAD_LAYOUT, CRC_BAD, ERRORS, EXCEPTION, INCOMPLETE, LINE_ERROR, MISMATCH, NOT_BYTES, REQUEST,
    TOO_LONG, TOO_SHORT,
};
use super::pairing::Message;
use crate::model::{Annotation, Kind, Shape, Style, Target, Text};

const RED: u8 = 0;
const GREEN: u8 = 2;
const BLUE: u8 = 4;
const ORANGE: u8 = 6;
const GREY: u8 = 7;

/// The shorter forms of the texts (the middle one and the bare one), found from the long key by the host: listed here so
/// the tests of the resources know the code uses them.
pub const FORM_KEYS: &[&str] = &[
    "ann-modbus-req-1",
    "ann-modbus-req-1-bare",
    "ann-modbus-rsp-1",
    "ann-modbus-rsp-1-bare",
    "ann-modbus-req-2",
    "ann-modbus-req-2-bare",
    "ann-modbus-rsp-2",
    "ann-modbus-rsp-2-bare",
    "ann-modbus-req-4",
    "ann-modbus-req-4-bare",
    "ann-modbus-rsp-4",
    "ann-modbus-rsp-4-bare",
    "ann-modbus-req-5",
    "ann-modbus-req-5-bare",
    "ann-modbus-rsp-5",
    "ann-modbus-rsp-5-bare",
    "ann-modbus-req-6",
    "ann-modbus-req-6-bare",
    "ann-modbus-rsp-6",
    "ann-modbus-rsp-6-bare",
    "ann-modbus-req-15",
    "ann-modbus-req-15-bare",
    "ann-modbus-rsp-15",
    "ann-modbus-rsp-15-bare",
    "ann-modbus-req-16",
    "ann-modbus-req-16-bare",
    "ann-modbus-rsp-16",
    "ann-modbus-rsp-16-bare",
    "ann-modbus-req-22",
    "ann-modbus-req-22-bare",
    "ann-modbus-rsp-22",
    "ann-modbus-rsp-22-bare",
    "ann-modbus-req-23",
    "ann-modbus-req-23-bare",
    "ann-modbus-rsp-23",
    "ann-modbus-rsp-23-bare",
    "ann-modbus-req-43",
    "ann-modbus-req-43-bare",
    "ann-modbus-rsp-43",
    "ann-modbus-rsp-43-bare",
    "ann-modbus-req-3",
    "ann-modbus-req-3-bare",
    "ann-modbus-rsp-3",
    "ann-modbus-rsp-3-bare",
    "ann-modbus-fn-other",
    "ann-modbus-fn-other-bare",
    "ann-modbus-exception-1",
    "ann-modbus-exception-1-bare",
    "ann-modbus-exception-2",
    "ann-modbus-exception-2-bare",
    "ann-modbus-exception-3",
    "ann-modbus-exception-3-bare",
    "ann-modbus-exception-4",
    "ann-modbus-exception-4-bare",
    "ann-modbus-exception-5",
    "ann-modbus-exception-5-bare",
    "ann-modbus-exception-6",
    "ann-modbus-exception-6-bare",
    "ann-modbus-exception-8",
    "ann-modbus-exception-8-bare",
    "ann-modbus-exception-10",
    "ann-modbus-exception-10-bare",
    "ann-modbus-exception-11",
    "ann-modbus-exception-11-bare",
    "ann-modbus-exception-other",
    "ann-modbus-exception-other-bare",
    "ann-modbus-short",
    "ann-modbus-short-bare",
];

fn exception_key(code: u8) -> &'static str {
    match code {
        1 => "ann-modbus-exception-1-full",
        2 => "ann-modbus-exception-2-full",
        3 => "ann-modbus-exception-3-full",
        4 => "ann-modbus-exception-4-full",
        5 => "ann-modbus-exception-5-full",
        6 => "ann-modbus-exception-6-full",
        8 => "ann-modbus-exception-8-full",
        10 => "ann-modbus-exception-10-full",
        11 => "ann-modbus-exception-11-full",
        _ => "ann-modbus-exception-other-full",
    }
}

fn hex8(value: u8) -> String {
    format!("0x{value:02X}")
}

fn hex16(value: u16) -> String {
    format!("0x{value:04X}")
}

fn message_text(key: &'static str, args: Vec<String>) -> Text {
    Text::Message { key, args }
}

/// Whether the data of a message does not fit the layout its function fixes.
#[must_use]
pub fn bad_layout(message: &Message, direction: u8, decimal: bool) -> bool {
    // A message that is cut, damaged or wrong in its check value has data that cannot be expected to fit.
    let unsound = TOO_SHORT | TOO_LONG | EXCEPTION | INCOMPLETE | LINE_ERROR | CRC_BAD;
    if message.flags & unsound != 0 || message.bytes.len() < 4 {
        return false;
    }
    let read = if direction == REQUEST {
        functions::request(message.function, &message.data, decimal)
    } else {
        functions::response(message.function, &message.data, decimal)
    };
    read == Read::BadLayout
}

/// The text of a message block.
fn block_text(message: &Message, direction: u8, decimal: bool) -> Text {
    let slave = message.slave.to_string();
    if message.flags & TOO_SHORT != 0 {
        return message_text(
            "ann-modbus-short-full",
            vec![message.bytes.len().to_string()],
        );
    }
    if message.flags & TOO_LONG != 0 {
        return message_text("ann-modbus-long", Vec::new());
    }
    if message.flags & INCOMPLETE != 0 && message.bytes.len() < 4 {
        return message_text("ann-modbus-incomplete", Vec::new());
    }
    if message.flags & EXCEPTION != 0 {
        let code = message.data.first().copied().unwrap_or(0);
        return message_text(
            exception_key(code),
            vec![slave, hex8(message.function & 0x7F), hex8(code)],
        );
    }
    let read = if direction == REQUEST {
        functions::request(message.function, &message.data, decimal)
    } else {
        functions::response(message.function, &message.data, decimal)
    };
    match read {
        Read::Ok { key, args } => {
            let [second, third] = args;
            message_text(key, vec![slave, second, third])
        }
        Read::Unknown | Read::BadLayout => message_text(
            "ann-modbus-fn-other-full",
            vec![
                slave,
                hex8(message.function),
                message.data.len().to_string(),
            ],
        ),
    }
}

/// The block of a message in the lane: one hexagon.
#[must_use]
pub fn block(message: &Message, direction: u8, decimal: bool) -> Annotation {
    let error = message.flags & ERRORS != 0;
    let colour = if error {
        RED
    } else if message.flags & EXCEPTION != 0 {
        ORANGE
    } else if message.flags & INCOMPLETE != 0 {
        GREY
    } else if direction == REQUEST {
        BLUE
    } else {
        GREEN
    };
    Annotation {
        kind: Kind::Range {
            start: message.start,
            end: message.end,
        },
        target: Target::Lane,
        style: Style {
            colour: Some(colour),
            shape: Shape::Part,
        },
        text: block_text(message, direction, decimal),
        error,
    }
}

fn flag(at: u64, key: &'static str, args: Vec<String>) -> Annotation {
    Annotation {
        kind: Kind::Point { at },
        target: Target::Lane,
        style: Style {
            colour: None,
            shape: Shape::Flag,
        },
        text: message_text(key, args),
        error: true,
    }
}

/// The marks of a message: at a wrong check value, at a damaged byte, at a response that does not fit, at
/// a frame that is not 8 bits wide.
#[must_use]
pub fn marks(message: &Message) -> Vec<Annotation> {
    let mut all = Vec::new();
    if message.flags & CRC_BAD != 0 {
        if let Some((found, expected)) = message.check {
            let at = message
                .starts
                .get(message.starts.len().saturating_sub(2))
                .copied()
                .unwrap_or(message.start);
            all.push(flag(
                at,
                "ann-modbus-error-crc",
                vec![hex16(found), hex16(expected)],
            ));
        }
    }
    if message.flags & LINE_ERROR != 0 {
        all.push(flag(
            message.line_at.unwrap_or(message.start),
            "ann-modbus-error-line",
            Vec::new(),
        ));
    }
    if message.flags & MISMATCH != 0 {
        all.push(flag(message.start, "ann-modbus-error-mismatch", Vec::new()));
    }
    if message.flags & NOT_BYTES != 0 {
        all.push(flag(
            message.not_bytes_at.unwrap_or(message.start),
            "ann-modbus-error-not-bytes",
            Vec::new(),
        ));
    }
    if message.flags & BAD_LAYOUT != 0 {
        all.push(flag(
            message.start,
            "ann-modbus-error-bad-layout",
            Vec::new(),
        ));
    }
    all
}

/// The mark at a request that got no answer.
#[must_use]
pub fn no_answer(at: u64) -> Annotation {
    flag(at, "ann-modbus-error-no-answer", Vec::new())
}
