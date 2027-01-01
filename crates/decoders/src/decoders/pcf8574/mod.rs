//! The I2C port expander decoder (PCF8574, PCF8574A): the state of the pins P0 to P7 from the I2C
//! bytes written to and read from the chip, published as virtual channels
//! (`specs/027-virtual-channels/contracts/pcf8574-decoder.md`).
//!
//! It reads the items of an I2C decoder. A transaction addressed to the chip arms it; each
//! acknowledged byte written is a new state of the pins, effective at the rising edge of SCL of the
//! byte's acknowledge (the outputs change at most 4 µs later, research R9); each byte read is the
//! state the chip sampled at the acknowledge before it. Before the first state and from each gap of
//! the capture until the next state, the pins are not known.

pub mod text;

use la_core::Error;

use crate::decoders::i2c::{ITEM as I2C_ITEM, items as i2c};
use crate::descriptor::{BlockOutline, Descriptor, Input, OptionKind, OptionSpec, VirtualChannel};
use crate::input::{Chunk, ItemChunk, SignalReader};
use crate::model::Item;
use crate::run::{DecodeError, End, Run, Sink};
use crate::setup::{Setup, Value};

/// The decoder id.
pub const ID: &str = "pcf8574";

/// The address of a PCF8574 with A2..A0 low.
pub const BASE_PCF8574: u16 = 0x20;
/// The address of a PCF8574A with A2..A0 low.
pub const BASE_PCF8574A: u16 = 0x38;

static OPTIONS: [OptionSpec; 2] = [
    OptionSpec {
        id: "chip",
        label: "decoder-pcf8574-chip",
        kind: OptionKind::Choice {
            choices: &[
                ("pcf8574", "decoder-pcf8574-chip-pcf8574"),
                ("pcf8574a", "decoder-pcf8574-chip-pcf8574a"),
            ],
            default: "pcf8574",
        },
    },
    OptionSpec {
        id: "address",
        label: "decoder-pcf8574-address",
        kind: OptionKind::Integer {
            min: 0,
            max: 7,
            default: 0,
        },
    },
];

static PINS: [VirtualChannel; 8] = [
    VirtualChannel { name: "P0" },
    VirtualChannel { name: "P1" },
    VirtualChannel { name: "P2" },
    VirtualChannel { name: "P3" },
    VirtualChannel { name: "P4" },
    VirtualChannel { name: "P5" },
    VirtualChannel { name: "P6" },
    VirtualChannel { name: "P7" },
];

/// The descriptor of the decoder.
pub static DESCRIPTOR: Descriptor = Descriptor {
    id: ID,
    version: 1,
    name: "decoder-pcf8574-name",
    description: "decoder-pcf8574-description",
    signals: &[],
    options: &OPTIONS,
    input: Input::Items(I2C_ITEM),
    outputs: &[],
    // The stacked generator comes with user story 7 (T068).
    generator: true,
    lane_rows: 1,
    needs_one_of: &[],
    block_outline: BlockOutline::Hexagon,
    buses: &[],
    virtual_channels: &PINS,
    presets: &[],
    preset_option: None,
    dynamic: None,
};

/// The address the instance answers: `0x20 + address` or `0x38 + address`.
///
/// # Errors
///
/// `decoder.invalid_setup` if an option is not valid.
pub fn address(setup: &Setup) -> Result<u16, Error> {
    let invalid = |id: &str| crate::error::invalid_setup(format!("options.{id}: invalid"));
    let base = match setup.option_value(&DESCRIPTOR, "chip") {
        Some(Value::Choice(chip)) if chip == "pcf8574" => BASE_PCF8574,
        Some(Value::Choice(chip)) if chip == "pcf8574a" => BASE_PCF8574A,
        _ => return Err(invalid("chip")),
    };
    let pins = match setup.option_value(&DESCRIPTOR, "address") {
        Some(Value::Integer(pins)) => u16::try_from(pins)
            .ok()
            .filter(|p| *p <= 7)
            .ok_or_else(|| invalid("address"))?,
        _ => return Err(invalid("address")),
    };
    Ok(base.saturating_add(pins))
}

/// Creates a pass.
///
/// # Errors
///
/// `decoder.invalid_setup` if an option is not valid.
pub fn create(setup: &Setup) -> Result<Box<dyn Run>, Error> {
    Ok(Box::new(Expander {
        address: address(setup)?,
        armed: None,
        previous_end: 0,
    }))
}

/// An I2C item, read from its payload.
struct Event {
    kind: u8,
    direction: u8,
    ack: u8,
    ten_bit: bool,
    value: u16,
}

fn event(item: &Item) -> Option<Event> {
    let crate::model::Payload::Bytes(bytes) = &item.payload else {
        return None;
    };
    let [kind, direction, ack, flags, high, low] = bytes.as_slice() else {
        return None;
    };
    Some(Event {
        kind: *kind,
        direction: *direction,
        ack: *ack,
        ten_bit: flags & i2c::TEN_BIT != 0,
        value: u16::from_be_bytes([*high, *low]),
    })
}

/// The direction of a transaction to the chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Armed {
    Write,
    Read,
}

struct Expander {
    address: u16,
    /// The direction of the transaction to the chip under way, if any.
    armed: Option<Armed>,
    /// The end of the last address or data item of that transaction: its `end − 1` is the rising
    /// edge of SCL of its acknowledge, where the chip samples the port for the next byte read.
    previous_end: u64,
}

impl Expander {
    fn set_pins(sink: &mut Sink, position: u64, state: u8) -> Result<(), DecodeError> {
        for pin in 0..8_u8 {
            sink.set_level(pin, position, state >> pin & 1 == 1)?;
        }
        Ok(())
    }

    fn gap(&mut self, sink: &mut Sink, start: u64) -> Result<(), DecodeError> {
        self.armed = None;
        for pin in 0..8_u8 {
            sink.set_unknown(pin, start)?;
        }
        Ok(())
    }

    fn item(&mut self, sink: &mut Sink, item: &Item) -> Result<(), DecodeError> {
        let Some(event) = event(item) else {
            return Ok(());
        };
        match event.kind {
            i2c::ADDRESS => {
                let own = !event.ten_bit && event.value == self.address && event.ack == i2c::ACK;
                self.armed = match (own, event.direction) {
                    (true, i2c::WRITE) => Some(Armed::Write),
                    (true, i2c::READ) => Some(Armed::Read),
                    _ => None,
                };
                self.previous_end = item.end;
            }
            i2c::DATA => {
                let byte = u8::try_from(event.value & 0xff).unwrap_or(0);
                match self.armed {
                    Some(Armed::Write) if event.ack == i2c::ACK => {
                        Self::set_pins(sink, item.end.saturating_sub(1), byte)?;
                        sink.annotate(text::written(item.start, item.end, byte))?;
                        self.previous_end = item.end;
                    }
                    Some(Armed::Write) => {
                        if event.ack == i2c::NAK {
                            sink.annotate(text::not_acknowledged(item.start, item.end))?;
                        }
                        self.armed = None;
                    }
                    Some(Armed::Read) => {
                        Self::set_pins(sink, self.previous_end.saturating_sub(1), byte)?;
                        sink.annotate(text::read(item.start, item.end, byte))?;
                        self.previous_end = item.end;
                    }
                    None => {}
                }
            }
            // A start, a repeated start, a stop or anything unknown ends a transaction.
            _ => self.armed = None,
        }
        Ok(())
    }
}

impl Run for Expander {
    fn process(&mut self, _: &Chunk, _: &SignalReader, _: &mut Sink) -> Result<(), DecodeError> {
        Ok(())
    }

    fn process_items(&mut self, chunk: &ItemChunk, sink: &mut Sink) -> Result<(), DecodeError> {
        let mut gaps = chunk.gaps.iter().peekable();
        for item in &chunk.items {
            while let Some(gap) = gaps.next_if(|g| g.start < item.end) {
                self.gap(sink, gap.start)?;
            }
            self.item(sink, item)?;
        }
        for gap in gaps {
            self.gap(sink, gap.start)?;
        }
        Ok(())
    }

    /// While a read is under way, the next byte read takes effect at the acknowledge before it,
    /// which may lie before the end of the chunk: the output is final only up to there.
    fn final_through(&self) -> Option<u64> {
        (self.armed == Some(Armed::Read)).then(|| self.previous_end.saturating_sub(1))
    }

    fn finish(&mut self, _: End, _: &SignalReader, _: &mut Sink) -> Result<(), DecodeError> {
        Ok(())
    }
}
