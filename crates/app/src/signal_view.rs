//! The signal view: draws a [`FramePlan`] on a canvas.
//!
//! The expensive part (the waveforms, the axis and the labels) is drawn into a cached layer that
//! is rebuilt only when the plan, the theme, the language or the layout change; the hover readout
//! and the marks of a drag are drawn into a cheap layer on top that never invalidates the cache.
//!
//! The legend strip (the first [`GUTTER`] pixels) is where channels are edited: a click on the
//! colour bar steps the colour, a click on the name edits it, a drag on the name moves the lane, a
//! drag on the border below a lane changes its height (`specs/014-gui-improvements`). The geometry
//! comes from [`crate::lane_layout`], so drawing and hit tests agree.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use iced::alignment::Vertical;
use iced::mouse;
use iced::widget::canvas::{self, Cache, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Color, Pixels, Point, Rectangle, Renderer, Size, Theme};
use la_decoders::ChannelRef;
use la_host::markers::{End, Kind, Placement, Pointer, Resolved};
use la_host::plan::{
    BusPlan, BusSegment, ChannelPlan, FramePlan, FrameState, LanePlan, LaneSlot, PlanShape, Segment,
};
use la_host::presentation::{Colour, LaneEdit, PALETTE_SIZE};
use la_host::sample_marks::{DOT_DIAMETER, SIGNAL_WIDTH, SampleMark, sample_marks};
use la_host::{Command, EdgeDirection, EdgeTarget, SelectLaneHow, ZoomAnchor, ZoomFactor};
use la_i18n::{Args, Key, Localizer};

use crate::app::Message;
use crate::decoder_view::{self, Look};
use crate::lane_layout::{
    self, AUTO_MAX, BAR_WIDTH, Hit as LegendHit, LaneKind, LaneSpec, Layout, Zone,
};
pub use crate::lane_layout::{AXIS_HEIGHT, GUTTER};
use crate::marker_marks;
use crate::theme::Variant;

const TEXT_SIZE: f32 = 13.0;
/// The size of the number of the channel under its name.
const NUMBER_SIZE: f32 = 10.0;
/// Half the height of the text field that edits a name.
const EDITOR_HALF: f32 = 11.0;
/// A lane at least this high shows its name and its number on two lines.
const TWO_LINES_FROM: f32 = 34.0;
/// How far the pointer must move after a press on a name before it is a drag.
const DRAG_THRESHOLD: f32 = 4.0;
/// Two presses on a border this close in time are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// The distance of the high and low levels of a waveform from the top and the bottom of its lane.
/// A dense band has the same extent, so that a lone dense column is a vertical stroke of the signal
/// and never a mark above or below its levels.
const WAVE_MARGIN: f32 = 7.0;
/// Far enough above the view that a lane moved there is not drawn.
const OFF_SCREEN: f32 = 100_000.0;
/// The width of the fold arrow at the left of the name of a bus shown as lines.
const FOLD_WIDTH: f32 = 14.0;
/// The most a side of the shape of a bus value slants at a change.
const SLANT: f32 = 4.0;
/// How far one notch of the wheel scrolls the legend.
const SCROLL_STEP: f32 = 30.0;
/// The side of a button that scrolls to the next edge.
const EDGE_BUTTON: f32 = 24.0;
/// The distance of that button from the end of the waveform area.
const EDGE_MARGIN: f32 = 4.0;
/// The side of a square of the strip that `LA_FRAME_TRACE` draws, in logical pixels.
const TRACE_CELL: f32 = 6.0;
/// How near to an end the pointer must be for the button to show.
const EDGE_ZONE: f32 = EDGE_BUTTON + EDGE_MARGIN;

/// What the canvas draws.
pub struct SignalView<'a> {
    /// The plan to draw.
    pub plan: &'a FramePlan,
    /// The cache of the expensive layer.
    pub cache: &'a Cache,
    /// The colour variant.
    pub variant: Variant,
    /// The language of every text.
    pub localizer: &'a Localizer,
    /// A channel name is being edited: a press anywhere in the view accepts it.
    pub editing: bool,
    /// The channel (physical or virtual) whose name is being edited, if one is: Tab goes on to the
    /// next lane, and a press on another name goes on to that one.
    pub renaming: Option<ChannelRef>,
    /// The marker being placed with the mouse, if any.
    pub placement: Option<Placement>,
    /// What the pointer means to that placement; `None` while it is not over the signal area.
    pub preview: Option<Resolved>,
    /// The marker end being dragged, as the host knows it (a pair whose ends crossed swaps roles).
    pub drag_end: Option<(u32, End)>,
    /// The single marker a pair is being made from: a press on another single marker, in the
    /// view as in the panel, is the other half.
    pub joining: Option<u32>,
    /// Whether dots mark the places where the signals were measured (spec 018).
    pub sample_marks: bool,
    /// The lanes selected to make a bus of (`specs/028-channel-buses`), by channel.
    pub selected: &'a BTreeSet<ChannelRef>,
    /// The width of the legend strip, in logical pixels ([`GUTTER`] until the user drags its
    /// edge).
    pub gutter: f32,
}

/// A press in the legend strip that has not been released yet.
#[derive(Debug, Clone, Copy)]
struct Press {
    lane: usize,
    zone: Zone,
    at: Point,
    /// A plain press on the name of a lane that was already selected: released without a drag,
    /// it starts the rename (research R7).
    renames: bool,
}

/// What a drag in the legend strip is doing.
#[derive(Debug, Clone, Copy)]
enum Drag {
    /// A lane is being moved; `y` is where the pointer is.
    Lane { from: usize, y: f32 },
    /// The border below `lane` is being dragged.
    Resize {
        lane: usize,
        start_height: f32,
        start_y: f32,
    },
    /// The right edge of the legend strip is being dragged: the strip gets wider or narrower.
    Legend { start_width: f32, start_x: f32 },
}

/// How far from the right edge of the legend strip a press grabs it, either way.
const LEGEND_EDGE: f32 = 4.0;

/// The room around the text of the time under the pointer.
const HOVER_PAD_X: f32 = 5.0;
/// The height of the box of the time under the pointer.
const HOVER_LABEL_HEIGHT: f32 = 20.0;
/// How far the box is from the crosshair, both ways.
const HOVER_OFFSET: f32 = 10.0;

/// How wide `content` is drawn at `size`: the advance of each glyph of the proportional font of the
/// interface (Fira Sans) as a share of the size, by kind of glyph. The text engine cannot be asked from
/// where the canvas draws, and one width for every glyph made the box much wider than a text of
/// narrow glyphs (the time, the digits and dots of an address).
fn estimated_width(content: &str, size: f32) -> f32 {
    content
        .chars()
        .map(|c| {
            let em = match c {
                ' ' => 0.25,
                'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '|' | '!' | '\'' | 'I' => 0.28,
                'f' | 't' | 'r' | '1' | '-' | '(' | ')' | '[' | ']' => 0.36,
                'm' | 'w' => 0.85,
                'M' | 'W' => 0.88,
                c if c.is_ascii_digit() => 0.58,
                c if c.is_uppercase() => 0.62,
                // Kana, kanji and the wide forms take a whole em.
                c if u32::from(c) >= 0x2e80 => 1.0,
                _ => 0.54,
            };
            em * size
        })
        .sum()
}

/// The size of the box for `content`.
fn hover_label_size(content: &str) -> Size {
    Size::new(
        estimated_width(content, TEXT_SIZE) + 2.0 * HOVER_PAD_X,
        HOVER_LABEL_HEIGHT,
    )
}

/// Where the box with the time goes: below and to the right of the crosshair; below and to the left
/// when there is no room on the right; above when there is no room below. It never covers the
/// time axis or the legend.
fn hover_label_rect(pointer: Point, size: Size, label: Size, left: f32) -> Rectangle {
    let right_fits = pointer.x + HOVER_OFFSET + label.width <= size.width - 2.0;
    let x = if right_fits {
        pointer.x + HOVER_OFFSET
    } else {
        (pointer.x - HOVER_OFFSET - label.width).max(left)
    };
    let below_fits = pointer.y + HOVER_OFFSET + label.height <= size.height - 2.0;
    let y = if below_fits {
        pointer.y + HOVER_OFFSET
    } else {
        pointer.y - HOVER_OFFSET - label.height
    };
    Rectangle::new(Point::new(x, y.max(AXIS_HEIGHT + 2.0)), label)
}

/// How many pixels the sample that was grabbed when the button went down is from the pointer, in the picture
/// of the window `start`/`length` over `pixels` columns: `origin` is the pointer's x and the first visible sample
/// at the press. Zero when the picture follows the pointer.
fn grab_offset(start: u64, length: u64, pixels: u32, origin: (f32, u64), pointer_x: f32) -> f32 {
    if pixels == 0 || length == 0 {
        return 0.0;
    }
    let (origin_x, origin_start) = origin;
    let per_pixel = length as f64 / f64::from(pixels);
    // The grabbed sample, and where the picture now has it.
    let grabbed = origin_start as f64 + f64::from(origin_x) * per_pixel;
    let now_at = (grabbed - start as f64) / per_pixel;
    (f64::from(pointer_x) - now_at) as f32
}

/// What the canvas remembers between events.
#[derive(Debug, Default)]
pub struct ViewState {
    /// The last width reported to the application.
    reported_width: f32,
    /// The modifier keys currently held.
    modifiers: iced::keyboard::Modifiers,
    /// The x position where a drag last was, while the left button is down.
    drag_from: Option<f32>,
    /// Where the left button went down on the signals: the pointer's x and the first visible sample then. A
    /// drag pans by the whole distance from here, so the time under the pointer does not drift.
    drag_origin: Option<(f32, u64)>,
    /// The distance from the press that was last sent: a move that does not change it (a fraction of a
    /// pixel) sends nothing, so slow movement does not queue work that changes nothing.
    drag_pixels: Option<i64>,
    /// The view has been moved sideways since the button went down: the pointer is a hand.
    panning: bool,
    /// The marker end being dragged.
    drag_marker: Option<(u32, End)>,
    /// How far the lanes are scrolled.
    scroll: f32,
    /// A press in the legend strip.
    press: Option<Press>,
    /// A drag that began in the legend strip.
    drag: Option<Drag>,
    /// The last press on a border, for the double click.
    last_border: Option<(Instant, usize)>,
    /// The last press on the right edge of the legend strip, for the double click.
    last_legend_edge: Option<Instant>,
    /// How far each channel lane is moved aside, right now, while a lane is carried: the lanes
    /// between the old slot and the new one make room (see [`Layout::shifts`]).
    shifts: Vec<f32>,
    /// When the shifts were last advanced.
    anim_at: Option<Instant>,
}

/// How many lanes the view shows at this height and scroll.
fn layout_count(view: &SignalView<'_>, height: f32, scroll: f32) -> usize {
    view.layout(height, scroll).count()
}

fn message(localizer: &Localizer, key: &'static str) -> String {
    localizer.message(&Key::from_static(key), &Args::new())
}

/// Cuts `text` to fit about `max_chars` characters, with an ellipsis.
fn fit(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{kept}\u{2026}")
}

/// About how wide a character of the names is, in logical pixels, at [`TEXT_SIZE`].
pub(crate) const NAME_CHAR_WIDTH: f32 = 6.5;
/// About how wide a character of the small numbers is, at [`NUMBER_SIZE`].
const NUMBER_CHAR_WIDTH: f32 = 5.2;
/// The space kept free at the right edge of the legend, and between two texts on one line.
pub(crate) const LABEL_GAP: f32 = 6.0;

/// How many characters of `char_width` fit in `room` pixels (at least one).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn label_chars(room: f32, char_width: f32) -> usize {
    (room / char_width).floor().max(1.0) as usize
}

/// The width of `text` at `char_width` pixels a character.
#[allow(clippy::cast_precision_loss)]
fn text_width(text: &str, char_width: f32) -> f32 {
    text.chars().count() as f32 * char_width
}

/// A name and a small text that share one line of `room` pixels: both whole when they fit;
/// otherwise the name keeps what it needs up to the room left by the small text (and at least
/// most of the line), and the small text gets the rest, or nothing when not two characters fit.
fn share_line(name: &str, small: &str, room: f32) -> (String, String) {
    let name_width = text_width(name, NAME_CHAR_WIDTH);
    let small_width = text_width(small, NUMBER_CHAR_WIDTH) + LABEL_GAP;
    if name_width + small_width <= room {
        return (name.to_owned(), small.to_owned());
    }
    let name_room = (room - small_width).max(room * 0.6).min(name_width);
    let small_room = room - name_room - LABEL_GAP;
    let small = if small_room < 2.0 * NUMBER_CHAR_WIDTH {
        String::new()
    } else {
        fit(small, label_chars(small_room, NUMBER_CHAR_WIDTH))
    };
    (fit(name, label_chars(name_room, NAME_CHAR_WIDTH)), small)
}

/// The next colour of the palette for a click on the colour bar (a custom colour goes to the first).
fn next_colour(colour: Colour) -> Colour {
    match colour {
        Colour::Palette(index) => Colour::Palette(index.saturating_add(1) % PALETTE_SIZE),
        Colour::Rgb(..) => Colour::Palette(0),
    }
}

/// A lane that carries one signal: a channel of the capture or a virtual channel.
struct SignalLane<'p> {
    channel: ChannelRef,
    colour: Colour,
    segments: &'p [Segment],
    /// The main text of its legend.
    name: String,
    /// The small text under the name: the input of the analyzer, or the identifier of a virtual
    /// channel.
    number: String,
    edge_before: bool,
    edge_after: bool,
    /// What decoder instances draw on top of a virtual channel (those on a channel of the capture
    /// are in the plan's overlays).
    overlays: &'p [(u32, la_decoders::lanes::Plan)],
    /// The index of the channel in the plan, for its sample marks; none for a virtual channel.
    marks: Option<usize>,
}

impl SignalView<'_> {
    /// The shown lanes from top to bottom: the channels and the decoder lanes, as the plan orders them.
    fn order(&self) -> Vec<LaneSlot> {
        self.plan.order()
    }

    /// The channel in lane `lane`, if that lane is a channel.
    /// The bus whose header or value lane is lane `lane`.
    fn bus_at(&self, lane: usize) -> Option<&BusPlan> {
        match self.order().get(lane)? {
            LaneSlot::Bus(n) => self.plan.buses.get(*n),
            _ => None,
        }
    }

    /// The bus a lane is a line of, if any.
    fn bus_of_line(&self, lane: usize) -> Option<&BusPlan> {
        let channel = match self.order().get(lane)? {
            LaneSlot::Channel(n) => ChannelRef::Physical(self.plan.channels.get(*n)?.channel),
            LaneSlot::Virtual(n) => self.plan.virtual_lanes.get(*n)?.channel,
            LaneSlot::Decoder(_) | LaneSlot::Bus(_) => return None,
        };
        self.plan
            .buses
            .iter()
            .find(|b| b.lines.iter().any(|l| l.channel == channel))
    }

    /// The lanes a move of lane `lane` carries: a bus header carries the line lanes listed under
    /// it, any other lane itself.
    fn carried(&self, lane: usize) -> usize {
        let Some(bus) = self.bus_at(lane) else {
            return 1;
        };
        let lines = (lane.saturating_add(1)..self.order().len())
            .take_while(|l| self.bus_of_line(*l).is_some_and(|b| b.id == bus.id))
            .count();
        lines.saturating_add(1)
    }

    fn channel_at(&self, lane: usize) -> Option<&ChannelPlan> {
        match self.order().get(lane)? {
            LaneSlot::Channel(n) => self.plan.channels.get(*n),
            LaneSlot::Decoder(_) | LaneSlot::Virtual(_) | LaneSlot::Bus(_) => None,
        }
    }

    /// The decoder lane in lane `lane`, if that lane is one.
    fn decoder_at(&self, lane: usize) -> Option<&LanePlan> {
        match self.order().get(lane)? {
            LaneSlot::Decoder(n) => self.plan.lanes.get(*n),
            LaneSlot::Channel(_) | LaneSlot::Virtual(_) | LaneSlot::Bus(_) => None,
        }
    }

    /// The signal in lane `lane`, if that lane carries one.
    fn signal_at(&self, lane: usize) -> Option<SignalLane<'_>> {
        match self.order().get(lane)? {
            LaneSlot::Channel(n) => {
                let channel = self.plan.channels.get(*n)?;
                Some(SignalLane {
                    channel: ChannelRef::Physical(channel.channel),
                    colour: channel.colour,
                    segments: &channel.segments,
                    name: self.channel_label(lane),
                    number: physical_label(channel.channel),
                    edge_before: channel.edge_before,
                    edge_after: channel.edge_after,
                    overlays: &[],
                    marks: Some(*n),
                })
            }
            LaneSlot::Virtual(n) => {
                let lane = self.plan.virtual_lanes.get(*n)?;
                Some(SignalLane {
                    channel: lane.channel,
                    colour: lane.colour,
                    segments: &lane.segments,
                    name: lane.name.clone(),
                    number: lane.identifier.clone(),
                    edge_before: lane.edge_before,
                    edge_after: lane.edge_after,
                    overlays: &lane.overlays,
                    marks: None,
                })
            }
            LaneSlot::Decoder(_) | LaneSlot::Bus(_) => None,
        }
    }

    /// The lane of each channel and of each decoder lane of the plan; `usize::MAX` for a channel
    /// that has no lane (a line of a folded bus, or of a bus shown as a value).
    fn lane_maps(&self) -> (Vec<usize>, Vec<usize>) {
        let mut channels = vec![usize::MAX; self.plan.channels.len()];
        let mut decoders = vec![0; self.plan.lanes.len()];
        for (lane, slot) in self.order().iter().enumerate() {
            match slot {
                LaneSlot::Channel(n) => {
                    if let Some(place) = channels.get_mut(*n) {
                        *place = lane;
                    }
                }
                LaneSlot::Decoder(n) => {
                    if let Some(place) = decoders.get_mut(*n) {
                        *place = lane;
                    }
                }
                LaneSlot::Virtual(_) | LaneSlot::Bus(_) => {}
            }
        }
        (channels, decoders)
    }

    fn channel_label(&self, index: usize) -> String {
        let Some(channel) = self.channel_at(index) else {
            return String::new();
        };
        if channel.name.is_empty() {
            self.localizer.message(
                &Key::from_static("channel-default"),
                &Args::new().uint("number", u64::from(channel.channel)),
            )
        } else {
            channel.name.clone()
        }
    }

    /// The lanes in the order they are shown: a channel has the height the user gave it (or the
    /// automatic one), a decoder lane the height the user gave it or the one its rows need.
    fn specs(&self) -> Vec<LaneSpec> {
        self.order()
            .iter()
            .filter_map(|slot| match slot {
                LaneSlot::Channel(n) => self.plan.channels.get(*n).map(|c| LaneSpec {
                    kind: LaneKind::Channel,
                    height: c.height,
                }),
                LaneSlot::Decoder(n) => self.plan.lanes.get(*n).map(|l| LaneSpec {
                    kind: LaneKind::Decoder,
                    height: if l.height != 0 {
                        l.height
                    } else {
                        decoder_view::fitting_height(usize::from(l.rows))
                    },
                }),
                LaneSlot::Virtual(n) => self.plan.virtual_lanes.get(*n).map(|l| LaneSpec {
                    kind: LaneKind::Channel,
                    height: l.height,
                }),
                LaneSlot::Bus(n) => self.plan.buses.get(*n).map(|b| LaneSpec {
                    kind: LaneKind::Channel,
                    height: b.height,
                }),
            })
            .collect()
    }

    fn layout(&self, height: f32, scroll: f32) -> Layout {
        Layout::new(&self.specs(), height, scroll).with_gutter(self.gutter)
    }

    /// The button that scrolls to an edge under the pointer: what it follows, the side and where
    /// it is drawn. It exists only inside the waveform area of a signal lane (a channel or a
    /// virtual channel) or of a bus lane, near the end where the plan says an edge lies beyond
    /// the window.
    fn edge_button(
        &self,
        position: Point,
        width: f32,
        layout: &Layout,
    ) -> Option<(EdgeTarget, EdgeDirection, Rectangle)> {
        if self.plan.state != FrameState::Ok || position.x < self.gutter || position.y < AXIS_HEIGHT
        {
            return None;
        }
        let index = (0..layout.count()).find(|i| {
            layout
                .lane(*i)
                .is_some_and(|l| position.y >= l.top && position.y < l.bottom())
        })?;
        let lane = layout.lane(index)?;
        // A bus follows the changes of its lines.
        let (target, edge_before, edge_after) = match (self.signal_at(index), self.bus_at(index)) {
            (Some(signal), _) => (
                EdgeTarget::Channel(signal.channel),
                signal.edge_before,
                signal.edge_after,
            ),
            (None, Some(bus)) => (EdgeTarget::Bus(bus.id), bus.edge_before, bus.edge_after),
            (None, None) => return None,
        };
        let top = lane.top + (lane.height - EDGE_BUTTON) / 2.0;
        let (direction, left) = if edge_after && position.x >= width - EDGE_ZONE {
            (EdgeDirection::Next, width - EDGE_ZONE)
        } else if edge_before && position.x <= self.gutter + EDGE_ZONE {
            (EdgeDirection::Previous, self.gutter + EDGE_MARGIN)
        } else {
            return None;
        };
        Some((
            target,
            direction,
            Rectangle::new(Point::new(left, top), Size::new(EDGE_BUTTON, EDGE_BUTTON)),
        ))
    }

    fn centred_text(&self, frame: &mut Frame, size: Size, content: String, color: Color) {
        frame.fill_text(Text {
            content,
            position: Point::new(size.width / 2.0, size.height / 2.0),
            color,
            size: Pixels(TEXT_SIZE + 2.0),
            align_x: iced::alignment::Horizontal::Center.into(),
            align_y: Vertical::Center,
            ..Text::default()
        });
    }

    /// The lane whose waveform area the pointer is in; `None` over the ruler, the legend, between
    /// lanes or outside the lanes.
    fn slot_under(&self, position: Point, layout: &Layout) -> Option<LaneSlot> {
        if position.x < self.gutter || position.y < AXIS_HEIGHT {
            return None;
        }
        let lane = (0..layout.count()).find(|i| {
            layout
                .lane(*i)
                .is_some_and(|l| position.y >= l.top && position.y < l.bottom())
        })?;
        self.order().get(lane).copied()
    }

    /// The bus whose lane the pointer is in, if it is in one.
    fn bus_under(&self, position: Point, layout: &Layout) -> Option<u32> {
        match self.slot_under(position, layout)? {
            LaneSlot::Bus(n) => self.plan.buses.get(n).map(|b| b.id),
            LaneSlot::Channel(_) | LaneSlot::Virtual(_) | LaneSlot::Decoder(_) => None,
        }
    }

    /// The channel whose lane the pointer is in; `None` over the ruler, the legend, between lanes,
    /// over a decoder lane or a bus lane, or outside the lanes.
    fn lane_under(&self, position: Point, layout: &Layout) -> Option<la_decoders::ChannelRef> {
        match &self.slot_under(position, layout)? {
            LaneSlot::Channel(n) => self
                .plan
                .channels
                .get(*n)
                .map(|c| la_decoders::ChannelRef::Physical(c.channel)),
            LaneSlot::Virtual(n) => self.plan.virtual_lanes.get(*n).map(|l| l.channel),
            LaneSlot::Decoder(_) | LaneSlot::Bus(_) => None,
        }
    }

    /// The pointer as the host takes it: pixels of the plan from the left of the signal area, and
    /// the lane it is over.
    fn host_pointer(&self, position: Point, width: f32, layout: &Layout) -> Pointer {
        let scale = (width - self.gutter).max(1.0) / self.plan.pixels.max(1) as f32;
        Pointer {
            x: (position.x - self.gutter).max(0.0) / scale,
            lane: self.lane_under(position, layout),
            bus: self.bus_under(position, layout),
        }
    }

    /// The marker end under a press: its mark or its line.
    fn marker_hit(&self, position: Point, scale: f32) -> Option<(u32, End)> {
        let bottom = AXIS_HEIGHT;
        let near = |x: f32, end: End| {
            ((x - position.x).abs() <= marker_marks::LINE_HIT && position.y >= bottom)
                || marker_marks::mark_bounds(x, bottom, end).contains(position)
        };
        for marker in self.plan.markers.iter().rev() {
            match marker.shape {
                PlanShape::Point { x } => {
                    if near(self.gutter + x as f32 * scale, End::Point) {
                        return Some((marker.id, End::Point));
                    }
                }
                PlanShape::Interval { start_x, end_x } => {
                    if near(self.gutter + end_x as f32 * scale, End::End) {
                        return Some((marker.id, End::End));
                    }
                    if near(self.gutter + start_x as f32 * scale, End::Start) {
                        return Some((marker.id, End::Start));
                    }
                }
            }
        }
        None
    }

    /// Where the marks of the fixed markers are in the ruler.
    fn mark_rectangles(&self, scale: f32) -> Vec<Rectangle> {
        let mut rectangles = Vec::new();
        for marker in &self.plan.markers {
            match marker.shape {
                PlanShape::Point { x } => rectangles.push(marker_marks::mark_bounds(
                    self.gutter + x as f32 * scale,
                    AXIS_HEIGHT,
                    End::Point,
                )),
                PlanShape::Interval { start_x, end_x } => {
                    rectangles.push(marker_marks::mark_bounds(
                        self.gutter + start_x as f32 * scale,
                        AXIS_HEIGHT,
                        End::Start,
                    ));
                    rectangles.push(marker_marks::mark_bounds(
                        self.gutter + end_x as f32 * scale,
                        AXIS_HEIGHT,
                        End::End,
                    ));
                }
            }
        }
        rectangles
    }

    /// The fixed markers: a solid line and a mark for each end, with the number in the mark.
    fn draw_markers(&self, frame: &mut Frame, size: Size) {
        let scale = (size.width - self.gutter).max(1.0) / self.plan.pixels.max(1) as f32;
        let inside = |x: f32| x > self.gutter - 40.0 && x < size.width + 40.0;
        for marker in &self.plan.markers {
            let mut colour = self.variant.marker(marker.colour);
            // While the other half of a pair is chosen, what cannot be chosen is shaded.
            if let Some(first) = self.joining
                && (marker.id == first || matches!(marker.shape, PlanShape::Interval { .. }))
            {
                colour.a = marker_marks::SHADED_ALPHA;
            }
            let ends: Vec<(f32, End)> = match marker.shape {
                PlanShape::Point { x } => vec![(self.gutter + x as f32 * scale, End::Point)],
                PlanShape::Interval { start_x, end_x } => vec![
                    (self.gutter + start_x as f32 * scale, End::Start),
                    (self.gutter + end_x as f32 * scale, End::End),
                ],
            };
            for (x, end) in ends {
                if !inside(x) {
                    continue;
                }
                marker_marks::draw_line(
                    frame,
                    x,
                    marker_marks::line_top(AXIS_HEIGHT, end),
                    size.height,
                    colour,
                    marker.selected,
                    false,
                );
                marker_marks::draw_mark(frame, x, AXIS_HEIGHT, end, colour, marker.number);
            }
        }
    }

    fn draw_plan(&self, frame: &mut Frame, size: Size, theme: &Theme, scroll: f32, shifts: &[f32]) {
        let palette = theme.palette();
        let text_colour = palette.text;
        let plan = self.plan;
        match plan.state {
            FrameState::NoCapture => {
                self.centred_text(
                    frame,
                    size,
                    message(self.localizer, "view-no-capture"),
                    text_colour,
                );
                return;
            }
            FrameState::CannotDraw(_) => {
                self.centred_text(
                    frame,
                    size,
                    message(self.localizer, "view-cannot-draw"),
                    palette.danger,
                );
                return;
            }
            FrameState::Ok | FrameState::Empty => {}
        }
        let area_width = (size.width - self.gutter).max(1.0);
        let scale = area_width / plan.pixels.max(1) as f32;
        let layout = self.layout(size.height, scroll);
        let (lane_of_channel, lane_of_decoder) = self.lane_maps();
        let lane_top = |index: usize| {
            layout.lane(index).map_or(AXIS_HEIGHT, |l| l.top)
                + shifts.get(index).copied().unwrap_or(0.0)
        };
        let lane_height = |index: usize| layout.lane(index).map_or(AUTO_MAX, |l| l.height);
        // The drawing of the decoders counts the channels first and the decoder lanes after them; this
        // turns such a number into the lane that is really there.
        let channels_shown = plan.channels.len();
        let real = |virtual_lane: usize| {
            if virtual_lane < channels_shown {
                lane_of_channel.get(virtual_lane).copied().unwrap_or(0)
            } else {
                lane_of_decoder
                    .get(virtual_lane.saturating_sub(channels_shown))
                    .copied()
                    .unwrap_or(0)
            }
        };
        // The overlays of a channel with no lane are drawn far above the view.
        let decoder_top = |virtual_lane: usize| match real(virtual_lane) {
            usize::MAX => -OFF_SCREEN,
            lane => lane_top(lane),
        };
        let decoder_height = |virtual_lane: usize| lane_height(real(virtual_lane));
        let hairline = self.variant.hairline();

        // The vertical grid of the time axis.
        for tick in &plan.axis.ticks {
            let x = self.gutter + tick.x as f32 * scale;
            frame.stroke(
                &Path::line(Point::new(x, AXIS_HEIGHT), Point::new(x, size.height)),
                Stroke::default().with_color(hairline).with_width(1.0),
            );
        }

        // The dots of the sample marks: one decision for every channel, taken by the host.
        let marks = if self.sample_marks {
            sample_marks(plan, area_width)
        } else {
            Vec::new()
        };

        let look = Look {
            variant: self.variant,
            localizer: self.localizer,
            theme,
            gutter: self.gutter,
        };
        // Lanes of the signals: the channels and the virtual channels, drawn alike; what is not
        // known of a virtual channel is a gap of its segments.
        for index in 0..layout.count() {
            let top = lane_top(index);
            let lane = lane_height(index);
            if top + lane < AXIS_HEIGHT || top > size.height {
                continue;
            }
            if let Some(bus) = self.bus_at(index) {
                self.draw_bus(frame, bus, top, lane, size.width, scale, hairline);
                continue;
            }
            let Some(signal) = self.signal_at(index) else {
                continue;
            };
            let colour = self.variant.channel(signal.colour);
            // The colour bar, which a click steps through the palette.
            draw_colour_bar(frame, top, lane, colour, signal.marks.is_none());
            self.draw_legend_text(frame, top, lane, &signal, colour);
            frame.stroke(
                &Path::line(
                    Point::new(0.0, top + lane),
                    Point::new(size.width, top + lane),
                ),
                Stroke::default().with_color(hairline).with_width(1.0),
            );
            self.draw_bands(frame, signal.segments, top, lane, scale, colour);
            frame.stroke(
                &waveform(
                    signal.segments,
                    self.gutter,
                    scale,
                    top + WAVE_MARGIN,
                    top + lane - WAVE_MARGIN,
                ),
                Stroke::default()
                    .with_color(colour)
                    .with_width(SIGNAL_WIDTH),
            );
            for (centre, radius) in mark_circles(
                signal
                    .marks
                    .and_then(|n| marks.get(n))
                    .map_or(&[], Vec::as_slice),
                self.gutter,
                scale,
                top + WAVE_MARGIN,
                top + lane - WAVE_MARGIN,
            ) {
                frame.fill(&Path::circle(centre, radius), colour);
            }
            for (_, overlay) in signal.overlays {
                decoder_view::draw_overlay(
                    frame,
                    overlay,
                    top + lane / 2.0,
                    Some(colour),
                    area_width,
                    scale,
                    &look,
                );
            }
        }
        // The lanes of the decoders come after the channels.
        for index in 0..plan.lanes.len() {
            let at = lane_of_decoder.get(index).copied().unwrap_or(index);
            let (top, lane) = (lane_top(at), lane_height(at));
            frame.stroke(
                &Path::line(
                    Point::new(0.0, top + lane),
                    Point::new(size.width, top + lane),
                ),
                Stroke::default().with_color(hairline).with_width(1.0),
            );
        }
        decoder_view::draw_lanes(
            frame,
            plan,
            plan.channels.len(),
            &decoder_top,
            &decoder_height,
            scale,
            &look,
        );
        decoder_view::draw_overlays(frame, plan, &decoder_top, &decoder_height, scale, &look);
        if plan.state == FrameState::Empty {
            frame.fill_text(Text {
                content: message(self.localizer, "view-empty"),
                position: Point::new(self.gutter + area_width / 2.0, AXIS_HEIGHT + AUTO_MAX / 2.0),
                color: text_colour,
                size: Pixels(TEXT_SIZE + 1.0),
                align_x: iced::alignment::Horizontal::Center.into(),
                align_y: Vertical::Center,
                ..Text::default()
            });
        }

        // The time axis, drawn last so that scrolled lanes pass under it.
        frame.fill_rectangle(
            Point::new(0.0, 0.0),
            Size::new(size.width, AXIS_HEIGHT),
            palette.background,
        );
        let marks = self.mark_rectangles(scale);
        for tick in &plan.axis.ticks {
            let x = self.gutter + tick.x as f32 * scale;
            let depth = if tick.major { 10.0 } else { 6.0 };
            frame.stroke(
                &Path::line(
                    Point::new(x, AXIS_HEIGHT - depth),
                    Point::new(x, AXIS_HEIGHT),
                ),
                Stroke::default().with_color(text_colour).with_width(1.0),
            );
            // A label that a mark of a marker covers is left out: the mark is over the axis.
            let content = self.localizer.format_duration(tick.seconds);
            let label = Rectangle::new(
                Point::new(x + 3.0, 4.0),
                Size::new(
                    content.chars().count() as f32 * (TEXT_SIZE - 1.0) * 0.62,
                    TEXT_SIZE,
                ),
            );
            if marks.iter().any(|mark| mark.intersects(&label)) {
                continue;
            }
            frame.fill_text(Text {
                content,
                position: Point::new(x + 3.0, 4.0),
                color: text_colour,
                size: Pixels(TEXT_SIZE - 1.0),
                ..Text::default()
            });
        }
        frame.stroke(
            &Path::line(
                Point::new(0.0, AXIS_HEIGHT),
                Point::new(size.width, AXIS_HEIGHT),
            ),
            Stroke::default().with_color(hairline).with_width(1.0),
        );
        // A thin bar at the right edge of the legend when the lanes are taller than the area.
        if layout.max_offset() > 0.0 {
            let visible = (size.height - AXIS_HEIGHT).max(1.0);
            let thumb = (visible * visible / layout.total_height()).clamp(16.0, visible);
            let travel = (visible - thumb).max(0.0);
            let y = AXIS_HEIGHT + travel * (layout.offset() / layout.max_offset());
            frame.fill_rectangle(
                Point::new(self.gutter - 4.0, AXIS_HEIGHT),
                Size::new(3.0, visible),
                Color {
                    a: 0.15,
                    ..text_colour
                },
            );
            frame.fill_rectangle(
                Point::new(self.gutter - 4.0, y),
                Size::new(3.0, thumb),
                Color {
                    a: 0.55,
                    ..text_colour
                },
            );
        }
    }

    /// A bus: its header (fold arrow, name, short form, missing lines), and, shown as a value, its
    /// value lane.
    #[allow(clippy::too_many_arguments)]
    fn draw_bus(
        &self,
        frame: &mut Frame,
        bus: &BusPlan,
        top: f32,
        lane: f32,
        width: f32,
        scale: f32,
        hairline: Color,
    ) {
        let colour = self.variant.channel(bus.colour);
        let value = bus.mode.shows_value();
        frame.fill_rectangle(Point::new(0.0, top), Size::new(BAR_WIDTH, lane), colour);
        if !value {
            // The header: a light band over the width of the view, no waveform.
            frame.fill_rectangle(
                Point::new(BAR_WIDTH, top),
                Size::new(width - BAR_WIDTH, lane),
                Color { a: 0.07, ..colour },
            );
        }
        let two_lines = lane >= TWO_LINES_FROM;
        let mut left = BAR_WIDTH + 6.0;
        let name_y = name_centre(top, lane);
        if !value {
            frame.fill_text(Text {
                content: if bus.folded { "\u{25b8}" } else { "\u{25be}" }.to_owned(),
                position: Point::new(left, name_y),
                color: colour,
                size: Pixels(TEXT_SIZE),
                align_y: Vertical::Center,
                ..Text::default()
            });
            left += FOLD_WIDTH;
        }
        let room = self.gutter - left - LABEL_GAP;
        let (name, short) = if two_lines {
            (
                fit(&bus.name, label_chars(room, NAME_CHAR_WIDTH)),
                fit(&bus.short, label_chars(room, NUMBER_CHAR_WIDTH)),
            )
        } else {
            share_line(&bus.name, &bus.short, room)
        };
        frame.fill_text(Text {
            content: name,
            position: Point::new(left, name_y),
            color: colour,
            size: Pixels(TEXT_SIZE),
            align_y: Vertical::Center,
            ..Text::default()
        });
        let (x, y, align) = if two_lines {
            (
                left,
                top + lane / 2.0 + 9.0,
                iced::alignment::Horizontal::Left,
            )
        } else {
            (
                self.gutter - 6.0,
                top + lane / 2.0,
                iced::alignment::Horizontal::Right,
            )
        };
        frame.fill_text(Text {
            content: short,
            position: Point::new(x, y),
            color: Color { a: 0.75, ..colour },
            size: Pixels(NUMBER_SIZE),
            align_x: align.into(),
            align_y: Vertical::Center,
            ..Text::default()
        });
        if !bus.missing.is_empty() {
            // The missing lines, beside the header where its waveform would be, or at the top of
            // the value lane.
            let count = u64::try_from(bus.missing.len()).unwrap_or(u64::MAX);
            let content = self.localizer.message(
                &Key::from_static("bus-missing"),
                &Args::new()
                    .uint("count", count)
                    .text("text", &bus.missing.join(", ")),
            );
            let (y, align_y) = if value {
                (top + 1.0, Vertical::Top)
            } else {
                (top + lane / 2.0, Vertical::Center)
            };
            frame.fill_text(Text {
                content: fit(&content, 80),
                position: Point::new(self.gutter + 6.0, y),
                color: Color { a: 0.75, ..colour },
                size: Pixels(NUMBER_SIZE),
                align_y,
                ..Text::default()
            });
        }
        frame.stroke(
            &Path::line(Point::new(0.0, top + lane), Point::new(width, top + lane)),
            Stroke::default().with_color(hairline).with_width(1.0),
        );
        if value {
            self.draw_bus_value(frame, bus, top, lane, scale, colour);
        }
    }

    /// The value lane of a bus: a shape for each stretch with no change, crossed at each change,
    /// with the value in hexadecimal inside when it fits; dense, not known and past the end as for a
    /// channel.
    fn draw_bus_value(
        &self,
        frame: &mut Frame,
        bus: &BusPlan,
        top: f32,
        lane: f32,
        scale: f32,
        colour: Color,
    ) {
        let bands: Vec<Segment> = bus
            .segments
            .iter()
            .map(|segment| match *segment {
                BusSegment::Value { from, to, .. } => Segment::Level {
                    from,
                    to,
                    high: false,
                },
                BusSegment::Change { column, x } => Segment::Edge {
                    column,
                    x,
                    rising: false,
                },
                BusSegment::Dense { column, count } => Segment::Dense { column, count },
                BusSegment::Unknown { from, to } => Segment::Gap { from, to },
                BusSegment::Beyond { from, to } => Segment::Beyond { from, to },
            })
            .collect();
        self.draw_bands(frame, &bands, top, lane, scale, colour);
        let shape = ValueShape {
            y_top: top + WAVE_MARGIN,
            y_bottom: top + lane - WAVE_MARGIN,
            colour,
            digits: usize::from(bus.width).div_ceil(4).max(1),
        };
        let x_of = |column: u32| self.gutter + column as f32 * scale;
        // The stretch being drawn: where it starts, whether it starts at a change, its value.
        let mut open: Option<(f32, bool, Option<u32>)> = None;
        let mut end = self.gutter;
        for segment in &bus.segments {
            match *segment {
                BusSegment::Value { from, to, value } => {
                    match &mut open {
                        Some((_, _, held)) => *held = Some(value),
                        None => open = Some((x_of(from), false, Some(value))),
                    }
                    end = x_of(to);
                }
                BusSegment::Change { x, .. } => {
                    let x = self.gutter + x as f32 * scale;
                    if let Some((start, crossed, value)) = open.take() {
                        shape.draw(frame, (start, crossed), (x, true), value);
                    }
                    open = Some((x, true, None));
                    end = x;
                }
                BusSegment::Dense { column, .. } => {
                    if let Some((start, crossed, value)) = open.take() {
                        shape.draw(frame, (start, crossed), (x_of(column), false), value);
                    }
                }
                BusSegment::Unknown { from, .. } | BusSegment::Beyond { from, .. } => {
                    if let Some((start, crossed, value)) = open.take() {
                        shape.draw(frame, (start, crossed), (x_of(from), false), value);
                    }
                }
            }
        }
        if let Some((start, crossed, value)) = open {
            shape.draw(frame, (start, crossed), (end, false), value);
        }
    }

    /// Dense activity, gaps and the part past the end.
    fn draw_bands(
        &self,
        frame: &mut Frame,
        segments: &[Segment],
        top: f32,
        lane: f32,
        scale: f32,
        colour: Color,
    ) {
        let mut run: Option<(u8, u32, u32)> = None;
        let flush = |frame: &mut Frame, run: &mut Option<(u8, u32, u32)>| {
            let Some((kind, from, to)) = run.take() else {
                return;
            };
            let x = self.gutter + from as f32 * scale;
            let width = (to.saturating_sub(from) as f32 * scale).max(1.0);
            let (y, height) = band_extent(kind, top, lane);
            match kind {
                // Dense activity: a band with a solid border in the channel colour.
                0 => {
                    frame.fill_rectangle(
                        Point::new(x, y),
                        Size::new(width, height),
                        Color { a: 0.38, ..colour },
                    );
                    for edge_y in [y, y + height] {
                        frame.stroke(
                            &Path::line(Point::new(x, edge_y), Point::new(x + width, edge_y)),
                            Stroke::default().with_color(colour).with_width(1.4),
                        );
                    }
                }
                // Lost samples: a muted band with a dashed border.
                1 => {
                    frame.fill_rectangle(
                        Point::new(x, y),
                        Size::new(width, height),
                        self.variant.no_data(),
                    );
                    let dashes = [4.0_f32, 3.0];
                    for edge_y in [y, y + height] {
                        frame.stroke(
                            &Path::line(Point::new(x, edge_y), Point::new(x + width, edge_y)),
                            Stroke {
                                line_dash: LineDash {
                                    segments: &dashes,
                                    offset: 0,
                                },
                                ..Stroke::default().with_color(colour).with_width(1.0)
                            },
                        );
                    }
                }
                // Past the end of the capture.
                _ => {
                    frame.fill_rectangle(
                        Point::new(x, y),
                        Size::new(width, height),
                        self.variant.no_data(),
                    );
                }
            }
        };
        for segment in segments {
            let (kind, from, to) = match *segment {
                Segment::Dense { column, .. } => (0, column, column.saturating_add(1)),
                Segment::Gap { from, to } => (1, from, to),
                Segment::Beyond { from, to } => (2, from, to),
                Segment::Level { .. } | Segment::Edge { .. } => {
                    flush(frame, &mut run);
                    continue;
                }
            };
            match &mut run {
                Some((k, _, end)) if *k == kind && *end == from => *end = to,
                _ => {
                    flush(frame, &mut run);
                    run = Some((kind, from, to));
                }
            }
        }
        flush(frame, &mut run);
    }
}

/// The top and the height of a band of kind `kind` (0 dense, 1 gap, 2 past the end) in a lane. A
/// dense band spans exactly the levels of the waveform.
fn band_extent(kind: u8, top: f32, lane: f32) -> (f32, f32) {
    let margin = if kind == 0 { WAVE_MARGIN } else { 3.0 };
    (top + margin, lane - 2.0 * margin)
}

/// How the stretches of a bus value are drawn.
struct ValueShape {
    y_top: f32,
    y_bottom: f32,
    colour: Color,
    /// The hexadecimal digits of a value.
    digits: usize,
}

impl ValueShape {
    /// The text of a value that fits in `room` pixels: `0x` and all the digits, or the digits
    /// alone, or the first digits and an ellipsis; `None` when not even that fits.
    fn text(&self, value: u32, room: f32) -> Option<String> {
        let digits = format!("{value:0width$X}", width = self.digits);
        let full = format!("0x{digits}");
        if estimated_width(&full, NUMBER_SIZE + 1.0) <= room {
            return Some(full);
        }
        if estimated_width(&digits, NUMBER_SIZE + 1.0) <= room {
            return Some(digits);
        }
        let mut cut = String::new();
        for c in digits.chars() {
            let next = format!("{cut}{c}\u{2026}");
            if estimated_width(&next, NUMBER_SIZE + 1.0) > room {
                break;
            }
            cut.push(c);
        }
        (!cut.is_empty()).then(|| format!("{cut}\u{2026}"))
    }

    /// One stretch from `start` to `end`, each `(x, crossed)`: a side at a change slants to the
    /// middle, so that two stretches make a cross there.
    fn draw(&self, frame: &mut Frame, start: (f32, bool), end: (f32, bool), value: Option<u32>) {
        let (x0, x1) = (start.0, end.0.max(start.0));
        let half = (x1 - x0) / 2.0;
        let d0 = if start.1 { SLANT.min(half) } else { 0.0 };
        let d1 = if end.1 { SLANT.min(half) } else { 0.0 };
        let middle = (self.y_top + self.y_bottom) / 2.0;
        let path = Path::new(|p| {
            p.move_to(Point::new(x0, middle));
            p.line_to(Point::new(x0 + d0, self.y_top));
            p.line_to(Point::new(x1 - d1, self.y_top));
            p.line_to(Point::new(x1, middle));
            p.line_to(Point::new(x1 - d1, self.y_bottom));
            p.line_to(Point::new(x0 + d0, self.y_bottom));
            p.close();
        });
        frame.fill(
            &path,
            Color {
                a: 0.12,
                ..self.colour
            },
        );
        frame.stroke(
            &path,
            Stroke::default()
                .with_color(self.colour)
                .with_width(SIGNAL_WIDTH),
        );
        let room = x1 - x0 - d0 - d1 - 4.0;
        if let Some(content) = value.and_then(|v| self.text(v, room)) {
            frame.fill_text(Text {
                content,
                position: Point::new((x0 + x1) / 2.0, middle),
                color: self.colour,
                size: Pixels(NUMBER_SIZE + 1.0),
                align_x: iced::alignment::Horizontal::Center.into(),
                align_y: Vertical::Center,
                ..Text::default()
            });
        }
    }
}

/// The y of the middle of the name in a lane at `top` of `height`: the name is the upper line when
/// the number is shown under it.
fn name_centre(top: f32, height: f32) -> f32 {
    if height >= TWO_LINES_FROM {
        top + height / 2.0 - 6.0
    } else {
        top + height / 2.0
    }
}

/// The colour bar at the left of a signal lane. The bar of a virtual channel is its mark: an
/// outline with a light fill instead of a solid bar.
fn draw_colour_bar(frame: &mut Frame, top: f32, height: f32, colour: Color, is_virtual: bool) {
    if !is_virtual {
        frame.fill_rectangle(Point::new(0.0, top), Size::new(BAR_WIDTH, height), colour);
        return;
    }
    frame.fill_rectangle(
        Point::new(0.0, top),
        Size::new(BAR_WIDTH, height),
        Color { a: 0.3, ..colour },
    );
    frame.stroke(
        &Path::rectangle(
            Point::new(1.0, top + 1.0),
            Size::new(BAR_WIDTH - 2.0, (height - 2.0).max(0.0)),
        ),
        Stroke::default().with_color(colour).with_width(2.0),
    );
}

/// The label of the channel of the analyzer a lane shows: `D` and the number, as the digital
/// inputs are marked on the devices. It is a mark, not a word, so it is not translated.
fn physical_label(channel: u8) -> String {
    format!("D{channel}")
}

/// The circles of the sample marks of one channel: centred on the line at the level of the sample,
/// three times as wide as the line.
fn mark_circles(
    marks: &[SampleMark],
    left: f32,
    scale: f32,
    y_high: f32,
    y_low: f32,
) -> Vec<(Point, f32)> {
    marks
        .iter()
        .map(|mark| {
            let y = if mark.high { y_high } else { y_low };
            (
                Point::new(left + mark.column as f32 * scale, y),
                DOT_DIAMETER / 2.0,
            )
        })
        .collect()
}

/// The path of a waveform: levels as horizontal lines, single transitions as vertical lines at
/// their exact position. The pen is lifted over dense columns, gaps and the part past the end.
fn waveform(segments: &[Segment], left: f32, scale: f32, y_high: f32, y_low: f32) -> Path {
    let y = |high: bool| if high { y_high } else { y_low };
    Path::new(|builder| {
        let mut level: Option<bool> = None;
        for segment in segments {
            match *segment {
                Segment::Level { from, to, high } => {
                    let start = Point::new(left + from as f32 * scale, y(high));
                    if level.is_none() {
                        builder.move_to(start);
                    } else if level != Some(high) {
                        builder.line_to(start);
                    }
                    builder.line_to(Point::new(left + to as f32 * scale, y(high)));
                    level = Some(high);
                }
                Segment::Edge { column, x, rising } => {
                    let before = !rising;
                    let column_start = Point::new(left + column as f32 * scale, y(before));
                    if level.is_none() {
                        builder.move_to(column_start);
                    } else if level != Some(before) {
                        builder.line_to(column_start);
                    }
                    let edge_x = left + x as f32 * scale;
                    builder.line_to(Point::new(edge_x, y(before)));
                    builder.line_to(Point::new(edge_x, y(rising)));
                    builder.line_to(Point::new(left + (column as f32 + 1.0) * scale, y(rising)));
                    level = Some(rising);
                }
                Segment::Dense { .. } | Segment::Gap { .. } | Segment::Beyond { .. } => {
                    level = None;
                }
            }
        }
    })
}

impl canvas::Program<Message> for SignalView<'_> {
    type State = ViewState;

    #[allow(
        clippy::too_many_lines,
        reason = "one match over the events of the view"
    )]
    fn update(
        &self,
        state: &mut ViewState,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let width = (bounds.width - self.gutter).max(1.0);
        if (width - state.reported_width).abs() >= 1.0 {
            state.reported_width = width;
            return Some(canvas::Action::publish(Message::AreaResized(width)));
        }
        match event {
            // A carried lane: the lanes between its old slot and its new one slide aside.
            canvas::Event::Window(iced::window::Event::RedrawRequested(now)) => {
                let Some(Drag::Lane { from, y }) = state.drag else {
                    return None;
                };
                let layout = self.layout(bounds.height, state.scroll);
                let count = layout.count();
                let targets = layout.shifts(from, layout.move_target(from, y), count);
                let dt = state
                    .anim_at
                    .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32())
                    .min(0.1);
                state.shifts.resize(count, 0.0);
                let mut moving = false;
                for (current, target) in state.shifts.iter_mut().zip(&targets) {
                    *current = lane_layout::ease(*current, *target, dt);
                    if (*current - *target).abs() > 0.3 {
                        moving = true;
                    } else {
                        *current = *target;
                    }
                }
                state.anim_at = moving.then_some(*now);
                moving.then(canvas::Action::request_redraw)
            }
            canvas::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
                None
            }
            // Tab while a name is edited: it is accepted and the editor goes on to the next
            // channel lane down (Shift+Tab: up), scrolled into view. Ctrl+Tab is the next tab.
            canvas::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),
                modifiers,
                ..
            }) if self.renaming.is_some() && !modifiers.command() => {
                let current = self.renaming?;
                let count = self.order().len();
                let at = (0..count)
                    .find(|l| self.signal_at(*l).is_some_and(|s| s.channel == current))?;
                let next = if modifiers.shift() {
                    (0..at).rev().find(|l| self.signal_at(*l).is_some())
                } else {
                    (at.saturating_add(1)..count).find(|l| self.signal_at(*l).is_some())
                };
                let Some(next) = next else {
                    return Some(canvas::Action::publish(Message::ChannelNameAccept).and_capture());
                };
                let lane = self.layout(bounds.height, state.scroll).lane(next)?;
                if lane.bottom() > bounds.height {
                    state.scroll += lane.bottom() - bounds.height;
                } else if lane.top < AXIS_HEIGHT {
                    state.scroll -= AXIS_HEIGHT - lane.top;
                }
                let layout = self.layout(bounds.height, state.scroll);
                state.scroll = layout.offset();
                let lane = layout.lane(next)?;
                let top = name_centre(lane.top, lane.height) - EDITOR_HALF;
                let channel = self.signal_at(next)?.channel;
                Some(canvas::Action::publish(Message::ChannelNameNext(channel, top)).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let position = cursor.position_in(bounds)?;
                let lines = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                if lines == 0.0 {
                    return None;
                }
                if position.x < self.gutter {
                    // Over the legend the wheel scrolls the lanes.
                    let layout = self.layout(bounds.height, state.scroll);
                    let wanted =
                        (state.scroll - lines * SCROLL_STEP).clamp(0.0, layout.max_offset());
                    if (wanted - state.scroll).abs() > f32::EPSILON {
                        state.scroll = wanted;
                        self.cache.clear();
                    }
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                let command = if state.modifiers.shift() {
                    Command::Pan {
                        pixels: (-lines * 60.0) as i64,
                    }
                } else {
                    // One notch changes the zoom by a factor of 5/4; a few notches at once
                    // are combined.
                    let notches = lines.abs().ceil().clamp(1.0, 5.0) as u32;
                    let (small, large) = (4_u64.pow(notches), 5_u64.pow(notches));
                    let (numerator, denominator) = if lines > 0.0 {
                        (small, large)
                    } else {
                        (large, small)
                    };
                    Command::Zoom {
                        factor: ZoomFactor {
                            numerator,
                            denominator,
                        },
                        anchor: ZoomAnchor::Column((position.x - self.gutter).max(0.0) as u32),
                    }
                };
                Some(canvas::Action::publish(Message::Run(command)).and_capture())
            }
            // The right button cancels a placement; on the legend of a lane it opens the menu of the
            // lane, and on a marker its actions.
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let position = cursor.position_in(bounds)?;
                if self.placement.is_some() {
                    return Some(
                        canvas::Action::publish(Message::Run(Command::CancelPlacement))
                            .and_capture(),
                    );
                }
                if position.x < self.gutter && !self.editing && !self.plan.picking {
                    let layout = self.layout(bounds.height, state.scroll);
                    let slot = layout
                        .lane_at(position.y)
                        .and_then(|lane| self.order().get(lane).copied())
                        .filter(|slot| !matches!(slot, LaneSlot::Decoder(_)));
                    if let Some(slot) = slot {
                        return Some(
                            canvas::Action::publish(Message::LaneMenu(slot, position))
                                .and_capture(),
                        );
                    }
                }
                let scale = (bounds.width - self.gutter).max(1.0) / self.plan.pixels.max(1) as f32;
                let (id, _) = self.marker_hit(position, scale)?;
                Some(canvas::Action::publish(Message::MarkerContext(id)).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                let layout = self.layout(bounds.height, state.scroll);
                if self.editing {
                    // A click on the name of another channel lane accepts the name being edited
                    // and edits that one; a click anywhere else only accepts it.
                    let other = layout
                        .zone_at(position.x, position.y)
                        .filter(|hit| hit.zone == Zone::Name)
                        .and_then(|hit| {
                            let signal = self.signal_at(hit.lane)?;
                            let lane = layout.lane(hit.lane)?;
                            (Some(signal.channel) != self.renaming).then(|| {
                                (
                                    signal.channel,
                                    name_centre(lane.top, lane.height) - EDITOR_HALF,
                                )
                            })
                        });
                    let message = match other {
                        Some((channel, top)) => Message::ChannelNameSwitch(channel, top),
                        None => Message::ChannelNameAccept,
                    };
                    return Some(canvas::Action::publish(message).and_capture());
                }
                if self.plan.picking {
                    // Pick mode: the lane under the pointer gives its channel; outside the lanes
                    // the mode ends.
                    let command = layout
                        .lane_at(position.y)
                        .and_then(|lane| self.order().get(lane).copied())
                        .map_or(Command::CancelChannelPick, Command::PickLane);
                    return Some(canvas::Action::publish(Message::Run(command)).and_capture());
                }
                // The right edge of the legend strip: a drag sets its width, a double click gives
                // the default back.
                if (position.x - self.gutter).abs() <= LEGEND_EDGE {
                    let now = Instant::now();
                    let double = state
                        .last_legend_edge
                        .is_some_and(|at| now.saturating_duration_since(at) < DOUBLE_CLICK);
                    state.last_legend_edge = Some(now);
                    if double {
                        state.last_legend_edge = None;
                        return Some(
                            canvas::Action::publish(Message::LegendDragEnd(GUTTER)).and_capture(),
                        );
                    }
                    state.drag = Some(Drag::Legend {
                        start_width: self.gutter,
                        start_x: position.x,
                    });
                    return Some(canvas::Action::capture());
                }
                if position.x < self.gutter {
                    let LegendHit { lane, zone } = layout.zone_at(position.x, position.y)?;
                    if zone == Zone::Border {
                        let now = Instant::now();
                        let double = state.last_border.is_some_and(|(at, l)| {
                            l == lane && now.saturating_duration_since(at) < DOUBLE_CLICK
                        });
                        state.last_border = Some((now, lane));
                        if double {
                            state.last_border = None;
                            return Some(
                                canvas::Action::publish(Message::Run(
                                    self.height_command(lane, 0)?,
                                ))
                                .and_capture(),
                            );
                        }
                        state.drag = Some(Drag::Resize {
                            lane,
                            start_height: layout.lane(lane).map_or(AUTO_MAX, |l| l.height),
                            start_y: position.y,
                        });
                    }
                    // A press on the name of a channel lane selects it: alone, Ctrl toggles it,
                    // Shift takes the range from the anchor. A plain press on a selected name
                    // keeps the selection, and its click renames.
                    let mut renames = false;
                    let mut select = None;
                    if zone == Zone::Name
                        && let Some(signal) = self.signal_at(lane)
                    {
                        let how = if state.modifiers.shift() {
                            Some(SelectLaneHow::Range)
                        } else if state.modifiers.command() {
                            Some(SelectLaneHow::Toggle)
                        } else if self.selected.contains(&signal.channel) {
                            renames = true;
                            None
                        } else {
                            Some(SelectLaneHow::Replace)
                        };
                        select = how.map(|how| Command::SelectLane { lane, how });
                    }
                    state.press = Some(Press {
                        lane,
                        zone,
                        at: position,
                        renames,
                    });
                    return Some(match select {
                        Some(command) => {
                            canvas::Action::publish(Message::Run(command)).and_capture()
                        }
                        None => canvas::Action::capture(),
                    });
                }
                // A click on the edge button scrolls to the edge and does nothing else.
                if let Some((target, direction, rectangle)) =
                    self.edge_button(position, bounds.width, &layout)
                    && rectangle.contains(position)
                {
                    return Some(
                        canvas::Action::publish(Message::Run(Command::ScrollToEdge {
                            target,
                            direction,
                        }))
                        .and_capture(),
                    );
                }
                let scale = (bounds.width - self.gutter).max(1.0) / self.plan.pixels.max(1) as f32;
                // While a marker is being placed a click fixes it (and does nothing else).
                if self.placement.is_some() {
                    let pointer = self.host_pointer(position, bounds.width, &layout);
                    return Some(
                        canvas::Action::publish(Message::Run(Command::FixPlacement { pointer }))
                            .and_capture(),
                    );
                }
                if let Some(first) = self.joining {
                    // Choosing the other half of a pair: a single marker other than the first
                    // is taken, everything else is ignored (no drag, no selection).
                    return Some(match self.marker_hit(position, scale) {
                        Some((id, End::Point)) if id != first => {
                            canvas::Action::publish(Message::MarkerMenu(id)).and_capture()
                        }
                        _ => canvas::Action::capture(),
                    });
                }
                state.drag_marker = self.marker_hit(position, scale);
                state.drag_from = Some(position.x);
                state.drag_origin = Some((position.x, self.plan.window.start));
                state.drag_pixels = None;
                match state.drag_marker {
                    // A press on a marker selects it and starts a drag of that end.
                    Some((id, _)) => Some(
                        canvas::Action::publish(Message::Run(Command::SelectMarker(Some(id))))
                            .and_capture(),
                    ),
                    None => Some(canvas::Action::capture()),
                }
            }
            // A drag that began in the legend strip: a border is dragged (the height follows the
            // pointer at once), or a lane is lifted and moved.
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. })
                if state.press.is_some() || state.drag.is_some() =>
            {
                let position = cursor.position_in(bounds)?;
                match state.drag {
                    Some(Drag::Legend {
                        start_width,
                        start_x,
                    }) => Some(
                        canvas::Action::publish(Message::LegendDrag(
                            start_width + position.x - start_x,
                        ))
                        .and_capture(),
                    ),
                    Some(Drag::Resize {
                        lane,
                        start_height,
                        start_y,
                    }) => {
                        let height = lane_layout::resized_height(start_height, start_y, position.y);
                        if height != self.chosen_height(lane)? {
                            return Some(
                                canvas::Action::publish(Message::Run(
                                    self.height_command(lane, height)?,
                                ))
                                .and_capture(),
                            );
                        }
                        None
                    }
                    Some(Drag::Lane { from, .. }) => {
                        state.drag = Some(Drag::Lane {
                            from,
                            y: position.y,
                        });
                        Some(canvas::Action::request_redraw().and_capture())
                    }
                    None => {
                        let press = state.press?;
                        let far = (position.x - press.at.x).hypot(position.y - press.at.y)
                            > DRAG_THRESHOLD;
                        // A line of a bus moves with its bus, never alone.
                        if press.zone == Zone::Name && far && self.bus_of_line(press.lane).is_none()
                        {
                            state.shifts =
                                vec![0.0; layout_count(self, bounds.height, state.scroll)];
                            state.anim_at = None;
                            state.drag = Some(Drag::Lane {
                                from: press.lane,
                                y: position.y,
                            });
                            return Some(canvas::Action::request_redraw().and_capture());
                        }
                        None
                    }
                }
            }
            // The hover line follows the pointer: it is drawn from the pointer position, so a
            // plain move over the view (no button, nothing to publish) must still ask for a
            // redraw, or the line waits for the next timer tick. It also has to go away when the
            // pointer leaves.
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if state.drag_from.is_none() => {
                // While a marker is being placed the application resolves the pointer (the snapping
                // and the position are the host's) and hands the answer back in `preview`.
                if self.placement.is_some() {
                    let position = cursor.position_in(bounds).filter(|p| p.x >= self.gutter);
                    let layout = self.layout(bounds.height, state.scroll);
                    let pointer = position.map(|p| self.host_pointer(p, bounds.width, &layout));
                    return Some(canvas::Action::publish(Message::PlacementPointer(
                        pointer,
                        Instant::now(),
                    )));
                }
                Some(canvas::Action::request_redraw())
            }
            canvas::Event::Mouse(mouse::Event::CursorLeft) => {
                if self.placement.is_some() {
                    return Some(canvas::Action::publish(Message::PlacementPointer(
                        None,
                        Instant::now(),
                    )));
                }
                Some(canvas::Action::request_redraw())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let from = state.drag_from?;
                let position = cursor.position_in(bounds)?;
                if let Some((id, end)) = state.drag_marker {
                    let layout = self.layout(bounds.height, state.scroll);
                    // A pair whose ends crossed has exchanged their roles: the host says which.
                    let end = self
                        .drag_end
                        .filter(|(dragged, _)| *dragged == id)
                        .map_or(end, |(_, role)| role);
                    let pointer = self.host_pointer(position, bounds.width, &layout);
                    return Some(
                        canvas::Action::publish(Message::Run(Command::MoveMarkerEnd {
                            id,
                            end,
                            pointer,
                        }))
                        .and_capture(),
                    );
                }
                if (from - position.x).abs() < f32::EPSILON {
                    return None;
                }
                crate::frame_log::pointer_moved();
                state.drag_from = Some(position.x);
                state.panning = true;
                // The whole distance from where the button went down, from the window then: the sample that
                // was under the pointer stays under it, and a zoom of less than a sample to a pixel works.
                let (origin_x, origin_start) = *state
                    .drag_origin
                    .get_or_insert((from, self.plan.window.start));
                let pixels = (origin_x - position.x).round() as i64;
                if state.drag_pixels == Some(pixels) {
                    return Some(canvas::Action::capture());
                }
                state.drag_pixels = Some(pixels);
                Some(
                    canvas::Action::publish(Message::Run(Command::PanFrom {
                        start: origin_start,
                        pixels,
                    }))
                    .and_capture(),
                )
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag_from = None;
                state.drag_origin = None;
                state.drag_pixels = None;
                state.panning = false;
                if state.drag_marker.take().is_some() {
                    return Some(
                        canvas::Action::publish(Message::Run(Command::EndMarkerDrag)).and_capture(),
                    );
                }
                let press = state.press.take();
                let drag = state.drag.take();
                state.shifts.clear();
                state.anim_at = None;
                let position = cursor.position_in(bounds);
                let layout = self.layout(bounds.height, state.scroll);
                match (drag, press) {
                    (Some(Drag::Lane { from, y }), _) => {
                        // Released outside the strip: cancelled.
                        let inside = position.is_some_and(|p| p.x < self.gutter);
                        let mut to = layout.move_target(from, y);
                        // A bus carries its line lanes: the host counts the target once they are
                        // all taken out, and a target among them is no move.
                        let carried = self.carried(from);
                        if to > from {
                            to = if to < from.saturating_add(carried) {
                                from
                            } else {
                                to.saturating_add(1).saturating_sub(carried)
                            };
                        }
                        if inside && to != from {
                            return Some(
                                canvas::Action::publish(Message::MoveLane { from, to })
                                    .and_capture(),
                            );
                        }
                        Some(canvas::Action::request_redraw().and_capture())
                    }
                    (Some(Drag::Resize { .. }), _) => Some(canvas::Action::capture()),
                    (Some(Drag::Legend { .. }), _) => Some(
                        canvas::Action::publish(Message::LegendDragEnd(self.gutter)).and_capture(),
                    ),
                    (None, Some(press)) => {
                        // The header of a bus: the colour bar steps its colour, the arrow folds it.
                        if let Some(bus) = self.bus_at(press.lane) {
                            let command = match press.zone {
                                Zone::Bar => Command::EditBus {
                                    bus: bus.id,
                                    edit: LaneEdit::Colour(next_colour(bus.colour)),
                                },
                                Zone::Name
                                    if !bus.mode.shows_value()
                                        && press.at.x < BAR_WIDTH + 6.0 + FOLD_WIDTH =>
                                {
                                    Command::FoldBus {
                                        bus: bus.id,
                                        folded: !bus.folded,
                                    }
                                }
                                // The name of the header: the editor opens over it.
                                Zone::Name => {
                                    let top = layout.lane(press.lane).map_or(AXIS_HEIGHT, |l| {
                                        name_centre(l.top, l.height) - EDITOR_HALF
                                    });
                                    return Some(
                                        canvas::Action::publish(Message::EditBusName(bus.id, top))
                                            .and_capture(),
                                    );
                                }
                                Zone::Border => return None,
                            };
                            return Some(
                                canvas::Action::publish(Message::Run(command)).and_capture(),
                            );
                        }
                        // A click on the legend of a decoder lane does nothing (it can be dragged).
                        let signal = self.signal_at(press.lane)?;
                        match press.zone {
                            Zone::Bar => {
                                let colour = next_colour(signal.colour);
                                let command = match signal.channel {
                                    ChannelRef::Physical(channel) => {
                                        Command::SetChannelColour { channel, colour }
                                    }
                                    channel => Command::EditVirtualLane {
                                        channel,
                                        edit: LaneEdit::Colour(colour),
                                    },
                                };
                                Some(canvas::Action::publish(Message::Run(command)).and_capture())
                            }
                            // A click that only selected (or a Ctrl or Shift click) does not rename.
                            Zone::Name if !press.renames => None,
                            Zone::Name => {
                                // The editor opens over the name: its top, for the app to place.
                                let top = layout.lane(press.lane).map_or(AXIS_HEIGHT, |l| {
                                    name_centre(l.top, l.height) - EDITOR_HALF
                                });
                                Some(
                                    canvas::Action::publish(Message::EditChannelName(
                                        signal.channel,
                                        top,
                                    ))
                                    .and_capture(),
                                )
                            }
                            Zone::Border => None,
                        }
                    }
                    (None, None) => None,
                }
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &ViewState,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        crate::frame_log::frame_started();
        let traced = crate::frame_log::trace_frame_started();
        let whole = Instant::now();
        let size = bounds.size();
        // While a lane is carried the others make room, so the layer is drawn afresh at their
        // moved places (the cache keeps the lanes at rest); the carried lane is left out of it and
        // drawn under the pointer in the overlay.
        let waveforms = if let Some(Drag::Lane { from, .. }) = state.drag {
            let mut shifts = state.shifts.clone();
            shifts.resize(
                layout_count(self, size.height, state.scroll).max(from.saturating_add(1)),
                0.0,
            );
            if let Some(carried) = shifts.get_mut(from) {
                *carried = -OFF_SCREEN;
            }
            let mut frame = Frame::new(renderer, size);
            self.draw_plan(&mut frame, size, theme, state.scroll, &shifts);
            frame.into_geometry()
        } else {
            self.cache.draw(renderer, size, |frame| {
                let started = Instant::now();
                self.draw_plan(frame, size, theme, state.scroll, &[]);
                crate::frame_log::record(crate::frame_log::Stage::Draw, started.elapsed());
            })
        };
        let mut overlay = Frame::new(renderer, size);
        // The marks are drawn in the layer above the waveforms and the axis, because the text of
        // a layer is drawn over its shapes: the labels of the axis must not be over the marks.
        self.draw_markers(&mut overlay, size);
        if self.placement.is_some() {
            self.draw_placement(&mut overlay, size, state.scroll);
        } else if let (Some((id, _)), Some(preview)) = (self.drag_end, self.preview) {
            // The drag of a marker placed earlier snaps like a placement: show the ring too.
            if let Some(marker) = self.plan.markers.iter().find(|m| m.id == id) {
                let colour = self.variant.marker(marker.colour);
                self.draw_snap(&mut overlay, size, state.scroll, colour, preview);
            }
        } else if let Some(position) = cursor.position_in(bounds) {
            self.draw_hover(&mut overlay, size, position, theme, state.scroll);
        }
        self.draw_lane_drag(&mut overlay, size, theme, state);
        if self.plan.picking
            && let Some(position) = cursor.position_in(bounds)
        {
            self.draw_pick_highlight(&mut overlay, size, theme, state.scroll, position.y);
        }
        if state.drag.is_none()
            && state.drag_from.is_none()
            && let Some(position) = cursor.position_in(bounds)
        {
            let layout = self.layout(size.height, state.scroll);
            if let Some((_, direction, rectangle)) = self.edge_button(position, size.width, &layout)
            {
                self.draw_edge_button(&mut overlay, theme, direction, rectangle);
            }
        }
        let grabbed =
            state
                .drag_origin
                .filter(|_| state.panning)
                .map(|(origin_x, origin_start)| {
                    let per_pixel = self.plan.window.length as f32 / self.plan.pixels.max(1) as f32;
                    origin_x + (origin_start as f32 - self.plan.window.start as f32) / per_pixel
                });
        if let Some((frame, _)) = traced {
            self.draw_trace_marks(&mut overlay, size, frame, grabbed);
        }
        let geometry = vec![waveforms, overlay.into_geometry()];
        crate::frame_log::record(crate::frame_log::Stage::Overlay, whole.elapsed());
        if let Some((frame, start_us)) = traced {
            crate::frame_log::trace_row(&crate::frame_log::TraceRow {
                frame,
                start_us,
                end_us: crate::frame_log::trace_now(),
                pointer_x: cursor.position_in(bounds).map_or(-1.0, |p| p.x),
                grabbed_x: grabbed.unwrap_or(-1.0),
                window_start: self.plan.window.start,
                window_length: self.plan.window.length,
                panning: state.panning,
            });
        }
        if state.panning {
            let offset = state.drag_origin.zip(cursor.position_in(bounds)).map(
                |((origin_x, origin_start), position)| {
                    grab_offset(
                        self.plan.window.start,
                        self.plan.window.length,
                        self.plan.pixels,
                        (origin_x, origin_start),
                        position.x,
                    )
                },
            );
            crate::frame_log::drag_drawn(offset);
        }
        geometry
    }

    fn mouse_interaction(
        &self,
        state: &ViewState,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if matches!(state.drag, Some(Drag::Lane { .. })) {
            return mouse::Interaction::Grabbing;
        }
        if matches!(state.drag, Some(Drag::Resize { .. })) {
            return mouse::Interaction::ResizingVertically;
        }
        if matches!(state.drag, Some(Drag::Legend { .. })) {
            return mouse::Interaction::ResizingHorizontally;
        }
        // The view is being moved sideways with the mouse: a hand, until the button is released.
        if state.panning {
            return mouse::Interaction::Grabbing;
        }
        let Some(position) = cursor.position_in(bounds) else {
            return mouse::Interaction::default();
        };
        let layout = self.layout(bounds.height, state.scroll);
        if self.plan.picking {
            return if layout.lane_at(position.y).is_some() {
                mouse::Interaction::Crosshair
            } else {
                mouse::Interaction::default()
            };
        }
        if !self.editing && (position.x - self.gutter).abs() <= LEGEND_EDGE {
            return mouse::Interaction::ResizingHorizontally;
        }
        if position.x < self.gutter {
            return match layout.zone_at(position.x, position.y).map(|h| h.zone) {
                Some(Zone::Border) => mouse::Interaction::ResizingVertically,
                Some(Zone::Bar | Zone::Name) => mouse::Interaction::Pointer,
                None => mouse::Interaction::default(),
            };
        }
        if self
            .edge_button(position, bounds.width, &layout)
            .is_some_and(|(_, _, rectangle)| rectangle.contains(position))
        {
            return mouse::Interaction::Pointer;
        }
        mouse::Interaction::Crosshair
    }
}

impl SignalView<'_> {
    /// In pick mode: the lane under the pointer, outlined and lightly filled in the accent colour.
    fn draw_pick_highlight(
        &self,
        frame: &mut Frame,
        size: Size,
        theme: &Theme,
        scroll: f32,
        y: f32,
    ) {
        let layout = self.layout(size.height, scroll);
        let Some(lane) = layout.lane_at(y).and_then(|index| layout.lane(index)) else {
            return;
        };
        let accent = theme.palette().primary;
        let rectangle = Path::rectangle(
            Point::new(1.0, lane.top + 1.0),
            Size::new((size.width - 2.0).max(0.0), (lane.height - 2.0).max(0.0)),
        );
        frame.fill(&rectangle, accent.scale_alpha(0.12));
        frame.stroke(
            &rectangle,
            Stroke::default().with_color(accent).with_width(2.0),
        );
    }

    /// The rounded square with an arrow that scrolls to the next edge on its side.
    fn draw_edge_button(
        &self,
        frame: &mut Frame,
        theme: &Theme,
        direction: EdgeDirection,
        rectangle: Rectangle,
    ) {
        let palette = theme.palette();
        let square = Path::rounded_rectangle(
            rectangle.position(),
            rectangle.size(),
            iced::border::Radius::from(5.0),
        );
        frame.fill(
            &square,
            Color {
                a: 0.9,
                ..palette.background
            },
        );
        frame.stroke(
            &square,
            Stroke::default()
                .with_color(palette.primary)
                .with_width(1.5),
        );
        // A chevron that points to the side the edge lies on.
        let centre = rectangle.center();
        let (tip, tail) = match direction {
            EdgeDirection::Next => (centre.x + 4.0, centre.x - 3.0),
            EdgeDirection::Previous => (centre.x - 4.0, centre.x + 3.0),
        };
        let chevron = Path::new(|b| {
            b.move_to(Point::new(tail, centre.y - 6.0));
            b.line_to(Point::new(tip, centre.y));
            b.line_to(Point::new(tail, centre.y + 6.0));
        });
        frame.stroke(
            &chevron,
            Stroke::default()
                .with_color(palette.primary)
                .with_width(2.0),
        );
    }

    /// The text of a lane in the legend: the name the user gave, as the main text, and under it the
    /// number of the channel of the analyzer (or the identifier of a virtual channel with its
    /// "virtual" mark), so that the wire is never lost when the lanes are moved. A lane too low for
    /// two lines shows the number small at the right edge instead.
    fn draw_legend_text(
        &self,
        frame: &mut Frame,
        top: f32,
        height: f32,
        signal: &SignalLane<'_>,
        colour: Color,
    ) {
        let left = BAR_WIDTH + 6.0;
        // A selected lane: its legend is tinted in its colour.
        if self.selected.contains(&signal.channel) {
            frame.fill_rectangle(
                Point::new(BAR_WIDTH, top),
                Size::new(self.gutter - BAR_WIDTH, height),
                Color { a: 0.18, ..colour },
            );
        }
        let two_lines = height >= TWO_LINES_FROM;
        let name_y = name_centre(top, height);
        let number = if two_lines || signal.marks.is_some() {
            signal.number.clone()
        } else {
            // One line: the identifier does not fit beside the name, so only the mark.
            message(self.localizer, "lane-virtual")
        };
        let room = self.gutter - left - LABEL_GAP;
        let (name, number) = if two_lines {
            (
                fit(&signal.name, label_chars(room, NAME_CHAR_WIDTH)),
                fit(&number, label_chars(room, NUMBER_CHAR_WIDTH)),
            )
        } else {
            share_line(&signal.name, &number, room)
        };
        frame.fill_text(Text {
            content: name,
            position: Point::new(left, name_y),
            color: colour,
            size: Pixels(TEXT_SIZE),
            align_y: Vertical::Center,
            ..Text::default()
        });
        let (x, y, align) = if two_lines {
            (
                left,
                top + height / 2.0 + 9.0,
                iced::alignment::Horizontal::Left,
            )
        } else {
            (
                self.gutter - 6.0,
                top + height / 2.0,
                iced::alignment::Horizontal::Right,
            )
        };
        frame.fill_text(Text {
            content: number,
            position: Point::new(x, y),
            color: Color { a: 0.75, ..colour },
            size: Pixels(NUMBER_SIZE),
            align_x: align.into(),
            align_y: Vertical::Center,
            ..Text::default()
        });
    }

    /// The lane that is being moved, lifted under the pointer as a whole (its background, its
    /// bands and its signal, the full width of the view), and the line where it will land (the
    /// other lanes make room there, see `shifts`).
    /// The lane that shows the edges of `channel`: its own lane, or the lane of the bus it is a
    /// line of when it has none (a bus shown as a value, or folded).
    fn lane_showing(&self, channel: ChannelRef) -> Option<usize> {
        let order = self.order();
        let own = order.iter().position(|slot| match slot {
            LaneSlot::Channel(n) => self
                .plan
                .channels
                .get(*n)
                .is_some_and(|c| ChannelRef::Physical(c.channel) == channel),
            LaneSlot::Virtual(n) => self
                .plan
                .virtual_lanes
                .get(*n)
                .is_some_and(|l| l.channel == channel),
            LaneSlot::Decoder(_) | LaneSlot::Bus(_) => false,
        });
        own.or_else(|| {
            order.iter().position(|slot| match slot {
                LaneSlot::Bus(n) => self
                    .plan
                    .buses
                    .get(*n)
                    .is_some_and(|b| b.lines.iter().any(|l| l.channel == channel)),
                _ => false,
            })
        })
    }

    /// The transition the line has snapped to: a ring on its lane and a tick over the lane. Used by
    /// a placement and by the drag of a marker that was placed earlier.
    fn draw_snap(
        &self,
        frame: &mut Frame,
        size: Size,
        scroll: f32,
        colour: Color,
        preview: Resolved,
    ) {
        let Some(snapped) = preview.snapped else {
            return;
        };
        let plan = self.plan;
        let scale = (size.width - self.gutter).max(1.0) / plan.pixels.max(1) as f32;
        let layout = self.layout(size.height, scroll);
        let lane = self
            .lane_showing(snapped.channel)
            .and_then(|index| layout.lane(index));
        let Some(lane) = lane else {
            return;
        };
        let offset = snapped.position as f64 - plan.window.start as f64;
        let x = self.gutter
            + (offset * plan.pixels.max(1) as f64 / plan.window.length.max(1) as f64) as f32
                * scale;
        let stroke = Stroke::default().with_color(colour).with_width(2.0);
        frame.stroke(
            &Path::line(Point::new(x, lane.top), Point::new(x, lane.bottom())),
            stroke,
        );
        frame.stroke(
            &Path::circle(Point::new(x, lane.top + lane.height / 2.0), 6.0),
            stroke,
        );
    }

    /// The marker being placed: its line, dotted, at the sample the pointer means, and its mark;
    /// for a pair the half that is already fixed is drawn solid, and each half has the mark of the
    /// role it would have (the start's square left of its line, the end's right of its line).
    fn draw_placement(&self, frame: &mut Frame, size: Size, scroll: f32) {
        let (Some(placement), Some(preview)) = (self.placement, self.preview) else {
            return;
        };
        let plan = self.plan;
        let colour = self.variant.marker(placement.colour);
        let scale = (size.width - self.gutter).max(1.0) / plan.pixels.max(1) as f32;
        let x_of = |sample: u64| {
            let offset = sample as f64 - plan.window.start as f64;
            self.gutter
                + (offset * plan.pixels.max(1) as f64 / plan.window.length.max(1) as f64) as f32
                    * scale
        };
        let pointer_x = x_of(preview.position);
        let draw_half = |frame: &mut Frame, x: f32, end: End, dotted: bool| {
            marker_marks::draw_line(
                frame,
                x,
                marker_marks::line_top(AXIS_HEIGHT, end),
                size.height,
                colour,
                false,
                dotted,
            );
            marker_marks::draw_mark(frame, x, AXIS_HEIGHT, end, colour, placement.number);
        };
        self.draw_snap(frame, size, scroll, colour, preview);
        match (placement.kind, placement.first) {
            (Kind::Single, _) => draw_half(frame, pointer_x, End::Point, true),
            (Kind::Pair, None) => draw_half(frame, pointer_x, End::Start, true),
            (Kind::Pair, Some(first)) => {
                let fixed_x = x_of(first);
                let (fixed_end, moving_end) = if preview.position >= first {
                    (End::Start, End::End)
                } else {
                    (End::End, End::Start)
                };
                draw_half(frame, fixed_x, fixed_end, false);
                draw_half(frame, pointer_x, moving_end, true);
            }
        }
    }

    fn draw_lane_drag(&self, frame: &mut Frame, size: Size, theme: &Theme, state: &ViewState) {
        let Some(Drag::Lane { from, y }) = state.drag else {
            return;
        };
        let layout = self.layout(size.height, state.scroll);
        let palette = theme.palette();
        let line = layout.landing_line(layout.landing(y));
        frame.stroke(
            &Path::line(Point::new(0.0, line), Point::new(size.width, line)),
            Stroke::default()
                .with_color(palette.primary)
                .with_width(2.0),
        );
        let Some(lane) = layout.lane(from) else {
            return;
        };
        let Some(signal) = self.signal_at(from) else {
            self.draw_decoder_lane_drag(frame, size, theme, from, y, &layout);
            return;
        };
        let colour = self.variant.channel(signal.colour);
        // The lifted lane follows the pointer, kept inside the lanes' area.
        let top = (y - lane.height / 2.0)
            .clamp(AXIS_HEIGHT, (size.height - lane.height).max(AXIS_HEIGHT));
        frame.fill_rectangle(
            Point::new(0.0, top),
            Size::new(size.width, lane.height),
            Color {
                a: 0.96,
                ..palette.background
            },
        );
        let scale = (size.width - self.gutter).max(1.0) / self.plan.pixels.max(1) as f32;
        self.draw_bands(frame, signal.segments, top, lane.height, scale, colour);
        frame.stroke(
            &waveform(
                signal.segments,
                self.gutter,
                scale,
                top + WAVE_MARGIN,
                top + lane.height - WAVE_MARGIN,
            ),
            Stroke::default().with_color(colour).with_width(1.6),
        );
        // The legend part on top of the signal, as in the lane at rest.
        frame.fill_rectangle(
            Point::new(0.0, top),
            Size::new(self.gutter, lane.height),
            Color {
                a: 0.96,
                ..palette.background
            },
        );
        draw_colour_bar(frame, top, lane.height, colour, signal.marks.is_none());
        self.draw_legend_text(frame, top, lane.height, &signal, colour);
        // The outline of the lifted lane.
        let outline = Path::rectangle(Point::new(0.0, top), Size::new(size.width, lane.height));
        frame.stroke(
            &outline,
            Stroke::default().with_color(colour).with_width(1.5),
        );
    }

    /// The lane of a decoder lifted by its legend: its name and an outline under the pointer.
    fn draw_decoder_lane_drag(
        &self,
        frame: &mut Frame,
        size: Size,
        theme: &Theme,
        from: usize,
        y: f32,
        layout: &Layout,
    ) {
        let (Some(lane), Some(decoder)) = (layout.lane(from), self.decoder_at(from)) else {
            return;
        };
        let palette = theme.palette();
        let top = (y - lane.height / 2.0)
            .clamp(AXIS_HEIGHT, (size.height - lane.height).max(AXIS_HEIGHT));
        frame.fill_rectangle(
            Point::new(0.0, top),
            Size::new(size.width, lane.height),
            Color {
                a: 0.96,
                ..palette.background
            },
        );
        frame.fill_text(Text {
            content: fit(
                &decoder.name,
                label_chars(self.gutter - 8.0 - LABEL_GAP, NAME_CHAR_WIDTH + 0.5),
            ),
            position: Point::new(8.0, top + lane.height / 2.0),
            color: palette.text,
            size: Pixels(TEXT_SIZE + 1.0),
            align_y: Vertical::Center,
            ..Text::default()
        });
        frame.stroke(
            &Path::rectangle(Point::new(0.0, top), Size::new(size.width, lane.height)),
            Stroke::default().with_color(palette.text).with_width(1.5),
        );
    }

    /// The command that gives the lane `lane` the height `height` (0: automatic): a channel's or a
    /// decoder's.
    fn height_command(&self, lane: usize, height: u16) -> Option<Command> {
        match self.order().get(lane)? {
            LaneSlot::Channel(n) => Some(Command::SetChannelHeight {
                channel: self.plan.channels.get(*n)?.channel,
                height,
            }),
            LaneSlot::Decoder(n) => Some(Command::SetDecoderLaneHeight {
                instance: self.plan.lanes.get(*n)?.instance,
                height,
            }),
            LaneSlot::Virtual(n) => Some(Command::EditVirtualLane {
                channel: self.plan.virtual_lanes.get(*n)?.channel,
                edit: la_host::presentation::LaneEdit::Height(height),
            }),
            LaneSlot::Bus(n) => self.plan.buses.get(*n).map(|b| Command::EditBus {
                bus: b.id,
                edit: LaneEdit::Height(height),
            }),
        }
    }

    /// The height the user gave the lane `lane` (0: none).
    fn chosen_height(&self, lane: usize) -> Option<u16> {
        match self.order().get(lane)? {
            LaneSlot::Channel(n) => self.plan.channels.get(*n).map(|c| c.height),
            LaneSlot::Decoder(n) => self.plan.lanes.get(*n).map(|l| l.height),
            LaneSlot::Virtual(n) => self.plan.virtual_lanes.get(*n).map(|l| l.height),
            LaneSlot::Bus(n) => self.plan.buses.get(*n).map(|b| b.height),
        }
    }

    /// The tops and heights of the lanes as the drawing of the decoders asks for them: it counts the
    /// channels first and the decoder lanes after them.
    fn decoder_lane_functions<'l>(
        &self,
        layout: &'l Layout,
    ) -> (impl Fn(usize) -> f32 + 'l, impl Fn(usize) -> f32 + 'l) {
        let (lane_of_channel, lane_of_decoder) = self.lane_maps();
        let channels_shown = self.plan.channels.len();
        let real = move |virtual_lane: usize| {
            if virtual_lane < channels_shown {
                lane_of_channel.get(virtual_lane).copied().unwrap_or(0)
            } else {
                lane_of_decoder
                    .get(virtual_lane.saturating_sub(channels_shown))
                    .copied()
                    .unwrap_or(0)
            }
        };
        let real_again = real.clone();
        (
            move |v: usize| match real(v) {
                usize::MAX => -OFF_SCREEN,
                lane => layout.lane(lane).map_or(AXIS_HEIGHT, |l| l.top),
            },
            move |v: usize| layout.lane(real_again(v)).map_or(AUTO_MAX, |l| l.height),
        )
    }

    /// The time under the pointer, with a vertical hairline.
    /// What `LA_FRAME_TRACE` draws over the view: the number of the drawing as a strip of squares that a program
    /// can read from a video (a white and a black square, then sixteen bits, most significant first; each
    /// square is [`TRACE_CELL`] pixels) with the number as text beside it, and, while the view is dragged,
    /// a line at the place of the grabbed sample.
    fn draw_trace_marks(&self, frame: &mut Frame, size: Size, number: u64, grabbed: Option<f32>) {
        let cell = TRACE_CELL;
        let paint = |frame: &mut Frame, index: usize, on: bool| {
            let colour = if on { Color::WHITE } else { Color::BLACK };
            frame.fill_rectangle(
                Point::new(cell * index as f32, 0.0),
                Size::new(cell, cell),
                colour,
            );
        };
        paint(frame, 0, true);
        paint(frame, 1, false);
        for bit in 0..16_u32 {
            let on = number.checked_shr(15_u32.saturating_sub(bit)).unwrap_or(0) & 1 == 1;
            paint(
                frame,
                usize::try_from(bit.saturating_add(2)).unwrap_or(0),
                on,
            );
        }
        frame.fill_text(Text {
            content: number.to_string(),
            position: Point::new(2.0, cell + 2.0),
            color: Color::WHITE,
            size: 14.0.into(),
            ..Text::default()
        });
        if let Some(x) = grabbed {
            frame.fill_rectangle(
                Point::new(x - 1.5, 0.0),
                Size::new(3.0, size.height),
                Color::from_rgb(1.0, 0.0, 1.0),
            );
        }
    }

    fn draw_hover(
        &self,
        frame: &mut Frame,
        size: Size,
        position: Point,
        theme: &Theme,
        scroll: f32,
    ) {
        let plan = self.plan;
        if plan.state != FrameState::Ok || position.x < self.gutter || plan.pixels == 0 {
            return;
        }
        let area_width = (size.width - self.gutter).max(1.0);
        let fraction = f64::from((position.x - self.gutter) / area_width).clamp(0.0, 1.0);
        let sample = plan.window.start as f64 + fraction * plan.window.length as f64;
        let seconds = sample / plan.sample_rate_hz.max(1) as f64;
        let colour = theme.palette().text;
        frame.stroke(
            &Path::line(
                Point::new(position.x, AXIS_HEIGHT),
                Point::new(position.x, size.height),
            ),
            Stroke::default()
                .with_color(Color { a: 0.5, ..colour })
                .with_width(1.0),
        );
        // The box is attached to the pointer, not to a corner where it would merge with the axis.
        let content = self.hover_content(size, position, scroll, seconds);
        let label = hover_label_rect(position, size, hover_label_size(&content), self.gutter);
        let palette = theme.palette();
        frame.fill_rectangle(
            label.position(),
            label.size(),
            Color {
                a: 0.92,
                ..palette.background
            },
        );
        frame.stroke(
            &Path::rectangle(label.position(), label.size()),
            Stroke::default()
                .with_color(Color { a: 0.5, ..colour })
                .with_width(1.0),
        );
        frame.fill_text(Text {
            content,
            position: Point::new(label.x + HOVER_PAD_X, label.y + label.height / 2.0),
            color: colour,
            size: Pixels(TEXT_SIZE),
            align_y: Vertical::Center,
            ..Text::default()
        });
    }

    /// What the box at the pointer says: over an annotation of a decoder its whole text, anywhere else
    /// the time under the pointer (`seconds`).
    fn hover_content(&self, size: Size, position: Point, scroll: f32, seconds: f64) -> String {
        let Some(hit) = self.annotation_under(size, position, scroll) else {
            return self.localizer.format_duration(seconds);
        };
        // The invisible isolating marks of the formatter take no room.
        la_host::decoders::annotation_text(self.localizer, &hit.text)
            .chars()
            .filter(|c| !('\u{2066}'..='\u{2069}').contains(c))
            .collect()
    }

    /// The annotation of a decoder under the pointer, if any.
    fn annotation_under(
        &self,
        size: Size,
        position: Point,
        scroll: f32,
    ) -> Option<decoder_view::Hit> {
        let plan = self.plan;
        let layout = self.layout(size.height, scroll);
        let (lane_top, lane_height) = self.decoder_lane_functions(&layout);
        let scale = (size.width - self.gutter).max(1.0) / plan.pixels.max(1) as f32;
        decoder_view::hit_test(
            plan,
            position,
            plan.channels.len(),
            &lane_top,
            &lane_height,
            self.gutter,
            scale,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No lane selected.
    static NO_SELECTION: BTreeSet<ChannelRef> = BTreeSet::new();
    use iced::widget::canvas::Program;
    use iced::{Point, Rectangle, mouse};
    use la_host::plan::MarkerPlan;
    use la_host::window::ViewSize;
    use la_host::{Shell, ShellConfig};

    fn event_result(
        state: &mut ViewState,
        event: &canvas::Event,
        cursor: mouse::Cursor,
    ) -> Option<(Option<Message>, iced::window::RedrawRequest)> {
        let shell = Shell::new(ShellConfig::for_tests(&std::env::temp_dir()));
        let plan = shell.frame_plan(ViewSize::default());
        let cache = Cache::new();
        let localizer = la_i18n::Localizer::new(la_i18n::Language::En);
        let view = SignalView {
            plan: &plan,
            cache: &cache,
            variant: Variant::Dark,
            localizer: &localizer,
            editing: false,
            renaming: None,
            placement: None,
            preview: None,
            drag_end: None,
            joining: None,
            sample_marks: false,
            selected: &NO_SELECTION,
            gutter: GUTTER,
        };
        let bounds = Rectangle::new(Point::ORIGIN, iced::Size::new(900.0, 500.0));
        // The width is reported first, as the view does on its first event.
        state.reported_width = bounds.width - GUTTER;
        view.update(state, event, bounds, cursor).map(|action| {
            let (message, redraw, _) = action.into_inner();
            (message, redraw)
        })
    }

    #[test]
    fn a_lane_shows_the_name_above_the_number_of_its_analyzer_channel() {
        // The number is the channel of the analyzer, not the place of the lane: moving a lane
        // never changes it.
        assert_eq!(physical_label(0), "D0");
        assert_eq!(physical_label(13), "D13");
        // Two lines from 34 px: the name is the upper one; a lower lane keeps one line.
        assert!(name_centre(100.0, 72.0) < 100.0 + 36.0);
        assert!((name_centre(100.0, 30.0) - 115.0).abs() < f32::EPSILON);
        const { assert!(NUMBER_SIZE < TEXT_SIZE) };
        // Both lines fit the smallest lane that has two: 13 + 10 pixels of text in 34.
        const { assert!(TWO_LINES_FROM >= TEXT_SIZE + NUMBER_SIZE + 8.0) };
    }

    #[test]
    fn a_dense_band_spans_the_levels_of_the_waveform_and_never_more() {
        for lane in [24.0_f32, 30.0, 72.0, 240.0] {
            let (y, height) = band_extent(0, 100.0, lane);
            assert!((y - (100.0 + WAVE_MARGIN)).abs() < f32::EPSILON, "{lane}");
            assert!(
                (y + height - (100.0 + lane - WAVE_MARGIN)).abs() < f32::EPSILON,
                "{lane}"
            );
            // Gaps and the part past the end keep their wider band.
            let (gap_y, _) = band_extent(1, 100.0, lane);
            assert!(gap_y < y);
        }
    }

    #[test]
    fn a_plain_pointer_move_asks_for_a_redraw_so_the_hover_line_follows_at_once() {
        let mut state = ViewState::default();
        let moved = canvas::Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(400.0, 200.0),
        });
        let result = event_result(
            &mut state,
            &moved,
            mouse::Cursor::Available(Point::new(400.0, 200.0)),
        )
        .expect("a move over the view is handled");
        assert!(
            result.0.is_none(),
            "nothing is published: no command is needed"
        );
        assert!(
            matches!(result.1, iced::window::RedrawRequest::NextFrame),
            "{:?}",
            result.1
        );
    }

    #[test]
    fn leaving_the_view_asks_for_a_redraw_so_the_hover_line_goes_away() {
        let mut state = ViewState::default();
        let left = canvas::Event::Mouse(mouse::Event::CursorLeft);
        let result = event_result(&mut state, &left, mouse::Cursor::Unavailable)
            .expect("leaving is handled");
        assert!(matches!(result.1, iced::window::RedrawRequest::NextFrame));
    }

    #[test]
    fn the_time_is_below_and_to_the_right_of_the_crosshair_when_there_is_room() {
        let size = Size::new(900.0, 500.0);
        let label = Size::new(80.0, HOVER_LABEL_HEIGHT);
        let place = hover_label_rect(Point::new(300.0, 200.0), size, label, GUTTER);
        assert_eq!(place.x, 300.0 + HOVER_OFFSET);
        assert_eq!(place.y, 200.0 + HOVER_OFFSET);
        assert_eq!(place.size(), label);
    }

    #[test]
    fn the_time_goes_to_the_left_when_the_right_side_is_too_narrow() {
        let size = Size::new(900.0, 500.0);
        let label = Size::new(80.0, HOVER_LABEL_HEIGHT);
        let place = hover_label_rect(Point::new(880.0, 200.0), size, label, GUTTER);
        assert_eq!(place.x, 880.0 - HOVER_OFFSET - 80.0);
        assert!(place.x + place.width <= 880.0, "left of the crosshair");
        assert_eq!(place.y, 200.0 + HOVER_OFFSET, "still below");
    }

    #[test]
    fn the_time_goes_above_near_the_bottom_and_never_over_the_axis_or_outside_the_view() {
        let size = Size::new(900.0, 500.0);
        let label = Size::new(80.0, HOVER_LABEL_HEIGHT);
        let low = hover_label_rect(Point::new(300.0, 495.0), size, label, GUTTER);
        assert!(low.y + low.height <= 495.0, "above the crosshair: {low:?}");
        // At the top the pointer is in the axis: the box stays under it.
        let top = hover_label_rect(Point::new(300.0, 5.0), size, label, GUTTER);
        assert!(top.y >= AXIS_HEIGHT, "{top:?}");
        // At the corners the box stays inside the view and clear of the legend.
        for point in [
            Point::new(GUTTER, 5.0),
            Point::new(size.width, size.height),
            Point::new(size.width, 5.0),
            Point::new(GUTTER + 1.0, size.height),
        ] {
            let r = hover_label_rect(point, size, label, GUTTER);
            assert!(r.x >= GUTTER, "{point:?}: {r:?}");
            assert!(r.x + r.width <= size.width + 0.5, "{point:?}: {r:?}");
            assert!(r.y >= AXIS_HEIGHT, "{point:?}: {r:?}");
        }
    }

    #[test]
    fn the_box_grows_with_its_text() {
        assert!(hover_label_size("1.234567 ms").width > hover_label_size("1 ms").width);
        assert_eq!(hover_label_size("").height, HOVER_LABEL_HEIGHT);
    }

    #[test]
    fn the_pointer_is_a_hand_while_the_view_is_moved_sideways_and_not_before() {
        let shell = Shell::new(ShellConfig::for_tests(&std::env::temp_dir()));
        let plan = shell.frame_plan(ViewSize::default());
        let cache = Cache::new();
        let localizer = la_i18n::Localizer::new(la_i18n::Language::En);
        let view = SignalView {
            plan: &plan,
            cache: &cache,
            variant: Variant::Dark,
            localizer: &localizer,
            editing: false,
            renaming: None,
            placement: None,
            preview: None,
            drag_end: None,
            joining: None,
            sample_marks: false,
            selected: &NO_SELECTION,
            gutter: GUTTER,
        };
        let bounds = Rectangle::new(Point::ORIGIN, iced::Size::new(900.0, 500.0));
        let at = mouse::Cursor::Available(Point::new(400.0, 200.0));
        // Pressed but not moved: still the crosshair.
        let pressed = ViewState {
            drag_from: Some(400.0),
            ..ViewState::default()
        };
        assert_eq!(
            view.mouse_interaction(&pressed, bounds, at),
            mouse::Interaction::Crosshair
        );
        // Moved: a hand.
        let moving = ViewState {
            drag_from: Some(400.0),
            panning: true,
            ..ViewState::default()
        };
        assert_eq!(
            view.mouse_interaction(&moving, bounds, at),
            mouse::Interaction::Grabbing
        );
    }

    #[test]
    fn dragging_sideways_makes_the_pointer_a_hand_until_the_button_is_released() {
        let mut state = ViewState {
            drag_from: Some(500.0),
            ..ViewState::default()
        };
        assert!(!state.panning);
        let moved = canvas::Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(480.0, 200.0),
        });
        let _ = event_result(
            &mut state,
            &moved,
            mouse::Cursor::Available(Point::new(480.0, 200.0)),
        );
        assert!(state.panning, "the view moved");
        let released = canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let _ = event_result(
            &mut state,
            &released,
            mouse::Cursor::Available(Point::new(480.0, 200.0)),
        );
        assert!(!state.panning, "the hand goes with the button");
    }

    #[test]
    fn dragging_still_pans_and_does_not_only_redraw() {
        let mut state = ViewState {
            drag_from: Some(500.0),
            ..ViewState::default()
        };
        let moved = canvas::Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(480.0, 200.0),
        });
        let result = event_result(
            &mut state,
            &moved,
            mouse::Cursor::Available(Point::new(480.0, 200.0)),
        )
        .expect("a drag is handled");
        assert!(result.0.is_some(), "a drag publishes the pan");
    }

    #[test]
    fn the_grab_offset_is_zero_when_the_picture_follows_the_pointer_and_the_gap_when_it_does_not() {
        // 1,000 samples over 500 columns: two samples to a column. Pressed at x = 300 with the window at 10,000.
        let origin = (300.0, 10_000);
        // The pointer moved 50 columns left and the window moved by 100 samples: the grab is under it.
        assert!(grab_offset(10_100, 1_000, 500, origin, 250.0).abs() < 1e-3);
        // The picture is still where it was (a frame behind): the grabbed sample is 50 columns right of
        // the pointer.
        assert!((grab_offset(10_000, 1_000, 500, origin, 250.0) + 50.0).abs() < 1e-3);
        // Behind by 20 columns.
        assert!((grab_offset(10_060, 1_000, 500, origin, 250.0) + 20.0).abs() < 1e-3);
        // Nothing to compare with.
        assert_eq!(grab_offset(0, 0, 500, origin, 1.0), 0.0);
        assert_eq!(grab_offset(0, 1_000, 0, origin, 1.0), 0.0);
    }

    #[test]
    fn a_drag_pans_by_the_whole_distance_from_where_the_button_went_down() {
        let mut state = ViewState {
            drag_from: Some(500.0),
            drag_origin: Some((500.0, 12_345)),
            ..ViewState::default()
        };
        let mut pixels = Vec::new();
        for x in [480.0_f32, 470.0, 470.4, 520.0] {
            let moved = canvas::Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(x, 200.0),
            });
            let result = event_result(
                &mut state,
                &moved,
                mouse::Cursor::Available(Point::new(x, 200.0)),
            )
            .expect("a drag is handled");
            if let Some(Message::Run(Command::PanFrom { start, pixels: p })) = result.0 {
                assert_eq!(start, 12_345, "from the window at the press");
                pixels.push(p);
            }
        }
        // The distance from the press each time, not from the last move: 20, 30, nothing for 30 again (the same
        // place to a pixel: a move that changes nothing sends nothing), and -20 to the right of the press.
        assert_eq!(pixels, [20, 30, -20]);
        let released = canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let _ = event_result(
            &mut state,
            &released,
            mouse::Cursor::Available(Point::new(520.0, 200.0)),
        );
        assert!(state.drag_origin.is_none());
    }

    /// A plan with four channels of a finished capture, for a view of 900 x 500.
    fn plan_with_channels() -> (FramePlan, Shell) {
        use la_host::{Activity, ConfigEdit};
        // A scratch directory of its own: the tests run in parallel.
        static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("la-legend-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut shell = Shell::new(ShellConfig::for_tests(&dir));
        for edit in [
            ConfigEdit::Realtime(false),
            ConfigEdit::Channels(la_devices::ChannelSet::from_u32(0b1111)),
            ConfigEdit::SampleRate(1_000_000),
            ConfigEdit::Length(50_000),
            ConfigEdit::Seed(Some(3)),
        ] {
            shell.apply(Command::EditConfig(edit));
        }
        shell.apply(Command::StartCapture);
        while shell.state().activity != Activity::Idle {
            shell.poll(Instant::now());
            std::thread::sleep(Duration::from_millis(2));
        }
        let plan = shell.frame_plan(ViewSize {
            pixels: 788,
            scale: 1.0,
        });
        let _ = std::fs::remove_dir_all(&dir);
        (plan, shell)
    }

    /// Delivers events to a view of `plan` one after another and collects what they publish.
    fn drive(
        plan: &FramePlan,
        state: &mut ViewState,
        events: &[(canvas::Event, Point)],
    ) -> Vec<Message> {
        drive_selected(plan, &NO_SELECTION, state, events)
    }

    /// As [`drive`], with the lanes of `selected` selected.
    fn drive_selected(
        plan: &FramePlan,
        selected: &BTreeSet<ChannelRef>,
        state: &mut ViewState,
        events: &[(canvas::Event, Point)],
    ) -> Vec<Message> {
        drive_with(plan, selected, None, state, events)
    }

    /// As [`drive`], with the name of `renaming` being edited.
    fn drive_renaming(
        plan: &FramePlan,
        renaming: ChannelRef,
        state: &mut ViewState,
        events: &[(canvas::Event, Point)],
    ) -> Vec<Message> {
        drive_with(plan, &NO_SELECTION, Some(renaming), state, events)
    }

    fn drive_with(
        plan: &FramePlan,
        selected: &BTreeSet<ChannelRef>,
        renaming: Option<ChannelRef>,
        state: &mut ViewState,
        events: &[(canvas::Event, Point)],
    ) -> Vec<Message> {
        let cache = Cache::new();
        let localizer = la_i18n::Localizer::new(la_i18n::Language::En);
        let view = SignalView {
            plan,
            cache: &cache,
            variant: Variant::Dark,
            localizer: &localizer,
            editing: renaming.is_some(),
            renaming,
            placement: None,
            preview: None,
            drag_end: None,
            joining: None,
            sample_marks: false,
            selected,
            gutter: GUTTER,
        };
        let bounds = Rectangle::new(Point::ORIGIN, iced::Size::new(900.0, 500.0));
        state.reported_width = bounds.width - GUTTER;
        let mut published = Vec::new();
        for (event, at) in events {
            if let Some(action) = view.update(state, event, bounds, mouse::Cursor::Available(*at)) {
                let (message, _, _) = action.into_inner();
                published.extend(message);
            }
        }
        published
    }

    fn press(at: Point) -> (canvas::Event, Point) {
        (
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            at,
        )
    }

    fn release(at: Point) -> (canvas::Event, Point) {
        (
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            at,
        )
    }

    fn tab(shift: bool) -> (canvas::Event, Point) {
        let key = iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab);
        let modifiers = if shift {
            iced::keyboard::Modifiers::SHIFT
        } else {
            iced::keyboard::Modifiers::empty()
        };
        (
            canvas::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Tab),
                location: iced::keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            }),
            Point::new(500.0, 60.0),
        )
    }

    #[test]
    fn tab_goes_on_to_the_next_channel_lane_and_shift_tab_back() {
        let (plan, _shell) = plan_with_channels();
        let first = ChannelRef::Physical(plan.channels[0].channel);
        let second = ChannelRef::Physical(plan.channels[1].channel);
        let published = drive_renaming(&plan, first, &mut ViewState::default(), &[tab(false)]);
        assert!(
            matches!(published.as_slice(), [Message::ChannelNameNext(c, top)] if *c == second && (*top - (130.0 - EDITOR_HALF)).abs() < 0.01),
            "{published:?}"
        );
        let published = drive_renaming(&plan, second, &mut ViewState::default(), &[tab(true)]);
        assert!(
            matches!(published.as_slice(), [Message::ChannelNameNext(c, _)] if *c == first),
            "{published:?}"
        );
        // Shift+Tab on the first lane, and Tab on the last, only accept the name.
        let published = drive_renaming(&plan, first, &mut ViewState::default(), &[tab(true)]);
        assert!(
            matches!(published.as_slice(), [Message::ChannelNameAccept]),
            "{published:?}"
        );
        let last = ChannelRef::Physical(plan.channels.last().unwrap().channel);
        let published = drive_renaming(&plan, last, &mut ViewState::default(), &[tab(false)]);
        assert!(
            matches!(published.as_slice(), [Message::ChannelNameAccept]),
            "{published:?}"
        );
        // Not while no channel name is edited.
        assert!(drive(&plan, &mut ViewState::default(), &[tab(false)]).is_empty());
    }

    #[test]
    fn while_editing_a_press_on_another_name_edits_that_one() {
        let (plan, _shell) = plan_with_channels();
        let first = ChannelRef::Physical(plan.channels[0].channel);
        let second = ChannelRef::Physical(plan.channels[1].channel);
        let name = Point::new(60.0, 130.0);
        let published = drive_renaming(&plan, first, &mut ViewState::default(), &[press(name)]);
        assert!(
            matches!(published.as_slice(), [Message::ChannelNameSwitch(c, _)] if *c == second),
            "{published:?}"
        );
        // Its own name, or the waveforms, only accept.
        for at in [Point::new(60.0, 60.0), Point::new(500.0, 130.0)] {
            let published = drive_renaming(&plan, first, &mut ViewState::default(), &[press(at)]);
            assert!(
                matches!(published.as_slice(), [Message::ChannelNameAccept]),
                "{published:?}"
            );
        }
    }

    #[test]
    fn the_edge_of_the_legend_is_dragged_and_a_double_click_gives_the_default() {
        let (plan, _shell) = plan_with_channels();
        let mut state = ViewState::default();
        let edge = Point::new(GUTTER + 2.0, 60.0);
        let wider = Point::new(GUTTER + 82.0, 70.0);
        let published = drive(
            &plan,
            &mut state,
            &[press(edge), moved(wider), release(wider)],
        );
        assert!(
            matches!(published.as_slice(), [Message::LegendDrag(w), Message::LegendDragEnd(_)] if (*w - (GUTTER + 80.0)).abs() < 0.01),
            "{published:?}"
        );
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(edge), release(edge), press(edge)],
        );
        assert!(
            matches!(published.as_slice(), [Message::LegendDragEnd(_), Message::LegendDragEnd(w)] if (*w - GUTTER).abs() < f32::EPSILON),
            "{published:?}"
        );
    }

    fn moved(at: Point) -> (canvas::Event, Point) {
        (
            canvas::Event::Mouse(mouse::Event::CursorMoved { position: at }),
            at,
        )
    }

    #[test]
    fn in_pick_mode_a_press_on_a_lane_picks_it_and_one_outside_the_lanes_cancels() {
        let (mut plan, _shell) = plan_with_channels();
        plan.picking = true;
        let order = plan.order();
        let layout = Layout::new(
            &{
                let cache = Cache::new();
                let localizer = la_i18n::Localizer::new(la_i18n::Language::En);
                view_of(&plan, &cache, &localizer).specs()
            },
            500.0,
            0.0,
        );
        let second = layout.lane(1).unwrap();
        let inside = Point::new(400.0, second.top + second.height / 2.0);
        let mut state = ViewState::default();
        let published = drive(&plan, &mut state, &[press(inside)]);
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::PickLane(slot))] if *slot == order[1]
            ),
            "{published:?}"
        );
        // The axis is not a lane: the mode ends.
        let published = drive(&plan, &mut state, &[press(Point::new(400.0, 2.0))]);
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::CancelChannelPick)]
            ),
            "{published:?}"
        );
        // Over the legend too, a lane is picked (not renamed or moved).
        let legend = Point::new(GUTTER / 2.0, second.top + second.height / 2.0);
        let published = drive(&plan, &mut state, &[press(legend)]);
        assert!(
            matches!(published.as_slice(), [Message::Run(Command::PickLane(_))]),
            "{published:?}"
        );
    }

    /// A plan whose first channel has edges on both sides and whose second has none.
    fn plan_with_edges() -> (FramePlan, Shell) {
        let (mut plan, shell) = plan_with_channels();
        for (index, channel) in plan.channels.iter_mut().enumerate() {
            channel.edge_before = index == 0 || index == 2;
            channel.edge_after = index == 0;
        }
        (plan, shell)
    }

    fn view_of<'a>(
        plan: &'a FramePlan,
        cache: &'a Cache,
        localizer: &'a Localizer,
    ) -> SignalView<'a> {
        SignalView {
            plan,
            cache,
            variant: Variant::Dark,
            localizer,
            editing: false,
            renaming: None,
            placement: None,
            preview: None,
            drag_end: None,
            joining: None,
            sample_marks: false,
            selected: &NO_SELECTION,
            gutter: GUTTER,
        }
    }

    #[test]
    fn a_sample_mark_is_a_circle_three_times_as_wide_as_the_line_on_the_level_of_its_sample() {
        let marks = [
            SampleMark {
                column: 10.0,
                high: true,
            },
            SampleMark {
                column: 20.0,
                high: false,
            },
        ];
        let circles = mark_circles(&marks, GUTTER, 2.0, 5.0, 25.0);
        assert_eq!(
            circles,
            vec![
                (Point::new(GUTTER + 20.0, 5.0), DOT_DIAMETER / 2.0),
                (Point::new(GUTTER + 40.0, 25.0), DOT_DIAMETER / 2.0),
            ]
        );
        // The diameter is three times the width of the line.
        assert!((circles[0].1 * 2.0 - 3.0 * SIGNAL_WIDTH).abs() < 1e-6);
        assert!(mark_circles(&[], GUTTER, 2.0, 5.0, 25.0).is_empty());
    }

    #[test]
    fn a_wider_legend_shows_more_of_a_name() {
        // A bus header: the name and its short form under it, from the fold arrow on.
        let room = |gutter: f32| gutter - (BAR_WIDTH + 6.0 + FOLD_WIDTH) - LABEL_GAP;
        let short = "pcf8574_3.P[7:4]";
        let at = |gutter: f32| fit(short, label_chars(room(gutter), NUMBER_CHAR_WIDTH));
        assert_eq!(at(GUTTER), "pcf8574_3.P[7:\u{2026}");
        assert_eq!(
            at(GUTTER + 20.0),
            short,
            "about the width it takes, not more"
        );
        assert_eq!(label_chars(0.0, NAME_CHAR_WIDTH), 1);
    }

    #[test]
    fn the_edge_button_shows_only_near_an_end_that_has_an_edge_beyond() {
        let (plan, _shell) = plan_with_edges();
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let layout = view.layout(500.0, 0.0);
        // Lane 0 is 28..100: ten pixels from the right end of the waveform area (900 wide).
        let right = view.edge_button(Point::new(890.0, 60.0), 900.0, &layout);
        let (index, direction, rectangle) = right.expect("the right button");
        assert_eq!(
            (index, direction),
            (
                EdgeTarget::Channel(ChannelRef::Physical(plan.channels[0].channel)),
                EdgeDirection::Next
            )
        );
        assert!((rectangle.width - EDGE_BUTTON).abs() < f32::EPSILON);
        // Centred in the lane.
        assert!((rectangle.center_y() - 64.0).abs() < 0.01, "{rectangle:?}");
        let left = view.edge_button(Point::new(120.0, 60.0), 900.0, &layout);
        assert_eq!(left.map(|(_, d, _)| d), Some(EdgeDirection::Previous));
        // The middle of the lane, the legend and the axis show nothing.
        for at in [
            Point::new(500.0, 60.0),
            Point::new(60.0, 60.0),
            Point::new(890.0, 10.0),
        ] {
            assert!(view.edge_button(at, 900.0, &layout).is_none(), "{at:?}");
        }
        // Lane 1 has no edge on either side; lane 2 only before.
        assert!(
            view.edge_button(Point::new(890.0, 130.0), 900.0, &layout)
                .is_none()
        );
        assert!(
            view.edge_button(Point::new(120.0, 130.0), 900.0, &layout)
                .is_none()
        );
        assert!(
            view.edge_button(Point::new(890.0, 200.0), 900.0, &layout)
                .is_none()
        );
        assert!(
            view.edge_button(Point::new(120.0, 200.0), 900.0, &layout)
                .is_some()
        );
    }

    #[test]
    fn a_decoder_lane_has_no_edge_button() {
        let (mut plan, _shell) = plan_with_edges();
        // Lanes below the channels are decoders; lane 4 would be the first one.
        plan.lanes.push(la_host::plan::LanePlan {
            instance: 1,
            name: "d".into(),
            state: la_host::decoders::InstanceState::Finished,
            incomplete: false,
            outdated: false,
            plan: la_decoders::lanes::Plan::default(),
            height: 0,
            slot: None,
            rows: 3,
            outline: la_decoders::descriptor::BlockOutline::Rectangle,
        });
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let layout = view.layout(500.0, 0.0);
        let decoder = layout.lane(4).expect("the decoder lane");
        let y = decoder.top + decoder.height / 2.0;
        assert!(
            view.edge_button(Point::new(890.0, y), 900.0, &layout)
                .is_none()
        );
        assert!(
            view.edge_button(Point::new(120.0, y), 900.0, &layout)
                .is_none()
        );
    }

    #[test]
    fn a_press_on_the_button_scrolls_and_a_press_next_to_it_does_not() {
        let (plan, _shell) = plan_with_edges();
        let channel = plan.channels[0].channel;
        // The button is x 872..896 (900 - 28 .. 900 - 4) and y 52..76 for lane 0.
        let on = Point::new(884.0, 64.0);
        let published = drive(&plan, &mut ViewState::default(), &[press(on), release(on)]);
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::ScrollToEdge { target: la_host::EdgeTarget::Channel(c), direction: EdgeDirection::Next })] if *c == la_decoders::ChannelRef::Physical(channel)
            ),
            "{published:?}"
        );
        let on_left = Point::new(124.0, 64.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(on_left), release(on_left)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::ScrollToEdge {
                    direction: EdgeDirection::Previous,
                    ..
                })]
            ),
            "{published:?}"
        );
        // Inside the zone but outside the button (above it): it is a press on the waveform.
        let beside = Point::new(884.0, 33.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(beside), release(beside)],
        );
        assert!(
            !published
                .iter()
                .any(|m| matches!(m, Message::Run(Command::ScrollToEdge { .. }))),
            "{published:?}"
        );
    }

    #[test]
    fn the_button_is_drawn_in_the_overlay_and_the_cache_is_not_cleared() {
        // The press and the hover never clear the cache: only the plan, the theme and the layout do.
        let (plan, _shell) = plan_with_edges();
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let mut state = ViewState::default();
        let at = Point::new(884.0, 64.0);
        let bounds = Rectangle::new(Point::ORIGIN, iced::Size::new(900.0, 500.0));
        state.reported_width = bounds.width - GUTTER;
        let hover = canvas::Event::Mouse(mouse::Event::CursorMoved { position: at });
        let action = view.update(&mut state, &hover, bounds, mouse::Cursor::Available(at));
        assert!(action.is_some_and(|a| a.into_inner().0.is_none()));
        assert!(matches!(
            view.mouse_interaction(&state, bounds, mouse::Cursor::Available(at)),
            mouse::Interaction::Pointer
        ));
        assert!(matches!(
            view.mouse_interaction(
                &state,
                bounds,
                mouse::Cursor::Available(Point::new(500.0, 64.0))
            ),
            mouse::Interaction::Crosshair
        ));
    }

    #[test]
    fn the_lanes_slide_aside_while_a_lane_is_carried_and_settle_on_their_places() {
        let (plan, _shell) = plan_with_channels();
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let bounds = Rectangle::new(Point::ORIGIN, iced::Size::new(900.0, 500.0));
        // Lane 0 (28..100) is carried down past the middle of lane 2 (172..244): lanes 1 and 2 make
        // room by moving up the height of lane 0.
        let mut state = ViewState {
            reported_width: bounds.width - GUTTER,
            drag: Some(Drag::Lane { from: 0, y: 230.0 }),
            shifts: vec![0.0; plan.channels.len()],
            ..ViewState::default()
        };
        let start = Instant::now();
        let mut frame_at = start;
        let mut asked_again = false;
        for _ in 0..60 {
            frame_at += Duration::from_millis(16);
            let event = canvas::Event::Window(iced::window::Event::RedrawRequested(frame_at));
            let action = view.update(&mut state, &event, bounds, mouse::Cursor::Unavailable);
            asked_again |= action.is_some();
            // Never past the target on the way.
            assert!(
                state.shifts[1] <= 0.0 && state.shifts[1] >= -72.0,
                "{:?}",
                state.shifts
            );
        }
        assert!(
            asked_again,
            "an unfinished movement asks for the next frame"
        );
        assert_eq!(state.shifts[0], 0.0, "the carried lane is not shifted");
        assert!(
            (state.shifts[1] + 72.0).abs() < f32::EPSILON,
            "{:?}",
            state.shifts
        );
        assert!(
            (state.shifts[2] + 72.0).abs() < f32::EPSILON,
            "{:?}",
            state.shifts
        );
        assert_eq!(state.shifts[3], 0.0);
        // Settled: no further frame is asked for.
        frame_at += Duration::from_millis(16);
        let event = canvas::Event::Window(iced::window::Event::RedrawRequested(frame_at));
        assert!(
            view.update(&mut state, &event, bounds, mouse::Cursor::Unavailable)
                .is_none()
        );
        // Without a carried lane the redraw event changes nothing.
        let mut idle = ViewState {
            reported_width: bounds.width - GUTTER,
            ..ViewState::default()
        };
        assert!(
            view.update(&mut idle, &event, bounds, mouse::Cursor::Unavailable)
                .is_none()
        );
        // Releasing the button clears the shifts.
        let release = canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let _ = view.update(
            &mut state,
            &release,
            bounds,
            mouse::Cursor::Available(Point::new(60.0, 200.0)),
        );
        assert!(state.shifts.is_empty());
    }

    // Four channels in an area of 500: the automatic height is clamp(472 / 4, 30, 72) = 72, so the
    // lanes are 28..100, 100..172, 172..244 and 244..316.

    #[test]
    fn a_click_on_the_colour_bar_steps_the_colour() {
        let (plan, _shell) = plan_with_channels();
        let first = plan.channels[0].clone();
        let at = Point::new(3.0, 50.0);
        let published = drive(&plan, &mut ViewState::default(), &[press(at), release(at)]);
        assert_eq!(published.len(), 1, "{published:?}");
        let Message::Run(Command::SetChannelColour { channel, colour }) = &published[0] else {
            panic!("{published:?}");
        };
        assert_eq!(*channel, first.channel);
        assert_eq!(*colour, next_colour(first.colour));
        // A custom colour goes back to the first of the palette.
        assert_eq!(next_colour(Colour::Rgb(1, 2, 3)), Colour::Palette(0));
        assert_eq!(next_colour(Colour::Palette(15)), Colour::Palette(0));
        assert_eq!(next_colour(Colour::Palette(4)), Colour::Palette(5));
    }

    #[test]
    fn a_click_on_the_name_selects_the_lane_and_a_click_on_a_selected_name_renames_it() {
        let (plan, _shell) = plan_with_channels();
        let at = Point::new(60.0, 120.0); // lane 1 (100..172)
        let published = drive(&plan, &mut ViewState::default(), &[press(at), release(at)]);
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::SelectLane {
                    lane: 1,
                    how: SelectLaneHow::Replace
                })]
            ),
            "{published:?}"
        );
        let selected: BTreeSet<ChannelRef> =
            [ChannelRef::Physical(plan.channels[1].channel)].into();
        let published = drive_selected(
            &plan,
            &selected,
            &mut ViewState::default(),
            &[press(at), release(at)],
        );
        assert_eq!(published.len(), 1, "{published:?}");
        let Message::EditChannelName(channel, top) = &published[0] else {
            panic!("{published:?}");
        };
        assert_eq!(*channel, ChannelRef::Physical(plan.channels[1].channel));
        // The editor sits over the name: the middle of the upper line of lane 1 (100..172) is 130.
        assert!((top - (130.0 - EDITOR_HALF)).abs() < f32::EPSILON, "{top}");
    }

    #[test]
    fn a_drag_on_the_name_moves_the_lane_and_a_small_movement_does_not() {
        let (plan, _shell) = plan_with_channels();
        let start = Point::new(60.0, 50.0);
        let down = Point::new(60.0, 300.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(start), moved(down), release(down)],
        );
        // The press selects the lane, the drag moves it.
        assert!(
            matches!(
                published.as_slice(),
                [
                    Message::Run(Command::SelectLane { lane: 0, .. }),
                    Message::MoveLane { from: 0, to: 3 }
                ]
            ),
            "{published:?}"
        );
        // A movement under the threshold is a click on the name: on a selected one, a rename.
        let near = Point::new(62.0, 52.0);
        let selected: BTreeSet<ChannelRef> =
            [ChannelRef::Physical(plan.channels[0].channel)].into();
        let published = drive_selected(
            &plan,
            &selected,
            &mut ViewState::default(),
            &[press(start), moved(near), release(near)],
        );
        assert!(
            matches!(published.as_slice(), [Message::EditChannelName(..)]),
            "{published:?}"
        );
        // Released outside the strip: the move is cancelled (the press selected the lane).
        let outside = Point::new(500.0, 300.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(start), moved(outside), release(outside)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::SelectLane { .. })]
            ),
            "{published:?}"
        );
    }

    /// The plan of four channels with a decoder lane put between the first and the second one.
    fn plan_with_a_decoder_lane() -> FramePlan {
        let (mut plan, _shell) = plan_with_channels();
        plan.lanes.push(la_host::plan::LanePlan {
            instance: 7,
            name: "I2C".into(),
            state: la_host::decoders::InstanceState::Finished,
            incomplete: false,
            outdated: false,
            plan: la_decoders::lanes::Plan::default(),
            height: 0,
            slot: Some(1),
            rows: 2,
            outline: la_decoders::descriptor::BlockOutline::Rectangle,
        });
        plan
    }

    /// The plan of four channels with the virtual channel P3 of instance 9 shown as lane 1, with an
    /// edge after the window and a part that is not known.
    fn plan_with_a_virtual_lane() -> FramePlan {
        let (mut plan, _shell) = plan_with_channels();
        let pixels = plan.pixels;
        plan.virtual_lanes.push(la_host::plan::VirtualLanePlan {
            channel: ChannelRef::Virtual {
                instance: 9,
                channel: 3,
            },
            name: "CS".into(),
            identifier: "pcf8574_1.P3".into(),
            source: "PCF8574".into(),
            colour: Colour::Palette(4),
            height: 0,
            slot: 1,
            edge_before: false,
            edge_after: true,
            segments: vec![
                Segment::Level {
                    from: 0,
                    to: pixels / 2,
                    high: true,
                },
                Segment::Gap {
                    from: pixels / 2,
                    to: pixels,
                },
            ],
            overlays: Vec::new(),
        });
        plan
    }

    #[test]
    fn a_virtual_lane_is_a_signal_lane_with_its_identifier_and_the_virtual_mark() {
        let plan = plan_with_a_virtual_lane();
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let signal = view
            .signal_at(1)
            .expect("lane 1 carries the virtual channel");
        assert_eq!(
            signal.channel,
            ChannelRef::Virtual {
                instance: 9,
                channel: 3
            }
        );
        assert_eq!(signal.name, "CS");
        assert_eq!(signal.number, "pcf8574_1.P3");
        assert!(signal.marks.is_none());
        // The channels keep their lanes around it.
        assert_eq!(
            view.signal_at(2).map(|s| s.channel),
            Some(ChannelRef::Physical(plan.channels[1].channel))
        );
        // It has the height of a channel.
        let layout = view.layout(500.0, 0.0);
        assert_eq!(
            layout.lane(1).map(|l| l.height),
            layout.lane(0).map(|l| l.height)
        );
        // The edge button scrolls along the virtual channel.
        let button = view.edge_button(Point::new(890.0, 130.0), 900.0, &layout);
        assert_eq!(
            button.map(|(c, d, _)| (c, d)),
            Some((EdgeTarget::Channel(signal.channel), EdgeDirection::Next))
        );
    }

    #[test]
    fn the_colour_bar_and_the_name_of_a_virtual_lane_work_as_those_of_a_channel() {
        let plan = plan_with_a_virtual_lane();
        let channel = plan.virtual_lanes[0].channel;
        let bar = Point::new(2.0, 130.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(bar), release(bar)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::EditVirtualLane {
                    channel: c,
                    edit: LaneEdit::Colour(Colour::Palette(5)),
                })] if *c == channel
            ),
            "{published:?}"
        );
        let name = Point::new(60.0, 120.0);
        let selected: BTreeSet<ChannelRef> = [channel].into();
        let published = drive_selected(
            &plan,
            &selected,
            &mut ViewState::default(),
            &[press(name), release(name)],
        );
        assert!(
            matches!(published.as_slice(), [Message::EditChannelName(c, _)] if *c == channel),
            "{published:?}"
        );
    }

    #[test]
    fn a_decoder_lane_between_channels_has_the_height_its_rows_need_and_the_channels_keep_theirs() {
        let plan = plan_with_a_decoder_lane();
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let layout = view.layout(500.0, 0.0);
        let heights: Vec<f32> = (0..5).map(|i| layout.lane(i).unwrap().height).collect();
        // Two rows: 3 + 2 * 24 + 3 = 54.
        assert!((heights[1] - 54.0).abs() < 1e-4, "{heights:?}");
        assert!(heights.iter().enumerate().all(|(i, h)| i == 1 || *h > 54.0));
        // The lane after the decoder is the second channel.
        assert_eq!(
            view.channel_at(2).map(|c| c.channel),
            Some(plan.channels[1].channel)
        );
        assert!(view.channel_at(1).is_none());
        assert_eq!(view.decoder_at(1).map(|l| l.instance), Some(7));
        // The pointer over the decoder lane is over no channel; over the next lane, the second one.
        let y = |lane: usize| layout.lane(lane).unwrap().top + 10.0;
        assert_eq!(view.lane_under(Point::new(500.0, y(1)), &layout), None);
        assert_eq!(
            view.lane_under(Point::new(500.0, y(2)), &layout),
            Some(la_decoders::ChannelRef::Physical(plan.channels[1].channel))
        );
    }

    #[test]
    fn the_border_of_a_decoder_lane_sets_its_height_and_a_double_click_makes_it_automatic() {
        let plan = plan_with_a_decoder_lane();
        // The decoder lane is 100..154 (the first channel lane is 72 high from the axis).
        let border = Point::new(60.0, 154.0);
        let to = Point::new(60.0, 184.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(border), moved(to), release(to)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::SetDecoderLaneHeight {
                    instance: 7,
                    height: 84
                })]
            ),
            "{published:?}"
        );
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[
                press(border),
                release(border),
                press(border),
                release(border),
            ],
        );
        assert!(
            published.iter().any(|m| matches!(
                m,
                Message::Run(Command::SetDecoderLaneHeight {
                    instance: 7,
                    height: 0
                })
            )),
            "{published:?}"
        );
    }

    #[test]
    fn a_decoder_lane_is_carried_by_its_name_and_a_click_on_it_does_nothing() {
        let plan = plan_with_a_decoder_lane();
        let start = Point::new(60.0, 125.0);
        let down = Point::new(60.0, 480.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(start), moved(down), release(down)],
        );
        assert!(
            matches!(published.as_slice(), [Message::MoveLane { from: 1, to: 4 }]),
            "{published:?}"
        );
        // Even the place of the colour bar of a channel is only the name here: a click is nothing.
        let near = Point::new(62.0, 127.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(start), moved(near), release(near)],
        );
        assert!(published.is_empty(), "{published:?}");
        let bar = Point::new(3.0, 125.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(bar), release(bar)],
        );
        assert!(published.is_empty(), "{published:?}");
    }

    #[test]
    fn the_lanes_after_a_decoder_lane_still_belong_to_their_channels() {
        let plan = plan_with_a_decoder_lane();
        // The colour bar of the lane after the decoder lane (154..226): the second channel.
        let bar = Point::new(3.0, 190.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(bar), release(bar)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::SetChannelColour { channel, .. })]
                    if *channel == plan.channels[1].channel
            ),
            "{published:?}"
        );
        // The border under it sets that channel's height.
        let border = Point::new(60.0, 226.0);
        let to = Point::new(60.0, 236.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(border), moved(to), release(to)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::SetChannelHeight { channel, height: 82 })]
                    if *channel == plan.channels[1].channel
            ),
            "{published:?}"
        );
    }

    #[test]
    fn the_width_of_the_box_follows_the_glyphs_of_the_text() {
        // Narrow glyphs make a narrow box, wide ones a wide box, at the same number of characters.
        let narrow = estimated_width("1.111.11 il.", TEXT_SIZE);
        let wide = estimated_width("MWMWMWMWMWMW", TEXT_SIZE);
        assert!(narrow < 0.5 * wide, "{narrow} {wide}");
        // A text of ordinary letters and digits is well under the old flat 0.62 of the size.
        let text = "Write to 0x50: 0x12 0x34";
        let flat = text.chars().count() as f32 * TEXT_SIZE * 0.62;
        let estimate = estimated_width(text, TEXT_SIZE);
        assert!(
            estimate < 0.9 * flat && estimate > 0.6 * flat,
            "{estimate} {flat}"
        );
        // The box is the text and the room at each side.
        let size = hover_label_size(text);
        assert!((size.width - (estimate + 2.0 * HOVER_PAD_X)).abs() < 1e-3);
        // Wide characters take a whole em.
        assert!((estimated_width("\u{3042}", TEXT_SIZE) - TEXT_SIZE).abs() < 1e-3);
        assert_eq!(estimated_width("", TEXT_SIZE), 0.0);
    }

    #[test]
    fn the_box_at_the_pointer_says_the_annotation_instead_of_the_time_over_one() {
        use la_decoders::lanes::{Cell, Plan, SpanCell};
        use la_decoders::model::{Shape, Style, Text as AnnotationText};
        let mut plan = plan_with_a_decoder_lane();
        let span = SpanCell {
            id: 1,
            start: 100,
            end: 300,
            x0: 100.0,
            x1: 300.0,
            style: Style {
                colour: Some(1),
                shape: Shape::Part,
            },
            text: AnnotationText::Literal("hello".into()),
            error: false,
        };
        plan.lanes[0].plan = Plan {
            rows: vec![vec![Cell::Span(span)], vec![]],
            ..Plan::default()
        };
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let size = Size::new(900.0, 500.0);
        // The decoder lane is 100..154; the annotation spans 100..300 pixels of the signal area.
        let over = Point::new(GUTTER + 150.0, 110.0);
        let said = view.hover_content(size, over, 0.0, 0.001);
        // Its text and nothing else: no length in time.
        assert_eq!(said, "hello");
        // Beside the annotation, and over a channel, it is the time.
        let beside = Point::new(GUTTER + 500.0, 110.0);
        let time = localizer.format_duration(0.001);
        assert_eq!(view.hover_content(size, beside, 0.0, 0.001), time);
        let channel = Point::new(GUTTER + 150.0, 60.0);
        assert_eq!(view.hover_content(size, channel, 0.0, 0.001), time);
    }

    #[test]
    fn dragging_a_border_sets_the_height_and_a_double_click_makes_it_automatic() {
        let (plan, _shell) = plan_with_channels();
        let border = Point::new(60.0, 100.0); // the border below lane 0 (72 high)
        let to = Point::new(60.0, 130.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(border), moved(to), release(to)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::SetChannelHeight { height: 102, .. })]
            ),
            "{published:?}"
        );
        // The height stops at the limit.
        let far = Point::new(60.0, 480.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(border), moved(far), release(far)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::SetChannelHeight { height: 240, .. })]
            ),
            "{published:?}"
        );
        // Two presses on the border: automatic.
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[
                press(border),
                release(border),
                press(border),
                release(border),
            ],
        );
        assert!(
            published
                .iter()
                .any(|m| matches!(m, Message::Run(Command::SetChannelHeight { height: 0, .. }))),
            "{published:?}"
        );
    }

    #[test]
    fn the_wheel_over_the_legend_scrolls_and_over_the_waveforms_it_zooms() {
        let (plan, _shell) = plan_with_channels();
        let wheel = |at: Point| {
            (
                canvas::Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 },
                }),
                at,
            )
        };
        // Everything fits, so there is nothing to scroll and nothing is published.
        let mut state = ViewState::default();
        let published = drive(&plan, &mut state, &[wheel(Point::new(50.0, 100.0))]);
        assert!(published.is_empty(), "{published:?}");
        assert!(state.scroll.abs() < f32::EPSILON);
        let published = drive(&plan, &mut state, &[wheel(Point::new(400.0, 100.0))]);
        assert!(
            matches!(published.as_slice(), [Message::Run(Command::Zoom { .. })]),
            "{published:?}"
        );
    }

    // ---- markers: placing, dragging (specs/015-markers-rework, user stories 1 and 2) ----------

    fn area() -> Rectangle {
        Rectangle::new(Point::ORIGIN, iced::Size::new(900.0, 500.0))
    }

    /// Sends one event to a view over `area()`, with the pointer at `at`.
    fn send_event(
        view: &SignalView<'_>,
        state: &mut ViewState,
        event: canvas::Event,
        at: Point,
    ) -> Option<(Option<Message>, iced::window::RedrawRequest)> {
        state.reported_width = area().width - GUTTER;
        view.update(state, &event, area(), mouse::Cursor::Available(at))
            .map(|action| {
                let (message, redraw, _) = action.into_inner();
                (message, redraw)
            })
    }

    fn button_down(button: mouse::Button) -> canvas::Event {
        canvas::Event::Mouse(mouse::Event::ButtonPressed(button))
    }

    fn pointer_moved(at: Point) -> canvas::Event {
        canvas::Event::Mouse(mouse::Event::CursorMoved { position: at })
    }

    fn placing(kind: Kind) -> Option<Placement> {
        Some(Placement {
            kind,
            first: None,
            colour: 0,
            number: 1,
        })
    }

    #[test]
    fn a_click_fixes_the_marker_while_one_is_being_placed() {
        let (plan, _shell) = plan_with_channels();
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let mut view = view_of(&plan, &cache, &localizer);
        view.placement = placing(Kind::Single);
        let mut state = ViewState::default();
        // The waveform area is 788 wide and the plan 788 columns: one column per pixel.
        let at = Point::new(GUTTER + 188.0, 60.0);
        let (message, _) =
            send_event(&view, &mut state, button_down(mouse::Button::Left), at).unwrap();
        let Some(Message::Run(Command::FixPlacement { pointer })) = message else {
            panic!("{message:?}");
        };
        assert!((pointer.x - 188.0).abs() < 0.01, "{}", pointer.x);
        assert_eq!(
            pointer.lane,
            Some(la_decoders::ChannelRef::Physical(plan.channels[0].channel)),
            "the lane under the pointer"
        );
        // Over the ruler there is no lane, and the click still fixes it.
        let (message, _) = send_event(
            &view,
            &mut state,
            button_down(mouse::Button::Left),
            Point::new(GUTTER + 5.0, 10.0),
        )
        .unwrap();
        let Some(Message::Run(Command::FixPlacement { pointer })) = message else {
            panic!("{message:?}");
        };
        assert_eq!(pointer.lane, None);
        // A click on the legend strip belongs to the legend, not to the placement.
        let message = send_event(
            &view,
            &mut state,
            button_down(mouse::Button::Left),
            Point::new(GUTTER - 50.0, 60.0),
        )
        .and_then(|(message, _)| message);
        assert!(!matches!(
            message,
            Some(Message::Run(Command::FixPlacement { .. }))
        ));
    }

    #[test]
    fn the_right_button_cancels_a_placement_and_means_nothing_otherwise() {
        let (plan, _shell) = plan_with_channels();
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let mut view = view_of(&plan, &cache, &localizer);
        let mut state = ViewState::default();
        let at = Point::new(GUTTER + 100.0, 60.0);
        assert!(send_event(&view, &mut state, button_down(mouse::Button::Right), at).is_none());
        view.placement = placing(Kind::Pair);
        let (message, _) =
            send_event(&view, &mut state, button_down(mouse::Button::Right), at).unwrap();
        assert!(matches!(
            message,
            Some(Message::Run(Command::CancelPlacement))
        ));
    }

    #[test]
    fn the_pointer_is_reported_to_the_application_while_placing() {
        let (plan, _shell) = plan_with_channels();
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let mut view = view_of(&plan, &cache, &localizer);
        view.placement = placing(Kind::Single);
        let mut state = ViewState::default();
        let at = Point::new(GUTTER + 300.0, 60.0);
        let (message, _) = send_event(&view, &mut state, pointer_moved(at), at).unwrap();
        let Some(Message::PlacementPointer(Some(pointer), _)) = message else {
            panic!("{message:?}");
        };
        assert!((pointer.x - 300.0).abs() < 0.01);
        assert_eq!(
            pointer.lane,
            Some(la_decoders::ChannelRef::Physical(plan.channels[0].channel))
        );
        // Over the legend there is no pointer for the signals; and leaving the view takes it away.
        let legend = Point::new(20.0, 60.0);
        let (message, _) = send_event(&view, &mut state, pointer_moved(legend), legend).unwrap();
        assert!(matches!(message, Some(Message::PlacementPointer(None, _))));
        let (message, _) = send_event(
            &view,
            &mut state,
            canvas::Event::Mouse(mouse::Event::CursorLeft),
            at,
        )
        .unwrap();
        assert!(matches!(message, Some(Message::PlacementPointer(None, _))));
        // Without a placement a move only asks for a redraw (the hover line).
        view.placement = None;
        let (message, redraw) = send_event(&view, &mut state, pointer_moved(at), at).unwrap();
        assert!(message.is_none());
        assert!(matches!(redraw, iced::window::RedrawRequest::NextFrame));
    }

    fn with_markers(plan: &FramePlan) -> FramePlan {
        let mut plan = plan.clone();
        plan.markers = vec![
            MarkerPlan {
                id: 1,
                name: "T1".into(),
                number: 1,
                colour: 0,
                comment: String::new(),
                selected: false,
                shape: PlanShape::Point { x: 200.0 },
            },
            MarkerPlan {
                id: 2,
                name: "P1".into(),
                number: 1,
                colour: 1,
                comment: String::new(),
                selected: false,
                shape: PlanShape::Interval {
                    start_x: 400.0,
                    end_x: 600.0,
                },
            },
        ];
        plan
    }

    #[test]
    fn a_press_on_a_marker_selects_it_and_a_drag_moves_that_end() {
        let (plan, _shell) = plan_with_channels();
        let plan = with_markers(&plan);
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let mut state = ViewState::default();
        // On the line of the single marker, a little below the ruler.
        let on_line = Point::new(GUTTER + 202.0, 60.0);
        let (message, _) =
            send_event(&view, &mut state, button_down(mouse::Button::Left), on_line).unwrap();
        assert!(matches!(
            message,
            Some(Message::Run(Command::SelectMarker(Some(1))))
        ));
        assert_eq!(state.drag_marker, Some((1, End::Point)));
        // Moving drags that end; the host decides where it lands.
        let to = Point::new(GUTTER + 250.0, 60.0);
        let (message, _) = send_event(&view, &mut state, pointer_moved(to), to).unwrap();
        let Some(Message::Run(Command::MoveMarkerEnd { id, end, pointer })) = message else {
            panic!("{message:?}");
        };
        assert_eq!((id, end), (1, End::Point));
        assert!((pointer.x - 250.0).abs() < 0.01);
        // The release ends the drag.
        let (message, _) = send_event(
            &view,
            &mut state,
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            to,
        )
        .unwrap();
        assert!(matches!(
            message,
            Some(Message::Run(Command::EndMarkerDrag))
        ));
        assert_eq!(state.drag_marker, None);
    }

    #[test]
    fn while_a_pair_is_made_a_press_on_another_single_marker_is_the_second_half() {
        let (plan, _shell) = plan_with_channels();
        let plan = with_markers(&plan);
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let mut view = view_of(&plan, &cache, &localizer);
        let on_single = Point::new(GUTTER + 202.0, 60.0);
        let on_pair = Point::new(GUTTER + 400.0, 60.0);
        // The first half is another marker: the press chooses this one and drags nothing.
        view.joining = Some(99);
        let mut state = ViewState::default();
        let (message, _) = send_event(
            &view,
            &mut state,
            button_down(mouse::Button::Left),
            on_single,
        )
        .unwrap();
        assert!(
            matches!(message, Some(Message::MarkerMenu(1))),
            "{message:?}"
        );
        assert_eq!(state.drag_marker, None);
        // A pair is not a half of a pair; the first marker is not its own other half.
        let (message, _) =
            send_event(&view, &mut state, button_down(mouse::Button::Left), on_pair).unwrap();
        assert!(message.is_none());
        assert_eq!(state.drag_marker, None);
        view.joining = Some(1);
        let (message, _) = send_event(
            &view,
            &mut state,
            button_down(mouse::Button::Left),
            on_single,
        )
        .unwrap();
        assert!(message.is_none());
        assert_eq!(state.drag_marker, None);
    }

    #[test]
    fn the_squares_of_a_pair_are_the_marks_of_its_start_and_its_end() {
        let (plan, _shell) = plan_with_channels();
        let plan = with_markers(&plan);
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let mut state = ViewState::default();
        // The square of the start is left of its line, in the ruler; that of the end, right of it.
        let start_square = Point::new(GUTTER + 400.0 - 6.0, AXIS_HEIGHT - 6.0);
        send_event(
            &view,
            &mut state,
            button_down(mouse::Button::Left),
            start_square,
        )
        .unwrap();
        assert_eq!(state.drag_marker, Some((2, End::Start)));
        let end_square = Point::new(GUTTER + 600.0 + 6.0, AXIS_HEIGHT - 6.0);
        send_event(
            &view,
            &mut state,
            button_down(mouse::Button::Left),
            end_square,
        )
        .unwrap();
        assert_eq!(state.drag_marker, Some((2, End::End)));
        // The wrong side of a line is not a mark.
        let wrong = Point::new(GUTTER + 400.0 + 8.0, AXIS_HEIGHT - 6.0);
        send_event(&view, &mut state, button_down(mouse::Button::Left), wrong).unwrap();
        assert_eq!(state.drag_marker, None);
    }

    #[test]
    fn after_a_pair_swapped_its_ends_the_drag_goes_on_with_the_role_the_host_gave() {
        let (plan, _shell) = plan_with_channels();
        let plan = with_markers(&plan);
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let mut view = view_of(&plan, &cache, &localizer);
        let mut state = ViewState::default();
        let end_line = Point::new(GUTTER + 600.0, 60.0);
        send_event(
            &view,
            &mut state,
            button_down(mouse::Button::Left),
            end_line,
        )
        .unwrap();
        assert_eq!(state.drag_marker, Some((2, End::End)));
        view.drag_end = Some((2, End::Start));
        let to = Point::new(GUTTER + 100.0, 60.0);
        let (message, _) = send_event(&view, &mut state, pointer_moved(to), to).unwrap();
        let Some(Message::Run(Command::MoveMarkerEnd { id, end, .. })) = message else {
            panic!("{message:?}");
        };
        assert_eq!((id, end), (2, End::Start));
    }

    #[test]
    fn a_press_away_from_the_markers_pans_the_view_as_before() {
        let (plan, _shell) = plan_with_channels();
        let plan = with_markers(&plan);
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let mut state = ViewState::default();
        let away = Point::new(GUTTER + 700.0, 60.0);
        let message = send_event(&view, &mut state, button_down(mouse::Button::Left), away)
            .and_then(|(message, _)| message);
        assert!(message.is_none());
        assert_eq!(state.drag_marker, None);
        assert!(state.drag_from.is_some());
    }

    /// The plan of four channels made one bus (their default labels share a prefix), shown as
    /// lines: the header is lane 0 (28..100), the lines lanes 1 to 4.
    fn plan_with_a_bus() -> (FramePlan, Shell) {
        let (_, mut shell) = plan_with_channels();
        let outcome = shell.apply(Command::MakeBus {
            from: la_host::BusFrom::Run(ChannelRef::Physical(0)),
        });
        assert!(matches!(outcome, la_host::Outcome::Done(_)), "{outcome:?}");
        let plan = shell.frame_plan(ViewSize {
            pixels: 788,
            scale: 1.0,
        });
        assert_eq!(plan.order().first(), Some(&LaneSlot::Bus(0)));
        (plan, shell)
    }

    #[test]
    fn a_bus_lane_has_the_arrows_of_its_lines_and_attracts_the_pointer() {
        let (mut plan, _shell) = plan_with_a_bus();
        plan.buses[0].edge_before = false;
        plan.buses[0].edge_after = true;
        let id = plan.buses[0].id;
        let (cache, localizer) = (Cache::new(), Localizer::new(la_i18n::Language::En));
        let view = view_of(&plan, &cache, &localizer);
        let layout = view.layout(500.0, 0.0);
        let right = view.edge_button(Point::new(890.0, 60.0), 900.0, &layout);
        assert_eq!(
            right.map(|(target, direction, _)| (target, direction)),
            Some((EdgeTarget::Bus(id), EdgeDirection::Next))
        );
        assert!(
            view.edge_button(Point::new(120.0, 60.0), 900.0, &layout)
                .is_none()
        );
        // Over the bus the pointer names the bus, over a line its channel.
        let pointer = view.host_pointer(Point::new(GUTTER + 100.0, 60.0), 900.0, &layout);
        assert_eq!((pointer.lane, pointer.bus), (None, Some(id)));
        let pointer = view.host_pointer(Point::new(GUTTER + 100.0, 120.0), 900.0, &layout);
        assert_eq!(pointer.bus, None);
        assert!(pointer.lane.is_some());
    }

    fn right_press(at: Point) -> (canvas::Event, Point) {
        (
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
            at,
        )
    }

    #[test]
    fn a_right_click_on_the_legend_opens_the_menu_of_that_lane() {
        let (plan, _shell) = plan_with_a_bus();
        let header = Point::new(60.0, 50.0);
        let published = drive(&plan, &mut ViewState::default(), &[right_press(header)]);
        assert!(
            matches!(published.as_slice(), [Message::LaneMenu(LaneSlot::Bus(0), at)] if *at == header),
            "{published:?}"
        );
        let line = Point::new(60.0, 120.0);
        let published = drive(&plan, &mut ViewState::default(), &[right_press(line)]);
        assert!(
            matches!(
                published.as_slice(),
                [Message::LaneMenu(LaneSlot::Channel(_), _)]
            ),
            "{published:?}"
        );
        // Over the waveforms it is not the menu of a lane.
        let waves = Point::new(GUTTER + 100.0, 120.0);
        let published = drive(&plan, &mut ViewState::default(), &[right_press(waves)]);
        assert!(published.is_empty(), "{published:?}");
    }

    #[test]
    fn the_arrow_folds_a_bus_and_its_bar_steps_its_colour() {
        let (plan, _shell) = plan_with_a_bus();
        let bus = plan.buses[0].clone();
        let arrow = Point::new(BAR_WIDTH + 8.0, 50.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(arrow), release(arrow)],
        );
        assert!(
            matches!(published.as_slice(), [Message::Run(Command::FoldBus { bus: id, folded: true })] if *id == bus.id),
            "{published:?}"
        );
        let bar = Point::new(3.0, 50.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(bar), release(bar)],
        );
        assert!(
            matches!(
                published.as_slice(),
                [Message::Run(Command::EditBus { edit: LaneEdit::Colour(c), .. })] if *c == next_colour(bus.colour)
            ),
            "{published:?}"
        );
    }

    #[test]
    fn a_line_of_a_bus_is_not_carried_and_the_header_carries_the_bus() {
        let (plan, _shell) = plan_with_a_bus();
        let line = Point::new(60.0, 120.0);
        let down = Point::new(60.0, 400.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(line), moved(down), release(down)],
        );
        assert!(
            !published
                .iter()
                .any(|m| matches!(m, Message::MoveLane { .. })),
            "{published:?}"
        );
        // The header carries its four lines: there is nowhere else to put them, so no move.
        let header = Point::new(60.0, 50.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(header), moved(down), release(down)],
        );
        assert!(published.is_empty(), "{published:?}");
    }

    #[test]
    fn a_value_is_written_whole_then_without_its_prefix_then_cut_then_left_out() {
        let shape = ValueShape {
            y_top: 0.0,
            y_bottom: 20.0,
            colour: Color::WHITE,
            digits: 2,
        };
        assert_eq!(shape.text(0xA5, 100.0).as_deref(), Some("0xA5"));
        assert_eq!(shape.text(0x5, 100.0).as_deref(), Some("0x05"));
        let digits = estimated_width("A5", NUMBER_SIZE + 1.0);
        assert_eq!(shape.text(0xA5, digits).as_deref(), Some("A5"));
        let cut = estimated_width("A\u{2026}", NUMBER_SIZE + 1.0);
        assert_eq!(shape.text(0xA5, cut).as_deref(), Some("A\u{2026}"));
        assert_eq!(shape.text(0xA5, 2.0), None);
        let wide = ValueShape { digits: 8, ..shape };
        assert_eq!(wide.text(0x1234, 500.0).as_deref(), Some("0x00001234"));
    }

    fn modifiers(modifiers: iced::keyboard::Modifiers) -> (canvas::Event, Point) {
        (
            canvas::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(modifiers)),
            Point::ORIGIN,
        )
    }

    #[test]
    fn shift_takes_a_range_and_ctrl_toggles_and_neither_renames() {
        let (plan, _shell) = plan_with_channels();
        let at = Point::new(60.0, 200.0); // lane 2 (172..244)
        let selected: BTreeSet<ChannelRef> =
            [ChannelRef::Physical(plan.channels[2].channel)].into();
        for (held, how) in [
            (iced::keyboard::Modifiers::SHIFT, SelectLaneHow::Range),
            (iced::keyboard::Modifiers::CTRL, SelectLaneHow::Toggle),
        ] {
            // Even on a selected lane, a click with Shift or Ctrl only selects.
            let published = drive_selected(
                &plan,
                &selected,
                &mut ViewState::default(),
                &[modifiers(held), press(at), release(at)],
            );
            assert!(
                matches!(
                    published.as_slice(),
                    [Message::Run(Command::SelectLane { lane: 2, how: h })] if *h == how
                ),
                "{published:?}"
            );
        }
    }

    #[test]
    fn a_click_on_the_name_of_a_bus_header_renames_the_bus() {
        let (plan, _shell) = plan_with_a_bus();
        let id = plan.buses[0].id;
        let name = Point::new(60.0, 50.0);
        let published = drive(
            &plan,
            &mut ViewState::default(),
            &[press(name), release(name)],
        );
        assert!(
            matches!(published.as_slice(), [Message::EditBusName(b, _)] if *b == id),
            "{published:?}"
        );
    }
}
