//! The Modbus RTU decoder (feature 021; `specs/021-modbus-rtu-decoder`).
//!
//! It reads the results of one or two UART decoders (the line of the master, `tx`, and the line of the
//! slave, `rx`), cuts the bytes into messages at the silences of the protocol, checks their CRC-16,
//! tells requests from responses, pairs them and reads the data of the common functions. Each message
//! is one hexagonal block of its lane; nothing is drawn on the channels.

pub mod crc;
pub mod framing;
pub mod functions;
pub mod items;
pub mod pairing;
pub mod text;

use std::collections::BTreeSet;

use la_core::Error;

use crate::decoders::uart::items as uart;
use crate::descriptor::{BlockOutline, Descriptor, Input, InputRole, OptionKind, OptionSpec};
use crate::input::{Chunk, ItemChunk, SignalReader};
use crate::model::Item;
use crate::run::{DecodeError, End, Run, Sink};

use self::framing::{Builder, Finished, Seen};
use self::pairing::{Emit, Message, Pairing, analyse};
use crate::setup::{Setup, Value};

/// The decoder id.
pub const ID: &str = "modbus";
/// The kind of the items it produces for a decoder stacked on it.
pub const ITEM: &str = "modbus";
/// The kind of item it reads: the items of the UART decoder.
pub const INPUT_KIND: &str = "uart";

static OPTIONS: [OptionSpec; 3] = [
    OptionSpec {
        id: "silence_us",
        label: "decoder-modbus-option-silence-us",
        kind: OptionKind::Integer {
            min: 0,
            max: 1_000_000,
            default: 0,
        },
    },
    OptionSpec {
        id: "check",
        label: "decoder-modbus-option-check",
        kind: OptionKind::Boolean { default: true },
    },
    OptionSpec {
        id: "registers",
        label: "decoder-modbus-option-registers",
        kind: OptionKind::Choice {
            choices: &[
                ("hex", "decoder-modbus-choice-registers-hex"),
                ("dec", "decoder-modbus-choice-registers-dec"),
            ],
            default: "hex",
        },
    },
];

/// The descriptor of the decoder.
pub static DESCRIPTOR: Descriptor = Descriptor {
    id: ID,
    version: 1,
    name: "decoder-modbus-name",
    description: "decoder-modbus-description",
    signals: &[],
    options: &OPTIONS,
    input: Input::ItemRoles {
        kind: INPUT_KIND,
        roles: &[
            InputRole {
                role: "tx",
                label: "decoder-modbus-input-tx",
            },
            InputRole {
                role: "rx",
                label: "decoder-modbus-input-rx",
            },
        ],
    },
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

/// The options of a validated setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The silence between messages in microseconds; 0 is automatic.
    pub silence_us: u64,
    /// Whether the check value is verified.
    pub check: bool,
    /// Whether registers are shown in decimal (otherwise hexadecimal).
    pub decimal: bool,
}

/// The options of a validated setup.
///
/// # Errors
///
/// `decoder.invalid_setup` if an option has a value of another kind or outside its range (it does not
/// after validation).
pub fn options(setup: &Setup) -> Result<Options, Error> {
    let invalid = |id: &str| crate::error::invalid_setup(format!("options.{id}: invalid"));
    let silence_us = match setup.option_value(&DESCRIPTOR, "silence_us") {
        Some(Value::Integer(value)) => u64::try_from(value).map_err(|_| invalid("silence_us"))?,
        _ => return Err(invalid("silence_us")),
    };
    let check = match setup.option_value(&DESCRIPTOR, "check") {
        Some(Value::Boolean(value)) => value,
        _ => return Err(invalid("check")),
    };
    let decimal = match setup.option_value(&DESCRIPTOR, "registers") {
        Some(Value::Choice(value)) => value == "dec",
        _ => return Err(invalid("registers")),
    };
    Ok(Options {
        silence_us,
        check,
        decimal,
    })
}

/// The most inputs of a decoder (the roles).
const INPUTS: usize = 4;

/// The state of one pass.
struct Modbus {
    options: Options,
    /// One line (or one decoder for both): the direction comes from the protocol, not the input.
    single: bool,
    builders: Vec<Builder>,
    /// Finished messages that wait for those that may still come before them, in order of end.
    pending: Vec<Message>,
    /// Made at the first items, when the sample rate is known.
    pairing: Option<Pairing>,
    rate: u64,
    covered: u64,
}

/// Creates the state of a pass from a validated setup.
///
/// # Errors
///
/// `decoder.invalid_setup` if an option is invalid (it is not after validation).
pub fn create(setup: &Setup) -> Result<Box<dyn Run>, Error> {
    let distinct: BTreeSet<u32> = setup.inputs.values().copied().collect();
    Ok(Box::new(Modbus {
        options: options(setup)?,
        single: distinct.len() <= 1,
        builders: (0..INPUTS)
            .map(|role| Builder::new(u8::try_from(role).unwrap_or(0)))
            .collect(),
        pending: Vec::new(),
        pairing: None,
        rate: 1,
        covered: 0,
    }))
}

/// What the UART decoder said, from one of its items.
fn seen(item: &Item) -> Option<Seen> {
    let event = uart::Event::from_item(item)?;
    match event.tag {
        uart::FRAME => Some(Seen::Frame {
            start: item.start,
            end: item.end,
            value: event.value,
            bits: event.bits,
            parity: event.flags & uart::PARITY_ERROR != 0,
            framing: event.flags & uart::FRAMING_ERROR != 0,
            incomplete: event.flags & uart::INCOMPLETE != 0,
        }),
        uart::BREAK => Some(Seen::Break { start: item.start }),
        _ => None,
    }
}

impl Modbus {
    /// Takes a finished message into the queue (in order of end, start and input).
    fn finished(&mut self, finished: Finished, early: bool) {
        let message = analyse(finished, self.options.check, early);
        let key = (message.end, message.start, message.role);
        let at = self
            .pending
            .partition_point(|m| (m.end, m.start, m.role) <= key);
        self.pending.insert(at, message);
    }

    /// Hands the messages that nothing can still come before to the pairing, and writes the results.
    fn release(&mut self, all: bool, sink: &mut Sink) -> Result<(), DecodeError> {
        let mut out = Vec::new();
        while let Some(first) = self.pending.first() {
            let safe = all
                || self
                    .builders
                    .iter()
                    .all(|b| b.is_empty() || first.end < b.last_end());
            if !safe {
                break;
            }
            let message = self.pending.remove(0);
            if let Some(pairing) = self.pairing.as_mut() {
                pairing.message(message, &mut out);
            }
        }
        self.write(out, sink)
    }

    fn write(&self, out: Vec<Emit>, sink: &mut Sink) -> Result<(), DecodeError> {
        for emit in out {
            match emit {
                Emit::Message {
                    mut message,
                    direction,
                    ..
                } => {
                    if text::bad_layout(&message, direction, self.options.decimal) {
                        message.flags |= items::BAD_LAYOUT;
                    }
                    sink.annotate(text::block(&message, direction, self.options.decimal))?;
                    for mark in text::marks(&message) {
                        sink.annotate(mark)?;
                    }
                    let event = items::Event {
                        tag: items::MESSAGE,
                        direction,
                        flags: message.flags,
                        slave: message.slave,
                        function: message.function,
                        data: message.data.clone(),
                    };
                    sink.emit(event.item(message.start, message.end))?;
                }
                Emit::Unanswered {
                    at,
                    slave,
                    function,
                } => {
                    sink.annotate(text::no_answer(at))?;
                    let event = items::Event {
                        tag: items::UNANSWERED,
                        direction: items::REQUEST,
                        flags: 0,
                        slave,
                        function,
                        data: Vec::new(),
                    };
                    sink.emit(event.item(at, at))?;
                }
            }
        }
        Ok(())
    }
}

impl Run for Modbus {
    fn process(
        &mut self,
        _chunk: &Chunk,
        _reader: &SignalReader,
        _sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        Ok(())
    }

    fn process_items(&mut self, chunk: &ItemChunk, sink: &mut Sink) -> Result<(), DecodeError> {
        self.rate = chunk.sample_rate_hz.max(1);
        let rate = self.rate;
        let single = self.single;
        self.pairing
            .get_or_insert_with(|| Pairing::new(single, rate));
        let us = self.options.silence_us;
        for (index, item) in chunk.items.iter().enumerate() {
            let role = usize::from(chunk.from.get(index).copied().unwrap_or(0));
            let Some(seen) = seen(item) else { continue };
            let done = self
                .builders
                .get_mut(role)
                .and_then(|builder| builder.push(seen, rate, us));
            if let Some(finished) = done {
                self.finished(finished, false);
            }
        }
        let mut flushed = Vec::new();
        for builder in &mut self.builders {
            if let Some(finished) = builder.flush_if_quiet(chunk.covered, rate, us) {
                flushed.push(finished);
            }
        }
        for finished in flushed {
            self.finished(finished, false);
        }
        self.covered = self.covered.max(chunk.covered);
        self.release(false, sink)?;
        // A request that has waited a second is unanswered.
        let mut out = Vec::new();
        if let Some(pairing) = self.pairing.as_mut() {
            pairing.quiet(chunk.covered, &mut out);
        }
        self.write(out, sink)
    }

    fn final_through(&self) -> Option<u64> {
        let mut through = self.covered;
        for builder in &self.builders {
            if !builder.is_empty() {
                through = through.min(builder.start());
            }
        }
        for message in &self.pending {
            through = through.min(message.start);
        }
        if let Some(mark) = self.pairing.as_ref().and_then(Pairing::pending_mark) {
            through = through.min(mark);
        }
        Some(through)
    }

    fn finish(
        &mut self,
        _end: End,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let length = reader.length();
        let rate = self.rate;
        let us = self.options.silence_us;
        let mut left = Vec::new();
        for builder in &mut self.builders {
            if let Some(finished) = builder.take(rate, us) {
                left.push(finished);
            }
        }
        for finished in left {
            let early = length < finished.end.saturating_add(finished.silence);
            self.finished(finished, early);
        }
        self.release(true, sink)?;
        let mut out = Vec::new();
        if let Some(pairing) = self.pairing.as_mut() {
            pairing.finish(length, &mut out);
        }
        self.write(out, sink)
    }
}
