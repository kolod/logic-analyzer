//! The menu of a lane in the legend (`specs/028-channel-buses`, research R8): Make a bus on a
//! channel lane, and the actions of a bus on its header. The host gives the entries
//! (`Shell::lane_menu`); the menu is drawn over the signal area at the place of the right click, as
//! the menu of a tab is drawn over the window. Once open it takes the arrow keys, Enter and Escape.

use iced::widget::{button, column, container, mouse_area, stack, text, tooltip};
use iced::{Element, Length, Point};
use la_host::buses::{LaneAction, LaneMenuEntry};
use la_host::plan::LaneSlot;

use crate::app::Message;

/// The open menu of a lane.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    /// The lane, as `FramePlan::order()` lists it.
    pub slot: LaneSlot,
    /// Where the right click was, in the signal area.
    pub at: Point,
    /// Its entries, from the host.
    pub entries: Vec<LaneMenuEntry>,
    /// The entry the keyboard is on, if any.
    pub focus: Option<usize>,
}

impl Menu {
    /// Moves the keyboard to the next enabled entry, down or up, wrapping around.
    pub fn step(&mut self, down: bool) {
        let count = self.entries.len();
        if count == 0 {
            return;
        }
        let last = count.saturating_sub(1);
        let mut at = self.focus.unwrap_or(if down { last } else { 0 });
        for _ in 0..count {
            at = if down {
                at.checked_add(1).filter(|n| *n < count).unwrap_or(0)
            } else {
                at.checked_sub(1).unwrap_or(last)
            };
            if self.entries.get(at).is_some_and(|e| e.enabled) {
                self.focus = Some(at);
                return;
            }
        }
    }

    /// The entry the keyboard is on, when it can be chosen.
    #[must_use]
    pub fn focused(&self) -> Option<usize> {
        self.focus
            .filter(|at| self.entries.get(*at).is_some_and(|e| e.enabled))
    }
}

/// The message key of the label of an action.
#[must_use]
pub fn label_key(action: LaneAction) -> &'static str {
    match action {
        LaneAction::MakeBus(_) => "lane-menu-make-bus",
        LaneAction::ShowAsValue => "lane-menu-show-value",
        LaneAction::ShowAsLines => "lane-menu-show-lines",
        LaneAction::Fold => "lane-menu-fold",
        LaneAction::Unfold => "lane-menu-unfold",
        LaneAction::RenameBus => "lane-menu-rename-bus",
        LaneAction::Ungroup => "lane-menu-ungroup",
    }
}

/// The signal area with the menu over it: a click beside the menu closes it. `label` gives the text
/// of an action and `reason` the text of why an entry is disabled.
pub fn over<'a>(
    signal: Element<'a, Message>,
    menu: &Menu,
    label: impl Fn(LaneAction) -> String,
    reason: impl Fn(&la_host::notices::NoticeContent) -> String,
) -> Element<'a, Message> {
    let labels: Vec<String> = menu.entries.iter().map(|e| label(e.action)).collect();
    // The entries fill the menu, so the menu takes its width from its longest label (a box that
    // shrinks around entries that fill comes out with no width at all).
    let longest = labels.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let width =
        (f32::from(u16::try_from(longest).unwrap_or(u16::MAX)) * 7.5 + 32.0).clamp(140.0, 420.0);
    let mut items = column![].spacing(1).padding(4).width(Length::Fixed(width));
    for ((at, entry), name) in menu.entries.iter().enumerate().zip(labels) {
        let focused = menu.focus == Some(at);
        let item = button(text(name).size(13))
            .style(if focused {
                button::primary
            } else {
                button::text
            })
            .padding([4, 12])
            .width(Length::Fill)
            .on_press_maybe(entry.enabled.then_some(Message::LaneMenuChoose(at)));
        items = items.push(match &entry.reason {
            Some(why) if !entry.enabled => tooltip(
                item,
                container(text(reason(why)).size(12))
                    .padding(4)
                    .max_width(360)
                    .style(container::bordered_box),
                tooltip::Position::Bottom,
            )
            .into(),
            _ => Element::from(item),
        });
    }
    let box_ = container(items).style(container::bordered_box);
    let placed = container(box_).padding(iced::Padding {
        top: menu.at.y.max(0.0),
        left: menu.at.x.max(0.0),
        ..iced::Padding::ZERO
    });
    stack![
        signal,
        mouse_area(
            container(iced::widget::Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
        )
        .on_press(Message::MenuClosed)
        .on_right_press(Message::MenuClosed),
        placed,
    ]
    .into()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn entry(action: LaneAction, enabled: bool) -> LaneMenuEntry {
        LaneMenuEntry {
            action,
            enabled,
            reason: None,
        }
    }

    #[test]
    fn the_keyboard_steps_over_disabled_entries_and_wraps() {
        let mut menu = Menu {
            slot: LaneSlot::Bus(0),
            at: Point::ORIGIN,
            entries: vec![
                entry(LaneAction::ShowAsValue, true),
                entry(LaneAction::Fold, false),
                entry(LaneAction::Ungroup, true),
            ],
            focus: None,
        };
        menu.step(true);
        assert_eq!(menu.focus, Some(0));
        menu.step(true);
        assert_eq!(menu.focus, Some(2));
        menu.step(true);
        assert_eq!(menu.focus, Some(0));
        menu.step(false);
        assert_eq!(menu.focus, Some(2));
        assert_eq!(menu.focused(), Some(2));
    }

    #[test]
    fn a_menu_with_nothing_enabled_has_no_focus() {
        let mut menu = Menu {
            slot: LaneSlot::Channel(0),
            at: Point::ORIGIN,
            entries: vec![entry(
                LaneAction::MakeBus(la_host::BusFrom::Selection),
                false,
            )],
            focus: None,
        };
        menu.step(true);
        assert_eq!(menu.focused(), None);
    }
}
