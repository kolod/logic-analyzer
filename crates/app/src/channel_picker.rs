//! The channel picker: one widget for every signal role of every decoder, grouped, filtered as one
//! types, with a button to pick a lane in the signal view (`specs/027-virtual-channels`, research R14).
//!
//! The host gives the rows (`Shell::channel_choices`); the application turns them into [`Row`]s in
//! the current language and colours, and this module only lays them out. Closed, the picker is a
//! button with the swatch, the name and the dimmed identifier of the channel assigned (or "not
//! assigned"). Open, it is a filter field over a scrollable list of group titles and rows; the
//! field takes the focus, Enter picks the first row that matches, Escape or a click outside
//! closes it.

use iced::widget::{Space, button, column, container, row, scrollable, text, text_input, tooltip};
use iced::{Alignment, Border, Color, Element, Length::Fill, Theme};
use la_decoders::ChannelRef;

use crate::app::Message;
use crate::icons::{Icon, plain_icon};

/// The id of the filter field, which takes the focus when the picker opens.
pub const FILTER_INPUT: &str = "channel-picker-filter";

/// The most a list is high before it scrolls, in logical pixels.
const LIST_HEIGHT: f32 = 280.0;

/// The side of a colour swatch.
const SWATCH: f32 = 10.0;

/// A row of the picker, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The channel, `None` for the "none" row.
    pub channel: Option<ChannelRef>,
    /// The title of its group; a title is drawn where it changes.
    pub group: String,
    /// The short name (`P0`), or the text of the "none" row.
    pub name: String,
    /// The identifier (`pcf8574_1.P0`), drawn dimmed after the name when it differs from it.
    pub identifier: String,
    /// The colour of the channel's lane, if it has one.
    pub colour: Option<Color>,
    /// A dimmed note after the identifier, e.g. "used by Clock".
    pub note: Option<String>,
    /// Drawn dimmed: another role of the same instance reads it.
    pub dimmed: bool,
    /// A bus that fills the whole bus role (`specs/028-channel-buses`): the prefix of the role and
    /// the bus. Only the first line of a bus role lists buses.
    pub bus: Option<(String, u32)>,
}

/// The texts of a picker in the current language.
#[derive(Debug, Clone)]
pub struct Texts {
    /// The closed picker of a role with no channel.
    pub unassigned: String,
    /// The placeholder of the filter field.
    pub filter: String,
    /// The tooltip of the pick button.
    pub pick: String,
    /// The list when no row matches the filter.
    pub no_match: String,
}

/// A picker for the role `role` of instance `instance`.
pub struct Picker<'a> {
    /// The instance.
    pub instance: u32,
    /// The role (a signal role, or a bus line `d3`).
    pub role: String,
    /// The rows, in the host's order.
    pub rows: Vec<Row>,
    /// The channel assigned now.
    pub current: Option<ChannelRef>,
    /// Whether the list is open.
    pub open: bool,
    /// The text of the filter field.
    pub filter: &'a str,
    /// The texts.
    pub texts: Texts,
}

/// Whether `row` matches the filter: the filter, trimmed, is found in its name or identifier,
/// ignoring case. An empty filter matches every row.
#[must_use]
pub fn matches(row: &Row, filter: &str) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty()
        || row.name.to_lowercase().contains(&filter)
        || row.identifier.to_lowercase().contains(&filter)
}

/// The first row that matches the filter: the row Enter picks.
#[must_use]
pub fn first_match<'r>(rows: &'r [Row], filter: &str) -> Option<&'r Row> {
    rows.iter().find(|row| matches(row, filter))
}

/// The style of dimmed text.
fn dim(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme.palette().text.scale_alpha(0.55)),
    }
}

/// A small square in the colour of the channel's lane, or an empty space of the same size.
fn swatch<'a>(colour: Option<Color>) -> Element<'a, Message> {
    let square = Space::new().width(SWATCH).height(SWATCH);
    match colour {
        Some(colour) => container(square)
            .style(move |_: &Theme| container::Style {
                background: Some(colour.into()),
                border: Border::default().rounded(2.0),
                ..container::Style::default()
            })
            .into(),
        None => square.into(),
    }
}

/// The swatch, the name, the identifier (when it says more than the name) and the note of a row.
fn label<'a>(row: &Row) -> Element<'a, Message> {
    let mut line = row![swatch(row.colour)]
        .spacing(6)
        .align_y(Alignment::Center);
    let name = text(row.name.clone()).size(13);
    line = line.push(if row.dimmed { name.style(dim) } else { name });
    if !row.identifier.is_empty() && row.identifier != row.name {
        line = line.push(text(row.identifier.clone()).size(11).style(dim));
    }
    if let Some(note) = &row.note {
        line = line.push(text(note.clone()).size(11).style(dim));
    }
    // A long name (in German, say) puts the identifier and the note on the next line instead of
    // cutting them.
    line.wrap().vertical_spacing(1).into()
}

/// The picker: the closed button, with the list under it when it is open, and the pick button.
pub fn view(picker: Picker<'_>) -> Element<'_, Message> {
    let Picker {
        instance,
        role,
        rows,
        current,
        open,
        filter,
        texts,
    } = picker;
    let shown = rows
        .iter()
        .find(|r| r.channel.is_some() && r.channel == current);
    let closed: Element<'_, Message> = match shown {
        Some(row) => label(row),
        None => text(texts.unassigned.clone()).size(13).style(dim).into(),
    };
    let underlay = button(container(closed).width(Fill))
        .width(Fill)
        .padding([3, 6])
        .style(button::secondary)
        .on_press(Message::PickerOpen(instance, role.to_owned()));
    let mut list = column![].spacing(1);
    let mut group: Option<&str> = None;
    let mut any = false;
    for row in rows.iter().filter(|r| matches(r, filter)) {
        any = true;
        if group != Some(row.group.as_str()) && !row.group.is_empty() {
            list =
                list.push(container(text(row.group.clone()).size(11).style(dim)).padding([4, 4]));
        }
        group = Some(row.group.as_str());
        let selected = row.bus.is_none() && row.channel == current;
        let choose = match &row.bus {
            Some((prefix, bus)) => Message::PickerChooseBus(instance, prefix.clone(), *bus),
            None => Message::PickerChoose(instance, role.to_owned(), row.channel),
        };
        list = list.push(
            button(label(row))
                .width(Fill)
                .padding([3, 8])
                .style(if selected {
                    button::primary
                } else {
                    button::text
                })
                .on_press(choose),
        );
    }
    if !any {
        list = list.push(container(text(texts.no_match.clone()).size(12).style(dim)).padding(6));
    }
    let overlay = container(
        column![
            text_input(&texts.filter, filter)
                .id(FILTER_INPUT)
                .size(13)
                .on_input(Message::PickerFilter)
                .on_submit(Message::PickerSubmit),
            container(scrollable(list).width(Fill)).max_height(LIST_HEIGHT),
        ]
        .spacing(4),
    )
    .padding(4)
    .width(Fill)
    .style(container::bordered_box);
    // No width of its own: the list is as wide as the closed picker (a `Fill` would make it as
    // wide as the window).
    let drop_down = iced_aw::DropDown::new(underlay, overlay, open)
        .alignment(iced_aw::drop_down::Alignment::Bottom)
        .on_dismiss(Message::PickerClose);
    let pick = tooltip(
        button(plain_icon(Icon::Pick, false))
            .padding(2)
            .style(button::text)
            .on_press(Message::Run(la_host::Command::BeginChannelPick {
                id: instance,
                role: role.to_owned(),
            })),
        container(text(texts.pick).size(12))
            .padding(4)
            .style(container::bordered_box),
        tooltip::Position::Top,
    );
    row![drop_down, pick]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    fn row(name: &str, identifier: &str) -> Row {
        Row {
            channel: Some(ChannelRef::Constant(false)),
            group: String::new(),
            name: name.into(),
            identifier: identifier.into(),
            colour: None,
            note: None,
            dimmed: false,
            bus: None,
        }
    }

    #[test]
    fn the_filter_ignores_case_and_looks_at_the_name_and_the_identifier() {
        let pin = row("P2", "pcf8574_1.P2");
        assert!(matches(&pin, ""));
        assert!(matches(&pin, "  p2 "));
        assert!(matches(&pin, "PCF8574_1"));
        assert!(!matches(&pin, "p3"));
        let rows = [row("SCL", "SCL"), pin.clone(), row("P2", "pcf8574_2.P2")];
        assert_eq!(first_match(&rows, "p2"), Some(&pin));
        assert_eq!(first_match(&rows, "nothing"), None);
    }
}
