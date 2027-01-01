//! The UART decoder (feature 020; `specs/020-uart-decoder`).
//!
//! It reads one channel. For every frame (the start bit, the data bits, the parity bit if any and the
//! stop bits) it shows in its lane a hexagonal block with the byte it carries, on the line a dot at the
//! start and an arrow at the instant each bit is read; a line held at the start level for a whole frame
//! is a break; a stop bit that is not at the stop level and a parity bit that does not match are errors.
//!
//! The bit times are worked out exactly from the baud rate and the sample rate (module [`timing`]), and
//! the state is a few counters (module [`frame`]), so a chunk is processed from where the last one
//! stopped and the result does not depend on how the capture is cut.

pub mod frame;
pub mod items;
mod text;
pub mod timing;

pub use text::{FRAME_KEYS, hex, hex_digits};

use la_core::Error;

use self::frame::{Machine, Mode, Parity, Settings};
use crate::descriptor::{BlockOutline, Descriptor, Input, OptionKind, OptionSpec, Signal};
use crate::input::{Chunk, SignalReader};
use crate::run::{DecodeError, End, Run, Sink};
use crate::setup::{Setup, Value};

/// The decoder id.
pub const ID: &str = "uart";
/// The kind of the items it produces for a decoder stacked on it.
pub const ITEM: &str = "uart";

static SIGNALS: [Signal; 1] = [Signal {
    role: "line",
    label: "decoder-uart-signal-line",
    required: true,
    may_share: false,
    names: &[],
}];

static OPTIONS: [OptionSpec; 7] = [
    OptionSpec {
        id: "baud",
        label: "decoder-uart-option-baud",
        kind: OptionKind::Integer {
            min: 1,
            max: 100_000_000,
            default: 9600,
        },
    },
    OptionSpec {
        id: "data_bits",
        label: "decoder-uart-option-data-bits",
        kind: OptionKind::Integer {
            min: 5,
            max: 9,
            default: 8,
        },
    },
    OptionSpec {
        id: "parity",
        label: "decoder-uart-option-parity",
        kind: OptionKind::Choice {
            choices: &[
                ("none", "decoder-uart-choice-parity-none"),
                ("even", "decoder-uart-choice-parity-even"),
                ("odd", "decoder-uart-choice-parity-odd"),
                ("mark", "decoder-uart-choice-parity-mark"),
                ("space", "decoder-uart-choice-parity-space"),
            ],
            default: "none",
        },
    },
    OptionSpec {
        id: "stop_bits",
        label: "decoder-uart-option-stop-bits",
        kind: OptionKind::Choice {
            choices: &[
                ("1", "decoder-uart-choice-stop-1"),
                ("1.5", "decoder-uart-choice-stop-1-5"),
                ("2", "decoder-uart-choice-stop-2"),
            ],
            default: "1",
        },
    },
    OptionSpec {
        id: "order",
        label: "decoder-uart-option-order",
        kind: OptionKind::Choice {
            choices: &[
                ("lsb", "decoder-uart-choice-order-lsb"),
                ("msb", "decoder-uart-choice-order-msb"),
            ],
            default: "lsb",
        },
    },
    OptionSpec {
        id: "invert",
        label: "decoder-uart-option-invert",
        kind: OptionKind::Boolean { default: false },
    },
    OptionSpec {
        id: "mode",
        label: "decoder-uart-option-mode",
        kind: OptionKind::Choice {
            choices: &[
                ("normal", "decoder-uart-choice-mode-normal"),
                ("address_msb0", "decoder-uart-choice-mode-address-msb0"),
                ("address_msb1", "decoder-uart-choice-mode-address-msb1"),
            ],
            default: "normal",
        },
    },
];

/// The descriptor of the decoder.
pub static DESCRIPTOR: Descriptor = Descriptor {
    id: ID,
    version: 1,
    name: "decoder-uart-name",
    description: "decoder-uart-description",
    signals: &SIGNALS,
    options: &OPTIONS,
    input: Input::Signals,
    outputs: &[ITEM],
    generator: true,
    lane_rows: 1,
    needs_one_of: &[],
    block_outline: BlockOutline::Hexagon,
    buses: &[],
    virtual_channels: &[],
    presets: &[],
    preset_option: None,
    dynamic: None,
};

/// The state of one pass.
struct Uart {
    machine: Machine,
}

/// The settings of a validated setup.
///
/// # Errors
///
/// `decoder.invalid_setup` if an option has a value of another kind or outside its range (it does not
/// after validation).
pub fn settings(setup: &Setup) -> Result<Settings, Error> {
    let invalid = |id: &str| crate::error::invalid_setup(format!("options.{id}: invalid"));
    let choice = |id: &str| match setup.option_value(&DESCRIPTOR, id) {
        Some(Value::Choice(value)) => Ok(value),
        _ => Err(invalid(id)),
    };
    let integer = |id: &str| match setup.option_value(&DESCRIPTOR, id) {
        Some(Value::Integer(value)) => Ok(value),
        _ => Err(invalid(id)),
    };
    let baud = u64::try_from(integer("baud")?)
        .ok()
        .filter(|b| *b >= 1)
        .ok_or_else(|| invalid("baud"))?;
    let data_bits = u8::try_from(integer("data_bits")?)
        .ok()
        .filter(|b| (5..=9).contains(b))
        .ok_or_else(|| invalid("data_bits"))?;
    let parity = match choice("parity")?.as_str() {
        "none" => Parity::None,
        "even" => Parity::Even,
        "odd" => Parity::Odd,
        "mark" => Parity::Mark,
        "space" => Parity::Space,
        _ => return Err(invalid("parity")),
    };
    let stop_halves = match choice("stop_bits")?.as_str() {
        "1" => 2,
        "1.5" => 3,
        "2" => 4,
        _ => return Err(invalid("stop_bits")),
    };
    let mode = match choice("mode")?.as_str() {
        "normal" => Mode::Normal,
        "address_msb0" => Mode::AddressMsb0,
        "address_msb1" => Mode::AddressMsb1,
        _ => return Err(invalid("mode")),
    };
    let invert = match setup.option_value(&DESCRIPTOR, "invert") {
        Some(Value::Boolean(value)) => value,
        _ => return Err(invalid("invert")),
    };
    Ok(Settings {
        baud,
        data_bits,
        parity,
        stop_halves,
        msb_first: choice("order")? == "msb",
        invert,
        mode,
    })
}

/// Creates the state of a pass from a validated setup.
///
/// # Errors
///
/// `decoder.invalid_setup` if the setup lacks the line or an option is invalid (neither happens after
/// validation).
pub fn create(setup: &Setup) -> Result<Box<dyn Run>, Error> {
    let channel = setup
        .channels
        .get("line")
        .copied()
        .ok_or_else(|| crate::error::invalid_setup("channels.line: missing".to_owned()))?;
    Ok(Box::new(Uart {
        machine: Machine::new(settings(setup)?, channel),
    }))
}

impl Run for Uart {
    fn process(
        &mut self,
        chunk: &Chunk,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        self.machine.advance(reader, chunk.end, sink)
    }

    fn final_through(&self) -> Option<u64> {
        Some(self.machine.cursor())
    }

    fn finish(
        &mut self,
        end: End,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        if end == End::Complete {
            // Everything is there: what was waited for is shown as it is (a frame that does not fit
            // is incomplete).
            self.machine.finish_up();
            while self.machine.cursor() < reader.length() {
                let before = self.machine.cursor();
                self.machine.advance(reader, reader.length(), sink)?;
                if self.machine.cursor() == before {
                    break;
                }
            }
        }
        Ok(())
    }
}
