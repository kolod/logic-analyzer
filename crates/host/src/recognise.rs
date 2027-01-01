//! Channels found by their names for the roles of a decoder, and presets applied to a setup (decoder API 2.1,
//! `specs/029-parallel-bus-decoder/research.md` R3 and R4).
//!
//! [`fill_by_names`] is pure: it reads a [`Names`], the shown names of the channels and buses a role may take,
//! which [`Shell::names_for`] gathers from the capture.

use std::collections::BTreeMap;

use la_decoders::ChannelRef;
use la_decoders::descriptor::{Descriptor, OptionKind, Preset};
use la_decoders::setup::{InstanceId, Setup};
use la_decoders::stack::dependants;

use crate::buses::split_number;
use crate::shell::Shell;
use crate::state::State;

impl Fill {
    /// Puts what was found into `setup`: the channels, marked filled, and the options.
    pub fn apply_to(&self, setup: &mut Setup) {
        for (role, channel) in &self.channels {
            setup.channels.insert(role.clone(), *channel);
            setup.filled.insert(role.clone());
        }
        for (option, value) in &self.options {
            setup.options.insert(
                option.clone(),
                la_decoders::setup::Value::Choice(value.clone()),
            );
        }
    }
}

/// Applies the preset `value` of the preset option to `setup` (research R3): sets its options, clears the
/// roles a preset or a name filled, and fills the empty roles again, by the preset's names first. `none`, or
/// a value that is no preset, fills by the roles' own names.
pub fn apply_preset(setup: &mut Setup, descriptor: &Descriptor, names: &Names, value: &str) {
    let preset = descriptor.presets.iter().find(|p| p.id == value);
    if let Some(preset) = preset {
        for (option, choice) in preset.options {
            setup.options.insert(
                (*option).to_owned(),
                la_decoders::setup::Value::Choice((*choice).to_owned()),
            );
        }
    }
    let filled: Vec<String> = setup.filled_roles().cloned().collect();
    for role in &filled {
        setup.channels.remove(role);
    }
    setup.filled.clear();
    fill_by_names(setup, descriptor, names, preset).apply_to(setup);
}

/// A channel a role may take, by the name it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The channel: physical or virtual, never a constant.
    pub channel: ChannelRef,
    /// The name it shows: the user's name or the default label of a physical channel; the lane's name
    /// or its own name (`P4`) for a virtual channel.
    pub name: String,
}

/// A bus of the capture (spec 028), by the name it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedBus {
    /// The name it shows.
    pub name: String,
    /// Its lines, bit 0 first, with no missing bit.
    pub lines: Vec<ChannelRef>,
}

/// What a role may be filled from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    /// The channels, in the picker's order.
    pub channels: Vec<Candidate>,
    /// The buses with no missing line.
    pub buses: Vec<NamedBus>,
}

/// What [`fill_by_names`] found: the roles to assign and the options to set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fill {
    /// Each role found and its channel; the lines of a bus are roles `{prefix}{n}`.
    pub channels: BTreeMap<String, ChannelRef>,
    /// `{role}_level` set to `low` for a role found by an active-low name.
    pub options: BTreeMap<String, String>,
}

/// A name without its active-low mark, upper-case and without `/`, and whether it had the mark: a leading `/`,
/// `#`, `~`, or `n` before an upper-case letter; a trailing `#`, `_n`, `_N` or `'`. `nWR` gives `("WR", true)`,
/// `R/W` gives `("RW", false)`, `nibble` gives `("NIBBLE", false)`.
#[must_use]
pub fn normalise(name: &str) -> (String, bool) {
    let mut rest = name.trim();
    let mut low = false;
    if let Some(stripped) = rest.strip_prefix(['/', '#', '~']) {
        rest = stripped;
        low = true;
    } else if let Some(stripped) = rest.strip_prefix('n') {
        if stripped.starts_with(|c: char| c.is_ascii_uppercase()) {
            rest = stripped;
            low = true;
        }
    }
    for mark in ["#", "_n", "_N", "'"] {
        if let Some(stripped) = rest.strip_suffix(mark) {
            if !stripped.is_empty() {
                rest = stripped;
                low = true;
                break;
            }
        }
    }
    let bare = rest
        .chars()
        .filter(|c| *c != '/')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (bare, low)
}

/// What a list of names found for a role.
pub(crate) enum Found<T> {
    None,
    One(T),
    /// Two or more: the role stays empty.
    Many,
}

/// The roles of `descriptor` that `setup` leaves empty, filled from `names` (research R4): with `preset`, first by
/// the preset's names for the role, then by the role's own. A single role takes the one channel whose name is one
/// of its names; a bus takes the one run of channels `{name}{n}` with numbers next to each other, lowest first, or
/// the one bus of the capture with such a name. A bus name ending in a number (`P4`) starts the run there. None
/// or two or more leave the role empty. The channels of the setup's other roles, and those found for a role before,
/// are no candidates.
#[must_use]
pub fn fill_by_names(
    setup: &Setup,
    descriptor: &Descriptor,
    names: &Names,
    preset: Option<&Preset>,
) -> Fill {
    let mut taken: Vec<ChannelRef> = setup.channels.values().copied().collect();
    let mut fill = Fill::default();
    let preset_names = |role: &str| -> &'static [&'static str] {
        preset
            .and_then(|p| p.names.iter().find(|(r, _)| *r == role))
            .map_or(&[], |(_, n)| *n)
    };
    for signal in descriptor.signals {
        if setup.channels.contains_key(signal.role) {
            continue;
        }
        let found = first_of([preset_names(signal.role), signal.names], |list| {
            single(list, names, &taken)
        });
        let Some((channel, low)) = found else {
            continue;
        };
        taken.push(channel);
        fill.channels.insert(signal.role.to_owned(), channel);
        let level = format!("{}_level", signal.role);
        let has_low = descriptor.options.iter().any(|o| {
            o.id == level
                && matches!(o.kind, OptionKind::Choice { choices, .. }
                    if choices.iter().any(|(id, _)| *id == "low"))
        });
        if low && has_low {
            fill.options.insert(level, "low".to_owned());
        }
    }
    for bus in descriptor.buses {
        if setup.channels.contains_key(&bus.line_role(0)) {
            continue;
        }
        let found = first_of([preset_names(bus.prefix), bus.names], |list| {
            run(
                list,
                names,
                &taken,
                usize::from(bus.min),
                usize::from(bus.max),
            )
        });
        let Some(lines) = found else {
            continue;
        };
        for (line, channel) in (0_u8..).zip(lines) {
            taken.push(channel);
            fill.channels.insert(bus.line_role(line), channel);
        }
    }
    fill
}

/// The first list that finds one; a list that finds two or more ends the search with nothing.
fn first_of<T>(lists: [&[&str]; 2], find: impl Fn(&[&str]) -> Found<T>) -> Option<T> {
    for list in lists {
        match find(list) {
            Found::One(found) => return Some(found),
            Found::Many => return None,
            Found::None => {}
        }
    }
    None
}

/// The channel whose name is one of `list`, and whether the name was active low.
pub(crate) fn single(
    list: &[&str],
    names: &Names,
    taken: &[ChannelRef],
) -> Found<(ChannelRef, bool)> {
    if list.is_empty() {
        return Found::None;
    }
    let mut found: Option<(ChannelRef, bool)> = None;
    for candidate in &names.channels {
        if taken.contains(&candidate.channel) {
            continue;
        }
        let (bare, low) = normalise(&candidate.name);
        if !list.contains(&bare.as_str()) {
            continue;
        }
        match found {
            Some((channel, _)) if channel != candidate.channel => return Found::Many,
            Some(_) => {}
            None => found = Some((candidate.channel, low)),
        }
    }
    found.map_or(Found::None, Found::One)
}

/// The lines of the one run of a bus whose name is in `list`, with `min..=max` lines.
pub(crate) fn run(
    list: &[&str],
    names: &Names,
    taken: &[ChannelRef],
    min: usize,
    max: usize,
) -> Found<Vec<ChannelRef>> {
    let fits = |lines: &[ChannelRef]| {
        lines.len() >= min.max(1) && lines.len() <= max && lines.iter().all(|c| !taken.contains(c))
    };
    let mut runs: Vec<Vec<ChannelRef>> = Vec::new();
    // The buses of the capture with a name of the list.
    for bus in &names.buses {
        let (bare, _) = normalise(&bus.name);
        if list.contains(&bare.as_str()) && fits(&bus.lines) && !runs.contains(&bus.lines) {
            runs.push(bus.lines.clone());
        }
    }
    let in_runs: Vec<ChannelRef> = runs.iter().flatten().copied().collect();
    for name in list {
        let (stem, start) = match split_number(name) {
            Some((stem, start)) => (stem, Some(start)),
            None => (*name, None),
        };
        let mut numbered: Vec<(u32, ChannelRef)> = Vec::new();
        for candidate in &names.channels {
            if taken.contains(&candidate.channel) || in_runs.contains(&candidate.channel) {
                continue;
            }
            let (bare, _) = normalise(&candidate.name);
            let Some((s, n)) = split_number(&bare) else {
                continue;
            };
            if s == stem && start.is_none_or(|first| n >= first) {
                numbered.push((n, candidate.channel));
            }
        }
        numbered.sort_unstable_by_key(|(n, _)| *n);
        if numbered
            .windows(2)
            .any(|w| matches!(w, [a, b] if a.0 == b.0))
        {
            return Found::Many;
        }
        // Split into runs of numbers next to each other.
        let mut current: Vec<ChannelRef> = Vec::new();
        let mut last: Option<u32> = None;
        let mut found_here: Vec<Vec<ChannelRef>> = Vec::new();
        for (n, channel) in numbered {
            let next = last.and_then(|l| l.checked_add(1));
            if last.is_some() && next != Some(n) {
                found_here.push(std::mem::take(&mut current));
            }
            if last.is_none() && start.is_some_and(|first| n != first) {
                break;
            }
            current.push(channel);
            last = Some(n);
        }
        if !current.is_empty() {
            found_here.push(current);
        }
        if start.is_some() {
            // Only the run from the start number counts.
            found_here.truncate(1);
        }
        for lines in found_here {
            if fits(&lines) && !runs.contains(&lines) {
                runs.push(lines);
            }
        }
    }
    match runs.len() {
        0 => Found::None,
        1 => runs.pop().map_or(Found::None, Found::One),
        _ => Found::Many,
    }
}

impl Shell {
    /// The names of what a role of `instance` may be filled from: the recorded channels of the capture, the
    /// virtual channels of the other instances (except those that read from `instance`), and the buses of the
    /// capture with no missing line. Empty when the instance does not exist.
    #[must_use]
    pub fn names_for(&self, instance: InstanceId) -> Names {
        let state = self.state();
        if !state.decoders.instances.iter().any(|i| i.id == instance) {
            return Names::default();
        }
        self.names_in(state, instance)
    }

    /// As [`Shell::names_for`], with the channels and instances of `state` (a state being changed); an
    /// instance not in it yet reads from nothing.
    pub(crate) fn names_in(&self, state: &State, instance: InstanceId) -> Names {
        let instances = &state.decoders.instances;
        let mut names = Names::default();
        let recorded = Self::recorded_channels(state);
        for style in &state.presentation.channels {
            if recorded
                .as_ref()
                .is_none_or(|channels| channels.contains(&style.index))
            {
                let channel = ChannelRef::Physical(style.index);
                names.channels.push(Candidate {
                    channel,
                    name: self.channel_identifier_in(state, channel),
                });
            }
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
            for (index, declared) in published.published(&source.setup).iter().enumerate() {
                let Ok(channel) = u8::try_from(index) else {
                    break;
                };
                let channel = ChannelRef::Virtual {
                    instance: source.id,
                    channel,
                };
                let name = state
                    .presentation
                    .virtual_lane(channel)
                    .map(|l| l.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| declared.clone());
                names.channels.push(Candidate { channel, name });
            }
        }
        let shown = self.bus_names(state);
        for (bus, name) in state.presentation.buses.iter().zip(shown) {
            if bus.lines.len() != usize::from(bus.width) {
                continue;
            }
            names.buses.push(NamedBus {
                name,
                lines: bus.lines.iter().map(|l| l.channel).collect(),
            });
        }
        names
    }
}
