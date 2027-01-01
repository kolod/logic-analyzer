//! What the user chooses for one decoder instance, and the rules a choice must obey
//! (`data-model.md`, "Decoder setup").

use std::collections::{BTreeMap, BTreeSet};

use la_core::Error;

use crate::ChannelRef;
use crate::descriptor::{Descriptor, Input, OptionKind, TextCheck, split_free_line, split_line};
use crate::error;
use crate::registry::Registry;
use crate::text::{is_clean_text, sanitize};

/// The most decoder instances in one capture.
pub const MAX_INSTANCES: usize = 8;
/// The most instances in one chain of stacked decoders.
pub const MAX_STACK_DEPTH: usize = 4;
/// The longest instance name, in characters.
pub const MAX_NAME_CHARS: usize = 64;

/// The id of a decoder instance, unique in a session and never reused.
pub type InstanceId = u32;

/// Where an instance reads from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The channels of the capture.
    Capture,
    /// The output items of another instance.
    Instance(InstanceId),
}

/// The value of an option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// The id of one choice.
    Choice(String),
    /// A whole number.
    Integer(i64),
    /// A switch.
    Boolean(bool),
    /// A text (decoder API 2.2).
    Text(String),
}

/// The choices for one instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    /// The instance id.
    pub instance: InstanceId,
    /// The id of the decoder.
    pub decoder: String,
    /// The instance name (empty means the localized default of the decoder).
    pub name: String,
    /// Where it reads from (a decoder with a single item input; `Capture` for the others).
    pub source: Source,
    /// The instances a decoder with several item inputs reads, by role (decoder API 1.4); empty for
    /// every other decoder.
    pub inputs: BTreeMap<String, InstanceId>,
    /// The channel of each signal role and bus line (`d0`, `d1`, ...); a role without an entry has
    /// no channel (decoder API 2.0: a physical channel, a constant level or a channel another
    /// instance publishes).
    pub channels: BTreeMap<String, ChannelRef>,
    /// The number of the instance among the instances of the same decoder in the capture, from 1,
    /// never reused; it names the channels the instance publishes (`pcf8574_1.P0`).
    pub ordinal: u32,
    /// The value of each option; a missing option takes its default.
    pub options: BTreeMap<String, Value>,
    /// Whether the lane is shown.
    pub lane_visible: bool,
    /// The options of the generator of the decoder, kept with the instance.
    pub generator: BTreeMap<String, i64>,
    /// The roles filled by a preset or by a name (decoder API 2.1), not by the user. Only the roles
    /// that also have a channel count: see [`Setup::is_filled`].
    pub filled: BTreeSet<String>,
}

impl Setup {
    /// A setup of `decoder` reading the capture, with nothing chosen yet.
    #[must_use]
    pub fn new(instance: InstanceId, decoder: impl Into<String>) -> Self {
        Self {
            instance,
            decoder: decoder.into(),
            name: String::new(),
            source: Source::Capture,
            inputs: BTreeMap::new(),
            channels: BTreeMap::new(),
            ordinal: 1,
            options: BTreeMap::new(),
            lane_visible: true,
            generator: BTreeMap::new(),
            filled: BTreeSet::new(),
        }
    }

    /// Whether `role` has a channel that a preset or a name filled (not the user).
    #[must_use]
    pub fn is_filled(&self, role: &str) -> bool {
        self.channels.contains_key(role) && self.filled.contains(role)
    }

    /// The roles that have a channel a preset or a name filled, in ascending order.
    pub fn filled_roles(&self) -> impl Iterator<Item = &String> {
        self.filled
            .iter()
            .filter(|role| self.channels.contains_key(role.as_str()))
    }

    /// The instances this one reads: the `source` instance, the instances of `inputs` in role order,
    /// then the instances whose channels it reads in role order, each once; empty for a decoder that
    /// reads only physical channels and constants.
    #[must_use]
    pub fn below(&self) -> Vec<InstanceId> {
        let mut found: Vec<InstanceId> = Vec::new();
        let source = match self.source {
            Source::Instance(id) => Some(id),
            Source::Capture => None,
        };
        let channels = self.channels.values().filter_map(|c| c.instance());
        for id in source
            .into_iter()
            .chain(self.inputs.values().copied())
            .chain(channels)
        {
            if !found.contains(&id) {
                found.push(id);
            }
        }
        found
    }

    /// The physical channel of a role; `None` when the role has no channel or reads a constant
    /// level or a channel another instance publishes (generators write physical channels only).
    #[must_use]
    pub fn physical(&self, role: &str) -> Option<u8> {
        self.channels.get(role).and_then(|c| c.physical())
    }

    /// The value of an option: the chosen one, or the default of the descriptor.
    #[must_use]
    pub fn option_value(&self, descriptor: &Descriptor, id: &str) -> Option<Value> {
        let spec = descriptor.option(id)?;
        if let Some(value) = self.options.get(id) {
            return Some(value.clone());
        }
        Some(match spec.kind {
            OptionKind::Choice { default, .. } => Value::Choice(default.to_owned()),
            OptionKind::Integer { default, .. } => Value::Integer(default),
            OptionKind::Boolean { default } => Value::Boolean(default),
            OptionKind::Text { .. } => Value::Text(String::new()),
        })
    }

    /// Checks the setup against the descriptor, the capture and the other instances.
    ///
    /// `others` are the setups of the other instances of the capture (an entry with the same
    /// instance id is ignored, so the old version of this setup may be left in); `channels` is the
    /// number of channels of the capture (or of the device before a capture exists).
    ///
    /// # Errors
    ///
    /// The first rule that is broken, with a code of the `decoder` domain; the detail names the
    /// setting (`name`, `source`, `channels.<role>`, `options.<id>`).
    pub fn validate(
        &self,
        registry: &Registry,
        others: &[Setup],
        channels: u8,
    ) -> Result<(), Error> {
        self.check(registry, others, channels, true)
    }

    /// Like [`Setup::validate`] but a required channel that is not chosen yet is not an error:
    /// the setup of an instance is built step by step, and everything that is there must be right.
    ///
    /// # Errors
    ///
    /// As [`Setup::validate`], except for a missing required channel.
    pub fn validate_partial(
        &self,
        registry: &Registry,
        others: &[Setup],
        channels: u8,
    ) -> Result<(), Error> {
        self.check(registry, others, channels, false)
    }

    fn check(
        &self,
        registry: &Registry,
        others: &[Setup],
        channels: u8,
        complete: bool,
    ) -> Result<(), Error> {
        let others: Vec<&Setup> = others
            .iter()
            .filter(|o| o.instance != self.instance)
            .collect();
        if others.len() >= MAX_INSTANCES {
            return Err(error::too_many_instances(format!(
                "{MAX_INSTANCES} instances already exist"
            )));
        }
        let Some(descriptor) = registry.get(&self.decoder) else {
            return Err(refused("decoder", "unknown decoder"));
        };
        if sanitize(&self.name).chars().count() > MAX_NAME_CHARS {
            return Err(refused("name", "longer than the limit"));
        }
        self.validate_channels(registry, descriptor, &others, channels, complete)?;
        self.validate_buses(descriptor, complete)?;
        self.validate_options(descriptor)?;
        self.validate_source(registry, descriptor, &others, complete)
    }

    fn validate_channels(
        &self,
        registry: &Registry,
        descriptor: &Descriptor,
        others: &[&Setup],
        channels: u8,
        complete: bool,
    ) -> Result<(), Error> {
        for (role, channel) in &self.channels {
            let setting = format!("channels.{role}");
            if !descriptor.reads_role(role) {
                let beyond = split_line(role)
                    .is_some_and(|(prefix, _)| descriptor.bus(prefix).is_some())
                    || descriptor.free_inputs().is_some_and(|free| {
                        split_free_line(role).is_some_and(|(name, _)| (free.accepts)(name))
                    });
                return Err(if beyond {
                    error::bus_size(format!("{setting}: beyond the last line of the bus"))
                } else {
                    refused(&setting, "unknown signal")
                });
            }
            match *channel {
                ChannelRef::Physical(index) if index >= channels => {
                    return Err(refused(&setting, "the channel does not exist"));
                }
                ChannelRef::Physical(_) | ChannelRef::Constant(_) => {}
                ChannelRef::Virtual { instance, channel } => {
                    if instance == self.instance {
                        return Err(error::stack_cycle(format!(
                            "{setting}: an instance cannot read its own channels"
                        )));
                    }
                    let declared = others
                        .iter()
                        .find(|o| o.instance == instance)
                        .and_then(|o| Some((registry.get(&o.decoder)?, *o)))
                        .is_some_and(|(d, o)| usize::from(channel) < d.published(o).len());
                    if !declared {
                        return Err(error::virtual_channel_unknown(format!(
                            "{setting}: instance {instance} publishes no channel {channel}"
                        )));
                    }
                }
            }
        }
        // A channel is read by one role, except constants and signals that may share.
        for (role, channel) in &self.channels {
            if matches!(channel, ChannelRef::Constant(_)) {
                continue;
            }
            let may_share = |r: &str| descriptor.signal(r).is_some_and(|s| s.may_share);
            let shared = self.channels.iter().any(|(other, c)| {
                other != role && c == channel && !(may_share(role) && may_share(other))
            });
            if shared {
                return Err(refused(
                    &format!("channels.{role}"),
                    "the channel is used by another signal",
                ));
            }
        }
        if complete {
            if let Some(signal) = descriptor
                .signals
                .iter()
                .find(|s| s.required && !self.channels.contains_key(s.role))
            {
                return Err(refused(
                    &format!("channels.{}", signal.role),
                    "a channel is required",
                ));
            }
        }
        // Every free input the texts name has a channel on each line they need (decoder API 2.2).
        if complete {
            for input in descriptor.inputs_of(self) {
                if let Some(line) = (0..input.lines)
                    .find(|l| !self.channels.contains_key(&format!("{}.{l}", input.name)))
                {
                    return Err(refused(
                        &format!("channels.{}.{line}", input.name),
                        "a channel is required",
                    ));
                }
            }
        }
        if complete
            && !descriptor.needs_one_of.is_empty()
            && !descriptor
                .needs_one_of
                .iter()
                .any(|role| self.channels.contains_key(*role))
        {
            let first = descriptor.needs_one_of.first().copied().unwrap_or("");
            return Err(refused(
                &format!("channels.{first}"),
                "a channel is required for at least one of the roles",
            ));
        }
        Ok(())
    }

    /// The lines of each bus are assigned from line 0 with no gap; a complete setup has at least
    /// `min` of them.
    fn validate_buses(&self, descriptor: &Descriptor, complete: bool) -> Result<(), Error> {
        for bus in descriptor.buses {
            let assigned = (0..bus.max)
                .filter(|line| self.channels.contains_key(&bus.line_role(*line)))
                .count();
            let length = (0..bus.max)
                .take_while(|line| self.channels.contains_key(&bus.line_role(*line)))
                .count();
            if assigned != length {
                return Err(error::bus_size(format!(
                    "channels.{}: line {length} is not assigned but a later line is",
                    bus.line_role(u8::try_from(length).unwrap_or(u8::MAX))
                )));
            }
            if complete && length < usize::from(bus.min) {
                return Err(error::bus_size(format!(
                    "channels.{}: the bus needs at least {} lines, {length} are assigned",
                    bus.line_role(0),
                    bus.min
                )));
            }
        }
        self.validate_free_inputs(descriptor)
    }

    /// The lines of each free input are assigned from line 0 with no gap, and there are at most
    /// `max_lines` of them in all (decoder API 2.2).
    fn validate_free_inputs(&self, descriptor: &Descriptor) -> Result<(), Error> {
        let Some(free) = descriptor.free_inputs() else {
            return Ok(());
        };
        let mut lines: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
        for role in self.channels.keys() {
            if let Some((name, line)) = descriptor.free_line(role) {
                lines.entry(name).or_default().push(line);
            }
        }
        let mut total: usize = 0;
        for (name, mut assigned) in lines {
            assigned.sort_unstable();
            let gap = assigned
                .iter()
                .zip(0u8..)
                .find(|(line, expected)| **line != *expected)
                .map(|(_, expected)| expected);
            if let Some(missing) = gap {
                return Err(error::bus_size(format!(
                    "channels.{name}.{missing}: the line is not assigned but a later line is"
                )));
            }
            total = total.saturating_add(assigned.len());
        }
        if total > usize::from(free.max_lines) {
            return Err(error::bus_size(format!(
                "channels: {total} input lines, at most {}",
                free.max_lines
            )));
        }
        Ok(())
    }

    fn validate_options(&self, descriptor: &Descriptor) -> Result<(), Error> {
        for (id, value) in &self.options {
            let setting = format!("options.{id}");
            let Some(spec) = descriptor.option(id) else {
                return Err(refused(&setting, "unknown option"));
            };
            let fits = match (spec.kind, value) {
                (OptionKind::Choice { choices, .. }, Value::Choice(v)) => {
                    choices.iter().any(|(id, _)| *id == v)
                }
                (OptionKind::Integer { min, max, .. }, Value::Integer(v)) => *v >= min && *v <= max,
                (OptionKind::Boolean { .. }, Value::Boolean(_)) => true,
                (OptionKind::Text { max_bytes, .. }, Value::Text(v)) => {
                    u32::try_from(v.len()).is_ok_and(|len| len <= max_bytes)
                }
                _ => false,
            };
            if !fits {
                return Err(refused(
                    &setting,
                    "the value is of the wrong type or out of range",
                ));
            }
            if let (OptionKind::Text { multiline, .. }, Value::Text(text)) = (spec.kind, value) {
                if !is_clean_text(text, multiline) {
                    return Err(refused(&setting, "the text holds a control character"));
                }
                let issues = descriptor.check_text(self, id, text, TextCheck::Kept);
                if !issues.is_empty() {
                    return Err(error::text_invalid(format!(
                        "{setting}: {} issues",
                        issues.len()
                    )));
                }
            }
        }
        Ok(())
    }

    fn validate_source(
        &self,
        registry: &Registry,
        descriptor: &Descriptor,
        others: &[&Setup],
        complete: bool,
    ) -> Result<(), Error> {
        let find = |id: InstanceId| others.iter().copied().find(|o| o.instance == id);
        let produces = |lower: &Setup, kind: &str| {
            registry
                .get(&lower.decoder)
                .is_some_and(|d| d.outputs.contains(&kind))
        };
        match (descriptor.input, self.source) {
            (Input::Signals, Source::Capture) => self.no_inputs()?,
            (Input::Signals, Source::Instance(_)) => {
                return Err(error::stack_incompatible(
                    "source: this decoder reads channels, not another decoder",
                ));
            }
            (Input::Items(_), Source::Capture) => {
                return Err(error::stack_incompatible(
                    "source: this decoder reads another decoder, not channels",
                ));
            }
            (Input::Items(kind), Source::Instance(first)) => {
                self.no_inputs()?;
                if first == self.instance {
                    return Err(error::stack_cycle("source: an instance cannot read itself"));
                }
                let Some(lower) = find(first) else {
                    return Err(refused("source", "the instance does not exist"));
                };
                if !produces(lower, kind) {
                    return Err(error::stack_incompatible(format!(
                        "source: instance {first} does not produce `{kind}`"
                    )));
                }
            }
            (Input::ItemRoles { .. }, Source::Instance(_)) => {
                return Err(error::stack_incompatible(
                    "source: this decoder reads its inputs, not a single source",
                ));
            }
            (Input::ItemRoles { kind, roles }, Source::Capture) => {
                for (role, id) in &self.inputs {
                    let setting = format!("inputs.{role}");
                    if !descriptor.has_input_role(role) {
                        return Err(refused(&setting, "unknown input"));
                    }
                    if *id == self.instance {
                        return Err(error::stack_cycle(format!(
                            "{setting}: an instance cannot read itself"
                        )));
                    }
                    let Some(lower) = find(*id) else {
                        return Err(refused(&setting, "the instance does not exist"));
                    };
                    if !produces(lower, kind) {
                        return Err(error::stack_incompatible(format!(
                            "{setting}: instance {id} does not produce `{kind}`"
                        )));
                    }
                }
                if complete && self.inputs.is_empty() {
                    let first = roles.first().map_or("", |r| r.role);
                    return Err(refused(
                        &format!("inputs.{first}"),
                        "an input is required for at least one of the roles",
                    ));
                }
            }
        }
        // Walk down every branch: reaching this instance again is a cycle; the longest chain, with
        // the ones stacked above this instance, is at most `MAX_STACK_DEPTH` deep.
        let below = height_below(self.instance, self, &find, others.len(), 0)?;
        let above = height_above(self.instance, others, 0);
        let total = below.saturating_add(1).saturating_add(above);
        if total > MAX_STACK_DEPTH {
            return Err(error::stack_too_deep(format!(
                "source: the chain would have {total} instances, at most {MAX_STACK_DEPTH}"
            )));
        }
        Ok(())
    }

    fn no_inputs(&self) -> Result<(), Error> {
        if self.inputs.is_empty() {
            Ok(())
        } else {
            Err(error::stack_incompatible(
                "inputs: this decoder has no input roles",
            ))
        }
    }
}

/// How many instances lie below `setup` along the longest branch (0 when it reads none); reaching
/// `start` again is a cycle.
fn height_below<'a>(
    start: InstanceId,
    setup: &Setup,
    find: &dyn Fn(InstanceId) -> Option<&'a Setup>,
    limit: usize,
    depth: usize,
) -> Result<usize, Error> {
    let mut longest = 0;
    for id in setup.below() {
        if id == start {
            return Err(error::stack_cycle("source: the choice closes a cycle"));
        }
        if depth > limit {
            return Err(error::stack_cycle("source: the chain loops"));
        }
        let Some(lower) = find(id) else { continue };
        let height = height_below(start, lower, find, limit, depth.saturating_add(1))?;
        longest = longest.max(height.saturating_add(1));
    }
    Ok(longest)
}

/// How many instances are stacked above `id` along the longest chain (0 when none).
fn height_above(id: InstanceId, others: &[&Setup], depth: usize) -> usize {
    if depth > MAX_INSTANCES {
        return 0;
    }
    others
        .iter()
        .filter(|o| o.below().contains(&id))
        .map(|o| height_above(o.instance, others, depth.saturating_add(1)).saturating_add(1))
        .max()
        .unwrap_or(0)
}

fn refused(setting: &str, why: &str) -> Error {
    error::invalid_setup(format!("{setting}: {why}"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::descriptor::{Dynamic, FreeInputs, OptionSpec, Signal, TextIssue};
    use crate::testing::HEALTHY;

    static TEXT_OPTIONS: [OptionSpec; 2] = [
        OptionSpec {
            id: "formulas",
            label: "decoder-sample-clocked-bits-name",
            kind: OptionKind::Text {
                max_bytes: 32,
                multiline: true,
            },
        },
        OptionSpec {
            id: "title",
            label: "decoder-sample-clocked-bits-name",
            kind: OptionKind::Text {
                max_bytes: 32,
                multiline: false,
            },
        },
    ];

    /// Refuses every text that holds `bad`.
    fn check(_: &Setup, _: &str, text: &str, _: TextCheck) -> Vec<TextIssue> {
        if text.contains("bad") {
            vec![TextIssue {
                line: 1,
                column: 1,
                length: 3,
                key: "decoder-sample-clocked-bits-name",
                args: Vec::new(),
            }]
        } else {
            Vec::new()
        }
    }

    /// The words of `formulas`, upper-cased.
    fn channels_of(setup: &Setup) -> Vec<String> {
        match setup.options.get("formulas") {
            Some(Value::Text(text)) => text.split_whitespace().map(str::to_uppercase).collect(),
            _ => Vec::new(),
        }
    }

    fn lowercase(name: &str) -> bool {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase())
    }

    static DYNAMIC: Dynamic = Dynamic {
        check_text: Some(check),
        channels_of: Some(channels_of),
        free_inputs: Some(FreeInputs {
            max_lines: 4,
            accepts: lowercase,
        }),
        inputs_of: None,
        rename_input: None,
    };

    static FREE: Descriptor = Descriptor {
        id: "test.free",
        signals: &[],
        options: &TEXT_OPTIONS,
        dynamic: Some(&DYNAMIC),
        ..HEALTHY
    };

    static READ: [Signal; 1] = [Signal {
        role: "line",
        label: "decoder-sample-clocked-bits-signal-clock",
        required: false,
        may_share: false,
        names: &[],
    }];

    static READER: Descriptor = Descriptor {
        id: "test.reader",
        signals: &READ,
        ..HEALTHY
    };

    fn registry() -> Registry {
        let mut registry = Registry::new();
        registry.register(&FREE).unwrap();
        registry.register(&READER).unwrap();
        registry
    }

    fn free() -> Setup {
        Setup::new(1, "test.free")
    }

    fn with_text(option: &str, text: &str) -> Setup {
        let mut setup = free();
        setup
            .options
            .insert(option.into(), Value::Text(text.into()));
        setup
    }

    fn with_roles(roles: &[&str]) -> Setup {
        let mut setup = free();
        for (index, role) in roles.iter().enumerate() {
            let channel = u8::try_from(index).unwrap();
            setup
                .channels
                .insert((*role).into(), ChannelRef::Physical(channel));
        }
        setup
    }

    fn code(setup: &Setup, others: &[Setup]) -> Option<&'static str> {
        setup
            .validate_partial(&registry(), others, 16)
            .err()
            .map(|e| e.code())
    }

    #[test]
    fn a_text_option_is_empty_by_default() {
        assert_eq!(
            free().option_value(&FREE, "formulas"),
            Some(Value::Text(String::new()))
        );
    }

    #[test]
    fn a_text_is_refused_above_its_bytes() {
        assert_eq!(code(&with_text("formulas", &"a".repeat(32)), &[]), None);
        assert_eq!(
            code(&with_text("formulas", &"a".repeat(33)), &[]),
            Some(error::INVALID_SETUP)
        );
        // Bytes, not characters: 16 letters of 2 bytes fit, 11 letters of 3 bytes do not.
        assert_eq!(code(&with_text("formulas", &"я".repeat(16)), &[]), None);
        assert_eq!(
            code(&with_text("formulas", &"ア".repeat(11)), &[]),
            Some(error::INVALID_SETUP)
        );
    }

    #[test]
    fn line_ends_and_tabs_are_kept_only_in_a_multiline_text() {
        assert_eq!(code(&with_text("formulas", "a\n\tb\n"), &[]), None);
        assert_eq!(
            code(&with_text("title", "a\nb"), &[]),
            Some(error::INVALID_SETUP)
        );
        assert_eq!(
            code(&with_text("title", "a\tb"), &[]),
            Some(error::INVALID_SETUP)
        );
        for control in ["\r", "\u{0}", "\u{1b}", "\u{202e}", "\u{200b}"] {
            assert_eq!(
                code(&with_text("formulas", &format!("a{control}b")), &[]),
                Some(error::INVALID_SETUP),
                "{control:?}"
            );
        }
    }

    #[test]
    fn a_text_with_issues_is_refused_with_text_invalid() {
        assert_eq!(code(&with_text("formulas", "good"), &[]), None);
        assert_eq!(
            code(&with_text("formulas", "a bad one"), &[]),
            Some(error::TEXT_INVALID)
        );
        assert_eq!(
            code(&with_text("title", "bad"), &[]),
            Some(error::TEXT_INVALID)
        );
    }

    #[test]
    fn a_text_value_for_another_kind_is_refused() {
        let mut setup = free();
        setup.options.insert("formulas".into(), Value::Integer(1));
        assert_eq!(code(&setup, &[]), Some(error::INVALID_SETUP));
    }

    #[test]
    fn free_input_roles_are_accepted_when_the_decoder_accepts_the_name() {
        assert_eq!(code(&with_roles(&["a.0", "a.1", "b.0"]), &[]), None);
        for role in ["A.0", "a", "a.", ".0", "a.01", "a.x", "a0"] {
            assert_eq!(
                code(&with_roles(&[role]), &[]),
                Some(error::INVALID_SETUP),
                "{role}"
            );
        }
        assert_eq!(
            code(&with_roles(&["a.32"]), &[]),
            Some(error::BUS_SIZE),
            "a line beyond 31"
        );
    }

    #[test]
    fn a_gap_in_the_lines_of_a_free_input_is_refused() {
        assert_eq!(
            code(&with_roles(&["a.0", "a.2"]), &[]),
            Some(error::BUS_SIZE)
        );
        assert_eq!(code(&with_roles(&["a.1"]), &[]), Some(error::BUS_SIZE));
        // Roles sort as text (`a.10` before `a.2`): the check does not depend on it.
        let lines: Vec<String> = (0..4).map(|l| format!("a.{l}")).collect();
        let roles: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!(code(&with_roles(&roles), &[]), None);
    }

    #[test]
    fn more_free_lines_than_the_decoder_allows_are_refused() {
        assert_eq!(code(&with_roles(&["a.0", "a.1", "b.0", "c.0"]), &[]), None);
        assert_eq!(
            code(&with_roles(&["a.0", "a.1", "b.0", "c.0", "d.0"]), &[]),
            Some(error::BUS_SIZE)
        );
    }

    #[test]
    fn a_virtual_channel_is_checked_against_what_the_other_instance_publishes() {
        let publisher = with_text("formulas", "cs we");
        let mut reader = Setup::new(2, "test.reader");
        for (channel, expected) in [
            (0, None),
            (1, None),
            (2, Some(error::VIRTUAL_CHANNEL_UNKNOWN)),
        ] {
            reader.channels.insert(
                "line".into(),
                ChannelRef::Virtual {
                    instance: 1,
                    channel,
                },
            );
            assert_eq!(
                code(&reader, std::slice::from_ref(&publisher)),
                expected,
                "channel {channel}"
            );
        }
        // With one name less, channel 1 is no longer published.
        let publisher = with_text("formulas", "cs");
        reader.channels.insert(
            "line".into(),
            ChannelRef::Virtual {
                instance: 1,
                channel: 1,
            },
        );
        assert_eq!(
            code(&reader, std::slice::from_ref(&publisher)),
            Some(error::VIRTUAL_CHANNEL_UNKNOWN)
        );
    }
}
