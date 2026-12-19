//! Channel buses (`specs/028-channel-buses`): channels named alike grouped into one bus, shown as
//! its lines or as one lane with its value, the rule of names that makes them, and the value of a bus
//! over the window.
//!
//! A bus is part of the presentation of a capture (research R1): no decoder reads it, and a setup
//! that was filled from a bus refers to its channels.

use la_decoders::ChannelRef;

use crate::channels::name_key;
use crate::plan::{BusLinePlan, BusPlan, FramePlan, LaneSlot};
use crate::presentation::Colour;

/// The most bits a bus spans, from its lowest number to its highest (the widest bus of the
/// supported devices).
pub const MAX_BUS_BITS: u32 = 32;

/// How a bus is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusMode {
    /// Its lines one by one, under a header that can be folded.
    Lines,
    /// One lane with its value in hexadecimal.
    Hex,
    /// A way of showing of a later version (2 to 255 in a session file): drawn as [`BusMode::Hex`]
    /// and written back as it was read.
    Other(u8),
}

impl BusMode {
    /// The byte that stands for the mode in a session file.
    #[must_use]
    pub fn byte(self) -> u8 {
        match self {
            Self::Lines => 0,
            Self::Hex => 1,
            Self::Other(byte) => byte,
        }
    }

    /// The mode a byte of a session file stands for.
    #[must_use]
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Lines,
            1 => Self::Hex,
            other => Self::Other(other),
        }
    }

    /// Whether the bus is drawn as one lane with its value.
    #[must_use]
    pub fn shows_value(self) -> bool {
        self != Self::Lines
    }
}

/// A line of a bus: a channel and its bit in the value (its number minus the lowest number).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusLine {
    /// The bit, below the width of the bus.
    pub bit: u8,
    /// The channel: physical or virtual, never a constant.
    pub channel: ChannelRef,
}

/// A bus of a capture (data-model.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bus {
    /// Unique within the capture, never reused.
    pub id: u32,
    /// The user's name (sanitized, no dot); empty: the default name.
    pub name: String,
    /// The number of bit 0.
    pub low: u32,
    /// The bits it spans, 1 to [`MAX_BUS_BITS`]; the bits with no line are missing.
    pub width: u8,
    /// Its lines in increasing bit, at least two.
    pub lines: Vec<BusLine>,
    /// How it is shown.
    pub mode: BusMode,
    /// Shown as lines: only the header is shown.
    pub folded: bool,
    /// Its colour; `None`: the colour of its bit 0.
    pub colour: Option<Colour>,
    /// The height of its lane in logical pixels (0: automatic).
    pub height: u16,
}

impl Bus {
    /// Whether `channel` is one of its lines.
    #[must_use]
    pub fn holds(&self, channel: ChannelRef) -> bool {
        self.lines.iter().any(|l| l.channel == channel)
    }

    /// The number of its highest bit.
    #[must_use]
    pub fn high(&self) -> u32 {
        self.low
            .saturating_add(u32::from(self.width))
            .saturating_sub(1)
    }

    /// Its lines in short form: `D[7:0]` for the prefix `D`, or `D[3]` for a width of one.
    #[must_use]
    pub fn short_form(&self, prefix: &str) -> String {
        if self.width <= 1 {
            format!("{}[{}]", prefix.trim_end(), self.low)
        } else {
            format!("{}[{}:{}]", prefix.trim_end(), self.high(), self.low)
        }
    }
}

/// What the rule of names makes of a list of channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusLines {
    /// The prefix the channels share, as the first channel writes it.
    pub prefix: String,
    /// The number of bit 0.
    pub low: u32,
    /// The bits spanned.
    pub width: u8,
    /// The lines in increasing bit.
    pub lines: Vec<BusLine>,
}

/// Why channels cannot form a bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusRefusalReason {
    /// A number is there twice (`D1` and `D01`).
    Repeat,
    /// The prefix differs from the first channel's.
    OtherPrefix,
    /// The name does not end with a number, or the number is too large.
    NoNumber,
    /// The channel is already in a bus.
    InBus,
    /// The lines span more than [`MAX_BUS_BITS`] bits.
    TooWide,
    /// Fewer than two channels.
    TooFew,
}

impl BusRefusalReason {
    /// The stable code of the refusal (`bus.repeat` …).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Repeat => "bus.repeat",
            Self::OtherPrefix => "bus.other_prefix",
            Self::NoNumber => "bus.no_number",
            Self::InBus => "bus.in_bus",
            Self::TooWide => "bus.too_wide",
            Self::TooFew => "bus.too_few",
        }
    }
}

/// A refusal of the rule: the first channel that breaks it, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusRefusal {
    /// The channel; `None` when there was no channel at all.
    pub channel: Option<ChannelRef>,
    /// The reason.
    pub reason: BusRefusalReason,
}

/// Splits an identifier into its prefix and the number its trailing ASCII digits make; `None` when
/// it has no trailing digits or the number does not fit in `u32`.
#[must_use]
pub fn split_number(identifier: &str) -> Option<(&str, u32)> {
    let prefix = identifier.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = identifier.get(prefix.len()..)?;
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u32>().ok().map(|number| (prefix, number))
}

/// The rule of names (research R2): every channel's identifier is the same prefix, ignoring case,
/// followed by a number; no number twice; at least two channels; at most [`MAX_BUS_BITS`] bits from
/// the lowest number to the highest; none in a bus (`in_bus`). The first channel that breaks it, in
/// the order given, is the one refused.
///
/// # Errors
///
/// The refusal, with the channel and the reason.
pub fn bus_rule(
    channels: &[(ChannelRef, String)],
    in_bus: impl Fn(ChannelRef) -> bool,
) -> Result<BusLines, BusRefusal> {
    let refuse = |channel: ChannelRef, reason| BusRefusal {
        channel: Some(channel),
        reason,
    };
    let mut prefix: Option<(String, String)> = None;
    let mut numbered: Vec<(u32, ChannelRef)> = Vec::new();
    let mut low = u32::MAX;
    let mut high = 0_u32;
    for (channel, identifier) in channels {
        let Some((stem, number)) = split_number(identifier) else {
            return Err(refuse(*channel, BusRefusalReason::NoNumber));
        };
        match &prefix {
            None => prefix = Some((stem.to_owned(), name_key(stem))),
            Some((_, key)) if *key != name_key(stem) => {
                return Err(refuse(*channel, BusRefusalReason::OtherPrefix));
            }
            Some(_) => {}
        }
        if in_bus(*channel) {
            return Err(refuse(*channel, BusRefusalReason::InBus));
        }
        if numbered.iter().any(|(n, _)| *n == number) {
            return Err(refuse(*channel, BusRefusalReason::Repeat));
        }
        low = low.min(number);
        high = high.max(number);
        if high.saturating_sub(low) >= MAX_BUS_BITS {
            return Err(refuse(*channel, BusRefusalReason::TooWide));
        }
        numbered.push((number, *channel));
    }
    let (Some((prefix, _)), true) = (prefix, numbered.len() >= 2) else {
        return Err(BusRefusal {
            channel: channels.first().map(|(c, _)| *c),
            reason: BusRefusalReason::TooFew,
        });
    };
    numbered.sort_unstable_by_key(|(n, _)| *n);
    let lines = numbered
        .iter()
        .filter_map(|(number, channel)| {
            let bit = u8::try_from(number.checked_sub(low)?).ok()?;
            Some(BusLine {
                bit,
                channel: *channel,
            })
        })
        .collect();
    let width = u8::try_from(high.saturating_sub(low).saturating_add(1)).unwrap_or(u8::MAX);
    Ok(BusLines {
        prefix,
        low,
        width,
        lines,
    })
}

/// The longest unbroken run of channels in `shown` (channel and identifier) that holds `clicked`:
/// the same prefix, ignoring case, and the numbers next to each other, leaving out a channel that
/// is in a bus, at most [`MAX_BUS_BITS`] of them. In increasing number. A clicked channel with no
/// number, in a bus or not in `shown` is alone, so that the rule says why.
#[must_use]
pub fn run_of(
    clicked: ChannelRef,
    shown: &[(ChannelRef, String)],
    in_bus: impl Fn(ChannelRef) -> bool,
) -> Vec<(ChannelRef, String)> {
    let Some(entry) = shown.iter().find(|(c, _)| *c == clicked) else {
        return Vec::new();
    };
    let alone = vec![entry.clone()];
    let Some((stem, number)) = split_number(&entry.1) else {
        return alone;
    };
    if in_bus(clicked) {
        return alone;
    }
    let key = name_key(stem);
    let find = |n: u32| {
        shown.iter().find(|(channel, identifier)| {
            !in_bus(*channel)
                && split_number(identifier).is_some_and(|(s, m)| m == n && name_key(s) == key)
        })
    };
    let mut low = number;
    while let Some(below) = low.checked_sub(1) {
        if number.saturating_sub(below) >= MAX_BUS_BITS || find(below).is_none() {
            break;
        }
        low = below;
    }
    let mut run = Vec::new();
    let mut n = low;
    while n.saturating_sub(low) < MAX_BUS_BITS {
        match find(n) {
            Some(found) => run.push(found.clone()),
            None => break,
        }
        let Some(next) = n.checked_add(1) else {
            break;
        };
        n = next;
    }
    run
}

/// The default name of a bus (research R5): its prefix without a trailing space, `_` or `-`; when
/// `taken` says that name is used, `{prefix}[{high}:{low}]`, then that followed by ` 2`, ` 3` …
#[must_use]
pub fn default_bus_name(prefix: &str, low: u32, width: u8, taken: impl Fn(&str) -> bool) -> String {
    let stem = prefix.trim_end_matches([' ', '_', '-']);
    if !stem.is_empty() && !taken(stem) {
        return stem.to_owned();
    }
    let high = low.saturating_add(u32::from(width)).saturating_sub(1);
    let ranged = format!("{stem}[{high}:{low}]");
    if !taken(&ranged) {
        return ranged;
    }
    (2_u32..)
        .map(|n| format!("{ranged} {n}"))
        .find(|name| !taken(name))
        .unwrap_or(ranged)
}

/// Groups the buses in a lane order (research R3): each bus is put at the place of its line with the
/// lowest bit among those in `order`; shown as lines and unfolded, its lines follow it in bit order,
/// and otherwise they are left out. A bus with no line in `order` is not listed. `channel_of` gives
/// the channel a lane shows.
#[must_use]
pub fn group_lanes(
    order: Vec<LaneSlot>,
    channel_of: impl Fn(LaneSlot) -> Option<ChannelRef>,
    buses: &[BusPlan],
) -> Vec<LaneSlot> {
    let mut order = order;
    for (n, bus) in buses.iter().enumerate() {
        let bit_of = |slot: LaneSlot| {
            let channel = channel_of(slot)?;
            bus.lines
                .iter()
                .find(|l| l.channel == channel)
                .map(|l| l.bit)
        };
        let mut members: Vec<(u8, LaneSlot)> = order
            .iter()
            .filter_map(|slot| bit_of(*slot).map(|bit| (bit, *slot)))
            .collect();
        members.sort_unstable_by_key(|(bit, _)| *bit);
        let Some(&(_, anchor)) = members.first() else {
            continue;
        };
        let expanded = !bus.mode.shows_value() && !bus.folded;
        let mut grouped = Vec::with_capacity(order.len().saturating_add(1));
        for slot in order {
            if slot == anchor {
                grouped.push(LaneSlot::Bus(n));
                if expanded {
                    grouped.extend(members.iter().map(|(_, s)| *s));
                }
            } else if bit_of(slot).is_none() {
                grouped.push(slot);
            }
        }
        order = grouped;
    }
    order
}

impl crate::shell::Shell {
    /// The plans of the buses of the capture for `plan`, whose channel and virtual lanes are
    /// already made: the name to show, the short form, the missing lines, the lines that have a
    /// lane, the colour and the edge arrows. The value segments are added later.
    pub(crate) fn bus_plans(&self, plan: &FramePlan) -> Vec<BusPlan> {
        let presentation = &self.state().presentation;
        if presentation.buses.is_empty() {
            return Vec::new();
        }
        // The names a default name must not take: those of the channels and of the buses.
        let mut taken: Vec<String> = presentation
            .channels
            .iter()
            .map(|s| name_key(&self.channel_identifier(ChannelRef::Physical(s.index))))
            .collect();
        taken.extend(
            presentation
                .buses
                .iter()
                .filter(|b| !b.name.is_empty())
                .map(|b| name_key(&b.name)),
        );
        let mut plans = Vec::with_capacity(presentation.buses.len());
        for bus in &presentation.buses {
            let identifiers: Vec<String> = bus
                .lines
                .iter()
                .map(|l| self.channel_identifier(l.channel))
                .collect();
            let prefix = identifiers
                .first()
                .and_then(|i| split_number(i))
                .map_or_else(String::new, |(prefix, _)| prefix.to_owned());
            let name = if bus.name.is_empty() {
                let name = default_bus_name(&prefix, bus.low, bus.width, |n| {
                    taken.contains(&name_key(n))
                });
                taken.push(name_key(&name));
                name
            } else {
                bus.name.clone()
            };
            let mut lines = Vec::with_capacity(bus.lines.len());
            let mut missing = Vec::new();
            let mut colour = None;
            let (mut edge_before, mut edge_after) = (false, false);
            for bit in 0..bus.width {
                let line = bus
                    .lines
                    .iter()
                    .zip(&identifiers)
                    .find(|(l, _)| l.bit == bit);
                let lane = line.and_then(|(l, _)| lane_of(plan, l.channel));
                match (line, lane) {
                    (Some((line, _)), Some(lane)) => {
                        lines.push(BusLinePlan {
                            bit,
                            channel: line.channel,
                        });
                        colour = colour.or(Some(lane.colour));
                        edge_before |= lane.edge_before;
                        edge_after |= lane.edge_after;
                    }
                    (Some((_, identifier)), None) => missing.push(identifier.clone()),
                    (None, _) => missing.push(format!(
                        "{prefix}{}",
                        bus.low.saturating_add(u32::from(bit))
                    )),
                }
            }
            plans.push(BusPlan {
                id: bus.id,
                name,
                short: bus.short_form(&prefix),
                missing,
                lines,
                mode: bus.mode,
                folded: bus.folded,
                colour: bus.colour.or(colour).unwrap_or(Colour::Palette(0)),
                height: bus.height,
                width: bus.width,
                edge_before,
                edge_after,
                segments: Vec::new(),
            });
        }
        plans
    }
}

/// What a bus takes from the lane of one of its lines.
struct LineLane {
    colour: Colour,
    edge_before: bool,
    edge_after: bool,
}

/// The lane of `channel` in `plan`, if it has one.
fn lane_of(plan: &FramePlan, channel: ChannelRef) -> Option<LineLane> {
    match channel {
        ChannelRef::Physical(index) => {
            plan.channels
                .iter()
                .find(|c| c.channel == index)
                .map(|c| LineLane {
                    colour: c.colour,
                    edge_before: c.edge_before,
                    edge_after: c.edge_after,
                })
        }
        ChannelRef::Virtual { .. } => plan
            .virtual_lanes
            .iter()
            .find(|l| l.channel == channel)
            .map(|l| LineLane {
                colour: l.colour,
                edge_before: l.edge_before,
                edge_after: l.edge_after,
            }),
        ChannelRef::Constant(_) => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_default_name_is_the_prefix_then_the_range_then_a_number() {
        let none = |_: &str| false;
        assert_eq!(default_bus_name("D", 0, 8, none), "D");
        assert_eq!(default_bus_name("Channel ", 0, 4, none), "Channel");
        assert_eq!(default_bus_name("data_", 0, 4, none), "data");
        assert_eq!(default_bus_name("bit-", 0, 4, none), "bit");
        assert_eq!(default_bus_name("D", 4, 4, |n| n == "D"), "D[7:4]");
        assert_eq!(
            default_bus_name("D", 4, 4, |n| n == "D" || n == "D[7:4]"),
            "D[7:4] 2"
        );
        // A prefix that is nothing but separators, or empty, takes the range.
        assert_eq!(default_bus_name("", 0, 2, none), "[1:0]");
    }

    #[test]
    fn a_number_is_the_trailing_digits() {
        assert_eq!(split_number("DB4"), Some(("DB", 4)));
        assert_eq!(split_number("pcf8574_1.P7"), Some(("pcf8574_1.P", 7)));
        assert_eq!(split_number("D01"), Some(("D", 1)));
        assert_eq!(split_number("7"), Some(("", 7)));
        assert_eq!(split_number("CLK"), None);
        assert_eq!(split_number("D99999999999"), None);
    }

    #[test]
    fn the_short_form_names_the_highest_and_lowest_bits() {
        let bus = Bus {
            id: 1,
            name: String::new(),
            low: 8,
            width: 8,
            lines: Vec::new(),
            mode: BusMode::Lines,
            folded: false,
            colour: None,
            height: 0,
        };
        assert_eq!(bus.short_form("A"), "A[15:8]");
        assert_eq!(BusMode::from_byte(7).byte(), 7);
        assert!(BusMode::Other(7).shows_value());
    }
}
