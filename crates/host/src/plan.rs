//! The frame plan: the signal view reduced to a few segments per channel.
//!
//! The plan is a pure function of the capture snapshot, the visible window, the width in pixels
//! and the channels to show. It is computed with the storage's indexed viewport query, so its
//! cost does not depend on the length of the capture (constitution Principle VIII), and it holds
//! no toolkit types: a user interface only draws it. Information is never dropped silently: a
//! column with several transitions is a [`Segment::Dense`] column, lost samples are a
//! [`Segment::Gap`], and columns past the end of the capture are [`Segment::Beyond`].

use std::panic::{AssertUnwindSafe, catch_unwind};

use la_decoders::ChannelRef;
use la_storage::{Activity, DerivedSnapshot, LevelState, PixelSummary, Snapshot};

use crate::axis::{AxisPlan, build_ticks};
use crate::decoders::InstanceState;
use crate::error;
use crate::presentation::Colour;
use crate::window::ViewWindow;

/// One channel to show, in display order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelView {
    /// The channel number in the capture.
    pub channel: u8,
    /// The (sanitized) name to show.
    pub name: String,
    /// The colour of the waveform.
    pub colour: Colour,
    /// The height of its signal in logical pixels (0: automatic).
    pub height: u16,
}

/// What the view can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameState {
    /// There is data to draw.
    Ok,
    /// There is no capture.
    NoCapture,
    /// The capture has no samples yet.
    Empty,
    /// The plan could not be built; the code is a stable error code.
    CannotDraw(&'static str),
}

/// A run of pixel columns of one channel. Columns are counted from the left of the signal area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    /// A constant level over the columns `from..to`.
    Level {
        /// First column.
        from: u32,
        /// One past the last column.
        to: u32,
        /// `true` for the high level.
        high: bool,
    },
    /// Exactly one transition inside `column`, at the sub-pixel position `x`.
    Edge {
        /// The column holding the transition.
        column: u32,
        /// Position of the transition in pixels from the left of the signal area.
        x: f64,
        /// `true` for a change from low to high.
        rising: bool,
    },
    /// More than one transition inside `column` (a dense-activity mark).
    Dense {
        /// The column.
        column: u32,
        /// Number of transitions in the column (saturating).
        count: u32,
    },
    /// Lost samples over the columns `from..to`: drawn as a gap, never as a level.
    Gap {
        /// First column.
        from: u32,
        /// One past the last column.
        to: u32,
    },
    /// Columns at or past the end of the capture.
    Beyond {
        /// First column.
        from: u32,
        /// One past the last column.
        to: u32,
    },
}

impl Segment {
    /// The columns the segment covers, `(from, to)` with `to` exclusive.
    #[must_use]
    pub fn range(&self) -> (u32, u32) {
        match *self {
            Segment::Level { from, to, .. }
            | Segment::Gap { from, to }
            | Segment::Beyond { from, to } => (from, to),
            Segment::Edge { column, .. } | Segment::Dense { column, .. } => {
                (column, column.saturating_add(1))
            }
        }
    }
}

/// The plan of one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPlan {
    /// The channel number in the capture.
    pub channel: u8,
    /// The name to show.
    pub name: String,
    /// The colour of the waveform.
    pub colour: Colour,
    /// The height of its signal in logical pixels (0: automatic).
    pub height: u16,
    /// A real edge of this channel lies before the window.
    pub edge_before: bool,
    /// A real edge of this channel lies after the window.
    pub edge_after: bool,
    /// The level at the first sample of the window differs from the level of the sample before
    /// it: a real change lies exactly at the left edge of the window. Only filled in by
    /// [`build_plan_for_marks`] with its flag set; `false` otherwise.
    pub edge_at_start: bool,
    /// Contiguous, sorted segments that cover every column.
    pub segments: Vec<Segment>,
}

/// Where the edges of a lane come from: a channel of the capture, or a virtual channel that an
/// instance publishes (decoder API 2.0). Both answer with the same indexed queries.
#[derive(Debug, Clone, Copy)]
pub(crate) enum EdgeSource<'a> {
    /// A channel of the capture.
    Capture {
        /// The capture.
        snapshot: &'a Snapshot,
        /// The channel.
        channel: u8,
    },
    /// A virtual channel: its levels are known only before the watermark, outside the not-known
    /// ranges and outside the gaps of the capture.
    Derived {
        /// The capture (for its gaps and length).
        capture: &'a Snapshot,
        /// What the instance published.
        channels: &'a DerivedSnapshot,
        /// The channel.
        channel: u8,
    },
}

impl EdgeSource<'_> {
    fn level(&self, position: u64) -> Option<LevelState> {
        match *self {
            Self::Capture { snapshot, channel } => snapshot.level_at(channel, position).ok(),
            Self::Derived {
                capture,
                channels,
                channel,
            } => channels.level_at(capture, channel, position).ok(),
        }
    }

    fn next(&self, from: u64) -> Option<u64> {
        match *self {
            Self::Capture { snapshot, channel } => snapshot.next_transition(channel, from),
            Self::Derived {
                channels, channel, ..
            } => channels.next_transition(channel, from),
        }
        .ok()
        .flatten()
        .map(|edge| edge.position)
    }

    fn previous(&self, before: u64) -> Option<u64> {
        match *self {
            Self::Capture { snapshot, channel } => snapshot.previous_transition(channel, before),
            Self::Derived {
                channels, channel, ..
            } => channels.previous_transition(channel, before),
        }
        .ok()
        .flatten()
        .map(|edge| edge.position)
    }

    /// How many edges next to missing data a search may have to skip: two for each gap of the
    /// capture and for each not-known range.
    fn skips(&self) -> usize {
        match *self {
            Self::Capture { snapshot, .. } => snapshot.gaps().len().saturating_mul(2),
            Self::Derived {
                capture,
                channels,
                channel,
            } => capture
                .gaps()
                .len()
                .saturating_add(channels.unknown_ranges(channel).map_or(0, <[_]>::len))
                .saturating_mul(2),
        }
    }

    /// Whether the change at `edge` (between `edge - 1` and `edge`) has data on both sides.
    fn is_real(&self, edge: u64) -> bool {
        let known = |position: u64| {
            self.level(position)
                .is_some_and(|level| level != LevelState::Missing)
        };
        edge > 0 && known(edge.saturating_sub(1)) && known(edge)
    }

    /// Whether the level at `position` differs from the level just before it, both being real data.
    fn changes_at(&self, position: u64) -> bool {
        let Some(before) = position.checked_sub(1) else {
            return false;
        };
        match (self.level(before), self.level(position)) {
            (Some(a), Some(b)) => a != b && a != LevelState::Missing && b != LevelState::Missing,
            _ => false,
        }
    }
}

/// The position of the first real transition of `source` after `from`; edges next to missing data
/// are skipped (at most two for each gap or not-known range, which bounds the search).
pub(crate) fn real_edge_after(source: EdgeSource<'_>, from: u64) -> Option<u64> {
    let mut at = from;
    for _ in 0..=source.skips() {
        let edge = source.next(at)?;
        if source.is_real(edge) {
            return Some(edge);
        }
        at = edge;
    }
    None
}

/// The position of the last real transition of `source` before `before`.
pub(crate) fn real_edge_before(source: EdgeSource<'_>, before: u64) -> Option<u64> {
    let mut at = before;
    for _ in 0..=source.skips() {
        let edge = source.previous(at)?;
        if source.is_real(edge) {
            return Some(edge);
        }
        at = edge;
    }
    None
}

/// Where a marker is, in pixels from the left of the signal area. A value below 0 or beyond the
/// width means that end is outside the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanShape {
    /// A single marker.
    Point {
        /// Its horizontal position.
        x: f64,
    },
    /// A pair marker.
    Interval {
        /// The horizontal position of its start.
        start_x: f64,
        /// The horizontal position of its end.
        end_x: f64,
    },
}

/// A marker that is at least partly inside the visible window.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerPlan {
    /// The marker's identity.
    pub id: u32,
    /// Its name (`T3`, `P1`): never translated. The side panel shows it; the view shows only the
    /// number.
    pub name: String,
    /// Its number within its kind (what is written in its mark).
    pub number: u32,
    /// Its colour index.
    pub colour: u8,
    /// Its comment (sanitized, possibly empty).
    pub comment: String,
    /// Whether it is the selected one.
    pub selected: bool,
    /// Where it is.
    pub shape: PlanShape,
}

/// The lane of one decoder instance: what to draw in it.
#[derive(Debug, Clone, PartialEq)]
pub struct LanePlan {
    /// The instance.
    pub instance: u32,
    /// Its name (the localized name of the decoder when the user gave none).
    pub name: String,
    /// Where the instance is in its life.
    pub state: InstanceState,
    /// The results are not whole.
    pub incomplete: bool,
    /// The results no longer match the setup or the source.
    pub outdated: bool,
    /// The rows of spans and marks and the dense cells.
    pub plan: la_decoders::lanes::Plan,
    /// The height the user gave the lane, in logical pixels (0: automatic).
    pub height: u16,
    /// Where the user put the lane among the shown lanes (`None`: after the channels).
    pub slot: Option<u16>,
    /// The rows of spans and marks the decoder asks for (its `lane_rows`).
    pub rows: u8,
    /// How the blocks of the lane are outlined (the decoder's `block_outline`).
    pub outline: la_decoders::descriptor::BlockOutline,
}

/// A lane of the signal view: a shown channel or a decoder lane, by position in its list of
/// `FramePlan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneSlot {
    /// `FramePlan::channels[n]`.
    Channel(usize),
    /// `FramePlan::lanes[n]`.
    Decoder(usize),
    /// `FramePlan::virtual_lanes[n]`.
    Virtual(usize),
    /// `FramePlan::buses[n]`: the header of a bus shown as lines, or its value lane.
    Bus(usize),
}

/// A line of a bus that is shown: its bit and its channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusLinePlan {
    /// Its bit in the value.
    pub bit: u8,
    /// Its channel, whose lane is in the plan.
    pub channel: ChannelRef,
}

/// A run of pixel columns of a bus shown as a value. Columns are counted from the left of the
/// signal area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BusSegment {
    /// The bus holds `value` over the columns `from..to`, with no change.
    Value {
        /// First column.
        from: u32,
        /// One past the last column.
        to: u32,
        /// The value: bit k is the level of the line of bit k, 0 for a missing line.
        value: u32,
    },
    /// One change of the bus inside `column` (lines that change in the same sample make one).
    Change {
        /// The column holding the change.
        column: u32,
        /// Position of the change in pixels from the left of the signal area.
        x: f64,
    },
    /// More than one change inside `column`.
    Dense {
        /// The column.
        column: u32,
        /// Number of transitions of the lines in the column (saturating).
        count: u32,
    },
    /// A line that is shown is not known over `from..to` (not decoded yet, a not-known range, a gap
    /// of the capture): drawn as not known, never as a value.
    Unknown {
        /// First column.
        from: u32,
        /// One past the last column.
        to: u32,
    },
    /// Columns at or past the end of the capture.
    Beyond {
        /// First column.
        from: u32,
        /// One past the last column.
        to: u32,
    },
}

/// A bus: its header, or its value lane (data-model.md).
#[derive(Debug, Clone, PartialEq)]
pub struct BusPlan {
    /// Its id in the capture.
    pub id: u32,
    /// The name to show (its default name when the user gave none).
    pub name: String,
    /// Its lines in short form (`D[7:0]`).
    pub short: String,
    /// The identifiers of its missing lines (no channel has their number, or the channel is not
    /// recorded), in bit order.
    pub missing: Vec<String>,
    /// Its lines that are shown, in bit order.
    pub lines: Vec<BusLinePlan>,
    /// How it is shown.
    pub mode: crate::buses::BusMode,
    /// Shown as lines: only the header is shown.
    pub folded: bool,
    /// Its colour (bit 0's when the user gave none).
    pub colour: Colour,
    /// The height of its lane in logical pixels (0: automatic).
    pub height: u16,
    /// The bits it spans (the value has `width.div_ceil(4)` hexadecimal digits).
    pub width: u8,
    /// A real edge of a line lies before the window.
    pub edge_before: bool,
    /// A real edge of a line lies after the window.
    pub edge_after: bool,
    /// Shown as a value: contiguous, sorted segments that cover every column. Empty as lines.
    pub segments: Vec<BusSegment>,
}

/// The order of the shown lanes: the channels in their order, with the lanes that have a place of
/// their own (the decoder lanes in `slots` that have one, and every virtual lane in
/// `virtual_slots`) put at that place, in the order of their places, then decoder lanes before
/// virtual ones, then of their position; the decoder lanes without a place come after the last one.
#[must_use]
pub fn lane_order(channels: usize, slots: &[Option<u16>], virtual_slots: &[u16]) -> Vec<LaneSlot> {
    let mut order: Vec<LaneSlot> = (0..channels).map(LaneSlot::Channel).collect();
    let mut placed: Vec<(u16, u8, usize)> = slots
        .iter()
        .enumerate()
        .filter_map(|(n, slot)| slot.map(|s| (s, 0, n)))
        .chain(virtual_slots.iter().enumerate().map(|(n, s)| (*s, 1, n)))
        .collect();
    placed.sort_unstable();
    for (slot, kind, n) in placed {
        let at = usize::from(slot).min(order.len());
        let lane = if kind == 0 {
            LaneSlot::Decoder(n)
        } else {
            LaneSlot::Virtual(n)
        };
        order.insert(at, lane);
    }
    for (n, slot) in slots.iter().enumerate() {
        if slot.is_none() {
            order.push(LaneSlot::Decoder(n));
        }
    }
    order
}

/// A virtual channel shown as a lane: drawn like a channel, from what its instance published.
#[derive(Debug, Clone, PartialEq)]
pub struct VirtualLanePlan {
    /// The channel (a [`ChannelRef::Virtual`]).
    pub channel: ChannelRef,
    /// The name to show: the user's name for the lane, or the channel's own (`P0`).
    pub name: String,
    /// The identifier, shown beside the name (`pcf8574_1.P0`).
    pub identifier: String,
    /// The title of the instance that publishes the channel: the user's name for it, or the
    /// decoder's name. It follows a rename of the instance; the identifier does not.
    pub source: String,
    /// The colour of the waveform.
    pub colour: Colour,
    /// The height of its signal in logical pixels (0: automatic).
    pub height: u16,
    /// Its place among the shown lanes.
    pub slot: u16,
    /// A real edge lies before the window.
    pub edge_before: bool,
    /// A real edge lies after the window.
    pub edge_after: bool,
    /// Contiguous, sorted segments that cover every column; what is not known yet (not decoded,
    /// a not-known range, a gap of the capture) is a [`Segment::Gap`].
    pub segments: Vec<Segment>,
    /// What decoder instances draw on top of it, by instance.
    pub overlays: Vec<(u32, la_decoders::lanes::Plan)>,
}

/// What the plan of a virtual lane needs from the storage.
pub(crate) struct VirtualSegments {
    pub(crate) segments: Vec<Segment>,
    pub(crate) edge_before: bool,
    pub(crate) edge_after: bool,
    pub(crate) probes: u64,
}

/// The segments of virtual channel `channel` of `channels` over `window`, and whether real edges
/// lie on either side. `None` when the storage refuses the query.
pub(crate) fn virtual_segments(
    capture: &Snapshot,
    channels: &DerivedSnapshot,
    channel: u8,
    window: &ViewWindow,
    pixels: u32,
) -> Option<VirtualSegments> {
    let end = window.start.checked_add(window.length)?;
    let result = channels
        .viewport(capture, channel, window.start, end, pixels)
        .ok()?;
    let source = EdgeSource::Derived {
        capture,
        channels,
        channel,
    };
    Some(VirtualSegments {
        segments: fold(&result.pixels, window, pixels),
        edge_before: real_edge_before(source, window.start).is_some(),
        edge_after: real_edge_after(source, end.saturating_sub(1)).is_some(),
        probes: result.stats.probes,
    })
}

/// What a decoder instance draws on top of one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayPlan {
    /// The channel.
    pub channel: u8,
    /// The instance.
    pub instance: u32,
    /// The marks, edges and dense cells.
    pub plan: la_decoders::lanes::Plan,
}

/// Cost counters of one plan, for the benchmarks and the frame log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlanStats {
    /// Index probes of all viewport queries.
    pub probes: u64,
    /// Number of segments of all channels.
    pub segments: usize,
}

/// Everything a user interface needs to draw the signal view once.
#[derive(Debug, Clone, PartialEq)]
pub struct FramePlan {
    /// Whether and why there is something to draw.
    pub state: FrameState,
    /// The visible window the plan was made for.
    pub window: ViewWindow,
    /// The width in pixel columns.
    pub pixels: u32,
    /// The sample rate of the capture in hertz (0 without a capture).
    pub sample_rate_hz: u64,
    /// The number of positions of the capture at the time of the snapshot.
    pub capture_length: u64,
    /// One plan per shown channel, in display order.
    pub channels: Vec<ChannelPlan>,
    /// The time axis.
    pub axis: AxisPlan,
    /// The markers inside the window (filled in by the shell; see `Shell::frame_plan`).
    pub markers: Vec<MarkerPlan>,
    /// One lane per visible decoder instance (filled in by the shell).
    pub lanes: Vec<LanePlan>,
    /// The overlays of decoder instances on the shown channels (filled in by the shell).
    pub overlays: Vec<OverlayPlan>,
    /// One plan per shown virtual lane (filled in by the shell).
    pub virtual_lanes: Vec<VirtualLanePlan>,
    /// One plan per bus with a line shown (filled in by the shell).
    pub buses: Vec<BusPlan>,
    /// Whether a role waits for a lane to be clicked (pick mode): the view shows a crosshair and
    /// highlights the lane under the pointer (filled in by the shell).
    pub picking: bool,
    /// Cost counters.
    pub stats: PlanStats,
}

impl FramePlan {
    /// The shown lanes from top to bottom, with each bus at the place of its bit 0 (research R3).
    #[must_use]
    pub fn order(&self) -> Vec<LaneSlot> {
        let slots: Vec<Option<u16>> = self.lanes.iter().map(|l| l.slot).collect();
        let virtual_slots: Vec<u16> = self.virtual_lanes.iter().map(|l| l.slot).collect();
        let order = lane_order(self.channels.len(), &slots, &virtual_slots);
        if self.buses.is_empty() {
            return order;
        }
        crate::buses::group_lanes(order, |slot| self.lane_channel(slot), &self.buses)
    }

    /// The channel a lane shows: a channel of the capture or a virtual channel; `None` for a
    /// decoder lane or a bus.
    #[must_use]
    pub fn lane_channel(&self, slot: LaneSlot) -> Option<ChannelRef> {
        match slot {
            LaneSlot::Channel(n) => self
                .channels
                .get(n)
                .map(|c| ChannelRef::Physical(c.channel)),
            LaneSlot::Virtual(n) => self.virtual_lanes.get(n).map(|l| l.channel),
            LaneSlot::Decoder(_) | LaneSlot::Bus(_) => None,
        }
    }

    fn blank(state: FrameState, window: &ViewWindow, pixels: u32) -> Self {
        Self {
            state,
            window: *window,
            pixels,
            sample_rate_hz: 0,
            capture_length: 0,
            channels: Vec::new(),
            axis: AxisPlan::empty(),
            markers: Vec::new(),
            lanes: Vec::new(),
            overlays: Vec::new(),
            virtual_lanes: Vec::new(),
            buses: Vec::new(),
            picking: false,
            stats: PlanStats::default(),
        }
    }
}

/// Builds the plan. Never panics and never fails: a problem gives
/// [`FrameState::CannotDraw`]. The part that only the sample marks need
/// ([`ChannelPlan::edge_at_start`]) is left out; see [`build_plan_for_marks`].
#[must_use]
pub fn build_plan(
    snapshot: Option<&Snapshot>,
    window: &ViewWindow,
    pixels: u32,
    channels: &[ChannelView],
) -> FramePlan {
    build_plan_for_marks(snapshot, window, pixels, channels, false)
}

/// Like [`build_plan`]; with `sample_marks` the plan also says, for each channel, whether the level
/// changes exactly at the first sample of the window ([`ChannelPlan::edge_at_start`]), which costs two
/// more index lookups per channel and is needed only while the sample marks are shown.
#[must_use]
pub fn build_plan_for_marks(
    snapshot: Option<&Snapshot>,
    window: &ViewWindow,
    pixels: u32,
    channels: &[ChannelView],
    sample_marks: bool,
) -> FramePlan {
    let built = catch_unwind(AssertUnwindSafe(|| {
        build_inner(snapshot, window, pixels, channels, sample_marks)
    }));
    built.unwrap_or_else(|_| {
        tracing::error!(target: "la_host", "the frame plan panicked");
        FramePlan::blank(FrameState::CannotDraw(error::RENDER_FAILED), window, pixels)
    })
}

fn cannot_draw(window: &ViewWindow, pixels: u32, detail: &str) -> FramePlan {
    tracing::warn!(target: "la_host", code = error::RENDER_FAILED, detail, "cannot draw the view");
    FramePlan::blank(FrameState::CannotDraw(error::RENDER_FAILED), window, pixels)
}

fn build_inner(
    snapshot: Option<&Snapshot>,
    window: &ViewWindow,
    pixels: u32,
    channels: &[ChannelView],
    sample_marks: bool,
) -> FramePlan {
    let Some(snapshot) = snapshot else {
        return FramePlan::blank(FrameState::NoCapture, window, pixels);
    };
    if pixels == 0 || window.length == 0 {
        return cannot_draw(window, pixels, "the window or its width is empty");
    }
    let Some(end) = window.start.checked_add(window.length) else {
        return cannot_draw(window, pixels, "the window overflows");
    };
    let length = snapshot.length();
    let sample_rate_hz = snapshot.sample_rate_hz();
    let axis = build_ticks(window, pixels, sample_rate_hz, 0);
    let mut plan = FramePlan {
        state: FrameState::Ok,
        window: *window,
        pixels,
        sample_rate_hz,
        capture_length: length,
        buses: Vec::new(),
        channels: Vec::with_capacity(channels.len()),
        axis,
        markers: Vec::new(),
        lanes: Vec::new(),
        overlays: Vec::new(),
        virtual_lanes: Vec::new(),
        picking: false,
        stats: PlanStats::default(),
    };
    if length == 0 {
        plan.state = FrameState::Empty;
        for view in channels {
            plan.channels.push(ChannelPlan {
                channel: view.channel,
                name: view.name.clone(),
                colour: view.colour,
                height: view.height,
                edge_before: false,
                edge_after: false,
                edge_at_start: false,
                segments: vec![Segment::Beyond {
                    from: 0,
                    to: pixels,
                }],
            });
        }
        plan.stats.segments = plan.channels.len();
        return plan;
    }
    for view in channels {
        let result = match snapshot.viewport(view.channel, window.start, end, pixels) {
            Ok(result) => result,
            Err(e) => return cannot_draw(window, pixels, e.detail()),
        };
        plan.stats.probes = plan.stats.probes.saturating_add(result.stats.probes);
        let segments = fold(&result.pixels, window, pixels);
        plan.stats.segments = plan.stats.segments.saturating_add(segments.len());
        let source = EdgeSource::Capture {
            snapshot,
            channel: view.channel,
        };
        plan.channels.push(ChannelPlan {
            channel: view.channel,
            name: view.name.clone(),
            colour: view.colour,
            height: view.height,
            edge_before: real_edge_before(source, window.start).is_some(),
            edge_after: real_edge_after(source, end.saturating_sub(1)).is_some(),
            edge_at_start: sample_marks && source.changes_at(window.start),
            segments,
        });
    }
    plan
}

/// Turns the pixel summaries of one channel into merged segments.
fn fold(summaries: &[PixelSummary], window: &ViewWindow, pixels: u32) -> Vec<Segment> {
    let scale = f64::from(pixels) / window.length as f64;
    let mut segments: Vec<Segment> = Vec::new();
    for (index, summary) in summaries.iter().enumerate() {
        let column = u32::try_from(index).unwrap_or(u32::MAX);
        let next = column.saturating_add(1);
        let segment = if summary.beyond_end {
            Segment::Beyond {
                from: column,
                to: next,
            }
        } else if summary.missing_data {
            Segment::Gap {
                from: column,
                to: next,
            }
        } else {
            match summary.activity {
                Activity::None => match summary.start_level {
                    LevelState::Missing => Segment::Gap {
                        from: column,
                        to: next,
                    },
                    level => Segment::Level {
                        from: column,
                        to: next,
                        high: level == LevelState::High,
                    },
                },
                Activity::One(edge) => Segment::Edge {
                    column,
                    x: edge.position.saturating_sub(window.start) as f64 * scale,
                    rising: edge.rising,
                },
                Activity::Many { count } => Segment::Dense { column, count },
            }
        };
        push_merged(&mut segments, segment);
    }
    segments
}

/// Appends `segment`, extending the previous one when both are runs of the same kind.
fn push_merged(segments: &mut Vec<Segment>, segment: Segment) {
    if let Some(last) = segments.last_mut() {
        match (&mut *last, &segment) {
            (
                Segment::Level {
                    to, high: previous, ..
                },
                Segment::Level {
                    to: new_to,
                    high: new,
                    ..
                },
            ) if previous == new => {
                *to = *new_to;
                return;
            }
            (Segment::Gap { to, .. }, Segment::Gap { to: new_to, .. })
            | (Segment::Beyond { to, .. }, Segment::Beyond { to: new_to, .. }) => {
                *to = *new_to;
                return;
            }
            _ => {}
        }
    }
    segments.push(segment);
}
