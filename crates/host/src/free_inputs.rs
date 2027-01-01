//! The free inputs of a decoder (decoder API 2.2): filled by names when a text names them, renamed and
//! removed (`specs/030-logic-expressions/research.md` R7, R8).

use la_decoders::ChannelRef;
use la_decoders::descriptor::{Descriptor, MAX_BUS_LINES};
use la_decoders::setup::Setup;

use crate::recognise::{Fill, Found, Names, run, single};

/// The free inputs the texts of `setup` name and that have no channel yet, filled from `names` with the rules of
/// 029 (research R8): an input used as one bit takes the one channel of its name (`E`); one used with an index
/// or a slice takes the one run `{name}{n}` from 0, or the one bus of that name, with at least the lines it needs
/// (`A0` to `A15`, or a bus `A`). None, or two, leave the input without channels.
#[must_use]
pub fn fill(setup: &Setup, descriptor: &Descriptor, names: &Names) -> Fill {
    let mut taken: Vec<ChannelRef> = setup.channels.values().copied().collect();
    let mut fill = Fill::default();
    for input in descriptor.inputs_of(setup) {
        if setup.channels.contains_key(&format!("{}.0", input.name)) {
            continue;
        }
        let upper = input.name.to_ascii_uppercase();
        let list = [upper.as_str()];
        if input.indexed {
            let Found::One(lines) = run(
                &list,
                names,
                &taken,
                usize::from(input.lines),
                usize::from(MAX_BUS_LINES),
            ) else {
                continue;
            };
            for (line, channel) in (0_u8..).zip(lines) {
                taken.push(channel);
                fill.channels
                    .insert(format!("{}.{line}", input.name), channel);
            }
        } else if let Found::One((channel, _)) = single(&list, names, &taken) {
            taken.push(channel);
            fill.channels.insert(format!("{}.0", input.name), channel);
        }
    }
    fill
}

/// Why a name cannot be that of a new input (`Shell::new_input_name`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputNameRefused {
    /// The decoder does not accept it as a name.
    Invalid,
    /// Another input or an output of the instance has it (case ignored).
    Taken,
}

/// A free input of an instance, as its block shows it: the name and the channel of each line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreeInputView {
    /// The name, as the roles write it (`a`).
    pub name: String,
    /// The channel of each line from 0, `None` for a line without one: as many as the texts need, or more
    /// when more are filled.
    pub lines: Vec<Option<ChannelRef>>,
}

impl crate::Shell {
    /// The name of a new free input of instance `id` as its roles write it (in lower case), from `name` as the
    /// user wrote it; refused when the decoder does not accept it, or another input or an output has it.
    ///
    /// # Errors
    ///
    /// Why the name is refused; [`InputNameRefused::Invalid`] too for an instance without free inputs.
    pub fn new_input_name(&self, id: u32, name: &str) -> Result<String, InputNameRefused> {
        let lower = name.trim().to_ascii_lowercase();
        let Some(view) = self.state().decoders.instance(id) else {
            return Err(InputNameRefused::Invalid);
        };
        let Some(descriptor) = self.decoders.registry.get(&view.setup.decoder) else {
            return Err(InputNameRefused::Invalid);
        };
        if descriptor.free_line(&format!("{lower}.0")).is_none() {
            return Err(InputNameRefused::Invalid);
        }
        let taken = self.free_inputs(id).iter().any(|i| i.name == lower)
            || descriptor
                .published(&view.setup)
                .iter()
                .any(|o| o.eq_ignore_ascii_case(&lower));
        if taken {
            return Err(InputNameRefused::Taken);
        }
        Ok(lower)
    }

    /// The free inputs the texts of instance `id` name, in order of first use, then those no text names that
    /// have channels, by name; with their channels. Empty for an instance that does not exist or a decoder
    /// without free inputs.
    #[must_use]
    pub fn free_inputs(&self, id: u32) -> Vec<FreeInputView> {
        let Some(view) = self.state().decoders.instance(id) else {
            return Vec::new();
        };
        let Some(descriptor) = self.decoders.registry.get(&view.setup.decoder) else {
            return Vec::new();
        };
        let named = descriptor.inputs_of(&view.setup);
        let channel =
            |name: &str, line: u8| view.setup.channels.get(&format!("{name}.{line}")).copied();
        let mut inputs: Vec<FreeInputView> = named
            .iter()
            .map(|input| {
                let filled = (0..MAX_BUS_LINES)
                    .take_while(|line| channel(&input.name, *line).is_some())
                    .count();
                let count = filled.max(usize::from(input.lines));
                FreeInputView {
                    name: input.name.clone(),
                    lines: (0_u8..)
                        .take(count)
                        .map(|l| channel(&input.name, l))
                        .collect(),
                }
            })
            .collect();
        // Those no text names, with channels: as many lines as the highest one with a channel.
        let mut others: Vec<(&str, u8)> = view
            .setup
            .channels
            .keys()
            .filter_map(|role| descriptor.free_line(role))
            .filter(|(name, _)| !named.iter().any(|i| i.name == *name))
            .collect();
        others.sort_unstable();
        for (name, line) in others {
            if inputs.last().is_some_and(|i| i.name == name) {
                continue;
            }
            let highest = (line..MAX_BUS_LINES)
                .rfind(|l| channel(name, *l).is_some())
                .unwrap_or(line);
            inputs.push(FreeInputView {
                name: name.to_owned(),
                lines: (0..=highest).map(|l| channel(name, l)).collect(),
            });
        }
        inputs
    }
}

/// The lines of a bus role of a decoder: a bus of its descriptor (`d`), or a free input (`a.`, decoder API 2.2),
/// whose lines are what its channels give (FR-003b), so up to [`MAX_BUS_LINES`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LineBus {
    /// The prefix of the roles: `d`, or `a.` for a free input.
    pub prefix: String,
    /// The most lines.
    pub max: u8,
}

impl LineBus {
    /// The bus role `prefix` of `descriptor`, if it has one.
    pub(crate) fn of(descriptor: &Descriptor, prefix: &str) -> Option<Self> {
        if let Some(bus) = descriptor.bus(prefix) {
            return Some(Self {
                prefix: bus.prefix.to_owned(),
                max: bus.max,
            });
        }
        let name = prefix.strip_suffix('.')?;
        let first = format!("{prefix}0");
        let free = descriptor.free_line(&first)?;
        (free.0 == name && name == name.to_ascii_lowercase()).then(|| Self {
            prefix: prefix.to_owned(),
            max: MAX_BUS_LINES,
        })
    }

    /// The role of line `line`: `{prefix}{line}`.
    pub(crate) fn line_role(&self, line: u8) -> String {
        format!("{}{line}", self.prefix)
    }
}

/// The line of a free role `{name}.{line}` whose name is `name` (in lower case), if `role` is one.
fn line_of(role: &str, name: &str) -> Option<u8> {
    let (prefix, line) = role.rsplit_once('.')?;
    if prefix == name {
        line.parse().ok()
    } else {
        None
    }
}

impl crate::Shell {
    /// `Command::RenameDecoderInput`.
    pub(crate) fn rename_decoder_input(
        &mut self,
        state: &mut crate::state::State,
        id: u32,
        from: &str,
        to: &str,
    ) -> Result<crate::shell::Executed, crate::shell::Reject> {
        let ignored = Err(crate::shell::Reject::Ignored(crate::error::INVALID_COMMAND));
        let Some(setup) = state.decoders.instance(id).map(|i| i.setup.clone()) else {
            return ignored;
        };
        let Some(descriptor) = self.decoders.registry.get(&setup.decoder) else {
            return ignored;
        };
        if descriptor.free_inputs().is_none() {
            return ignored;
        }
        let from = from.to_ascii_lowercase();
        let to = to.trim().to_owned();
        let to_role = to.to_ascii_lowercase();
        let named = |setup: &Setup, name: &str| {
            descriptor.inputs_of(setup).iter().any(|i| i.name == name)
                || setup.channels.keys().any(|r| line_of(r, name).is_some())
        };
        if !named(&setup, &from) {
            return ignored;
        }
        // Another input or an output with the new name.
        let taken = to_role != from
            && (named(&setup, &to_role)
                || descriptor
                    .published(&setup)
                    .iter()
                    .any(|o| o.eq_ignore_ascii_case(&to)));
        if taken {
            return Ok(Self::refuse(
                state,
                &la_decoders::error::input_in_use(format!("inputs.{to_role}: the name is in use")),
            ));
        }
        let mut candidate = setup;
        let roles: Vec<(String, u8)> = candidate
            .channels
            .keys()
            .filter_map(|r| line_of(r, &from).map(|line| (r.clone(), line)))
            .collect();
        for (role, line) in roles {
            let renamed = format!("{to_role}.{line}");
            if let Some(channel) = candidate.channels.remove(&role) {
                candidate.channels.insert(renamed.clone(), channel);
            }
            if candidate.filled.remove(&role) {
                candidate.filled.insert(renamed);
            }
        }
        for value in candidate.options.values_mut() {
            if let la_decoders::setup::Value::Text(text) = value {
                if let Some(renamed) = descriptor.rename_input(text, &from, &to) {
                    *text = renamed;
                }
            }
        }
        if let Some(refused) = self.refuse_text(state, descriptor, &candidate) {
            return Ok(refused);
        }
        self.configure_decoder(state, id, candidate)
    }

    /// `Command::RemoveDecoderInput`.
    pub(crate) fn remove_decoder_input(
        &mut self,
        state: &mut crate::state::State,
        id: u32,
        name: &str,
    ) -> Result<crate::shell::Executed, crate::shell::Reject> {
        let ignored = Err(crate::shell::Reject::Ignored(crate::error::INVALID_COMMAND));
        let Some(setup) = state.decoders.instance(id).map(|i| i.setup.clone()) else {
            return ignored;
        };
        let Some(descriptor) = self.decoders.registry.get(&setup.decoder) else {
            return ignored;
        };
        let name = name.to_ascii_lowercase();
        if descriptor.inputs_of(&setup).iter().any(|i| i.name == name) {
            return Ok(Self::refuse(
                state,
                &la_decoders::error::input_in_use(format!("inputs.{name}: a text names it")),
            ));
        }
        if !setup.channels.keys().any(|r| line_of(r, &name).is_some()) {
            return ignored;
        }
        self.edit_decoder(state, id, |setup| {
            setup
                .channels
                .retain(|role, _| line_of(role, &name).is_none());
            setup.filled.retain(|role| line_of(role, &name).is_none());
        })
    }
}
