//! The SPI decoder (feature 019; `specs/019-spi-decoder`).
//!
//! It reads the clock, the enable line and one or both data lines. For every frame (the time the
//! enable line is active) it shows in its lane the words of the configured number of bits with the
//! value of each data line, and the whole frame below them; on the clock an arrow at every edge at
//! which the data lines are read, and on the enable line a dot where a frame begins and ends.
//!
//! The state is a few counters (module [`frame`]), so there is nothing to calibrate and a chunk is
//! processed from where the last one stopped.

pub mod frame;
pub mod items;
mod text;

pub use text::{WORD_KEYS, hex, hex_digits};

use la_core::Error;

use self::frame::{Lines, Machine, Settings, WORK_EDGES};
use crate::descriptor::{BlockOutline, Descriptor, Input, OptionKind, OptionSpec, Signal};
use crate::input::{Chunk, SignalReader};
use crate::run::{DecodeError, End, Run, Sink};
use crate::setup::{Setup, Value};

/// The decoder id.
pub const ID: &str = "spi";
/// The kind of the items it produces for a decoder stacked on it.
pub const ITEM: &str = "spi";

/// The order the lists of channels are shown in: the data lines, the clock, the enable line.
static SIGNALS: [Signal; 4] = [
    Signal {
        role: "mosi",
        label: "decoder-spi-signal-mosi",
        required: false,
        may_share: false,
        names: &[],
    },
    Signal {
        role: "miso",
        label: "decoder-spi-signal-miso",
        required: false,
        may_share: false,
        names: &[],
    },
    Signal {
        role: "clk",
        label: "decoder-spi-signal-clk",
        required: true,
        may_share: false,
        names: &[],
    },
    Signal {
        role: "enable",
        label: "decoder-spi-signal-enable",
        required: false,
        may_share: false,
        names: &[],
    },
];

static OPTIONS: [OptionSpec; 5] = [
    OptionSpec {
        id: "order",
        label: "decoder-spi-option-order",
        kind: OptionKind::Choice {
            choices: &[
                ("msb", "decoder-spi-choice-order-msb"),
                ("lsb", "decoder-spi-choice-order-lsb"),
            ],
            default: "msb",
        },
    },
    OptionSpec {
        id: "bits",
        label: "decoder-spi-option-bits",
        kind: OptionKind::Integer {
            min: 1,
            max: 64,
            default: 8,
        },
    },
    OptionSpec {
        id: "cpol",
        label: "decoder-spi-option-cpol",
        kind: OptionKind::Choice {
            choices: &[
                ("0", "decoder-spi-choice-cpol-0"),
                ("1", "decoder-spi-choice-cpol-1"),
            ],
            default: "0",
        },
    },
    OptionSpec {
        id: "cpha",
        label: "decoder-spi-option-cpha",
        kind: OptionKind::Choice {
            choices: &[
                ("0", "decoder-spi-choice-cpha-0"),
                ("1", "decoder-spi-choice-cpha-1"),
            ],
            default: "0",
        },
    },
    OptionSpec {
        id: "enable_active",
        label: "decoder-spi-option-enable-active",
        kind: OptionKind::Choice {
            choices: &[
                ("low", "decoder-spi-choice-enable-active-low"),
                ("high", "decoder-spi-choice-enable-active-high"),
            ],
            default: "low",
        },
    },
];

/// The descriptor of the decoder.
pub static DESCRIPTOR: Descriptor = Descriptor {
    id: ID,
    version: 1,
    name: "decoder-spi-name",
    description: "decoder-spi-description",
    signals: &SIGNALS,
    options: &OPTIONS,
    input: Input::Signals,
    outputs: &[ITEM],
    generator: true,
    lane_rows: 2,
    needs_one_of: &["mosi", "miso"],
    block_outline: BlockOutline::Hexagon,
    buses: &[],
    virtual_channels: &[],
    presets: &[],
    preset_option: None,
    dynamic: None,
};

/// The state of one pass.
struct Spi {
    machine: Machine,
}

/// The settings of a validated setup.
///
/// # Errors
///
/// `decoder.invalid_setup` if an option has a value of another kind (it does not after validation).
pub fn settings(setup: &Setup) -> Result<Settings, Error> {
    let invalid = |id: &str| crate::error::invalid_setup(format!("options.{id}: invalid"));
    let choice = |id: &str| match setup.option_value(&DESCRIPTOR, id) {
        Some(Value::Choice(value)) => Ok(value),
        _ => Err(invalid(id)),
    };
    let bits = match setup.option_value(&DESCRIPTOR, "bits") {
        Some(Value::Integer(bits)) => u8::try_from(bits)
            .ok()
            .filter(|b| (1..=64).contains(b))
            .ok_or_else(|| invalid("bits"))?,
        _ => return Err(invalid("bits")),
    };
    Ok(Settings {
        msb_first: choice("order")? == "msb",
        bits,
        cpol_high: choice("cpol")? == "1",
        cpha_second: choice("cpha")? == "1",
        enable_high: choice("enable_active")? == "high",
    })
}

/// Creates the state of a pass from a validated setup.
///
/// # Errors
///
/// `decoder.invalid_setup` if the setup lacks the clock or both data lines, or an option is invalid
/// (neither happens after validation).
pub fn create(setup: &Setup) -> Result<Box<dyn Run>, Error> {
    let channel = |role: &str| {
        setup
            .channels
            .get(role)
            .copied()
            .ok_or_else(|| crate::error::invalid_setup(format!("channels.{role}: missing")))
    };
    let lines = Lines {
        clk: channel("clk")?,
        enable: setup.channels.get("enable").copied(),
        mosi: setup.channels.contains_key("mosi"),
        miso: setup.channels.contains_key("miso"),
    };
    if !lines.mosi && !lines.miso {
        return Err(crate::error::invalid_setup(
            "channels.mosi: at least one data line is required".to_owned(),
        ));
    }
    Ok(Box::new(Spi {
        machine: Machine::new(settings(setup)?, lines),
    }))
}

impl Run for Spi {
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
        let at = if end == End::Complete {
            // Everything is there: drain what was held back by the work limit.
            while self.machine.cursor() < reader.length() {
                self.machine.advance(reader, reader.length(), sink)?;
            }
            reader.length()
        } else {
            self.machine.cursor()
        };
        // What is in progress is shown as it is: at the end of the capture, or where a cut pass had
        // got to.
        self.machine.flush(at, sink)
    }
}

/// The most edges one call looks at (for the benchmark and the tests).
pub const WORK_LIMIT: usize = WORK_EDGES;
