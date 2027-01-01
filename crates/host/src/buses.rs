//! Channel buses (`specs/028-channel-buses`): channels named alike grouped into one bus, shown as
//! its lines or as one lane with its value, the rule of names that makes them, and the value of a bus
//! over the window.
//!
//! A bus is part of the presentation of a capture (research R1): no decoder reads it, and a setup
//! that was filled from a bus refers to its channels.

use la_decoders::ChannelRef;

use crate::plan::{BusLinePlan, BusPlan, BusSegment, FramePlan, LaneSlot, Segment};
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
            Self::Repeat => crate::error::BUS_REPEAT,
            Self::OtherPrefix => crate::error::BUS_OTHER_PREFIX,
            Self::NoNumber => crate::error::BUS_NO_NUMBER,
            Self::InBus => crate::error::BUS_IN_BUS,
            Self::TooWide => crate::error::BUS_TOO_WIDE,
            Self::TooFew => crate::error::BUS_TOO_FEW,
        }
    }

    /// The message of the refusal that names the channel (`ui.ftl`); the localizer finds it from
    /// the code (`Localizer::error_message_naming`).
    #[must_use]
    pub fn message_key(self) -> &'static str {
        match self {
            Self::Repeat => "refused-bus-repeat",
            Self::OtherPrefix => "refused-bus-other-prefix",
            Self::NoNumber => "refused-bus-no-number",
            Self::InBus => "refused-bus-in-bus",
            Self::TooWide => "refused-bus-too-wide",
            Self::TooFew => "refused-bus-too-few",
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

/// The rule of names (research R2): every channel's identifier is the same prefix, case included,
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
    let mut prefix: Option<String> = None;
    let mut numbered: Vec<(u32, ChannelRef)> = Vec::new();
    let mut low = u32::MAX;
    let mut high = 0_u32;
    for (channel, identifier) in channels {
        let Some((stem, number)) = split_number(identifier) else {
            return Err(refuse(*channel, BusRefusalReason::NoNumber));
        };
        match &prefix {
            None => prefix = Some(stem.to_owned()),
            Some(first) if first != stem => {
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
    let (Some(prefix), true) = (prefix, numbered.len() >= 2) else {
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
/// the same prefix, case included, and the numbers next to each other, leaving out a channel that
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
    let key = stem;
    let find = |n: u32| {
        shown.iter().find(|(channel, identifier)| {
            !in_bus(*channel) && split_number(identifier).is_some_and(|(s, m)| m == n && s == key)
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

/// What [`group_lanes`] needs of a bus: a [`Bus`] of the presentation or a [`BusPlan`].
pub trait BusShape {
    /// The bit of `channel` in the bus, if it is one of its lines.
    fn bit_of(&self, channel: ChannelRef) -> Option<u8>;
    /// Whether its line lanes are listed under it: shown as lines and not folded.
    fn expanded(&self) -> bool;
}

impl BusShape for Bus {
    fn bit_of(&self, channel: ChannelRef) -> Option<u8> {
        self.lines
            .iter()
            .find(|l| l.channel == channel)
            .map(|l| l.bit)
    }

    fn expanded(&self) -> bool {
        !self.mode.shows_value() && !self.folded
    }
}

impl BusShape for BusPlan {
    fn bit_of(&self, channel: ChannelRef) -> Option<u8> {
        self.lines
            .iter()
            .find(|l| l.channel == channel)
            .map(|l| l.bit)
    }

    fn expanded(&self) -> bool {
        !self.mode.shows_value() && !self.folded
    }
}

/// The order of all the lanes (lines of buses included, each where it is) from a grouped one: a
/// bus header gives its lines in `flat` in bit order, and a line of a bus elsewhere is left out (it
/// came with its header). The inverse of [`group_lanes`] for an order it made.
#[must_use]
pub fn ungroup_lanes<B: BusShape>(
    grouped: &[LaneSlot],
    flat: &[LaneSlot],
    channel_of: impl Fn(LaneSlot) -> Option<ChannelRef>,
    buses: &[B],
) -> Vec<LaneSlot> {
    let member = |slot: LaneSlot| {
        let channel = channel_of(slot)?;
        buses
            .iter()
            .enumerate()
            .find_map(|(n, bus)| bus.bit_of(channel).map(|bit| (n, bit)))
    };
    let mut out = Vec::with_capacity(flat.len());
    for slot in grouped {
        match slot {
            LaneSlot::Bus(n) => {
                let mut lines: Vec<(u8, LaneSlot)> = flat
                    .iter()
                    .filter_map(|s| match member(*s) {
                        Some((m, bit)) if m == *n => Some((bit, *s)),
                        _ => None,
                    })
                    .collect();
                lines.sort_unstable_by_key(|(bit, _)| *bit);
                out.extend(lines.into_iter().map(|(_, s)| s));
            }
            other if member(*other).is_some() => {}
            other => out.push(*other),
        }
    }
    out
}

/// Groups the buses in a lane order (research R3): each bus is put at the place of its line with the
/// lowest bit among those in `order`; shown as lines and unfolded, its lines follow it in bit order,
/// and otherwise they are left out. A bus with no line in `order` is not listed. `channel_of` gives
/// the channel a lane shows.
#[must_use]
pub fn group_lanes<B: BusShape>(
    order: Vec<LaneSlot>,
    channel_of: impl Fn(LaneSlot) -> Option<ChannelRef>,
    buses: &[B],
) -> Vec<LaneSlot> {
    let mut order = order;
    for (n, bus) in buses.iter().enumerate() {
        let bit_of = |slot: LaneSlot| bus.bit_of(channel_of(slot)?);
        let mut members: Vec<(u8, LaneSlot)> = order
            .iter()
            .filter_map(|slot| bit_of(*slot).map(|bit| (bit, *slot)))
            .collect();
        members.sort_unstable_by_key(|(bit, _)| *bit);
        let Some(&(_, anchor)) = members.first() else {
            continue;
        };
        let expanded = bus.expanded();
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

/// What one column of a bus shows, before the columns are merged into segments.
#[derive(Clone, Copy)]
enum Column {
    Value(u32),
    Change(f64),
    Dense(u32),
    Unknown,
    Beyond,
}

/// The value of a bus over the window (research R4): its segments, combined from the lane segments
/// of its present lines (`(bit, segments)`), with a missing line at 0. A column is beyond the end
/// when a line's is, not known when a line's is (a gap of the capture, a range not known or not
/// decoded yet), dense when a line is dense there or lines change at different positions, a change
/// when they all change at one position (lines that change in the same sample make one change),
/// and a value otherwise. The result is contiguous, sorted and merged, and covers `pixels` columns.
/// It steps from one boundary of the lines' segments to the next, so it costs O(n·S) for n lines
/// and S segments in all, at most O(n·W) for W columns.
#[must_use]
pub fn bus_segments(lines: &[(u8, &[Segment])], pixels: u32) -> Vec<BusSegment> {
    let mut out: Vec<BusSegment> = Vec::new();
    if lines.is_empty() {
        if pixels > 0 {
            out.push(BusSegment::Unknown {
                from: 0,
                to: pixels,
            });
        }
        return out;
    }
    // The index of the segment of each line that holds the current column.
    let mut cursors = vec![0_usize; lines.len()];
    let mut column = 0_u32;
    while column < pixels {
        let (kind, next) = bus_run(lines, &mut cursors, column);
        // Every line keeps its segment up to `next`, so the bus keeps what it shows there.
        let next = next.clamp(column.saturating_add(1), pixels);
        push_run(&mut out, column, next, kind);
        column = next;
    }
    out
}

/// What the bus shows from column `column` on, and the first column where a line's segment
/// changes; moves each line's cursor to the segment that holds `column`.
fn bus_run(lines: &[(u8, &[Segment])], cursors: &mut [usize], column: u32) -> (Column, u32) {
    let mut value = 0_u32;
    let mut beyond = false;
    let mut unknown = false;
    let mut dense = false;
    let mut count = 0_u32;
    let mut change: Option<f64> = None;
    let mut next = u32::MAX;
    for ((bit, segments), cursor) in lines.iter().zip(cursors.iter_mut()) {
        while segments.get(*cursor).is_some_and(|s| s.range().1 <= column) {
            *cursor = cursor.saturating_add(1);
        }
        let current = segments.get(*cursor);
        // A line whose segments do not reach the column is not known there, up to its next one.
        let segment = current.filter(|s| s.range().0 <= column);
        next = next.min(match (segment, current) {
            (Some(s), _) => s.range().1,
            (None, Some(later)) => later.range().0,
            (None, None) => u32::MAX,
        });
        match segment.copied() {
            Some(Segment::Level { high, .. }) => {
                if high {
                    value |= 1_u32.checked_shl(u32::from(*bit)).unwrap_or(0);
                }
            }
            Some(Segment::Edge { x, .. }) => {
                count = count.saturating_add(1);
                match change {
                    Some(at) if at.to_bits() != x.to_bits() => dense = true,
                    _ => change = Some(x),
                }
            }
            Some(Segment::Dense { count: n, .. }) => {
                count = count.saturating_add(n);
                dense = true;
            }
            Some(Segment::Beyond { .. }) => beyond = true,
            Some(Segment::Gap { .. }) | None => unknown = true,
        }
    }
    let kind = if beyond {
        Column::Beyond
    } else if unknown {
        Column::Unknown
    } else if dense {
        Column::Dense(count)
    } else if let Some(x) = change {
        Column::Change(x)
    } else {
        Column::Value(value)
    };
    (kind, next)
}

/// Adds the columns `column..next` to the segments, merging them with the last one when they are
/// alike. A change or a dense column is one column wide (it comes from a segment one column wide).
fn push_run(out: &mut Vec<BusSegment>, column: u32, next: u32, kind: Column) {
    match (kind, out.last_mut()) {
        (Column::Value(v), Some(BusSegment::Value { to, value, .. })) if *value == v => *to = next,
        (Column::Unknown, Some(BusSegment::Unknown { to, .. }))
        | (Column::Beyond, Some(BusSegment::Beyond { to, .. })) => *to = next,
        (Column::Value(value), _) => out.push(BusSegment::Value {
            from: column,
            to: next,
            value,
        }),
        (Column::Change(x), _) => out.push(BusSegment::Change { column, x }),
        (Column::Dense(count), _) => out.push(BusSegment::Dense { column, count }),
        (Column::Unknown, _) => out.push(BusSegment::Unknown {
            from: column,
            to: next,
        }),
        (Column::Beyond, _) => out.push(BusSegment::Beyond {
            from: column,
            to: next,
        }),
    }
}

/// What an entry of the context menu of a lane does (`Shell::lane_menu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneAction {
    /// Makes a bus (`Command::MakeBus`).
    MakeBus(crate::command::BusFrom),
    /// Shows the bus as one lane with its value (`Command::SetBusMode`).
    ShowAsValue,
    /// Shows the bus as its lines (`Command::SetBusMode`).
    ShowAsLines,
    /// Folds the lines of the bus (`Command::FoldBus`).
    Fold,
    /// Unfolds the lines of the bus (`Command::FoldBus`).
    Unfold,
    /// Starts the rename of the bus in its header (then `Command::RenameBus`).
    RenameBus,
    /// Removes the bus (`Command::UngroupBus`).
    Ungroup,
}

/// An entry of the context menu of a lane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneMenuEntry {
    /// What it does.
    pub action: LaneAction,
    /// Whether it can be chosen.
    pub enabled: bool,
    /// Why it cannot, when it is disabled: the message of the refusal it would get.
    pub reason: Option<crate::notices::NoticeContent>,
}

impl LaneMenuEntry {
    fn enabled(action: LaneAction) -> Self {
        Self {
            action,
            enabled: true,
            reason: None,
        }
    }
}

impl crate::shell::Shell {
    /// The context menu of the lane `slot` of `FramePlan::order()` (research R8): "Make a bus" for
    /// a channel lane or a shown virtual lane, disabled with the reason of the rule when it fails;
    /// for a bus header, the way to show it, folding (as lines), rename and ungroup. Empty for a
    /// decoder lane or a lane that is not shown.
    #[must_use]
    pub fn lane_menu(&self, slot: LaneSlot) -> Vec<LaneMenuEntry> {
        let state = self.state();
        if let LaneSlot::Bus(n) = slot {
            let Some(bus) = state.presentation.buses.get(n) else {
                return Vec::new();
            };
            let mut entries = Vec::new();
            if bus.mode.shows_value() {
                entries.push(LaneMenuEntry::enabled(LaneAction::ShowAsLines));
            } else {
                entries.push(LaneMenuEntry::enabled(LaneAction::ShowAsValue));
                entries.push(LaneMenuEntry::enabled(if bus.folded {
                    LaneAction::Unfold
                } else {
                    LaneAction::Fold
                }));
            }
            entries.push(LaneMenuEntry::enabled(LaneAction::RenameBus));
            entries.push(LaneMenuEntry::enabled(LaneAction::Ungroup));
            return entries;
        }
        let layout = self.grouped_layout(state);
        let Some(channel) = layout.channel_of(state, slot) else {
            return Vec::new();
        };
        let from = if state.lane_selection.contains(channel) {
            crate::command::BusFrom::Selection
        } else {
            crate::command::BusFrom::Run(channel)
        };
        let action = LaneAction::MakeBus(from);
        let rule = match from {
            crate::command::BusFrom::Selection => self.selection_rule(state, &layout),
            crate::command::BusFrom::Run(_) => self.run_rule(state, &layout, channel),
        };
        match rule {
            Ok(_) => vec![LaneMenuEntry::enabled(action)],
            Err(refusal) => {
                let text = self.channel_identifier_in(state, refusal.channel.unwrap_or(channel));
                vec![LaneMenuEntry {
                    action,
                    enabled: false,
                    reason: Some(crate::notices::NoticeContent::error_with(
                        refusal.reason.code(),
                        text,
                    )),
                }]
            }
        }
    }

    /// The rule of names on the run of `channel` among the shown lanes.
    fn run_rule(
        &self,
        state: &crate::state::State,
        layout: &crate::decoders::GroupedLayout,
        channel: ChannelRef,
    ) -> Result<BusLines, BusRefusal> {
        let shown: Vec<(ChannelRef, String)> = layout
            .flat
            .iter()
            .filter_map(|slot| layout.channel_of(state, *slot))
            .map(|c| (c, self.channel_identifier_in(state, c)))
            .collect();
        let in_bus = |c: ChannelRef| state.presentation.bus_of(c).is_some();
        let run = run_of(channel, &shown, in_bus);
        if run.is_empty() {
            return Err(BusRefusal {
                channel: Some(channel),
                reason: BusRefusalReason::TooFew,
            });
        }
        bus_rule(&run, in_bus)
    }

    /// The rule of names on the selected lanes, in the order they are shown.
    fn selection_rule(
        &self,
        state: &crate::state::State,
        layout: &crate::decoders::GroupedLayout,
    ) -> Result<BusLines, BusRefusal> {
        let selected: Vec<(ChannelRef, String)> = layout
            .flat
            .iter()
            .filter_map(|slot| layout.channel_of(state, *slot))
            .filter(|c| state.lane_selection.contains(*c))
            .map(|c| (c, self.channel_identifier_in(state, c)))
            .collect();
        bus_rule(&selected, |c| state.presentation.bus_of(c).is_some())
    }

    /// `Command::SelectLane` (data-model.md): `Replace` and `Toggle` set the anchor; `Range` takes
    /// the channel lanes from the anchor to the lane in the shown order, skipping decoder lanes and
    /// bus headers, and keeps the anchor. A lane that is not a channel lane or a shown virtual lane
    /// is ignored.
    pub(crate) fn select_lane(
        &self,
        state: &mut crate::state::State,
        lane: usize,
        how: crate::command::SelectLaneHow,
    ) -> Result<crate::shell::Executed, crate::shell::Reject> {
        use crate::command::SelectLaneHow;
        let layout = self.grouped_layout(state);
        let channel = layout
            .grouped
            .get(lane)
            .and_then(|slot| layout.channel_of(state, *slot))
            .ok_or(crate::shell::Reject::Ignored(crate::error::INVALID_COMMAND))?;
        let before = state.lane_selection.clone();
        let anchor_at = state.lane_selection.anchor.and_then(|anchor| {
            layout
                .grouped
                .iter()
                .position(|slot| layout.channel_of(state, *slot) == Some(anchor))
        });
        let selection = &mut state.lane_selection;
        match (how, anchor_at) {
            (SelectLaneHow::Range, Some(from)) => {
                let (low, high) = (from.min(lane), from.max(lane));
                let lanes = layout
                    .grouped
                    .get(low..=high)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|slot| layout.channel_of(state, *slot))
                    .collect();
                state.lane_selection.lanes = lanes;
            }
            (SelectLaneHow::Toggle, _) => {
                if !selection.lanes.remove(&channel) {
                    selection.lanes.insert(channel);
                }
                selection.anchor = Some(channel);
            }
            // A range with no anchor shown is the lane alone.
            (SelectLaneHow::Replace | SelectLaneHow::Range, _) => {
                selection.lanes = std::iter::once(channel).collect();
                selection.anchor = Some(channel);
            }
        }
        if state.lane_selection == before {
            return Err(crate::shell::Reject::Ignored(crate::error::INVALID_COMMAND));
        }
        Ok(crate::shell::Executed::Changed(
            crate::command::Changes::PRESENTATION,
        ))
    }

    /// Empties the selection when a lane it holds is no longer shown (a hidden channel, a removed
    /// virtual lane or instance) or another tab is shown.
    pub(crate) fn drop_stale_selection(
        &self,
        state: &mut crate::state::State,
        tab_changed: bool,
    ) -> crate::command::Changes {
        if state.lane_selection.lanes.is_empty() {
            return crate::command::Changes::NONE;
        }
        let stale = tab_changed || {
            let layout = self.grouped_layout(state);
            let shown: std::collections::BTreeSet<ChannelRef> = layout
                .flat
                .iter()
                .filter_map(|slot| layout.channel_of(state, *slot))
                .collect();
            !state.lane_selection.lanes.is_subset(&shown)
        };
        if !stale {
            return crate::command::Changes::NONE;
        }
        state.lane_selection.clear();
        crate::command::Changes::PRESENTATION
    }

    /// The bus checks of `RenameChannel` (research R5) for the physical channel `channel` that is to
    /// be shown as `shown`: a name a bus has is taken; for a line of a bus, the rule of names runs
    /// on the bus with the new name. Gives the bus and its lines as the new name makes them.
    pub(crate) fn check_channel_rename(
        &self,
        state: &crate::state::State,
        channel: u8,
        shown: &str,
    ) -> Result<Option<(u32, BusLines)>, la_core::Error> {
        let presentation = &state.presentation;
        if presentation
            .buses
            .iter()
            .any(|b| !b.name.is_empty() && b.name == shown)
        {
            return Err(crate::error::bus_refused(
                crate::error::BUS_NAME_TAKEN,
                format!("channel {channel}"),
            ));
        }
        let me = ChannelRef::Physical(channel);
        let Some(bus) = presentation
            .bus_of(me)
            .and_then(|id| presentation.buses.iter().find(|b| b.id == id))
        else {
            return Ok(None);
        };
        let lines: Vec<(ChannelRef, String)> = bus
            .lines
            .iter()
            .map(|l| {
                let identifier = if l.channel == me {
                    shown.to_owned()
                } else {
                    self.channel_identifier_in(state, l.channel)
                };
                (l.channel, identifier)
            })
            .collect();
        let others = |c: ChannelRef| presentation.bus_of(c).is_some_and(|id| id != bus.id);
        bus_rule(&lines, others)
            .map(|lines| Some((bus.id, lines)))
            .map_err(|_| {
                crate::error::bus_refused(
                    crate::error::BUS_LINE_RENAME,
                    format!("channel {channel} of bus {}", bus.id),
                )
            })
    }

    /// `Command::RenameBus` (research R5): sanitized; empty gives the default name back; refused
    /// for a name with a dot, or one that a channel or another bus has (case included).
    pub(crate) fn rename_bus(
        &self,
        state: &mut crate::state::State,
        id: u32,
        name: &str,
    ) -> Result<crate::shell::Executed, crate::shell::Reject> {
        use crate::shell::Reject;
        let name = crate::sanitize::sanitize_text(name, crate::sanitize::MAX_NAME_CHARS);
        let Some(bus) = state.presentation.buses.iter().find(|b| b.id == id) else {
            return Err(Reject::Ignored(crate::error::INVALID_COMMAND));
        };
        if bus.name == name {
            return Err(Reject::Ignored(crate::error::INVALID_COMMAND));
        }
        if name.contains('.') {
            return Err(Reject::Failed(crate::error::bus_refused(
                crate::error::BUS_NAME_HAS_DOT,
                format!("bus {id}"),
            )));
        }
        if !name.is_empty() {
            let channels = state
                .presentation
                .channels
                .iter()
                .map(|s| ChannelRef::Physical(s.index))
                .chain(state.presentation.virtual_lanes.iter().map(|l| l.channel));
            let taken = channels
                .map(|c| self.channel_identifier_in(state, c))
                .chain(
                    state
                        .presentation
                        .buses
                        .iter()
                        .filter(|b| b.id != id)
                        .map(|b| b.name.clone()),
                )
                .any(|other| other == name);
            if taken {
                return Err(Reject::Failed(crate::error::bus_refused(
                    crate::error::BUS_NAME_TAKEN,
                    format!("bus {id}"),
                )));
            }
        }
        if let Some(bus) = state.presentation.bus_mut(id) {
            bus.name = name;
        }
        crate::shell::mark_dirty(state);
        Ok(crate::shell::Executed::Changed(
            crate::command::Changes::PRESENTATION,
        ))
    }

    /// `Command::MakeBus`: the bus is shown as lines, unfolded, in the colour of its bit 0; its
    /// lines are put together after its bit 0, and the selection is cleared.
    pub(crate) fn make_bus(
        &self,
        state: &mut crate::state::State,
        from: crate::command::BusFrom,
    ) -> Result<crate::shell::Executed, crate::shell::Reject> {
        use crate::shell::Reject;
        let layout = self.grouped_layout(state);
        let lines = match from {
            crate::command::BusFrom::Run(channel) => {
                let shown = layout
                    .flat
                    .iter()
                    .any(|slot| layout.channel_of(state, *slot) == Some(channel));
                if !shown {
                    return Err(Reject::Ignored(crate::error::INVALID_COMMAND));
                }
                self.run_rule(state, &layout, channel).map_err(|refusal| {
                    let named = refusal.channel.unwrap_or(channel);
                    Reject::Named(
                        crate::error::bus_refused(
                            refusal.reason.code(),
                            format!("make a bus from the run of {named:?}"),
                        ),
                        self.channel_identifier_in(state, named),
                    )
                })?
            }
            crate::command::BusFrom::Selection => {
                if state.lane_selection.lanes.is_empty() {
                    return Err(Reject::Ignored(crate::error::INVALID_COMMAND));
                }
                self.selection_rule(state, &layout)
                    .map_err(|refusal| match refusal.channel {
                        Some(named) => Reject::Named(
                            crate::error::bus_refused(
                                refusal.reason.code(),
                                format!("make a bus from the selection at {named:?}"),
                            ),
                            self.channel_identifier_in(state, named),
                        ),
                        None => Reject::Ignored(crate::error::INVALID_COMMAND),
                    })?
            }
        };
        let id = state.presentation.next_bus_id.max(1);
        state.presentation.next_bus_id = id.saturating_add(1);
        state.presentation.buses.push(Bus {
            id,
            name: String::new(),
            low: lines.low,
            width: lines.width,
            lines: lines.lines,
            mode: BusMode::Lines,
            folded: false,
            colour: None,
            height: 0,
        });
        state.lane_selection.clear();
        // Its lines go together after its bit 0, so that they stay there when it is ungrouped.
        let order = {
            let channel_of = |slot| layout.channel_of(state, slot);
            let grouped = group_lanes(layout.flat.clone(), channel_of, &state.presentation.buses);
            ungroup_lanes(
                &grouped,
                &layout.flat,
                channel_of,
                &state.presentation.buses,
            )
        };
        self.apply_lane_order(state, &layout, &order);
        crate::shell::mark_dirty(state);
        Ok(crate::shell::Executed::Changed(
            crate::command::Changes::PRESENTATION,
        ))
    }

    /// `Command::UngroupBus`, `SetBusMode`, `FoldBus` and `EditBus`: a change of one bus. An
    /// unknown bus, or a change that changes nothing, is ignored.
    pub(crate) fn change_bus(
        state: &mut crate::state::State,
        id: u32,
        change: BusChange,
    ) -> Result<crate::shell::Executed, crate::shell::Reject> {
        use crate::presentation::{LaneEdit, MAX_HEIGHT, MIN_HEIGHT, PALETTE_SIZE};
        let ignored = Err(crate::shell::Reject::Ignored(crate::error::INVALID_COMMAND));
        if let BusChange::Ungroup = change {
            let before = state.presentation.buses.len();
            state.presentation.buses.retain(|b| b.id != id);
            if state.presentation.buses.len() == before {
                return ignored;
            }
        } else {
            let Some(bus) = state.presentation.bus_mut(id) else {
                return ignored;
            };
            let before = bus.clone();
            match change {
                BusChange::Ungroup => {}
                BusChange::Mode(mode) => bus.mode = mode,
                BusChange::Fold(folded) => bus.folded = folded,
                BusChange::Edit(LaneEdit::Colour(Colour::Palette(index))) => {
                    bus.colour = Some(Colour::Palette(index % PALETTE_SIZE));
                }
                BusChange::Edit(LaneEdit::Colour(rgb)) => bus.colour = Some(rgb),
                BusChange::Edit(LaneEdit::Height(0)) => bus.height = 0,
                BusChange::Edit(LaneEdit::Height(height)) => {
                    bus.height = height.clamp(MIN_HEIGHT, MAX_HEIGHT);
                }
                // A bus is not hidden; a rename is `RenameBus`.
                BusChange::Edit(LaneEdit::Visible(_) | LaneEdit::Rename(_)) => return ignored,
            }
            if *bus == before {
                return ignored;
            }
        }
        crate::shell::mark_dirty(state);
        Ok(crate::shell::Executed::Changed(
            crate::command::Changes::PRESENTATION,
        ))
    }

    /// The names the buses of `state` show, in their order: the name the user gave, or the default
    /// one (research R5), which takes no name of a channel or of a bus before it.
    pub(crate) fn bus_names(&self, state: &crate::state::State) -> Vec<String> {
        let presentation = &state.presentation;
        // The names of the named channels. An unnamed channel's default label ends with its number
        // in every language, so a name can clash with it only through that number: one label is
        // formatted for the check, not one for each channel at each frame.
        let mut taken: Vec<String> = presentation
            .channels
            .iter()
            .filter(|s| !s.name.is_empty())
            .map(|s| s.name.clone())
            .collect();
        let unnamed: Vec<u8> = presentation
            .channels
            .iter()
            .filter(|s| s.name.is_empty())
            .map(|s| s.index)
            .collect();
        let a_default_label = |name: &str| {
            split_number(name)
                .and_then(|(_, number)| u8::try_from(number).ok())
                .filter(|index| unnamed.contains(index))
                .is_some_and(|index| {
                    self.channel_identifier_in(state, ChannelRef::Physical(index)) == name
                })
        };
        taken.extend(
            presentation
                .buses
                .iter()
                .filter(|b| !b.name.is_empty())
                .map(|b| b.name.clone()),
        );
        let mut names = Vec::with_capacity(presentation.buses.len());
        for bus in &presentation.buses {
            if !bus.name.is_empty() {
                names.push(bus.name.clone());
                continue;
            }
            let prefix = bus
                .lines
                .first()
                .map(|l| self.channel_identifier_in(state, l.channel))
                .and_then(|i| split_number(&i).map(|(prefix, _)| prefix.to_owned()))
                .unwrap_or_default();
            let name = default_bus_name(&prefix, bus.low, bus.width, |n| {
                taken.iter().any(|t| t == n) || a_default_label(n)
            });
            taken.push(name.clone());
            names.push(name);
        }
        names
    }

    /// The plans of the buses of the capture for `plan`, whose channel and virtual lanes are
    /// already made: the name to show, the short form, the missing lines, the lines that have a
    /// lane, the colour, the edge arrows and, shown as a value, its segments.
    pub(crate) fn bus_plans(&self, plan: &FramePlan) -> Vec<BusPlan> {
        let presentation = &self.state().presentation;
        if presentation.buses.is_empty() {
            return Vec::new();
        }
        let names = self.bus_names(self.state());
        let mut plans = Vec::with_capacity(presentation.buses.len());
        for (bus, name) in presentation.buses.iter().zip(names) {
            // Only the first line's identifier is formatted for the prefix, and a line's own only
            // when it is missing: the default labels go through the localizer.
            let prefix = bus
                .lines
                .first()
                .map(|l| self.channel_identifier(l.channel))
                .and_then(|i| split_number(&i).map(|(prefix, _)| prefix.to_owned()))
                .unwrap_or_default();
            let mut lines = Vec::with_capacity(bus.lines.len());
            let mut value_lines: Vec<(u8, &[Segment])> = Vec::new();
            let mut missing = Vec::new();
            let mut colour = None;
            let (mut edge_before, mut edge_after) = (false, false);
            for bit in 0..bus.width {
                let line = bus.lines.iter().find(|l| l.bit == bit);
                let lane = line.and_then(|l| lane_of(plan, l.channel));
                match (line, lane) {
                    (Some(line), Some(lane)) => {
                        lines.push(BusLinePlan {
                            bit,
                            channel: line.channel,
                        });
                        colour = colour.or(Some(lane.colour));
                        value_lines.push((bit, lane.segments));
                        edge_before |= lane.edge_before;
                        edge_after |= lane.edge_after;
                    }
                    (Some(line), None) => missing.push(self.channel_identifier(line.channel)),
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
                // Shown as a value: combined from the lanes of its lines, with no query of its own.
                segments: if bus.mode.shows_value() && !value_lines.is_empty() {
                    bus_segments(&value_lines, plan.pixels)
                } else {
                    Vec::new()
                },
            });
        }
        plans
    }
}

/// A bus offered for the first line of a bus role of a decoder (`Shell::bus_choices`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusChoice {
    /// The bus.
    pub bus: u32,
    /// The name it shows.
    pub name: String,
    /// Its lines (the bits that have a channel).
    pub lines: u8,
    /// The bits it spans.
    pub width: u8,
    /// Its colour.
    pub colour: Colour,
}

impl crate::shell::Shell {
    /// The buses the role `role` of instance `id` can take whole (research R10): only for the first
    /// line of a bus role; a bus with a line the role cannot take (it would close a cycle) is left
    /// out. In the order of the buses.
    #[must_use]
    pub fn bus_choices(&self, id: u32, role: &str) -> Vec<BusChoice> {
        let state = self.state();
        let Some(descriptor) = state
            .decoders
            .instance(id)
            .and_then(|i| self.decoders.registry.get(&i.setup.decoder))
        else {
            return Vec::new();
        };
        // The first line of a bus of the descriptor, or of a free input (`a.0`).
        let first = descriptor.buses.iter().any(|b| b.line_role(0) == role)
            || descriptor
                .free_line(role)
                .is_some_and(|(_, line)| line == 0);
        if !first {
            return Vec::new();
        }
        let allowed: Vec<ChannelRef> = self
            .channel_choices(id, role)
            .into_iter()
            .filter_map(|c| c.channel)
            .collect();
        let names = self.bus_names(state);
        state
            .presentation
            .buses
            .iter()
            .zip(names)
            .filter(|(bus, _)| {
                bus.lines.iter().all(|l| {
                    matches!(l.channel, ChannelRef::Physical(_)) || allowed.contains(&l.channel)
                })
            })
            .map(|(bus, name)| BusChoice {
                bus: bus.id,
                name,
                lines: u8::try_from(bus.lines.len()).unwrap_or(u8::MAX),
                width: bus.width,
                colour: bus.colour.unwrap_or_else(|| {
                    bus.lines
                        .first()
                        .map_or(Colour::Palette(0), |l| line_colour(state, l.channel))
                }),
            })
            .collect()
    }

    /// `Command::AssignBus`: the bus role `prefix` of instance `id` takes the bus, bit 0 to line 0;
    /// a bit with no line gives `Constant(false)`, the lines after the bus are cleared, and a bus
    /// wider than the role fills it to its last line, with a notice naming the lines left out.
    pub(crate) fn assign_bus(
        &mut self,
        state: &mut crate::state::State,
        id: u32,
        prefix: &str,
        bus_id: u32,
    ) -> Result<crate::shell::Executed, crate::shell::Reject> {
        let ignored = || crate::shell::Reject::Ignored(crate::error::INVALID_COMMAND);
        let role_bus = state
            .decoders
            .instance(id)
            .and_then(|i| self.decoders.registry.get(&i.setup.decoder))
            .and_then(|d| crate::free_inputs::LineBus::of(d, prefix))
            .ok_or_else(ignored)?;
        let bus = state
            .presentation
            .bus(bus_id)
            .cloned()
            .ok_or_else(ignored)?;
        let filled = bus.width.min(role_bus.max);
        let lines: Vec<(String, ChannelRef)> = (0..filled)
            .map(|bit| {
                let channel = bus
                    .lines
                    .iter()
                    .find(|l| l.bit == bit)
                    .map_or(ChannelRef::Constant(false), |l| l.channel);
                (role_bus.line_role(bit), channel)
            })
            .collect();
        let left_out: Vec<String> = bus
            .lines
            .iter()
            .filter(|l| l.bit >= filled)
            .map(|l| self.channel_identifier_in(state, l.channel))
            .collect();
        let executed = self.edit_decoder(state, id, |setup| {
            for line in 0..role_bus.max {
                let role = role_bus.line_role(line);
                setup.channels.remove(&role);
                // Assigned by hand now (029).
                setup.filled.remove(&role);
            }
            for (role, channel) in lines {
                setup.channels.insert(role, channel);
            }
        })?;
        let taken = state.decoders.refusal.is_none();
        if !taken || left_out.is_empty() {
            return Ok(executed);
        }
        state.notices.add(
            crate::notices::Severity::Info,
            crate::notices::NoticeContent::Info {
                key: "notice-bus-lines-left-out",
                text: Some(left_out.join(", ")),
            },
            crate::shell::now_seconds(),
        );
        Ok(match executed {
            crate::shell::Executed::Changed(changes) => {
                crate::shell::Executed::Changed(changes | crate::command::Changes::NOTICES)
            }
            other => other,
        })
    }
}

/// The colour of the lane of `channel`: a physical channel's, or a virtual channel's.
fn line_colour(state: &crate::state::State, channel: ChannelRef) -> Colour {
    match channel {
        ChannelRef::Physical(index) => state
            .presentation
            .channels
            .iter()
            .find(|s| s.index == index)
            .map_or(
                Colour::Palette(index % crate::presentation::PALETTE_SIZE),
                |s| s.colour,
            ),
        other => crate::presentation::virtual_colour(state.presentation.virtual_lane(other), other),
    }
}

/// A change of one bus (`Shell::change_bus`).
pub(crate) enum BusChange {
    /// Removes it.
    Ungroup,
    /// Shows it as lines or as a value.
    Mode(BusMode),
    /// Folds or unfolds it.
    Fold(bool),
    /// Recolours it or sets its height.
    Edit(crate::presentation::LaneEdit),
}

/// What a bus takes from the lane of one of its lines.
struct LineLane<'a> {
    colour: Colour,
    edge_before: bool,
    edge_after: bool,
    segments: &'a [Segment],
}

/// The lane of `channel` in `plan`, if it has one.
fn lane_of(plan: &FramePlan, channel: ChannelRef) -> Option<LineLane<'_>> {
    match channel {
        ChannelRef::Physical(index) => {
            plan.channels
                .iter()
                .find(|c| c.channel == index)
                .map(|c| LineLane {
                    colour: c.colour,
                    edge_before: c.edge_before,
                    edge_after: c.edge_after,
                    segments: &c.segments,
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
                segments: &l.segments,
            }),
        ChannelRef::Constant(_) => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_message_of_a_refusal_follows_from_its_code() {
        use BusRefusalReason::{InBus, NoNumber, OtherPrefix, Repeat, TooFew, TooWide};
        for reason in [Repeat, OtherPrefix, NoNumber, InBus, TooWide, TooFew] {
            assert_eq!(
                reason.message_key(),
                format!("refused-{}", reason.code().replace(['.', '_'], "-"))
            );
        }
    }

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
