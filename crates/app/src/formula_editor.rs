//! The editor of the formulas of a Logic expressions instance: the draft, Apply, Ctrl+Enter, the issues and
//! the inputs (`specs/030-logic-expressions/research.md` R10).
//!
//! The editor works for any text option (decoder API 2.2): the draft is the application's, and the setup
//! changes only when the draft is applied.

use std::collections::BTreeMap;

use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{self, Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, renderer};
use iced::keyboard;
use iced::touch;
use iced::widget::text_editor::{self, Binding, Content, KeyPress};
use iced::widget::{button, column, row, text};
use iced::{Element, Event, Fill, Font, Length, Rectangle, Renderer, Size, Theme};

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

    /// Whether a draft differs from the text of the setup.
    #[must_use]
    pub fn is_changed(&self, id: u32, option: &str) -> bool {
        self.drafts
            .get(&(id, option.to_owned()))
            .is_some_and(|d| d.content.text() != d.applied)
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
    /// The mark of a draft that differs from the setup.
    pub not_applied: String,
    /// The title of the list of inputs.
    pub inputs: String,
}

/// The editor of option `option` of instance `id`, with Apply, the mark of changes not applied, the issues of the
/// last refused text (`line:column  message`) and the inputs, or `None` when it has no draft yet. Leaving the
/// field (a mouse press outside it, or Escape) applies the draft.
#[must_use]
pub fn view<'a>(
    drafts: &'a Drafts,
    id: u32,
    option: &str,
    labels: Labels,
    issues: Vec<String>,
    inputs: Vec<InputRow>,
) -> Option<Element<'a, Message>> {
    let content = drafts.content(id, option)?;
    let edited = option.to_owned();
    let applied = option.to_owned();
    let escaped = option.to_owned();
    let pressed = option.to_owned();
    let editor = iced::widget::text_editor(content)
        .id(editor_id(id, option))
        .font(Font::MONOSPACE)
        .size(13)
        .height(EDITOR_HEIGHT)
        .on_action(move |action| Message::FormulaEdited(id, edited.clone(), action))
        .key_binding(move |key_press| {
            binding(
                key_press,
                Message::FormulaApplied(id, applied.clone()),
                Message::FormulaLeft(id, escaped.clone()),
            )
        });
    let editor = Leave {
        content: editor.into(),
        on_leave: Message::FormulaLeft(id, option.to_owned()),
    };
    let mut actions = row![
        button(text(labels.apply).size(12))
            .padding([2, 8])
            .on_press(Message::FormulaApplied(id, pressed))
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    if drafts.is_changed(id, option) {
        actions = actions.push(text(labels.not_applied).size(12).style(text::warning));
    }
    let mut block =
        column![text(labels.option).size(12), Element::from(editor), actions].spacing(3);
    if !issues.is_empty() {
        let mut list = column![].spacing(1);
        for issue in issues {
            list = list.push(
                text(issue)
                    .size(12)
                    .font(Font::MONOSPACE)
                    .style(text::danger),
            );
        }
        block = block.push(list);
    }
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

/// The keys of the editor: Ctrl+Enter (Cmd+Enter on macOS) applies the draft, Escape leaves the field (which
/// applies it too), every other key edits it as usual.
pub fn binding<M>(key_press: KeyPress, apply: M, leave: M) -> Option<Binding<M>> {
    let focused = matches!(key_press.status, text_editor::Status::Focused { .. });
    let named = |named| key_press.key.as_ref() == keyboard::Key::Named(named);
    if focused && named(keyboard::key::Named::Enter) && key_press.modifiers.command() {
        return Some(Binding::Custom(apply));
    }
    if focused && named(keyboard::key::Named::Escape) {
        return Some(Binding::Sequence(vec![
            Binding::Unfocus,
            Binding::Custom(leave),
        ]));
    }
    Binding::from_key_press(key_press)
}

/// Whether a widget under an operation has the focus.
struct Focused(bool);

impl Operation for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(
        &mut self,
        _id: Option<&widget::Id>,
        _bounds: Rectangle,
        state: &mut dyn Focusable,
    ) {
        self.0 |= state.is_focused();
    }
}

/// The editor, and a message when the user leaves it with the mouse: a press outside it while it has the focus.
/// The editor of iced 0.14 drops its focus then without telling, so the press is seen before the editor gets it.
struct Leave<'a> {
    content: Element<'a, Message>,
    on_leave: Message,
}

impl Widget<Message, Theme, Renderer> for Leave<'_> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        match tree.children.first_mut() {
            Some(child) => self.content.as_widget_mut().layout(child, renderer, limits),
            None => layout::Node::new(Size::ZERO),
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(child) = tree.children.first_mut() {
            self.content
                .as_widget_mut()
                .operate(child, layout, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Some(child) = tree.children.first_mut() else {
            return;
        };
        let pressed = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(touch::Event::FingerPressed { .. })
        );
        let leaving = pressed && !cursor.is_over(layout.bounds()) && {
            let mut focused = Focused(false);
            self.content
                .as_widget_mut()
                .operate(child, layout, renderer, &mut focused);
            focused.0
        };
        self.content.as_widget_mut().update(
            child, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if leaving {
            shell.publish(self.on_leave.clone());
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        tree.children
            .first()
            .map_or(mouse::Interaction::None, |child| {
                self.content
                    .as_widget()
                    .mouse_interaction(child, layout, cursor, viewport, renderer)
            })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(child) = tree.children.first() {
            self.content
                .as_widget()
                .draw(child, renderer, theme, style, layout, cursor, viewport);
        }
    }
}

impl<'a> From<Leave<'a>> for Element<'a, Message> {
    fn from(leave: Leave<'a>) -> Self {
        Element::new(leave)
    }
}
