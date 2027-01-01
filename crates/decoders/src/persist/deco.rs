//! The `DECO` section: the setup of the decoder instances of a capture
//! (`contracts/deco-section.md`; version 3 in
//! `specs/027-virtual-channels/contracts/deco-section-3.md`, version 4 in
//! `specs/029-parallel-bus-decoder/contracts/api-changes.md`, version 5 in
//! `specs/030-logic-expressions/contracts/api-changes.md`).
//!
//! Version 4 adds the roles filled by a preset or a name, and up to 24 options; version 5 adds text
//! values. The writer writes the lowest version the records need, so such a file opens in a build
//! that reads only an older one.
//!
//! Reading validates every rule of the contract and never trusts a length before it has been
//! checked against the bytes that remain. A record of a decoder this version does not know (or that a
//! newer version wrote) is kept as the bytes it came in, so that saving writes it back untouched.

use std::collections::{BTreeMap, BTreeSet};

use super::Rejection;
use super::varint::{Invalid, Reader, Writer};
use crate::ChannelRef;
use crate::descriptor::{Descriptor, OptionKind};
use crate::error;
use crate::registry::Registry;
use crate::setup::{
    InstanceId, MAX_INSTANCES, MAX_NAME_CHARS, MAX_STACK_DEPTH, Setup, Source, Value,
};
use crate::text::{is_clean_text, sanitize};

/// The newest version of the payload this code reads and writes. Versions 1 and 2 are no longer read.
pub const VERSION: u8 = 5;
/// The version written when no record needs version 5 but one needs version 4.
pub const VERSION_4: u8 = 4;
/// The version written when no record needs version 4.
pub const VERSION_3: u8 = 3;
/// The longest saved text value, in bytes (version 5).
pub const MAX_TEXT_BYTES: u64 = 16_000;
/// The tag of a text value (version 5).
const TAG_TEXT: u8 = 3;
/// The flag of a record that has an inputs block.
const FLAG_INPUTS: u8 = 2;
/// The flag of a record that has a filled block (version 4).
const FLAG_FILLED: u8 = 4;
/// The most item inputs of an instance.
const MAX_INPUTS: u64 = 4;
/// The longest saved instance name, in bytes.
pub const MAX_NAME_BYTES: u64 = 256;
/// The longest identifier.
const MAX_ID_BYTES: u64 = 48;
/// The most options of an instance in version 4, and of the generator in every version.
const MAX_ENTRIES: u64 = crate::descriptor::MAX_OPTIONS as u64;
/// The most options of an instance, and of its generator, in version 3.
const MAX_ENTRIES_V3: u64 = 16;
/// The most roles (single roles and bus lines) of an instance.
const MAX_ROLES: u64 = crate::descriptor::MAX_CHANNELS_READ as u64;
/// The most decoder ids of the table of next ordinals.
const MAX_ORDINAL_ENTRIES: u64 = 64;
/// The most virtual channels of an instance.
const MAX_VIRTUAL: u64 = crate::descriptor::MAX_VIRTUAL_CHANNELS as u64;

/// What the reader checks a payload against.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    /// The decoders this version knows.
    pub registry: &'a Registry,
    /// The number of channels of the capture.
    pub channels: u8,
}

/// What a payload holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    /// For each decoder id, the next ordinal to give.
    pub next_ordinals: BTreeMap<String, u32>,
    /// The records, in the order of the payload.
    pub records: Vec<Record>,
    /// The references that were left unassigned on loading, once per instance, with the code of
    /// the reason (`decoder.stack_cycle`, `decoder.stack_too_deep`,
    /// `decoder.virtual_channel_unknown`).
    pub unassigned: Vec<(InstanceId, &'static str)>,
}

/// A record that was understood.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    /// What the user had chosen.
    pub setup: Setup,
    /// The decoder version the options were saved with.
    pub decoder_version: u16,
    /// How many options this version does not know (kept in the raw record).
    pub skipped_options: usize,
}

/// One record of the section.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// The instance id.
    pub id: u32,
    /// The content of the record as it was read (written back as it is when unchanged).
    pub raw: Vec<u8>,
    /// What it means, or `None` for a decoder this version does not know.
    pub parsed: Option<Parsed>,
}

fn identifier(reader: &mut Reader<'_>) -> Result<String, Invalid> {
    let text = reader.string(1, MAX_ID_BYTES)?;
    if !crate::descriptor::is_identifier(text) {
        return Err(Invalid("an identifier is malformed"));
    }
    Ok(text.to_owned())
}

/// One option as written: its id and its value. A text is read only in `version` 5.
fn read_value(reader: &mut Reader<'_>, version: u8) -> Result<Value, Invalid> {
    match reader.u8()? {
        0 => Ok(Value::Integer(reader.zigzag()?)),
        1 => match reader.u8()? {
            0 => Ok(Value::Boolean(false)),
            1 => Ok(Value::Boolean(true)),
            _ => Err(Invalid("a boolean is neither 0 nor 1")),
        },
        2 => Ok(Value::Choice(reader.string(1, MAX_ID_BYTES)?.to_owned())),
        TAG_TEXT if version >= VERSION => {
            let text = reader.string(0, MAX_TEXT_BYTES)?;
            if !is_clean_text(text, true) {
                return Err(Invalid("a text holds a control character"));
            }
            Ok(Value::Text(text.to_owned()))
        }
        _ => Err(Invalid("an option has an unknown kind")),
    }
}

fn write_value(writer: &mut Writer, value: &Value) {
    match value {
        Value::Integer(v) => {
            writer.u8(0);
            writer.zigzag(*v);
        }
        Value::Boolean(v) => {
            writer.u8(1);
            writer.u8(u8::from(*v));
        }
        Value::Choice(v) => {
            writer.u8(2);
            writer.string(v);
        }
        Value::Text(v) => {
            writer.u8(TAG_TEXT);
            writer.string(v);
        }
    }
}

/// Whether `value` is allowed for the option `id` of `descriptor`.
fn fits(descriptor: &Descriptor, id: &str, value: &Value) -> Option<bool> {
    let spec = descriptor.option(id)?;
    Some(match (spec.kind, value) {
        (OptionKind::Choice { choices, .. }, Value::Choice(v)) => {
            choices.iter().any(|(choice, _)| choice == v)
        }
        (OptionKind::Integer { min, max, .. }, Value::Integer(v)) => (min..=max).contains(v),
        (OptionKind::Boolean { .. }, Value::Boolean(_)) => true,
        (
            OptionKind::Text {
                max_bytes,
                multiline,
            },
            Value::Text(v),
        ) => {
            u32::try_from(v.len()).is_ok_and(|len| len <= max_bytes) && is_clean_text(v, multiline)
        }
        _ => false,
    })
}

/// The content of the record of one instance.
#[must_use]
pub fn encode_instance(setup: &Setup, decoder_version: u16) -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(u64::from(setup.instance));
    w.string(&setup.decoder);
    w.varint(u64::from(decoder_version));
    w.varint(u64::from(setup.ordinal));
    w.string(&sanitize(&setup.name));
    w.varint(match setup.source {
        Source::Capture => 0,
        Source::Instance(id) => u64::from(id).saturating_add(1),
    });
    let has_inputs = !setup.inputs.is_empty();
    let filled: Vec<&String> = setup.filled_roles().collect();
    w.u8(u8::from(setup.lane_visible)
        | if has_inputs { FLAG_INPUTS } else { 0 }
        | if filled.is_empty() { 0 } else { FLAG_FILLED });
    if has_inputs {
        w.varint(u64::try_from(setup.inputs.len()).unwrap_or(0));
        for (role, instance) in &setup.inputs {
            w.string(role);
            w.varint(u64::from(*instance).saturating_add(1));
        }
    }
    w.varint(u64::try_from(setup.channels.len()).unwrap_or(0));
    for (role, channel) in &setup.channels {
        w.string(role);
        write_chref(&mut w, *channel);
    }
    if !filled.is_empty() {
        w.varint(u64::try_from(filled.len()).unwrap_or(0));
        for role in filled {
            w.string(role);
        }
    }
    w.varint(u64::try_from(setup.options.len()).unwrap_or(0));
    for (id, value) in &setup.options {
        w.string(id);
        write_value(&mut w, value);
    }
    let mut generator = Writer::new();
    generator.varint(u64::try_from(setup.generator.len()).unwrap_or(0));
    for (id, value) in &setup.generator {
        generator.string(id);
        write_value(&mut generator, &Value::Integer(*value));
    }
    w.record(&generator.bytes);
    w.bytes
}

fn write_chref(w: &mut Writer, channel: ChannelRef) {
    match channel {
        ChannelRef::Physical(index) => {
            w.u8(0);
            w.varint(u64::from(index));
        }
        ChannelRef::Constant(level) => {
            w.u8(1);
            w.u8(u8::from(level));
        }
        ChannelRef::Virtual { instance, channel } => {
            w.u8(2);
            w.varint(u64::from(instance));
            w.varint(u64::from(channel));
        }
    }
}

fn read_chref(r: &mut Reader<'_>, context: &Context<'_>) -> Result<ChannelRef, Invalid> {
    Ok(match r.u8()? {
        0 => {
            let index = u8::try_from(r.bounded(255)?).map_err(|_| Invalid("a channel"))?;
            if index >= context.channels {
                return Err(Invalid("a channel is beyond the capture"));
            }
            ChannelRef::Physical(index)
        }
        1 => match r.u8()? {
            0 => ChannelRef::Constant(false),
            1 => ChannelRef::Constant(true),
            _ => return Err(Invalid("a constant level is neither 0 nor 1")),
        },
        2 => {
            let instance = u32::try_from(r.varint()?)
                .map_err(|_| Invalid("an instance id is beyond 32 bits"))?;
            let channel = u8::try_from(r.bounded(MAX_VIRTUAL.saturating_sub(1))?)
                .map_err(|_| Invalid("a virtual channel"))?;
            ChannelRef::Virtual { instance, channel }
        }
        _ => return Err(Invalid("a channel reference has an unknown tag")),
    })
}

/// The payload of the section from the next ordinals and the content of its records (in stack
/// order).
#[must_use]
pub fn assemble(next_ordinals: &BTreeMap<String, u32>, records: &[Vec<u8>]) -> Vec<u8> {
    let mut w = Writer::new();
    let version = records
        .iter()
        .map(|r| needed_version(r))
        .max()
        .unwrap_or(VERSION_3);
    w.u8(version);
    w.varint(u64::try_from(next_ordinals.len()).unwrap_or(0));
    for (decoder, next) in next_ordinals {
        w.string(decoder);
        w.varint(u64::from(*next));
    }
    w.varint(u64::try_from(records.len()).unwrap_or(0));
    for record in records {
        w.record(record);
    }
    w.bytes
}

/// Reads the payload.
///
/// # Errors
///
/// [`Rejection::Newer`] when the version byte is above this one's; [`Rejection::TooOld`] for
/// versions 1 and 2; [`Rejection::Invalid`] naming the first rule of the contract that is broken.
pub fn decode(bytes: &[u8], context: &Context<'_>) -> Result<Decoded, Rejection> {
    let mut reader = Reader::new(bytes);
    let version = reader.u8().map_err(Rejection::Invalid)?;
    if version > VERSION {
        return Err(Rejection::Newer);
    }
    if version == 1 || version == 2 {
        return Err(Rejection::TooOld);
    }
    if version < VERSION_3 {
        return Err(Rejection::Invalid(Invalid("the version is not 3, 4 or 5")));
    }
    let next_ordinals = read_ordinals(&mut reader).map_err(Rejection::Invalid)?;
    let mut records = read_records(&mut reader, context, version).map_err(Rejection::Invalid)?;
    // The writer picks the lowest version the records need, so the output stays canonical.
    let needed = records
        .iter()
        .map(|r| needed_version(&r.raw))
        .max()
        .unwrap_or(VERSION_3);
    if version > VERSION_3 && needed != version {
        return Err(Rejection::Invalid(Invalid(
            "no record needs the version of the section",
        )));
    }
    check_ordinals(&records, &next_ordinals).map_err(Rejection::Invalid)?;
    let unassigned = resolve(&mut records, context).map_err(Rejection::Invalid)?;
    Ok(Decoded {
        next_ordinals,
        records,
        unassigned,
    })
}

fn read_ordinals(reader: &mut Reader<'_>) -> Result<BTreeMap<String, u32>, Invalid> {
    let count = reader.bounded(MAX_ORDINAL_ENTRIES)?;
    let mut ordinals = BTreeMap::new();
    let mut previous: Option<String> = None;
    for _ in 0..count {
        let decoder = identifier(reader)?;
        if previous.as_ref().is_some_and(|p| *p >= decoder) {
            return Err(Invalid(
                "the next ordinals are not in ascending decoder order",
            ));
        }
        let next = u32::try_from(reader.varint()?)
            .ok()
            .filter(|n| *n >= 1)
            .ok_or(Invalid("a next ordinal is outside 1..=2^32-1"))?;
        previous = Some(decoder.clone());
        ordinals.insert(decoder, next);
    }
    Ok(ordinals)
}

/// What a record says about itself, before it is checked against the decoder.
struct Fields {
    decoder: String,
    decoder_version: u16,
    ordinal: u32,
    name: String,
    source: Source,
    flags: u8,
    inputs: BTreeMap<String, u32>,
    channels: BTreeMap<String, ChannelRef>,
    filled: BTreeSet<String>,
    options: Vec<(String, Value)>,
    generator: BTreeMap<String, i64>,
}

/// The lowest version a record's content needs: 5 for a text value, 4 for a filled block or more
/// options than version 3 holds, else 3. Content that does not read as a record needs 3.
fn needed_version(raw: &[u8]) -> u8 {
    let mut r = Reader::new(raw);
    let skip = |r: &mut Reader<'_>| -> Result<u8, Invalid> {
        r.varint()?;
        identifier(r)?;
        r.varint()?;
        r.varint()?;
        r.string(0, MAX_NAME_BYTES)?;
        r.varint()?;
        let flags = r.u8()?;
        let mut needed = if flags & FLAG_FILLED != 0 {
            VERSION_4
        } else {
            VERSION_3
        };
        if flags & FLAG_INPUTS != 0 {
            for _ in 0..r.bounded(MAX_INPUTS)? {
                identifier(r)?;
                r.varint()?;
            }
        }
        let roles = r.bounded(MAX_ROLES)?;
        for _ in 0..roles {
            identifier(r)?;
            match r.u8()? {
                0 => {
                    r.varint()?;
                }
                1 => {
                    r.u8()?;
                }
                _ => {
                    r.varint()?;
                    r.varint()?;
                }
            }
        }
        if flags & FLAG_FILLED != 0 {
            for _ in 0..r.bounded(roles)? {
                identifier(r)?;
            }
        }
        let options = r.bounded(MAX_ENTRIES)?;
        if options > MAX_ENTRIES_V3 {
            needed = needed.max(VERSION_4);
        }
        for _ in 0..options {
            identifier(r)?;
            if matches!(read_value(r, VERSION)?, Value::Text(_)) {
                needed = VERSION;
            }
        }
        Ok(needed)
    };
    skip(&mut r).unwrap_or(VERSION_3)
}

fn read_records(
    reader: &mut Reader<'_>,
    context: &Context<'_>,
    version: u8,
) -> Result<Vec<Record>, Invalid> {
    let count = reader.bounded(MAX_INSTANCES as u64)?;
    let mut records: Vec<Record> = Vec::new();
    // For every record read so far, the instances it reads items from, to check chains.
    let mut sources: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for _ in 0..count {
        let raw_reader = reader.record()?;
        let raw = raw_reader.rest().to_vec();
        let mut r = raw_reader;
        let id = u32::try_from(r.varint()?).map_err(|_| Invalid("an id is beyond 32 bits"))?;
        if sources.contains_key(&id) {
            return Err(Invalid("an id repeats"));
        }
        let fields = read_fields(&mut r, context, &sources, version)?;
        let mut below_all: Vec<u32> = Vec::new();
        if let Source::Instance(below) = fields.source {
            below_all.push(below);
        }
        for below in fields.inputs.values() {
            if !below_all.contains(below) {
                below_all.push(*below);
            }
        }
        if chain_depth(&below_all, &sources, 0) > MAX_STACK_DEPTH {
            return Err(Invalid("a chain is deeper than allowed"));
        }
        sources.insert(id, below_all);
        let parsed = parse(id, fields, context)?;
        records.push(Record { id, raw, parsed });
    }
    if !reader.is_empty() {
        return Err(Invalid("bytes remain after the last record"));
    }
    Ok(records)
}

fn read_fields(
    r: &mut Reader<'_>,
    context: &Context<'_>,
    sources: &BTreeMap<u32, Vec<u32>>,
    version: u8,
) -> Result<Fields, Invalid> {
    let (allowed_flags, max_options) = if version <= VERSION_3 {
        (1 | FLAG_INPUTS, MAX_ENTRIES_V3)
    } else {
        (1 | FLAG_INPUTS | FLAG_FILLED, MAX_ENTRIES)
    };
    let decoder = identifier(r)?;
    let decoder_version =
        u16::try_from(r.varint()?).map_err(|_| Invalid("a decoder version is beyond 16 bits"))?;
    let ordinal = u32::try_from(r.varint()?)
        .ok()
        .filter(|o| *o >= 1)
        .ok_or(Invalid("an ordinal is outside 1..=2^32-1"))?;
    let name = r.string(0, MAX_NAME_BYTES)?.to_owned();
    if sanitize(&name) != name {
        return Err(Invalid("a name is not in its sanitized form"));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(Invalid("a name is too long"));
    }
    let source = match r.varint()? {
        0 => Source::Capture,
        n => {
            let below = u32::try_from(n.saturating_sub(1))
                .map_err(|_| Invalid("a source is beyond 32 bits"))?;
            if !sources.contains_key(&below) {
                return Err(Invalid("a source is not an earlier record"));
            }
            Source::Instance(below)
        }
    };
    let flags = r.u8()?;
    if flags & !allowed_flags != 0 {
        return Err(Invalid("a reserved bit is set"));
    }
    let mut inputs: BTreeMap<String, u32> = BTreeMap::new();
    if flags & FLAG_INPUTS != 0 {
        let count = r.bounded(MAX_INPUTS)?;
        if count == 0 {
            return Err(Invalid("an inputs block is empty"));
        }
        let mut previous: Option<String> = None;
        for _ in 0..count {
            let role = identifier(r)?;
            if previous.as_ref().is_some_and(|p| *p >= role) {
                return Err(Invalid("input roles are not in ascending order"));
            }
            let below = u32::try_from(r.varint()?.saturating_sub(1))
                .map_err(|_| Invalid("an input is beyond 32 bits"))?;
            if !sources.contains_key(&below) {
                return Err(Invalid("an input is not an earlier record"));
            }
            previous = Some(role.clone());
            inputs.insert(role, below);
        }
    }
    let channel_count = r.bounded(MAX_ROLES)?;
    let mut channels: BTreeMap<String, ChannelRef> = BTreeMap::new();
    let mut previous: Option<String> = None;
    for _ in 0..channel_count {
        let role = identifier(r)?;
        if previous.as_ref().is_some_and(|p| *p >= role) {
            return Err(Invalid("roles are not in ascending order"));
        }
        let channel = read_chref(r, context)?;
        previous = Some(role.clone());
        channels.insert(role, channel);
    }
    let mut filled: BTreeSet<String> = BTreeSet::new();
    if flags & FLAG_FILLED != 0 {
        let count = r.bounded(channel_count)?;
        if count == 0 {
            return Err(Invalid("a filled block is empty"));
        }
        let mut previous: Option<String> = None;
        for _ in 0..count {
            let role = identifier(r)?;
            if previous.as_ref().is_some_and(|p| *p >= role) {
                return Err(Invalid("filled roles are not in ascending order"));
            }
            if !channels.contains_key(&role) {
                return Err(Invalid("a filled role has no channel"));
            }
            previous = Some(role.clone());
            filled.insert(role);
        }
    }
    let option_count = r.bounded(max_options)?;
    let mut options: Vec<(String, Value)> = Vec::new();
    let mut previous: Option<String> = None;
    for _ in 0..option_count {
        let option = identifier(r)?;
        if previous.as_ref().is_some_and(|p| *p >= option) {
            return Err(Invalid("options are not in ascending order"));
        }
        let value = read_value(r, version)?;
        previous = Some(option.clone());
        options.push((option, value));
    }
    let mut generator_reader = r.record()?;
    let generator_count = generator_reader.bounded(MAX_ENTRIES_V3)?;
    let mut generator: BTreeMap<String, i64> = BTreeMap::new();
    let mut previous: Option<String> = None;
    for _ in 0..generator_count {
        let option = identifier(&mut generator_reader)?;
        if previous.as_ref().is_some_and(|p| *p >= option) {
            return Err(Invalid("generator options are not in ascending order"));
        }
        match read_value(&mut generator_reader, VERSION_3)? {
            Value::Integer(v) => {
                generator.insert(option.clone(), v);
            }
            _ => return Err(Invalid("a generator option is not a number")),
        }
        previous = Some(option);
    }
    if !generator_reader.is_empty() || !r.is_empty() {
        return Err(Invalid("bytes remain in a record"));
    }
    Ok(Fields {
        decoder,
        decoder_version,
        ordinal,
        name,
        source,
        flags,
        inputs,
        channels,
        filled,
        options,
        generator,
    })
}

/// The setup of a record of a decoder this version knows; `None` for another decoder.
fn parse(id: u32, fields: Fields, context: &Context<'_>) -> Result<Option<Parsed>, Invalid> {
    let Some(descriptor) = context
        .registry
        .get(&fields.decoder)
        .filter(|d| fields.decoder_version <= d.version)
    else {
        return Ok(None);
    };
    let mut setup = Setup::new(id, &fields.decoder);
    setup.ordinal = fields.ordinal;
    setup.name = fields.name;
    setup.source = fields.source;
    for role in fields.inputs.keys() {
        if !descriptor.has_input_role(role) {
            return Err(Invalid("an input role is unknown to its decoder"));
        }
    }
    setup.inputs = fields.inputs;
    setup.lane_visible = fields.flags & 1 != 0;
    setup.generator = fields.generator;
    for role in fields.channels.keys() {
        if !descriptor.reads_role(role) {
            return Err(Invalid("a role is unknown to its decoder"));
        }
    }
    for bus in descriptor.buses {
        let assigned = (0..bus.max)
            .filter(|line| fields.channels.contains_key(&bus.line_role(*line)))
            .count();
        let length = (0..bus.max)
            .take_while(|line| fields.channels.contains_key(&bus.line_role(*line)))
            .count();
        if assigned != length {
            return Err(Invalid("the lines of a bus have a gap"));
        }
    }
    if let Some(free) = descriptor.free_inputs() {
        let mut lines: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
        for role in fields.channels.keys() {
            if let Some((name, line)) = descriptor.free_line(role) {
                lines.entry(name).or_default().push(line);
            }
        }
        let mut total: usize = 0;
        for assigned in lines.values() {
            // The roles are in ascending text order, so `a.10` comes before `a.2`: compare as a set.
            let count = assigned.len();
            if (0..count).any(|line| u8::try_from(line).map_or(true, |l| !assigned.contains(&l))) {
                return Err(Invalid("the lines of a free input have a gap"));
            }
            total = total.saturating_add(count);
        }
        if total > usize::from(free.max_lines) {
            return Err(Invalid("too many free input lines"));
        }
    }
    setup.channels = fields.channels;
    setup.filled = fields.filled;
    let mut skipped = 0;
    for (option, value) in fields.options {
        match fits(descriptor, &option, &value) {
            None => skipped = usize::saturating_add(skipped, 1),
            // A text the decoder refuses stays in the raw record, as an option it does not know.
            Some(true)
                if matches!(&value, Value::Text(text)
                    if !descriptor.check_text(&setup, &option, text, crate::descriptor::TextCheck::Kept).is_empty()) =>
            {
                skipped = usize::saturating_add(skipped, 1);
            }
            Some(true) => {
                setup.options.insert(option, value);
            }
            Some(false) => {
                return Err(Invalid("an option value is outside its range or type"));
            }
        }
    }
    Ok(Some(Parsed {
        setup,
        decoder_version: fields.decoder_version,
        skipped_options: skipped,
    }))
}

/// The decoder and the ordinal of a record, read again from its raw content.
fn decoder_and_ordinal(raw: &[u8]) -> Result<(String, u32), Invalid> {
    let mut r = Reader::new(raw);
    r.varint()?;
    let decoder = identifier(&mut r)?;
    r.varint()?;
    let ordinal = u32::try_from(r.varint()?).map_err(|_| Invalid("an ordinal"))?;
    Ok((decoder, ordinal))
}

/// The decoder id and the ordinal of a record's content (as [`encode_instance`] writes it or as it
/// was read), or `None` if the content does not start as a record does.
#[must_use]
pub fn record_identity(raw: &[u8]) -> Option<(String, u32)> {
    decoder_and_ordinal(raw).ok()
}

/// Ordinals are unique per decoder and below the decoder's next ordinal.
fn check_ordinals(records: &[Record], next: &BTreeMap<String, u32>) -> Result<(), Invalid> {
    let mut seen: BTreeSet<(String, u32)> = BTreeSet::new();
    for record in records {
        let (decoder, ordinal) = decoder_and_ordinal(&record.raw)?;
        if next.get(&decoder).is_none_or(|n| ordinal >= *n) {
            return Err(Invalid(
                "an ordinal is not below the next ordinal of its decoder",
            ));
        }
        if !seen.insert((decoder, ordinal)) {
            return Err(Invalid("an ordinal repeats"));
        }
    }
    Ok(())
}

/// The virtual references of a record: `(role, instance, channel)`, in role order.
fn virtual_refs(raw: &[u8], context: &Context<'_>) -> Result<Vec<(String, u32, u8)>, Invalid> {
    // The roles of an unknown decoder are read from the raw record, which was checked already.
    let mut r = Reader::new(raw);
    r.varint()?;
    identifier(&mut r)?;
    r.varint()?;
    r.varint()?;
    r.string(0, MAX_NAME_BYTES)?;
    r.varint()?;
    let flags = r.u8()?;
    if flags & FLAG_INPUTS != 0 {
        let count = r.bounded(MAX_INPUTS)?;
        for _ in 0..count {
            identifier(&mut r)?;
            r.varint()?;
        }
    }
    let count = r.bounded(MAX_ROLES)?;
    let mut refs = Vec::new();
    for _ in 0..count {
        let role = identifier(&mut r)?;
        if let ChannelRef::Virtual { instance, channel } = read_chref(&mut r, context)? {
            refs.push((role, instance, channel));
        }
    }
    Ok(refs)
}

/// Checks the virtual references and leaves unassigned those that name an undeclared channel,
/// close a cycle or make a chain too deep, in record order then role order (the later reference
/// loses). Returns the instances concerned with the reason, once per instance.
fn resolve(
    records: &mut [Record],
    context: &Context<'_>,
) -> Result<Vec<(InstanceId, &'static str)>, Invalid> {
    let ids: Vec<u32> = records.iter().map(|r| r.id).collect();
    // The fixed edges: item sources and inputs (always earlier records), and the references of
    // records of unknown decoders, which are kept as they are.
    let mut edges: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut pending: Vec<(usize, String, u32, u8)> = Vec::new();
    for (index, record) in records.iter().enumerate() {
        let entry = edges.entry(record.id).or_default();
        let refs = virtual_refs(&record.raw, context)?;
        for (_, instance, _) in &refs {
            if !ids.contains(instance) {
                return Err(Invalid("a virtual reference names no record"));
            }
            if *instance == record.id {
                return Err(Invalid("a record refers to its own channels"));
            }
        }
        match &record.parsed {
            Some(parsed) => {
                if let Source::Instance(below) = parsed.setup.source {
                    entry.insert(below);
                }
                entry.extend(parsed.setup.inputs.values().copied());
                pending.extend(
                    refs.into_iter()
                        .map(|(role, instance, channel)| (index, role, instance, channel)),
                );
            }
            // The item source of an unknown record is an earlier record: it cannot close a
            // cycle.
            None => entry.extend(refs.iter().map(|(_, instance, _)| *instance)),
        }
    }
    let mut unassigned: Vec<(InstanceId, &'static str)> = Vec::new();
    for (index, role, instance, channel) in pending {
        let Some(id) = records.get(index).map(|r| r.id) else {
            continue;
        };
        let raw = records_raw(records, instance)?;
        let declared = context
            .registry
            .get(&decoder_and_ordinal(&raw)?.0)
            .map(|d| {
                let published = records
                    .iter()
                    .find(|r| r.id == instance)
                    .and_then(|r| r.parsed.as_ref())
                    .map_or(d.virtual_channels.len(), |p| d.published(&p.setup).len());
                usize::from(channel) < published
            });
        let reason = if declared == Some(false) {
            Some(error::VIRTUAL_CHANNEL_UNKNOWN)
        } else {
            let entry = edges.entry(id).or_default();
            let added = entry.insert(instance);
            if reaches(&edges, instance, id) {
                if added {
                    edges.entry(id).or_default().remove(&instance);
                }
                Some(error::STACK_CYCLE)
            } else if longest_chain(&edges) > MAX_STACK_DEPTH {
                if added {
                    edges.entry(id).or_default().remove(&instance);
                }
                Some(error::STACK_TOO_DEEP)
            } else {
                None
            }
        };
        if let Some(code) = reason {
            if let Some(parsed) = records.get_mut(index).and_then(|r| r.parsed.as_mut()) {
                parsed.setup.channels.remove(&role);
            }
            if !unassigned.contains(&(id, code)) {
                unassigned.push((id, code));
            }
        }
    }
    Ok(unassigned)
}

/// The raw content of the record `id`.
fn records_raw(records: &[Record], id: u32) -> Result<Vec<u8>, Invalid> {
    records
        .iter()
        .find(|r| r.id == id)
        .map(|r| r.raw.clone())
        .ok_or(Invalid("a virtual reference names no record"))
}

/// Whether `to` is reachable from `from` along the edges (an instance to the ones it reads).
fn reaches(edges: &BTreeMap<u32, BTreeSet<u32>>, from: u32, to: u32) -> bool {
    let mut stack = vec![from];
    let mut seen = BTreeSet::new();
    while let Some(at) = stack.pop() {
        if at == to {
            return true;
        }
        if seen.insert(at) {
            if let Some(next) = edges.get(&at) {
                stack.extend(next.iter().copied());
            }
        }
    }
    false
}

/// The most instances on one chain of the (acyclic) graph.
fn longest_chain(edges: &BTreeMap<u32, BTreeSet<u32>>) -> usize {
    fn height(edges: &BTreeMap<u32, BTreeSet<u32>>, at: u32, depth: usize) -> usize {
        if depth > MAX_INSTANCES {
            return depth;
        }
        edges.get(&at).map_or(1, |next| {
            next.iter()
                .map(|n| height(edges, *n, depth.saturating_add(1)))
                .max()
                .unwrap_or(0)
                .saturating_add(1)
        })
    }
    edges
        .keys()
        .map(|id| height(edges, *id, 0))
        .max()
        .unwrap_or(0)
}

/// The depth of a chain that starts with a record reading `below`: itself plus the longest chain below.
fn chain_depth(below: &[u32], sources: &BTreeMap<u32, Vec<u32>>, depth: usize) -> usize {
    if depth > MAX_INSTANCES {
        return depth;
    }
    let longest = below
        .iter()
        .map(|id| {
            sources.get(id).map_or(0, |lower| {
                chain_depth(lower, sources, depth.saturating_add(1))
            })
        })
        .max()
        .unwrap_or(0);
    if below.is_empty() {
        1
    } else {
        longest.max(1).saturating_add(1)
    }
}
