//! The row of tabs above the status line (`specs/026-capture-tabs`, research R8): the Capture tab,
//! the `>>` button, then the other tabs in a row that scrolls sideways. A right click on a tab
//! opens its menu: **Close**, **Clear** and **Copy to**.

use iced::widget::{button, column, container, mouse_area, row, scrollable, text, tooltip};
use iced::{Element, Length};
use la_host::Command;
use la_host::State;
use la_host::tabs::{CopyWhat, TabKind, TabView};

use crate::app::Message;

/// The id of the scrollable row of the other tabs.
pub const ROW_ID: &str = "tab-row";

/// Where the scrolling row should be for the shown tab to be in view: a fraction of its width
/// (0 at the left end, 1 at the right end), `None` when the shown tab is the Capture tab, which
/// is outside the row.
#[must_use]
pub fn scroll_fraction(state: &State) -> Option<f32> {
    let others: Vec<u32> = state
        .tabs
        .iter()
        .filter(|t| t.kind != TabKind::Capture)
        .map(|t| t.id)
        .collect();
    let index = others.iter().position(|id| *id == state.shown_tab)?;
    let last = others.len().saturating_sub(1);
    if last == 0 {
        return Some(0.0);
    }
    #[allow(clippy::cast_precision_loss)]
    Some(index as f32 / last as f32)
}

/// The texts of the row that do not come from the tabs.
pub struct Texts {
    /// Tooltip of `>>`.
    pub keep: String,
    /// Tooltip of a tab while tabs cannot be switched.
    pub locked: String,
}

/// The open menu of a tab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Menu {
    /// The tab whose menu it is.
    pub tab: u32,
    /// The open submenu of **Copy to**, if any.
    pub copy: Option<CopyWhat>,
    /// Where the pointer was when it was opened, in the window's layout coordinates.
    pub at: iced::Point,
}

/// The texts of the menu of a tab.
pub struct MenuTexts {
    /// **Close**.
    pub close: String,
    /// **Clear**.
    pub clear: String,
    /// **Copy to** (the heading of the three submenus).
    pub copy: String,
    /// The submenu that copies the decoders.
    pub decoders: String,
    /// The submenu that copies the channel settings.
    pub channels: String,
    /// The submenu that copies both.
    pub all: String,
}

/// An entry of the menu; disabled when `message` is `None`.
fn entry<'a>(label: String, message: Option<Message>) -> Element<'a, Message> {
    button(text(label).size(13))
        .style(button::text)
        .padding([4, 12])
        .width(Length::Shrink)
        .on_press_maybe(message)
        .into()
}

/// The menu of a tab, drawn over the window just above the row of tabs.
///
/// It opens at the place of the click, upwards (the row is at the bottom of the window): its bottom
/// edge is at the pointer, and its left edge, or its right edge in the right half of a window
/// `width` wide, too.
pub fn menu_view<'a>(
    state: &State,
    menu: Menu,
    texts: &MenuTexts,
    width: Option<f32>,
) -> Element<'a, Message> {
    let locked = state.tabs_locked;
    let kind = state
        .tabs
        .iter()
        .find(|t| t.id == menu.tab)
        .map_or(TabKind::Kept, |t| t.kind);
    let others: Vec<&TabView> = state.tabs.iter().filter(|t| t.id != menu.tab).collect();
    let mut items = column![].spacing(1).padding(4);
    items = items.push(if kind == TabKind::Capture {
        entry(
            texts.clear.clone(),
            (!locked).then_some(Message::Run(Command::NewCapture)),
        )
    } else {
        entry(
            texts.close.clone(),
            (!locked).then_some(Message::Run(Command::CloseTab(menu.tab))),
        )
    });
    let copy_enabled = !locked && !others.is_empty();
    for (what, label) in [
        (CopyWhat::Decoders, &texts.decoders),
        (CopyWhat::ChannelSettings, &texts.channels),
        (CopyWhat::All, &texts.all),
    ] {
        let open = menu.copy == Some(what);
        let mark = if open { "\u{25be}" } else { "\u{25b8}" };
        items = items.push(entry(
            format!("{} \u{2192} {label}  {mark}", texts.copy),
            copy_enabled.then_some(Message::TabCopyMenu(what)),
        ));
        if copy_enabled && open {
            for target in &others {
                items = items.push(
                    container(entry(
                        target.label.clone(),
                        Some(Message::Run(Command::CopyToTab {
                            from: menu.tab,
                            to: target.id,
                            what,
                        })),
                    ))
                    .padding(iced::Padding {
                        left: 16.0,
                        ..iced::Padding::ZERO
                    }),
                );
            }
        }
    }
    let x = menu.at.x.max(0.0);
    let up = container(container(items).style(container::bordered_box))
        .align_bottom(Length::Fixed(menu.at.y.max(1.0)));
    if width.is_some_and(|w| x > w / 2.0) {
        container(up).align_right(Length::Fixed(x)).into()
    } else {
        container(up)
            .padding(iced::Padding {
                left: x,
                ..iced::Padding::ZERO
            })
            .into()
    }
}

/// One tab: its label (with a mark when unsaved) and its tooltip.
fn tab<'a>(view: &TabView, shown: bool, locked: bool, texts: &Texts) -> Element<'a, Message> {
    let label = if view.unsaved {
        format!("{} \u{2022}", view.label)
    } else {
        view.label.clone()
    };
    let mut press = button(text(label).size(13))
        .padding([3, 10])
        .style(if shown {
            button::primary
        } else {
            button::secondary
        });
    if !locked && !shown {
        press = press.on_press(Message::Run(Command::ShowTab(view.id)));
    }
    let tip = if locked && !shown {
        texts.locked.clone()
    } else {
        view.tooltip.clone()
    };
    let press = tooltip(
        press,
        container(text(tip).size(12))
            .padding(4)
            .style(container::bordered_box),
        tooltip::Position::Top,
    );
    mouse_area(press)
        .on_right_press(Message::TabMenu(view.id))
        .into()
}

/// The row.
pub fn view<'a>(state: &State, texts: &Texts) -> Element<'a, Message> {
    let locked = state.tabs_locked;
    let mut first = row![].spacing(4).align_y(iced::Alignment::Center);
    let mut others = row![].spacing(4).align_y(iced::Alignment::Center);
    for view in &state.tabs {
        let shown = view.id == state.shown_tab;
        let element = tab(view, shown, locked, texts);
        if view.kind == TabKind::Capture {
            first = first.push(element);
        } else {
            others = others.push(element);
        }
    }
    let capture_shown = state.tabs.first().is_some_and(|t| t.id == state.shown_tab);
    // A drawn icon, not a glyph: it is centred on the tabs whatever the font.
    let enabled = !locked && capture_shown && state.capture.is_some();
    let mut keep = button(crate::icons::plain_icon(crate::icons::Icon::Keep, !enabled))
        .padding([0, 6])
        .style(button::text);
    if enabled {
        keep = keep.on_press(Message::Run(Command::KeepCapture));
    }
    let keep = tooltip(
        keep,
        container(text(texts.keep.clone()).size(12))
            .padding(4)
            .style(container::bordered_box),
        tooltip::Position::Top,
    );
    let others = scrollable(others)
        .id(ROW_ID)
        .horizontal()
        .width(Length::Fill);
    // While the pointer is over the row its moves are followed, so that a menu opens where it is.
    mouse_area(
        container(
            row![first, keep, others]
                .spacing(4)
                .align_y(iced::Alignment::Center),
        )
        .padding([2, 6])
        .width(Length::Fill),
    )
    .on_enter(Message::TabRowHover(true))
    .on_exit(Message::TabRowHover(false))
    .into()
}
