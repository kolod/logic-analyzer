//! How channels are shown: names, colours, order and visibility.
//!
//! The presentation is the user's choice, kept apart from the signal data: the capture is never
//! changed by it. Names are user text: they are sanitized for display and never translated.

use la_decoders::ChannelRef;
use la_devices::ChannelSet;
use std::collections::BTreeMap;

use crate::sanitize::{MAX_NAME_CHARS, sanitize_text};

/// The number of colours of the built-in palette.
pub const PALETTE_SIZE: u8 = 16;
/// The shortest height a user can give a signal.
pub const MIN_HEIGHT: u16 = 24;
/// The longest height a user can give a signal.
pub const MAX_HEIGHT: u16 = 240;

/// The colour of a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colour {
    /// An entry of the built-in palette (`0..PALETTE_SIZE`), which the theme maps to a colour
    /// that is legible on light, dark and high-contrast backgrounds.
    Palette(u8),
    /// A colour the user picked.
    Rgb(u8, u8, u8),
}

/// How one channel is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStyle {
    /// The channel number in the capture.
    pub index: u8,
    /// The user's name for it (sanitized, possibly empty: the interface then shows its default
    /// label).
    pub name: String,
    /// The colour of its waveform.
    pub colour: Colour,
    /// Whether it is shown.
    pub visible: bool,
    /// The height of its signal in logical pixels: 0 is automatic, otherwise
    /// [`MIN_HEIGHT`]`..=`[`MAX_HEIGHT`].
    pub height: u16,
}

/// A virtual channel shown as a lane (`specs/027-virtual-channels`, data-model.md): it is shown,
/// moved, renamed, recoloured, hidden and given a height like a channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualLane {
    /// The channel shown: always a [`ChannelRef::Virtual`].
    pub channel: ChannelRef,
    /// The user's name for it in the view (sanitized; empty: the channel's own name).
    pub name: String,
    /// The colour of its waveform.
    pub colour: Colour,
    /// Whether it is shown; a hidden lane stays in the list.
    pub visible: bool,
    /// The height of its signal in logical pixels: 0 is automatic, otherwise
    /// [`MIN_HEIGHT`]`..=`[`MAX_HEIGHT`].
    pub height: u16,
    /// Its place among the shown lanes.
    pub slot: u16,
}

/// The colour a virtual lane gets when it is shown: a palette colour picked by the channel, so that
/// the pins of one instance differ from each other.
#[must_use]
pub fn virtual_lane_colour(channel: ChannelRef) -> Colour {
    match channel {
        ChannelRef::Virtual { instance, channel } => {
            let index = u32::from(channel)
                .wrapping_add(instance.wrapping_mul(3))
                .checked_rem(u32::from(PALETTE_SIZE))
                .unwrap_or(0);
            Colour::Palette(u8::try_from(index).unwrap_or(0))
        }
        _ => Colour::Palette(0),
    }
}

/// The colour of virtual channel `channel`: the colour of its lane `lane` when it has one, shown
/// or hidden, otherwise the colour its lane gets when it is shown.
#[must_use]
pub fn virtual_colour(lane: Option<&VirtualLane>, channel: ChannelRef) -> Colour {
    lane.map_or_else(|| virtual_lane_colour(channel), |l| l.colour)
}

/// A change of how a virtual lane is shown (`Command::EditVirtualLane`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaneEdit {
    /// A new name (sanitized; empty gives the channel's own name back).
    Rename(String),
    /// A new colour.
    Colour(Colour),
    /// Shown or hidden.
    Visible(bool),
    /// A new height (0: automatic).
    Height(u16),
}

/// The presentation of every channel of a capture, in display order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Presentation {
    /// One entry per channel of the capture, in display order.
    pub channels: Vec<ChannelStyle>,
    /// The height the user gave the lane of a decoder instance (absent: automatic), by instance.
    /// Kept in the session file with the heights of the channels.
    pub decoder_heights: BTreeMap<u32, u16>,
    /// Where the user put the lane of a decoder instance among the shown lanes, by instance (absent:
    /// after the channels, in stack order). Like the order of the channels, not saved.
    pub decoder_slots: BTreeMap<u32, u16>,
    /// The virtual channels shown as lanes, each at its own place among the shown lanes.
    pub virtual_lanes: Vec<VirtualLane>,
    /// The buses of the capture (`specs/028-channel-buses`), in the order they were made.
    pub buses: Vec<crate::buses::Bus>,
    /// The id the next bus gets: ids are never reused within a capture.
    pub next_bus_id: u32,
}

impl Presentation {
    /// The defaults for a capture of `channel_count` channels of which those in `enabled_mask`
    /// were enabled: index order, palette colours cycled, only the enabled channels shown.
    #[must_use]
    pub fn defaults(channel_count: u8, enabled: ChannelSet) -> Self {
        let channels = (0..channel_count)
            .map(|index| ChannelStyle {
                index,
                name: String::new(),
                colour: Colour::Palette(index % PALETTE_SIZE),
                visible: enabled.contains(index),
                height: 0,
            })
            .collect();
        Self {
            channels,
            ..Self::default()
        }
    }

    /// Makes the list exactly `channel_count` long. What the user set for the channels that stay
    /// (name, colour, order) is kept; a new channel is shown when `enabled_mask` records it.
    ///
    /// The channels past the count leave their buses; the ids of the buses this ungroups (fewer
    /// than two lines left) are returned.
    pub fn resize(&mut self, channel_count: u8, enabled: ChannelSet) -> Vec<u32> {
        self.channels.retain(|s| s.index < channel_count);
        let ungrouped = self.drop_bus_lines(
            |channel| matches!(channel, ChannelRef::Physical(index) if index >= channel_count),
        );
        for index in 0..channel_count {
            if !self.channels.iter().any(|s| s.index == index) {
                self.channels.push(ChannelStyle {
                    index,
                    name: String::new(),
                    colour: Colour::Palette(index % PALETTE_SIZE),
                    visible: enabled.contains(index),
                    height: 0,
                });
            }
        }
        ungrouped
    }

    /// The bus `channel` is a line of, by id.
    #[must_use]
    pub fn bus_of(&self, channel: ChannelRef) -> Option<u32> {
        self.buses.iter().find(|b| b.holds(channel)).map(|b| b.id)
    }

    /// The bus with id `id`.
    #[must_use]
    pub fn bus(&self, id: u32) -> Option<&crate::buses::Bus> {
        self.buses.iter().find(|b| b.id == id)
    }

    /// The bus with id `id`, to change it.
    pub fn bus_mut(&mut self, id: u32) -> Option<&mut crate::buses::Bus> {
        self.buses.iter_mut().find(|b| b.id == id)
    }

    /// Takes the lines whose channel `gone` picks out of their buses, and ungroups the buses left
    /// with fewer than two lines. Returns the ids of the buses it ungrouped.
    pub fn drop_bus_lines(&mut self, gone: impl Fn(ChannelRef) -> bool) -> Vec<u32> {
        let mut ungrouped = Vec::new();
        self.buses.retain_mut(|bus| {
            bus.lines.retain(|line| !gone(line.channel));
            if bus.lines.len() < 2 {
                ungrouped.push(bus.id);
                false
            } else {
                true
            }
        });
        ungrouped
    }

    /// Sets the flag of every channel below `limit` from the recording mask: the one flag of a
    /// channel means both "shown" and "recorded by the next capture". Channels at or above the
    /// limit (a capture opened from a file made with a bigger device) keep their flag.
    pub fn visible_from_mask(&mut self, enabled: ChannelSet, limit: u8) {
        for style in self.channels.iter_mut().filter(|s| s.index < limit) {
            style.visible = enabled.contains(style.index);
        }
    }

    /// The channels whose flag is on.
    #[must_use]
    pub fn visible_mask(&self) -> ChannelSet {
        let mut set = ChannelSet::empty();
        for style in self.channels.iter().filter(|s| s.visible) {
            set.insert(style.index);
        }
        set
    }

    fn style_mut(&mut self, channel: u8) -> Option<&mut ChannelStyle> {
        self.channels.iter_mut().find(|s| s.index == channel)
    }

    /// Renames a channel (the name is sanitized). `false` if the channel does not exist.
    pub fn rename(&mut self, channel: u8, name: &str) -> bool {
        self.style_mut(channel)
            .map(|s| {
                s.name = sanitize_text(name, MAX_NAME_CHARS);
            })
            .is_some()
    }

    /// Changes the colour of a channel. `false` if the channel does not exist.
    pub fn set_colour(&mut self, channel: u8, colour: Colour) -> bool {
        let colour = match colour {
            Colour::Palette(index) => Colour::Palette(index % PALETTE_SIZE),
            rgb @ Colour::Rgb(..) => rgb,
        };
        self.style_mut(channel).map(|s| s.colour = colour).is_some()
    }

    /// Shows or hides a channel. `false` if the channel does not exist.
    pub fn set_visible(&mut self, channel: u8, visible: bool) -> bool {
        self.style_mut(channel)
            .map(|s| s.visible = visible)
            .is_some()
    }

    /// Sets the height of a channel's signal: 0 is automatic, anything else is limited to
    /// `MIN_HEIGHT..=MAX_HEIGHT`. `false` if the channel does not exist.
    pub fn set_height(&mut self, channel: u8, height: u16) -> bool {
        let height = if height == 0 {
            0
        } else {
            height.clamp(MIN_HEIGHT, MAX_HEIGHT)
        };
        self.style_mut(channel).map(|s| s.height = height).is_some()
    }

    /// Makes every height automatic.
    pub fn clear_heights(&mut self) {
        for style in &mut self.channels {
            style.height = 0;
        }
        for lane in &mut self.virtual_lanes {
            lane.height = 0;
        }
        self.decoder_heights.clear();
    }

    /// Sets the height of the lane of a decoder instance: 0 is automatic, anything else is limited to
    /// `MIN_HEIGHT..=MAX_HEIGHT`.
    pub fn set_decoder_height(&mut self, instance: u32, height: u16) {
        if height == 0 {
            self.decoder_heights.remove(&instance);
        } else {
            self.decoder_heights
                .insert(instance, height.clamp(MIN_HEIGHT, MAX_HEIGHT));
        }
    }

    /// Forgets what the user chose for the lane of a decoder instance that is gone, and removes the
    /// lanes of its virtual channels.
    pub fn forget_decoder(&mut self, instance: u32) {
        self.decoder_heights.remove(&instance);
        self.decoder_slots.remove(&instance);
        self.virtual_lanes.retain(|lane| {
            !matches!(lane.channel, ChannelRef::Virtual { instance: i, .. } if i == instance)
        });
        // Its channels leave their buses too.
        self.drop_bus_lines(
            |channel| matches!(channel, ChannelRef::Virtual { instance: i, .. } if i == instance),
        );
    }

    /// The lane of virtual channel `channel`, if it is in the list.
    #[must_use]
    pub fn virtual_lane(&self, channel: ChannelRef) -> Option<&VirtualLane> {
        self.virtual_lanes.iter().find(|l| l.channel == channel)
    }

    /// Applies `edit` to the lane of `channel`. `false` if there is no such lane.
    pub fn edit_virtual_lane(&mut self, channel: ChannelRef, edit: &LaneEdit) -> bool {
        let Some(lane) = self.virtual_lanes.iter_mut().find(|l| l.channel == channel) else {
            return false;
        };
        match edit {
            LaneEdit::Rename(name) => lane.name = sanitize_text(name, MAX_NAME_CHARS),
            LaneEdit::Colour(Colour::Palette(index)) => {
                lane.colour = Colour::Palette(index % PALETTE_SIZE);
            }
            LaneEdit::Colour(rgb) => lane.colour = *rgb,
            LaneEdit::Visible(visible) => lane.visible = *visible,
            LaneEdit::Height(0) => lane.height = 0,
            LaneEdit::Height(height) => lane.height = (*height).clamp(MIN_HEIGHT, MAX_HEIGHT),
        }
        true
    }

    /// Makes every lane of a decoder follow the channels again.
    pub fn clear_decoder_slots(&mut self) {
        self.decoder_slots.clear();
    }

    /// Moves the entry at position `from` of the order to position `to`. `false` if either is
    /// outside the order.
    pub fn move_channel(&mut self, from: usize, to: usize) -> bool {
        if from >= self.channels.len() || to >= self.channels.len() {
            return false;
        }
        let style = self.channels.remove(from);
        self.channels.insert(to, style);
        true
    }
}
