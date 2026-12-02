//! The functions of Modbus: what a request and a response of each carry, as the numbers a message
//! text shows (`specs/021-modbus-rtu-decoder/research.md`, R12).
//!
//! A reading is a message key (of the long form; the shorter ones follow from it) and the two numbers
//! that go with the slave address in the text: all of them numbers or short lists of numbers, so no
//! word is made here and every word can be translated.

/// What the data of a message reads as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// The data fits the layout of the function: the key and its two arguments after the slave.
    Ok {
        /// The message key of the long form.
        key: &'static str,
        /// The numbers.
        args: [String; 2],
    },
    /// A function the table does not read.
    Unknown,
    /// A function the table reads whose data does not fit its layout.
    BadLayout,
}

/// The most values of a list that are shown.
const MAX_LISTED: usize = 32;

/// How values are written: `0x01AB` or decimal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// Whether registers are shown in decimal.
    pub decimal: bool,
}

impl Style {
    fn word(self, value: u16) -> String {
        if self.decimal {
            value.to_string()
        } else {
            format!("0x{value:04X}")
        }
    }
}

fn ellipsis(mut text: String, more: bool) -> String {
    if more {
        text.push_str(" …");
    }
    text
}

/// A list of values as the text shows it, separated by spaces, with an ellipsis after the 32nd.
#[must_use]
pub fn list(values: &[u16], decimal: bool) -> String {
    let style = Style { decimal };
    let text = values
        .iter()
        .take(MAX_LISTED)
        .map(|v| style.word(*v))
        .collect::<Vec<_>>()
        .join(" ");
    ellipsis(text, values.len() > MAX_LISTED)
}

/// A list of bytes in hexadecimal (`0xCD`), with an ellipsis after the 32nd.
fn bytes_list(bytes: &[u8]) -> String {
    let text = bytes
        .iter()
        .take(MAX_LISTED)
        .map(|b| format!("0x{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ");
    ellipsis(text, bytes.len() > MAX_LISTED)
}

/// The 16-bit big-endian numbers of `bytes` (a trailing odd byte is ignored).
fn words(bytes: &[u8]) -> Vec<u16> {
    bytes
        .chunks_exact(2)
        .map(|pair| u16::from_be_bytes([*pair.first().unwrap_or(&0), *pair.get(1).unwrap_or(&0)]))
        .collect()
}

fn word_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([
        *data.get(at)?,
        *data.get(at.checked_add(1)?)?,
    ]))
}

fn ok(key: &'static str, first: String, second: String) -> Read {
    Read::Ok {
        key,
        args: [first, second],
    }
}

/// Reads the data of a request.
#[must_use]
pub fn request(function: u8, data: &[u8], decimal: bool) -> Read {
    let style = Style { decimal };
    let key = match function {
        1 => "ann-modbus-req-1-full",
        2 => "ann-modbus-req-2-full",
        3 => "ann-modbus-req-3-full",
        4 => "ann-modbus-req-4-full",
        5 => "ann-modbus-req-5-full",
        6 => "ann-modbus-req-6-full",
        15 => "ann-modbus-req-15-full",
        16 => "ann-modbus-req-16-full",
        22 => "ann-modbus-req-22-full",
        23 => "ann-modbus-req-23-full",
        43 => "ann-modbus-req-43-full",
        _ => return Read::Unknown,
    };
    let bad = Read::BadLayout;
    match function {
        1..=4 => match (data.len(), word_at(data, 0), word_at(data, 2)) {
            (4, Some(addr), Some(qty)) => ok(key, addr.to_string(), qty.to_string()),
            _ => bad,
        },
        5 => match (data.len(), word_at(data, 0), word_at(data, 2)) {
            (4, Some(addr), Some(value @ (0 | 0xFF00))) => {
                ok(key, addr.to_string(), format!("0x{value:04X}"))
            }
            _ => bad,
        },
        6 => match (data.len(), word_at(data, 0), word_at(data, 2)) {
            (4, Some(addr), Some(value)) => ok(key, addr.to_string(), style.word(value)),
            _ => bad,
        },
        15 | 16 => {
            let (Some(addr), Some(qty), Some(count)) =
                (word_at(data, 0), word_at(data, 2), data.get(4))
            else {
                return bad;
            };
            let wanted = if function == 15 {
                usize::from(qty).div_ceil(8)
            } else {
                usize::from(qty).saturating_mul(2)
            };
            if qty == 0 || usize::from(*count) != wanted || data.len() != wanted.saturating_add(5) {
                return bad;
            }
            ok(key, addr.to_string(), qty.to_string())
        }
        22 => match (
            data.len(),
            word_at(data, 0),
            word_at(data, 2),
            word_at(data, 4),
        ) {
            (6, Some(addr), Some(and), Some(or)) => ok(
                key,
                addr.to_string(),
                format!("{}/{}", style.word(and), style.word(or)),
            ),
            _ => bad,
        },
        23 => {
            let (Some(read_addr), Some(read_qty), Some(write_addr), Some(write_qty), Some(count)) = (
                word_at(data, 0),
                word_at(data, 2),
                word_at(data, 4),
                word_at(data, 6),
                data.get(8),
            ) else {
                return bad;
            };
            if write_qty == 0
                || usize::from(*count) != usize::from(write_qty).saturating_mul(2)
                || data.len() != usize::from(*count).saturating_add(9)
            {
                return bad;
            }
            ok(
                key,
                format!("{read_addr}+{read_qty}"),
                format!("{write_addr}+{write_qty}"),
            )
        }
        _ => match data {
            [0x0E, code, object] => ok(key, code.to_string(), object.to_string()),
            _ => bad,
        },
    }
}

/// Reads the data of a response.
#[must_use]
pub fn response(function: u8, data: &[u8], decimal: bool) -> Read {
    let style = Style { decimal };
    let key = match function {
        1 => "ann-modbus-rsp-1-full",
        2 => "ann-modbus-rsp-2-full",
        3 => "ann-modbus-rsp-3-full",
        4 => "ann-modbus-rsp-4-full",
        5 => "ann-modbus-rsp-5-full",
        6 => "ann-modbus-rsp-6-full",
        15 => "ann-modbus-rsp-15-full",
        16 => "ann-modbus-rsp-16-full",
        22 => "ann-modbus-rsp-22-full",
        23 => "ann-modbus-rsp-23-full",
        43 => "ann-modbus-rsp-43-full",
        _ => return Read::Unknown,
    };
    let bad = Read::BadLayout;
    match function {
        1 | 2 => match data.split_first() {
            Some((count, rest)) if usize::from(*count) == rest.len() => {
                ok(key, count.to_string(), bytes_list(rest))
            }
            _ => bad,
        },
        3 | 4 | 23 => match data.split_first() {
            Some((count, rest)) if usize::from(*count) == rest.len() && rest.len() % 2 == 0 => {
                let values = words(rest);
                ok(key, values.len().to_string(), list(&values, decimal))
            }
            _ => bad,
        },
        5 => match (data.len(), word_at(data, 0), word_at(data, 2)) {
            (4, Some(addr), Some(value @ (0 | 0xFF00))) => {
                ok(key, addr.to_string(), format!("0x{value:04X}"))
            }
            _ => bad,
        },
        6 => match (data.len(), word_at(data, 0), word_at(data, 2)) {
            (4, Some(addr), Some(value)) => ok(key, addr.to_string(), style.word(value)),
            _ => bad,
        },
        15 | 16 => match (data.len(), word_at(data, 0), word_at(data, 2)) {
            (4, Some(addr), Some(qty)) => ok(key, addr.to_string(), qty.to_string()),
            _ => bad,
        },
        22 => match (
            data.len(),
            word_at(data, 0),
            word_at(data, 2),
            word_at(data, 4),
        ) {
            (6, Some(addr), Some(and), Some(or)) => ok(
                key,
                addr.to_string(),
                format!("{}/{}", style.word(and), style.word(or)),
            ),
            _ => bad,
        },
        _ => match data {
            [0x0E, _code, conformity, _more, _next, objects, ..] => {
                ok(key, objects.to_string(), format!("0x{conformity:02X}"))
            }
            _ => bad,
        },
    }
}
