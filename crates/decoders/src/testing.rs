//! Decoders that fail on purpose, for fault injection (feature `test-support`).
//!
//! These are fixtures. They are documented as such and never registered in a production build:
//! each one breaks the contract of `docs/decoder-api.md` in exactly one way, so that a test can show
//! that the framework contains it. They read the `clock` channel and call the chunks they see by
//! number (the first chunk is number 1).

#![allow(
    clippy::panic,
    reason = "the fixtures break the contract on purpose: this module exists to panic and to fail"
)]

use std::sync::atomic::{AtomicBool, Ordering};

use la_core::Error;

use crate::ChannelRef;
use crate::descriptor::{Descriptor, Input, InputRole, Signal};
use crate::input::{Chunk, ItemChunk, Level, SignalReader};
use crate::model::{Annotation, Item, Kind, Payload, Shape, Style, Target, Text};
use crate::registry::Registry;
use crate::run::{DecodeError, End, Run, Sink};
use crate::setup::Setup;

/// The chunk (counting from 1) at which a fixture misbehaves.
pub const FAULT_AT_CHUNK: u64 = 3;

/// Lets the threads of `never_returns` end (call it when a test is over, so that no thread of a
/// test keeps running).
static RELEASE: AtomicBool = AtomicBool::new(false);

/// Lets the stuck decoders of this process return.
pub fn release_stuck_decoders() {
    RELEASE.store(true, Ordering::Release);
}

/// Makes the stuck decoders stick again (for the next test).
pub fn hold_stuck_decoders() {
    RELEASE.store(false, Ordering::Release);
}

static SIGNALS: [Signal; 1] = [Signal {
    role: "clock",
    label: "decoder-sample-clocked-bits-signal-clock",
    required: true,
    may_share: false,
    names: &[],
}];

const fn descriptor(id: &'static str) -> Descriptor {
    Descriptor {
        id,
        version: 1,
        name: "decoder-sample-clocked-bits-name",
        description: "decoder-sample-clocked-bits-description",
        signals: &SIGNALS,
        options: &[],
        input: Input::Signals,
        outputs: &[],
        generator: false,
        lane_rows: 3,
        needs_one_of: &[],
        block_outline: crate::descriptor::BlockOutline::Rectangle,
        buses: &[],
        virtual_channels: &[],
        presets: &[],
        preset_option: None,
        dynamic: None,
    }
}

/// Produces one `byte` item per chunk (its payload is the number of the chunk): the lower decoder
/// of the stacking tests.
pub static LOWER_BYTES: Descriptor = Descriptor {
    outputs: &["byte"],
    ..descriptor("test.lower_bytes")
};
/// Reads `byte` items of up to two instances (roles `a` and `b`), annotates each with the role it came
/// from and its number, and emits a `byte` item with the role in its payload: the decoder with two
/// item inputs of the stacking tests.
pub static TWO_ROLES: Descriptor = Descriptor {
    signals: &[],
    input: Input::ItemRoles {
        kind: "byte",
        roles: &[
            InputRole {
                role: "a",
                label: "decoder-test-input-a",
            },
            InputRole {
                role: "b",
                label: "decoder-test-input-b",
            },
        ],
    },
    outputs: &["byte"],
    ..descriptor("test.two_roles")
};
/// Reads `byte` items and annotates them in pairs, producing a `word` item for each pair: the upper
/// decoder of the stacking tests. A byte left over at the end is an error mark.
pub static UPPER_WORDS: Descriptor = Descriptor {
    signals: &[],
    input: Input::Items("byte"),
    outputs: &["word"],
    ..descriptor("test.upper_words")
};
/// Reads the `i2c` items of the I2C decoder and annotates every one with its span and its payload as
/// hexadecimal text (a trailing `!` marks an item with the error flag): the upper decoder of the
/// I2C stacking tests.
pub static I2C_READER: Descriptor = Descriptor {
    signals: &[],
    input: Input::Items("i2c"),
    outputs: &[],
    ..descriptor("test.i2c_reader")
};
/// Reads the `modbus` items of the Modbus RTU decoder and annotates every one with its payload as
/// hexadecimal text (a trailing `!` marks an item with the error flag): the upper decoder of the Modbus
/// stacking tests.
pub static MODBUS_READER: Descriptor = Descriptor {
    signals: &[],
    input: Input::Items("modbus"),
    outputs: &[],
    ..descriptor("test.modbus_reader")
};
/// Reads the `parallel` items of the Parallel decoder and annotates every one with its payload as
/// hexadecimal text (a trailing `!` marks an item with the error flag): the upper decoder of the
/// Parallel round trip. Its stacked generator ([`parallel_reader_claim`]) gives the Parallel instance
/// below it cycles of its own content.
pub static PARALLEL_READER: Descriptor = Descriptor {
    signals: &[],
    input: Input::Items("parallel"),
    outputs: &[],
    ..descriptor("test.parallel_reader")
};
/// Counts chunks and emits a range for each: the healthy neighbour of the faulty ones.
pub static HEALTHY: Descriptor = descriptor("test.healthy");
/// Healthy, but takes 20 ms for every chunk.
pub static SLOW: Descriptor = descriptor("test.slow");
/// Returns an error at chunk [`FAULT_AT_CHUNK`].
pub static RETURNS_ERROR: Descriptor = descriptor("test.returns_error");
/// Panics at chunk [`FAULT_AT_CHUNK`].
pub static PANICS: Descriptor = descriptor("test.panics");
/// Loops forever at chunk [`FAULT_AT_CHUNK`], ignoring the cancel flag.
pub static NEVER_RETURNS: Descriptor = descriptor("test.never_returns");
/// Emits long texts until the memory limit stops it.
pub static GROWS_MEMORY: Descriptor = descriptor("test.grows_memory");
/// Emits many points until the annotation limit stops it.
pub static TOO_MANY_ANNOTATIONS: Descriptor = descriptor("test.too_many_annotations");
/// Emits records that are not valid, among valid ones.
pub static INVALID_OUTPUT: Descriptor = descriptor("test.invalid_output");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind0 {
    Healthy,
    Lower,
    Upper,
    Roles,
    I2cReader,
    ModbusReader,
    ParallelReader,
    Slow,
    ReturnsError,
    Panics,
    NeverReturns,
    GrowsMemory,
    TooMany,
    Invalid,
}

struct Fixture {
    kind: Kind0,
    chunks: u64,
    channel: Option<ChannelRef>,
    pending: Option<Item>,
}

fn style() -> Style {
    Style {
        colour: Some(0),
        shape: Shape::Bar,
    }
}

fn annotation(kind: Kind, target: Target, text: Text) -> Annotation {
    Annotation {
        kind,
        target,
        style: style(),
        text,
        error: false,
    }
}

impl Run for Fixture {
    fn process(
        &mut self,
        chunk: &Chunk,
        _reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        self.chunks = self.chunks.saturating_add(1);
        let range = Kind::Range {
            start: chunk.start,
            end: chunk.end,
        };
        match self.kind {
            Kind0::Upper
            | Kind0::Roles
            | Kind0::I2cReader
            | Kind0::ModbusReader
            | Kind0::ParallelReader => {}
            Kind0::Lower => {
                sink.emit(Item {
                    kind: "byte",
                    start: chunk.start,
                    end: chunk.end,
                    payload: Payload::Integer(self.chunks),
                    error: false,
                })?;
            }
            Kind0::Healthy | Kind0::Slow => {
                if self.kind == Kind0::Slow {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                sink.annotate(annotation(range, Target::Lane, Text::Literal("ok".into())))?;
            }
            Kind0::ReturnsError | Kind0::Panics | Kind0::NeverReturns => {
                if self.chunks == FAULT_AT_CHUNK {
                    match self.kind {
                        Kind0::ReturnsError => return Err(DecodeError::new("planned error")),
                        Kind0::Panics => panic!("planned panic of a test decoder"),
                        _ => {
                            while !RELEASE.load(Ordering::Acquire) {
                                std::thread::sleep(std::time::Duration::from_millis(5));
                            }
                            return Ok(());
                        }
                    }
                }
                sink.annotate(annotation(
                    range,
                    Target::Lane,
                    Text::Literal("before".into()),
                ))?;
            }
            Kind0::GrowsMemory => loop {
                sink.annotate(annotation(
                    Kind::Point { at: chunk.start },
                    Target::Lane,
                    Text::Literal("x".repeat(200)),
                ))?;
            },
            Kind0::TooMany => loop {
                sink.annotate(annotation(
                    Kind::Point { at: chunk.start },
                    Target::Lane,
                    Text::Literal(String::new()),
                ))?;
            },
            Kind0::Invalid => {
                let beyond = chunk.capture_length.saturating_add(10);
                let bad = [
                    annotation(
                        Kind::Range {
                            start: chunk.end,
                            end: chunk.start,
                        },
                        Target::Lane,
                        Text::Literal("order".into()),
                    ),
                    annotation(
                        Kind::Point { at: beyond },
                        Target::Lane,
                        Text::Literal("position".into()),
                    ),
                    annotation(
                        Kind::Point { at: chunk.start },
                        Target::Channel(ChannelRef::Physical(200)),
                        Text::Literal("channel".into()),
                    ),
                    annotation(
                        Kind::Point { at: chunk.start },
                        Target::Lane,
                        Text::Literal("t".repeat(1_000)),
                    ),
                ];
                for a in bad {
                    sink.annotate(a)?;
                }
                // An item that goes backwards in `end`: the second one is refused.
                for end in [chunk.end, chunk.start] {
                    sink.emit(Item {
                        kind: "x",
                        start: chunk.start,
                        end,
                        payload: Payload::Integer(0),
                        error: false,
                    })?;
                }
                sink.annotate(annotation(
                    range,
                    Target::Lane,
                    Text::Literal("valid".into()),
                ))?;
            }
        }
        let _ = self.channel;
        Ok(())
    }

    fn process_items(&mut self, chunk: &ItemChunk, sink: &mut Sink) -> Result<(), DecodeError> {
        if self.kind == Kind0::Roles {
            for (i, item) in chunk.items.iter().enumerate() {
                let from = chunk.from.get(i).copied().unwrap_or(0);
                let number = match item.payload {
                    Payload::Integer(n) => n,
                    _ => 0,
                };
                sink.annotate(annotation(
                    Kind::Range {
                        start: item.start,
                        end: item.end,
                    },
                    Target::Lane,
                    Text::Literal(format!("{from}:{number}")),
                ))?;
                sink.emit(Item {
                    kind: "byte",
                    start: item.start,
                    end: item.end,
                    payload: Payload::Integer(u64::from(from)),
                    error: false,
                })?;
            }
            return Ok(());
        }
        if matches!(
            self.kind,
            Kind0::I2cReader | Kind0::ModbusReader | Kind0::ParallelReader
        ) {
            for item in &chunk.items {
                let mut text = String::new();
                if let Payload::Bytes(bytes) = &item.payload {
                    for byte in bytes {
                        text.push_str(&format!("{byte:02x}"));
                    }
                }
                if item.error {
                    text.push('!');
                }
                sink.annotate(annotation(
                    Kind::Range {
                        start: item.start,
                        end: item.end,
                    },
                    Target::Lane,
                    Text::Literal(text),
                ))?;
            }
            return Ok(());
        }
        if self.kind != Kind0::Upper {
            return Ok(());
        }
        for item in &chunk.items {
            match self.pending.take() {
                None => self.pending = Some(item.clone()),
                Some(first) => {
                    sink.annotate(annotation(
                        Kind::Range {
                            start: first.start,
                            end: item.end,
                        },
                        Target::Lane,
                        Text::Literal("pair".into()),
                    ))?;
                    sink.emit(Item {
                        kind: "word",
                        start: first.start,
                        end: item.end,
                        payload: Payload::Integer(0),
                        error: false,
                    })?;
                }
            }
        }
        Ok(())
    }

    fn finish(&mut self, _: End, _: &SignalReader, sink: &mut Sink) -> Result<(), DecodeError> {
        if let Some(first) = self.pending.take() {
            let mut mark = annotation(
                Kind::Point { at: first.start },
                Target::Lane,
                Text::Literal("odd".into()),
            );
            mark.error = true;
            sink.annotate(mark)?;
        }
        Ok(())
    }
}

macro_rules! create {
    ($name:ident, $kind:expr) => {
        fn $name(setup: &Setup) -> Result<Box<dyn Run>, Error> {
            Ok(Box::new(Fixture {
                kind: $kind,
                chunks: 0,
                channel: setup.channels.get("clock").copied(),
                pending: None,
            }))
        }
    };
}

create!(create_healthy, Kind0::Healthy);
create!(create_slow, Kind0::Slow);
create!(create_lower, Kind0::Lower);
create!(create_upper, Kind0::Upper);
create!(create_roles, Kind0::Roles);
create!(create_i2c_reader, Kind0::I2cReader);
create!(create_modbus_reader, Kind0::ModbusReader);
create!(create_parallel_reader, Kind0::ParallelReader);
create!(create_returns_error, Kind0::ReturnsError);
create!(create_panics, Kind0::Panics);
create!(create_never_returns, Kind0::NeverReturns);
create!(create_grows_memory, Kind0::GrowsMemory);
create!(create_too_many, Kind0::TooMany);
create!(create_invalid, Kind0::Invalid);

static COPY_SIGNALS: [Signal; 1] = [Signal {
    role: "in",
    label: "decoder-sample-clocked-bits-signal-clock",
    required: true,
    may_share: false,
    names: &[],
}];
static COPY_CHANNELS: [crate::descriptor::VirtualChannel; 1] =
    [crate::descriptor::VirtualChannel { name: "Q" }];

/// Publishes channel `Q`, a copy of its input `in`: each transition at an edge of the input (a
/// legal producer of decoder API 2.0), not known inside the gaps of the capture.
pub static COPY: Descriptor = Descriptor {
    signals: &COPY_SIGNALS,
    virtual_channels: &COPY_CHANNELS,
    presets: &[],
    preset_option: None,
    dynamic: None,
    ..descriptor("test.copy")
};

/// Like [`COPY`], but its pass returns an error at chunk [`FAULT_AT_CHUNK`]: a source of
/// virtual channels that fails.
pub static COPY_FAILS: Descriptor = Descriptor {
    signals: &COPY_SIGNALS,
    virtual_channels: &COPY_CHANNELS,
    presets: &[],
    preset_option: None,
    dynamic: None,
    ..descriptor("test.copy_fails")
};

static BUS_D: [crate::descriptor::Bus; 1] = [crate::descriptor::Bus {
    prefix: "d",
    label: "decoder-sample-clocked-bits-signal-clock",
    min: 1,
    max: 8,
    names: &[],
}];

/// Reads a bus `d` of 1 to 8 lines and writes its value (`0x..`) as a lane point at every edge.
pub static BUS_VALUE: Descriptor = Descriptor {
    signals: &[],
    buses: &BUS_D,
    ..descriptor("test.bus_value")
};

/// The pass of [`COPY`] and of [`COPY_FAILS`].
struct Copier {
    started: bool,
    /// The chunks seen so far.
    chunks: u64,
    /// The chunk at which the pass fails, if it does.
    fail_at: Option<u64>,
}

impl Run for Copier {
    fn process(
        &mut self,
        chunk: &Chunk,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        self.chunks = self.chunks.saturating_add(1);
        if self.fail_at == Some(self.chunks) {
            return Err(DecodeError::new("planned error"));
        }
        // Events in position order: a gap start makes `Q` not known; at its end (and at the start
        // of the pass) `Q` takes the level of the input; an edge is copied.
        let mut events: Vec<(u64, u8, bool)> = Vec::new();
        if !self.started {
            self.started = true;
            events.push((chunk.start, 1, false));
        }
        for gap in &chunk.gaps {
            if gap.start >= chunk.start {
                events.push((gap.start, 0, false));
            }
            if let Some(end) = gap.end() {
                if end < chunk.end {
                    events.push((end, 1, false));
                }
            }
        }
        for edge in reader.edges(chunk.start, chunk.end) {
            events.push((edge.position, 2, edge.rising));
        }
        events.sort_by_key(|(position, order, _)| (*position, *order));
        for (position, order, rising) in events {
            match order {
                0 => sink.set_unknown(0, position)?,
                1 => match reader.level("in", position) {
                    Level::High => sink.set_level(0, position, true)?,
                    Level::Low => sink.set_level(0, position, false)?,
                    Level::Missing => {}
                },
                _ => sink.set_level(0, position, rising)?,
            }
        }
        Ok(())
    }

    fn finish(&mut self, _: End, _: &SignalReader, _: &mut Sink) -> Result<(), DecodeError> {
        Ok(())
    }
}

/// The pass of [`BUS_VALUE`].
struct BusValue;

impl Run for BusValue {
    fn process(
        &mut self,
        chunk: &Chunk,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let lines = reader.bus_len("d");
        let mut last = None;
        for edge in reader.edges(chunk.start, chunk.end) {
            if last == Some(edge.position) {
                continue;
            }
            last = Some(edge.position);
            let mut value = 0_u32;
            let mut known = true;
            for line in 0..lines {
                match reader.line_level("d", line, edge.position) {
                    Level::High => value |= 1 << line,
                    Level::Low => {}
                    Level::Missing => known = false,
                }
            }
            let text = if known {
                format!("{value:#x}")
            } else {
                "?".to_owned()
            };
            sink.annotate(annotation(
                Kind::Point { at: edge.position },
                Target::Lane,
                Text::Literal(text),
            ))?;
        }
        Ok(())
    }

    fn finish(&mut self, _: End, _: &SignalReader, _: &mut Sink) -> Result<(), DecodeError> {
        Ok(())
    }
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "the signature of a registry entry"
)]
fn create_copy(_: &Setup) -> Result<Box<dyn Run>, Error> {
    Ok(Box::new(Copier {
        started: false,
        chunks: 0,
        fail_at: None,
    }))
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "the signature of a registry entry"
)]
fn create_copy_fails(_: &Setup) -> Result<Box<dyn Run>, Error> {
    Ok(Box::new(Copier {
        started: false,
        chunks: 0,
        fail_at: Some(FAULT_AT_CHUNK),
    }))
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "the signature of a registry entry"
)]
fn create_bus_value(_: &Setup) -> Result<Box<dyn Run>, Error> {
    Ok(Box::new(BusValue))
}

/// Every fixture with the function that creates its passes.
#[must_use]
pub fn fixtures() -> Vec<(&'static Descriptor, crate::registry::Create)> {
    vec![
        (&HEALTHY, create_healthy),
        (&SLOW, create_slow),
        (&LOWER_BYTES, create_lower),
        (&UPPER_WORDS, create_upper),
        (&TWO_ROLES, create_roles),
        (&I2C_READER, create_i2c_reader),
        (&MODBUS_READER, create_modbus_reader),
        (&PARALLEL_READER, create_parallel_reader),
        (&RETURNS_ERROR, create_returns_error),
        (&PANICS, create_panics),
        (&NEVER_RETURNS, create_never_returns),
        (&GROWS_MEMORY, create_grows_memory),
        (&TOO_MANY_ANNOTATIONS, create_too_many),
        (&INVALID_OUTPUT, create_invalid),
        (&COPY, create_copy),
        (&COPY_FAILS, create_copy_fails),
        (&BUS_VALUE, create_bus_value),
    ]
}

/// A registry holding the fixtures (and nothing else).
#[must_use]
pub fn registry() -> Registry {
    let mut registry = Registry::new();
    for (descriptor, create) in fixtures() {
        let _ = registry.register_decoder(descriptor, create);
    }
    registry
}

/// The setup of a fixture on channel 0 of the capture.
#[must_use]
pub fn setup(descriptor: &Descriptor, instance: u32) -> Setup {
    let mut setup = Setup::new(instance, descriptor.id);
    setup
        .channels
        .insert("clock".into(), ChannelRef::Physical(0));
    setup
}

/// The setup of an instance of a decoder with item roles: each `(role, instance)` of `inputs` is read.
#[must_use]
pub fn setup_roles(descriptor: &Descriptor, instance: u32, inputs: &[(&str, u32)]) -> Setup {
    let mut setup = Setup::new(instance, descriptor.id);
    for (role, below) in inputs {
        setup.inputs.insert((*role).to_owned(), *below);
    }
    setup
}

/// The setup of an instance of a decoder that reads the items of instance `below`.
#[must_use]
pub fn setup_above(descriptor: &Descriptor, instance: u32, below: u32) -> Setup {
    let mut setup = Setup::new(instance, descriptor.id);
    setup.source = crate::setup::Source::Instance(below);
    setup
}

/// The seed of the content [`PARALLEL_READER`] gives the Parallel instance below it, for the seed of the
/// capture.
#[must_use]
pub fn parallel_reader_content(seed: u64) -> u64 {
    crate::generators::clocked_bits::instance_seed(seed ^ 0x2EAD, 0)
}

/// The stacked generator of [`PARALLEL_READER`]: the Parallel instance it reads makes cycles of the
/// content of [`parallel_reader_content`] (register it with `Registry::register_stacked_generator`).
#[must_use]
pub fn parallel_reader_claim(
    setup: &Setup,
    all: &[Setup],
) -> Option<crate::generators::composite::Claim> {
    let crate::setup::Source::Instance(below) = setup.source else {
        return None;
    };
    let lower = all
        .iter()
        .find(|s| s.instance == below && s.decoder == crate::decoders::parallel::ID)?;
    crate::generators::parallel::claim_with(lower, Some(parallel_reader_content))
}
