//! The channels of a capture as the host offers them: identifiers, names and their rules, the
//! picker's choices and bus filling (`specs/027-virtual-channels/contracts/host-api-4.0.md`).

use la_decoders::ChannelRef;
use la_decoders::descriptor::Descriptor;
use la_decoders::setup::{InstanceId, Setup};
use la_decoders::stack::dependants;
use la_i18n::{Args, Key};

use crate::command::FillBy;
use crate::presentation::Colour;
use crate::shell::{Executed, Reject, Shell};
use crate::state::State;

/// The group of a row of the channel picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceGroup {
    /// The "none" row of a role that may be left unassigned.
    None,
    /// The constant levels 0 and 1.
    Constants,
    /// The channels of the capture.
    Physical,
    /// The virtual channels another instance publishes.
    Instance(InstanceId),
}

/// A row of the channel picker (data-model.md, `ChannelChoice`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelChoice {
    /// The channel, `None` for the "none" row.
    pub channel: Option<ChannelRef>,
    /// The group of the row; the rows of a group are together.
    pub group: ChoiceGroup,
    /// The title of the group in the current language (the instance for a group of virtual
    /// channels).
    pub group_label: String,
    /// The text that names the channel everywhere, e.g. `pcf8574_1.P0`.
    pub identifier: String,
    /// The short name, e.g. `P0`.
    pub name: String,
    /// The colour of its lane: a physical channel's, or a virtual channel's (the one its lane gets
    /// when it is shown, if it has none); `None` for the constants and "none".
    pub colour: Option<Colour>,
    /// The label of another role of the same instance that already reads this channel.
    pub used_by: Option<String>,
    /// For a physical channel: whether it is recorded. A channel that is assigned but not recorded
    /// is still offered, so that the assignment is not lost silently.
    pub recorded: bool,
    /// Whether a preset or a name filled the role with this channel (feature 029), not the user.
    pub recognised: bool,
}

impl Shell {
    /// The text that names `channel`: the name of a physical channel or its default label, `0` or
    /// `1` for a constant, and `{decoder}_{ordinal}.{name}` for a virtual channel. A virtual channel
    /// of an instance that does not exist, or that its decoder does not declare, gives `?`.
    #[must_use]
    pub fn channel_identifier(&self, channel: ChannelRef) -> String {
        self.channel_identifier_in(self.state(), channel)
    }

    /// As [`Shell::channel_identifier`], with the names and the instances of `state` (a state being
    /// changed, or one being opened).
    pub(crate) fn channel_identifier_in(&self, state: &State, channel: ChannelRef) -> String {
        match channel {
            ChannelRef::Virtual { instance, channel } => {
                match self.virtual_channel_in(state, instance, channel) {
                    Some((setup, name)) => format!("{}_{}.{name}", setup.decoder, setup.ordinal),
                    None => "?".to_owned(),
                }
            }
            ChannelRef::Physical(index) => self.physical_name_in(state, index),
            ChannelRef::Constant(high) => if high { "1" } else { "0" }.to_owned(),
        }
    }

    /// The short name of `channel`: as [`Shell::channel_identifier`], but only the channel's own
    /// name for a virtual one (`P0`).
    #[must_use]
    pub fn channel_name(&self, channel: ChannelRef) -> String {
        match channel {
            ChannelRef::Physical(index) => self.physical_name(index),
            ChannelRef::Constant(high) => if high { "1" } else { "0" }.to_owned(),
            ChannelRef::Virtual { instance, channel } => self
                .virtual_channel(instance, channel)
                .map_or_else(|| "?".to_owned(), |(_, name)| name),
        }
    }

    /// The channels the role `role` of instance `instance` can be assigned to, grouped and in order:
    /// "none" (for a role that is not required), the constants, the physical channels (recorded
    /// ones, and an assigned one that is not recorded, flagged), then one group per other instance
    /// that publishes virtual channels, in creation order. The channels of an instance that reads
    /// from `instance`, directly or through others, are left out: they would close a cycle. Empty
    /// when the instance or the role does not exist. `role` may be a bus line (`d3`).
    #[must_use]
    pub fn channel_choices(&self, instance: InstanceId, role: &str) -> Vec<ChannelChoice> {
        let state = self.state();
        let instances = &state.decoders.instances;
        let Some(view) = instances.iter().find(|i| i.id == instance) else {
            return Vec::new();
        };
        let Some(descriptor) = self.decoders.registry.get(&view.setup.decoder) else {
            return Vec::new();
        };
        let Some(required) = role_required(descriptor, role) else {
            return Vec::new();
        };
        let used_by = |channel: ChannelRef| {
            view.setup
                .channels
                .iter()
                .find(|(r, c)| r.as_str() != role && **c == channel)
                .map(|(r, _)| self.role_label(descriptor, r))
        };
        let text = |key: &'static str| {
            self.localizer()
                .message(&Key::from_static(key), &Args::new())
        };
        let row = |channel: ChannelRef, group: ChoiceGroup, group_label: &str| ChannelChoice {
            channel: Some(channel),
            group,
            group_label: group_label.to_owned(),
            identifier: self.channel_identifier(channel),
            name: self.channel_name(channel),
            colour: None,
            used_by: used_by(channel),
            recorded: true,
            // A channel a preset or a name filled the role with (029).
            recognised: view.setup.is_filled(role)
                && view.setup.channels.get(role) == Some(&channel),
        };
        let mut choices = Vec::new();
        if !required {
            choices.push(ChannelChoice {
                channel: None,
                group: ChoiceGroup::None,
                group_label: String::new(),
                identifier: text("decoder-channel-none"),
                name: text("decoder-channel-none"),
                colour: None,
                used_by: None,
                recorded: true,
                recognised: false,
            });
        }
        let constants = text("decoder-channel-group-constants");
        for high in [false, true] {
            choices.push(row(
                ChannelRef::Constant(high),
                ChoiceGroup::Constants,
                &constants,
            ));
        }
        let physical = text("decoder-channel-group-physical");
        let recorded = Self::recorded_channels(state);
        let assigned = view.setup.channels.get(role).and_then(|c| c.physical());
        for style in &state.presentation.channels {
            let is_recorded = recorded
                .as_ref()
                .is_none_or(|channels| channels.contains(&style.index));
            if !is_recorded && assigned != Some(style.index) {
                continue;
            }
            let mut choice = row(
                ChannelRef::Physical(style.index),
                ChoiceGroup::Physical,
                &physical,
            );
            choice.colour = Some(style.colour);
            choice.recorded = is_recorded;
            choices.push(choice);
        }
        let setups: Vec<Setup> = instances.iter().map(|i| i.setup.clone()).collect();
        let above = dependants(&setups, instance);
        for source in instances {
            if source.id == instance || above.contains(&source.id) {
                continue;
            }
            let Some(published) = self.decoders.registry.get(&source.setup.decoder) else {
                continue;
            };
            let count = published.published(&source.setup).len();
            if count == 0 {
                continue;
            }
            let mut name = self.instance_title(source);
            if name.is_empty() {
                name.clone_from(&source.setup.decoder);
            }
            let label = self.localizer().message(
                &Key::from_static("decoder-channel-group-instance"),
                &Args::new()
                    .text("name", &name)
                    .text("prefix", &source.identifier_prefix()),
            );
            for index in 0..count {
                let Ok(channel) = u8::try_from(index) else {
                    break;
                };
                let reference = ChannelRef::Virtual {
                    instance: source.id,
                    channel,
                };
                let mut choice = row(reference, ChoiceGroup::Instance(source.id), &label);
                // The colour of its lane, or the one its lane gets when it is shown.
                choice.colour = Some(crate::presentation::virtual_colour(
                    state.presentation.virtual_lane(reference),
                    reference,
                ));
                choices.push(choice);
            }
        }
        choices
    }

    /// The setup of `instance` and the name of its virtual channel `channel`, if both exist.
    fn virtual_channel(&self, instance: InstanceId, channel: u8) -> Option<(&Setup, String)> {
        self.virtual_channel_in(self.state(), instance, channel)
    }

    /// As [`Shell::virtual_channel`], with the instances of `state`.
    fn virtual_channel_in<'s>(
        &self,
        state: &'s State,
        instance: InstanceId,
        channel: u8,
    ) -> Option<(&'s Setup, String)> {
        let view = state.decoders.instances.iter().find(|i| i.id == instance)?;
        let descriptor = self.decoders.registry.get(&view.setup.decoder)?;
        let name = descriptor
            .published(&view.setup)
            .into_iter()
            .nth(usize::from(channel))?;
        Some((&view.setup, name))
    }

    /// The name of physical channel `index`, or its default label when it has none.
    fn physical_name(&self, index: u8) -> String {
        self.physical_name_in(self.state(), index)
    }

    /// As [`Shell::physical_name`], with the names of `state`.
    fn physical_name_in(&self, state: &State, index: u8) -> String {
        let named = state
            .presentation
            .channels
            .iter()
            .find(|s| s.index == index)
            .map(|s| s.name.as_str())
            .filter(|n| !n.is_empty());
        named.map_or_else(
            || {
                self.localizer().message(
                    &Key::from_static("channel-default"),
                    &Args::new().uint("number", u64::from(index)),
                )
            },
            str::to_owned,
        )
    }

    /// The label of a role of `descriptor` in the current language: the signal's label, or the
    /// bus label and the line number for a bus line.
    fn role_label(&self, descriptor: &Descriptor, role: &str) -> String {
        let text = |key: &'static str| {
            self.localizer()
                .message(&Key::from_static(key), &Args::new())
        };
        if let Some(signal) = descriptor.signals.iter().find(|s| s.role == role) {
            return text(signal.label);
        }
        for bus in descriptor.buses {
            if let Some(line) = bus_line(bus.prefix, role) {
                return format!("{} {line}", text(bus.label));
            }
        }
        // A line of a free input as a formula reads it: `a(3)`.
        if let Some((name, line)) = descriptor.free_line(role) {
            return format!("{name}({line})");
        }
        role.to_owned()
    }
}

impl Shell {
    /// `Command::FillBus`: the lines after the first become the channels that follow it, by the
    /// picker's order or by name, up to the most lines of the bus (FR-028). Refused with
    /// `decoder.bus_size` when the first line is not set.
    pub(crate) fn fill_bus(
        &mut self,
        state: &mut crate::state::State,
        id: InstanceId,
        prefix: &str,
        by: FillBy,
    ) -> Result<Executed, Reject> {
        let ignored = || Reject::Ignored(crate::error::INVALID_COMMAND);
        let view = state.decoders.instance(id).ok_or_else(ignored)?;
        let bus = self
            .decoders
            .registry
            .get(&view.setup.decoder)
            .and_then(|d| crate::free_inputs::LineBus::of(d, prefix))
            .ok_or_else(ignored)?;
        let first_role = bus.line_role(0);
        let Some(first) = view.setup.channels.get(&first_role).copied() else {
            let error = la_decoders::error::bus_size(format!(
                "channels.{first_role}: the first line of the bus is not set"
            ));
            return Ok(Self::refuse(state, &error));
        };
        // The channels a line can take, in the picker's order: no "none" and no constant.
        let choices: Vec<(ChannelRef, String)> = self
            .channel_choices(id, &first_role)
            .into_iter()
            .filter(|c| matches!(c.group, ChoiceGroup::Physical | ChoiceGroup::Instance(_)))
            .filter_map(|c| c.channel.map(|channel| (channel, c.identifier)))
            .collect();
        let most = usize::from(bus.max);
        let mut lines = vec![first];
        match by {
            FillBy::Following => lines.extend(
                choices
                    .iter()
                    .skip_while(|(channel, _)| *channel != first)
                    .skip(1)
                    .map(|(channel, _)| *channel)
                    .take(most.saturating_sub(1)),
            ),
            FillBy::Names => {
                let mut name = self.channel_identifier(first);
                while lines.len() < most {
                    let Some(next) = next_name(&name) else {
                        break;
                    };
                    let key = name_key(&next);
                    let Some((channel, identifier)) =
                        choices.iter().find(|(_, i)| name_key(i) == key)
                    else {
                        break;
                    };
                    lines.push(*channel);
                    name.clone_from(identifier);
                }
            }
        }
        self.edit_decoder(state, id, |setup| {
            for line in 1..bus.max {
                let role = bus.line_role(line);
                setup.channels.remove(&role);
                // Assigned by hand now (029).
                setup.filled.remove(&role);
            }
            for (line, channel) in (0..bus.max).zip(lines).skip(1) {
                setup.channels.insert(bus.line_role(line), channel);
            }
        })
    }
}

/// The name that follows `name` in a bus: its number plus one (`D0` → `D1`, `DB4` → `DB5`); none
/// for a name that does not end with a number.
fn next_name(name: &str) -> Option<String> {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let number: u64 = name.get(stem.len()..)?.parse().ok()?;
    Some(format!("{stem}{}", number.checked_add(1)?))
}

/// Whether `role` of `descriptor` must be assigned; `None` when the decoder has no such role. A bus
/// line, or a line of a free input, may be left unassigned (the host keeps a bus without gaps).
pub(crate) fn role_required(descriptor: &Descriptor, role: &str) -> Option<bool> {
    if let Some(signal) = descriptor.signals.iter().find(|s| s.role == role) {
        return Some(signal.required);
    }
    descriptor
        .buses
        .iter()
        .find(|bus| bus_line(bus.prefix, role).is_some_and(|line| line < bus.max))
        .map(|_| false)
        // A line of a free input may be cleared too; one the texts need is to be chosen (decoder API 2.2).
        .or_else(|| descriptor.free_line(role).map(|_| false))
}

/// The line number of `role` in the bus `prefix` (`d3` → 3).
fn bus_line(prefix: &str, role: &str) -> Option<u8> {
    let digits = role.strip_prefix(prefix)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The key two channel names are compared by: case is ignored (`CLK` and `clk` are one name).
#[must_use]
pub(crate) fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// Checks a new name for physical channel `channel` (R13): `name` is sanitized as names are, and
/// refused with `channel.name_has_dot` if it holds a dot, or with `channel.name_taken` if another
/// channel has it, ignoring case, as its name or as the default label it shows unnamed. An empty
/// name gives the channel back its default label, which must be free in the same way. `0` and `1`
/// are names like any other. Returns the sanitized name.
pub(crate) fn check_name(
    presentation: &crate::presentation::Presentation,
    channel: u8,
    name: &str,
    default_label: &dyn Fn(u8) -> String,
) -> Result<String, la_core::Error> {
    let name = crate::sanitize::sanitize_text(name, crate::sanitize::MAX_NAME_CHARS);
    if name.contains('.') {
        return Err(crate::error::name_has_dot(format!("channel {channel}")));
    }
    let shown = if name.is_empty() {
        default_label(channel)
    } else {
        name.clone()
    };
    let key = name_key(&shown);
    let taken = presentation.channels.iter().any(|style| {
        style.index != channel
            && name_key(&if style.name.is_empty() {
                default_label(style.index)
            } else {
                style.name.clone()
            }) == key
    });
    if taken {
        return Err(crate::error::name_taken(format!("channel {channel}")));
    }
    Ok(name)
}

/// Clears the names of physical channels that this version does not allow, as an earlier one
/// did (R12, R13): a name with a dot, a name that repeats one before it (ignoring case), and a
/// name equal to the default label of another channel left unnamed. The first occurrence in
/// channel order keeps its name; `0` and `1` are names like any other. Returns the names cleared,
/// in channel order.
pub(crate) fn clear_invalid_names(
    presentation: &mut crate::presentation::Presentation,
    default_label: &dyn Fn(u8) -> String,
) -> Vec<String> {
    let mut cleared: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for style in &mut presentation.channels {
        if style.name.is_empty() {
            continue;
        }
        let key = name_key(&style.name);
        if style.name.contains('.') || seen.contains(&key) {
            cleared.push(std::mem::take(&mut style.name));
        } else {
            seen.push(key);
        }
    }
    let unnamed: Vec<(u8, String)> = presentation
        .channels
        .iter()
        .filter(|s| s.name.is_empty())
        .map(|s| (s.index, name_key(&default_label(s.index))))
        .collect();
    for style in &mut presentation.channels {
        if style.name.is_empty() {
            continue;
        }
        let key = name_key(&style.name);
        if unnamed
            .iter()
            .any(|(index, label)| *index != style.index && *label == key)
        {
            cleared.push(std::mem::take(&mut style.name));
        }
    }
    cleared
}
