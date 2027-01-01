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
    /// The free inputs the texts of instance `id` name, in order of first use, with their channels. Empty for
    /// an instance that does not exist or a decoder without free inputs.
    #[must_use]
    pub fn free_inputs(&self, id: u32) -> Vec<FreeInputView> {
        let Some(view) = self.state().decoders.instance(id) else {
            return Vec::new();
        };
        let Some(descriptor) = self.decoders.registry.get(&view.setup.decoder) else {
            return Vec::new();
        };
        descriptor
            .inputs_of(&view.setup)
            .into_iter()
            .map(|input| {
                let channel = |line: u8| {
                    view.setup
                        .channels
                        .get(&format!("{}.{line}", input.name))
                        .copied()
                };
                let filled = (0..MAX_BUS_LINES)
                    .take_while(|line| channel(*line).is_some())
                    .count();
                let count = filled.max(usize::from(input.lines));
                let lines = (0_u8..).take(count).map(channel).collect();
                FreeInputView {
                    name: input.name,
                    lines,
                }
            })
            .collect()
    }
}
