//! What the user chooses for one decoder instance, and the rules a choice must obey
//! (`data-model.md`, "Decoder setup").

use std::collections::BTreeMap;

use la_core::Error;

use crate::descriptor::{Descriptor, Input, OptionKind};
use crate::error;
use crate::registry::Registry;
use crate::text::sanitize;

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
    /// The channel of each signal role; a role without an entry has no channel.
    pub channels: BTreeMap<String, u8>,
    /// The value of each option; a missing option takes its default.
    pub options: BTreeMap<String, Value>,
    /// Whether the lane is shown.
    pub lane_visible: bool,
    /// The options of the generator of the decoder, kept with the instance.
    pub generator: BTreeMap<String, i64>,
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
            options: BTreeMap::new(),
            lane_visible: true,
            generator: BTreeMap::new(),
        }
    }

    /// The instances this one reads: the `source` instance, or the distinct instances of `inputs` in
    /// role order; empty for a decoder that reads the capture.
    #[must_use]
    pub fn below(&self) -> Vec<InstanceId> {
        let mut found: Vec<InstanceId> = Vec::new();
        if let Source::Instance(id) = self.source {
            found.push(id);
        }
        for id in self.inputs.values() {
            if !found.contains(id) {
                found.push(*id);
            }
        }
        found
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
        self.validate_channels(descriptor, channels, complete)?;
        self.validate_options(descriptor)?;
        self.validate_source(registry, descriptor, &others, complete)
    }

    fn validate_channels(
        &self,
        descriptor: &Descriptor,
        channels: u8,
        complete: bool,
    ) -> Result<(), Error> {
        for (role, channel) in &self.channels {
            let setting = format!("channels.{role}");
            if descriptor.signal(role).is_none() {
                return Err(refused(&setting, "unknown signal"));
            }
            if *channel >= channels {
                return Err(refused(&setting, "the channel does not exist"));
            }
        }
        for signal in descriptor.signals {
            let setting = format!("channels.{}", signal.role);
            match self.channels.get(signal.role) {
                None if signal.required && complete => {
                    return Err(refused(&setting, "a channel is required"));
                }
                None => {}
                Some(channel) => {
                    let shared = self.channels.iter().any(|(other, c)| {
                        other != signal.role
                            && c == channel
                            && !(signal.may_share
                                && descriptor.signal(other).is_some_and(|s| s.may_share))
                    });
                    if shared {
                        return Err(refused(&setting, "the channel is used by another signal"));
                    }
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
                _ => false,
            };
            if !fits {
                return Err(refused(
                    &setting,
                    "the value is of the wrong type or out of range",
                ));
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
            (Input::Signals, Source::Capture) => return self.no_inputs(),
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
