//! The editor of the formulas of a Logic expressions instance: the draft, Apply, Ctrl+Enter, the issues and
//! the inputs (`specs/030-logic-expressions/research.md` R10).
//!
//! The editor works for any text option (decoder API 2.2): the draft is the application's, and the setup
//! changes only when the draft is applied.

use std::collections::BTreeMap;

use iced::keyboard;
use iced::widget::text_editor::{self, Binding, Content, KeyPress};
use iced::widget::{button, column, row, text};
use iced::{Element, Fill, Font};

use crate::app::Message;

/// The height of the editor, in pixels.
const EDITOR_HEIGHT: f32 = 120.0;

/// The draft of one text option.
struct Draft {
    /// What is being edited.
    content: Content,
    /// The text of the setup the draft was last brought up to date with.
    applied: String,
}

/// The drafts of the text options of the instances, by instance and option.
#[derive(Default)]
pub struct Drafts {
    drafts: BTreeMap<(u32, String), Draft>,
}

impl Drafts {
    /// Brings the draft of option `option` of instance `id` up to date with the text of its setup: a new
    /// draft starts from it; a text changed from outside (a session, the host API) replaces a draft that was
    /// not edited, and an edited draft is kept.
    pub fn sync(&mut self, id: u32, option: &str, current: &str) {
        let key = (id, option.to_owned());
        match self.drafts.get_mut(&key) {
            None => {
                self.drafts.insert(
                    key,
                    Draft {
                        content: Content::with_text(current),
                        applied: current.to_owned(),
                    },
                );
            }
            Some(draft) if draft.applied != current => {
                if draft.content.text() == draft.applied {
                    draft.content = Content::with_text(current);
                }
                current.clone_into(&mut draft.applied);
            }
            Some(_) => {}
        }
    }

    /// Keeps only the drafts `keep` accepts (of the instances and options that are still there).
    pub fn retain(&mut self, mut keep: impl FnMut(u32, &str) -> bool) {
        self.drafts.retain(|(id, option), _| keep(*id, option));
    }

    /// Performs an edit on a draft.
    pub fn perform(&mut self, id: u32, option: &str, action: text_editor::Action) {
        if let Some(draft) = self.drafts.get_mut(&(id, option.to_owned())) {
            draft.content.perform(action);
        }
    }

    /// The text of a draft.
    #[must_use]
    pub fn text(&self, id: u32, option: &str) -> Option<String> {
        self.drafts
            .get(&(id, option.to_owned()))
            .map(|d| d.content.text())
    }

    /// What a draft edits, for its view.
    #[must_use]
    fn content(&self, id: u32, option: &str) -> Option<&Content> {
        self.drafts
            .get(&(id, option.to_owned()))
            .map(|d| &d.content)
    }
}

/// One free input as the block lists it: its name and the channels of its lines.
pub struct InputRow {
    /// The name, as the text writes it in upper case (`A`).
    pub name: String,
    /// The names of the channels of its lines, `—` for a line without one.
    pub channels: String,
}

/// The texts of the editor, in the current language.
pub struct Labels {
    /// The label of the option.
    pub option: String,
    /// The Apply button.
    pub apply: String,
    /// The title of the list of inputs.
    pub inputs: String,
}

/// The editor of option `option` of instance `id`, with Apply and the inputs, or `None` when it has no
/// draft yet.
#[must_use]
pub fn view<'a>(
    drafts: &'a Drafts,
    id: u32,
    option: &str,
    labels: Labels,
    inputs: Vec<InputRow>,
) -> Option<Element<'a, Message>> {
    let content = drafts.content(id, option)?;
    let edited = option.to_owned();
    let applied = option.to_owned();
    let pressed = option.to_owned();
    let editor = iced::widget::text_editor(content)
        .id(editor_id(id, option))
        .font(Font::MONOSPACE)
        .size(13)
        .height(EDITOR_HEIGHT)
        .on_action(move |action| Message::FormulaEdited(id, edited.clone(), action))
        .key_binding(move |key_press| {
            binding(key_press, Message::FormulaApplied(id, applied.clone()))
        });
    let mut block = column![
        text(labels.option).size(12),
        editor,
        row![
            button(text(labels.apply).size(12))
                .padding([2, 8])
                .on_press(Message::FormulaApplied(id, pressed))
        ]
    ]
    .spacing(3);
    if !inputs.is_empty() {
        let mut list = column![text(labels.inputs).size(12)].spacing(2);
        for input in inputs {
            list = list.push(
                row![
                    text(input.name).size(12).font(Font::MONOSPACE).width(60),
                    text(input.channels).size(12).width(Fill),
                ]
                .spacing(4),
            );
        }
        block = block.push(list);
    }
    Some(block.into())
}

/// The identity of the editor of option `option` of instance `id`.
#[must_use]
pub fn editor_id(id: u32, option: &str) -> iced::widget::Id {
    iced::widget::Id::from(format!("decoder-{id}-text-{option}"))
}

/// The keys of the editor: Ctrl+Enter (Cmd+Enter on macOS) applies the draft, every other key edits it as
/// usual.
pub fn binding<M>(key_press: KeyPress, apply: M) -> Option<Binding<M>> {
    let focused = matches!(key_press.status, text_editor::Status::Focused { .. });
    let enter = matches!(
        key_press.key.as_ref(),
        keyboard::Key::Named(keyboard::key::Named::Enter)
    );
    if focused && enter && key_press.modifiers.command() {
        return Some(Binding::Custom(apply));
    }
    Binding::from_key_press(key_press)
}
