//! Commands a user interface sends to the host, and what comes back.
//!
//! Every user-visible action — a menu entry, a toolbar button, a shortcut, a mouse gesture — is
//! exactly one [`Command`] (contract `docs/host-api.md`).

use std::ops::BitOr;
use std::path::PathBuf;

use la_devices::{ChannelSet, DeviceAction, DeviceId, Pattern, Trigger};
use la_i18n::Language;

use la_decoders::setup::{Setup, Source, Value};

use crate::decoders::AnnotationRef;
use crate::devices::SignalProfile;
use crate::markers::{End, Kind, Pointer};
use crate::notices::NoticeId;
use crate::presentation::Colour;
use crate::settings::Theme;
use crate::window::ViewSize;

/// A change of the device configuration the user is editing.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigEdit {
    /// The enabled channels.
    Channels(ChannelSet),
    /// The sample rate in hertz.
    SampleRate(u64),
    /// The capture length in samples.
    Length(u64),
    /// The trigger, or none.
    Trigger(Option<Trigger>),
    /// The levels of a pattern trigger, or none.
    Pattern(Option<Pattern>),
    /// The samples to keep from before the trigger (part of the capture length).
    PreTrigger(u64),
    /// The number of bursts of one capture; `0` is a single capture.
    Bursts(u32),
    /// The seed of the virtual device, or none for a fresh one.
    Seed(Option<u64>),
    /// The signal profile of the virtual device.
    Profile(SignalProfile),
    /// Whether the virtual device is paced in real time (otherwise it runs as fast as it can).
    /// The application always uses real time; the switch is kept for tests, which need fast captures.
    Realtime(bool),
    /// Whether to start a finite capture although its worst-case storage cost exceeds the
    /// memory limit (the capture then ends cleanly if the limit is really reached).
    AcceptBudgetRisk(bool),
}

/// How much the view zooms: the new length is `length × numerator / denominator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomFactor {
    /// Numerator.
    pub numerator: u64,
    /// Denominator.
    pub denominator: u64,
}

/// What stays in place while zooming.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomAnchor {
    /// The sample under this pixel column (a pointer position).
    Column(u32),
    /// The centre of the view (keyboard and controls).
    Centre,
}

/// Direction of a zoom step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomDirection {
    /// Show less time.
    In,
    /// Show more time.
    Out,
}

/// A keyboard pan step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanStep {
    /// A tenth of the window towards the start.
    Left,
    /// A tenth of the window towards the end.
    Right,
    /// A whole window towards the start.
    PageLeft,
    /// A whole window towards the end.
    PageRight,
}

/// The user's answer to a question about unsaved data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Save first, then carry on.
    Save,
    /// Throw the unsaved data away and carry on.
    Discard,
    /// Do not carry on.
    Cancel,
}

impl Decision {
    /// The word the settings file keeps for a remembered answer.
    #[must_use]
    pub fn as_setting(self) -> &'static str {
        match self {
            Decision::Save => "save",
            Decision::Discard => "discard",
            Decision::Cancel => "cancel",
        }
    }

    /// The answer a settings word stands for; `None` for a word that is none of the three.
    #[must_use]
    pub fn from_setting(word: &str) -> Option<Self> {
        match word {
            "save" => Some(Decision::Save),
            "discard" => Some(Decision::Discard),
            "cancel" => Some(Decision::Cancel),
            _ => None,
        }
    }
}

/// Which part of the capture a cut or a trim keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropSide {
    /// The data to the left of a single marker is deleted.
    Left,
    /// The data to the right of a single marker is deleted.
    Right,
    /// Only the data between the ends of a pair marker is kept.
    Pair,
}

/// A cut or a trim of the capture that waits for the user to confirm it: the positions kept are
/// `start..end` of the `total` positions of the capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropPlan {
    /// What is kept.
    pub side: CropSide,
    /// The first position kept.
    pub start: u64,
    /// One past the last position kept.
    pub end: u64,
    /// The length of the capture as it is now.
    pub total: u64,
}

impl CropPlan {
    /// How many positions are kept.
    #[must_use]
    pub fn kept(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    /// How many positions are deleted.
    #[must_use]
    pub fn lost(&self) -> u64 {
        self.total.saturating_sub(self.kept())
    }
}

/// A command that waits for a [`Decision`] because unsaved data would be lost, or because the
/// user is asked to confirm it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guarded {
    /// A cut or a trim of the capture: asked to confirm, since it cannot be undone. The answer
    /// `Discard` is "delete", `Cancel` is "keep everything".
    Crop(CropPlan),
    /// Starting a new, empty capture.
    NewCapture,
    /// Starting a capture while one is on screen.
    StartCapture,
    /// Closing an unsaved tab (the one shown).
    CloseTab(u32),
    /// Saving onto this file, which another tab shows: that tab keeps its data without the file.
    /// The answer `Discard` is "replace", `Cancel` keeps the file.
    OverwriteOpenFile(PathBuf),
    /// Removing a decoder that other decoders are stacked on (they go with it).
    RemoveDecoder(u32),
    /// Closing found tabs that could not be kept for the next start. `Discard` closes anyway and
    /// loses them, `Cancel` goes back, `Save` shows the first of them and saves it.
    CloseFailed {
        /// The ids of those tabs.
        tabs: Vec<u32>,
    },
}

/// Which annotation `GoToAnnotation` moves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationTarget {
    /// The selected one.
    Selected,
    /// The next one by start, in the store of the selected annotation.
    Next,
    /// The previous one by start, in the store of the selected annotation.
    Previous,
}

/// How `Command::FillBus` chooses the lines after the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillBy {
    /// The channels that follow the first line in the channel picker's list, in order.
    Following,
    /// The channels whose identifiers share the first line's prefix and carry the next numbers
    /// (`D0`, `D1`, ...; case is ignored).
    Names,
}

/// Everything a user interface can ask of the host.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Lists the devices again.
    RefreshDevices,
    /// Selects a device.
    SelectDevice(DeviceId),
    /// Defines a chain of boards (or replaces the one of this name): 2 to 5 devices that can be chained and are
    /// listed now, none of them in another chain, with a shift in samples for each. Saved in the settings; the
    /// chain is a device of its own while all its boards are present.
    DefineChain {
        /// The name of the chain.
        name: String,
        /// The boards in order; the first is the master.
        boards: Vec<DeviceId>,
        /// For each board, how many samples to drop from the start of its data.
        shifts: Vec<u32>,
    },
    /// Removes the chain of this name (its boards stay as they are).
    RemoveChain(String),
    /// Asks the selected device to do something besides capturing (restart, restart into the bootloader).
    /// Only for an idle host and an action the device declares; the answer arrives later, and a failure is a
    /// notice.
    DeviceAction(DeviceAction),
    /// Edits the configuration of the selected device.
    EditConfig(ConfigEdit),
    /// Starts a capture with the validated configuration.
    StartCapture,
    /// Stops the running capture; everything captured so far is kept.
    StopCapture,
    /// Clears the capture and returns to idle.
    NewCapture,
    /// Tells the host the size of the signal area.
    SetViewSize(ViewSize),
    /// Zooms by a factor around an anchor.
    Zoom {
        /// The factor.
        factor: ZoomFactor,
        /// What stays in place.
        anchor: ZoomAnchor,
    },
    /// Zooms in or out by a factor of two around the centre.
    ZoomStep(ZoomDirection),
    /// Pans by pixels of the current zoom.
    Pan {
        /// Pixels; positive moves towards the end of the capture.
        pixels: i64,
    },
    /// Pans by a keyboard step.
    PanStep(PanStep),
    /// Drags the view: puts the window where it would be if it had started at `start` and been moved by `pixels`
    /// of the current zoom, rounded to the nearest sample. The total move since the press is given each time,
    /// so the sample that was under the pointer when the button went down stays under it (no error builds up,
    /// and at a zoom of less than a sample to a pixel the view still follows the pointer).
    PanFrom {
        /// The first visible sample when the button went down.
        start: u64,
        /// Pixels from the pointer's place at the press; positive moves towards the end of the capture.
        pixels: i64,
    },
    /// Shows the whole capture.
    FitAll,
    /// Moves the view to the start of the capture.
    GoToStart,
    /// Moves the view to the end of the capture.
    GoToEnd,
    /// Shows the samples from `start` to `end`.
    ZoomToRange {
        /// First sample.
        start: u64,
        /// End sample.
        end: u64,
    },
    /// Turns following the newest data on or off.
    SetFollowLatest(bool),
    /// Renames a channel.
    RenameChannel {
        /// The channel.
        channel: u8,
        /// The new name (sanitized by the host).
        name: String,
    },
    /// Changes the colour of a channel.
    SetChannelColour {
        /// The channel.
        channel: u8,
        /// The colour.
        colour: Colour,
    },
    /// Shows or hides a channel.
    SetChannelVisible {
        /// The channel.
        channel: u8,
        /// Whether it is shown.
        visible: bool,
    },
    /// Moves a channel in the display order.
    MoveChannel {
        /// Current position in the order.
        from: usize,
        /// New position in the order.
        to: usize,
    },
    /// Sets the height of the signal of a channel (0: automatic, otherwise 24 to 240 pixels).
    SetChannelHeight {
        /// The channel.
        channel: u8,
        /// The height in logical pixels.
        height: u16,
    },
    /// Sets the height of the lane of a decoder instance (0: automatic, otherwise 24 to 240 pixels).
    SetDecoderLaneHeight {
        /// The decoder instance.
        instance: u32,
        /// The height in logical pixels.
        height: u16,
    },
    /// Moves a lane among the lanes that are shown (the channels and the decoders, as the frame plan
    /// lists them in `FramePlan::order`): the lane at position `from` goes to position `to`, counted
    /// after it has been taken out. A channel changes its place in the order of the channels, a
    /// decoder its place among the lanes.
    MoveLane {
        /// Current position among the shown lanes.
        from: usize,
        /// New position among the shown lanes.
        to: usize,
    },
    /// Restores the default names, colours, order, heights and visibility.
    ResetPresentation,
    /// Chooses the view of the panel at the right edge (or hides it).
    SetSidePanel(crate::state::SidePanel),
    /// Sets the width of the panel at the right edge in logical pixels, kept within
    /// `settings::PANEL_WIDTH_RANGE`. Saved in the settings.
    SetPanelWidth(u32),
    /// Sets the width of the legend at the left of the signals in logical pixels, kept within
    /// `settings::LEGEND_WIDTH_RANGE`. Saved in the settings.
    SetLegendWidth(u32),
    /// Remembers the answer to the question about an unsaved capture (`Some(Save)` or
    /// `Some(Discard)`: the question is not asked again and the answer is applied) or goes back to
    /// asking (`None`). `Cancel` cannot be remembered and is ignored. Saved in the settings.
    SetUnsavedChoice(Option<Decision>),
    /// Scrolls to the next edge of a channel, or the next change of a bus, beyond the visible
    /// window, a quarter of the view from the side it came from; the zoom does not change.
    ScrollToEdge {
        /// The channel (of the capture, or a shown virtual channel) or the bus.
        target: EdgeTarget,
        /// The side to look on.
        direction: crate::state::EdgeDirection,
    },
    /// Makes a bus of channels named alike (`specs/028-channel-buses`), shown as its lines,
    /// unfolded, in the colour of its bit 0; its lines move together after its bit 0, and the
    /// lane selection is cleared. Refused with the reason of the rule of names and the channel it
    /// failed on.
    MakeBus {
        /// The channels it is made of.
        from: BusFrom,
    },
    /// Removes a bus; its lines stay where they are, as separate lanes. An unknown id is ignored.
    UngroupBus(u32),
    /// Renames a bus (sanitized; empty gives the default name back). Refused for a name with a
    /// dot, or one a channel or another bus has.
    RenameBus {
        /// The bus.
        bus: u32,
        /// The new name.
        name: String,
    },
    /// Shows a bus as its lines or as one lane with its value.
    SetBusMode {
        /// The bus.
        bus: u32,
        /// How it is shown.
        mode: crate::buses::BusMode,
    },
    /// Folds or unfolds the lines of a bus shown as lines.
    FoldBus {
        /// The bus.
        bus: u32,
        /// Only its header is shown.
        folded: bool,
    },
    /// Recolours a bus or sets the height of its lane. A rename is [`Command::RenameBus`]; hiding
    /// is ignored, a bus is not hidden.
    EditBus {
        /// The bus.
        bus: u32,
        /// What changes.
        edit: crate::presentation::LaneEdit,
    },
    /// Changes the selection of lanes a bus can be made from. Ignored for a lane that is not a
    /// channel lane or a shown virtual lane.
    SelectLane {
        /// The position of the lane among the shown lanes (`FramePlan::order()`).
        lane: usize,
        /// How the selection changes.
        how: SelectLaneHow,
    },
    /// Empties the selection of lanes.
    ClearLaneSelection,
    /// Fills a bus role of an instance from a bus, bit 0 to line 0: a missing line of the bus
    /// gives `Constant(false)`, the lines past the bus are cleared, and a bus wider than the role
    /// fills it up to its last line (with a notice). Refused as `SetDecoderChannel`; ignored for a
    /// role that is not a bus.
    AssignBus {
        /// The instance.
        id: u32,
        /// The prefix of the bus role (`d`).
        prefix: String,
        /// The bus.
        bus: u32,
    },
    /// Removes a file from the list of recent files.
    RemoveRecentFile(PathBuf),
    /// Empties the list of recent files.
    ClearRecentFiles,
    /// Starts placing a marker of a kind with the mouse; nothing is added until a click fixes it
    /// (`FixPlacement`). The same kind again cancels the placement, the other kind switches to it.
    BeginPlacement(Kind),
    /// Ends the placement under way and adds nothing.
    CancelPlacement,
    /// A click while placing: fixes the marker (for a pair, its next half) where the pointer is.
    FixPlacement {
        /// Where the pointer is over the signal area.
        pointer: Pointer,
    },
    /// Moves one end of a marker (a drag); snaps like a placement.
    MoveMarkerEnd {
        /// The marker.
        id: u32,
        /// Which end.
        end: End,
        /// Where the pointer is over the signal area.
        pointer: Pointer,
    },
    /// The button of a drag was released: puts back the view an automatic zoom replaced.
    EndMarkerDrag,
    /// One frame of the automatic zoom of a crowded snapping zone; the window it replaces is
    /// remembered and put back when the marker is fixed or the placement ends.
    PlacementZoomTo {
        /// First visible sample.
        start: u64,
        /// Number of visible samples.
        length: u64,
    },
    /// Sets the colour of a marker (an index below `MARKER_COLOURS`).
    SetMarkerColour {
        /// The marker.
        id: u32,
        /// The colour.
        colour: u8,
    },
    /// Sets the comment of a marker (sanitized and shortened by the host).
    SetMarkerComment {
        /// The marker.
        id: u32,
        /// The comment.
        comment: String,
    },
    /// Selects a marker, or none.
    SelectMarker(Option<u32>),
    /// Makes the position of a single marker the origin of time (time counts from it).
    SetTimeOrigin(u32),
    /// Puts the origin of time back to the start of the capture.
    ResetTimeOrigin,
    /// Deletes the data to the left of a single marker (after the user confirms).
    CutLeft(u32),
    /// Deletes the data to the right of a single marker (after the user confirms).
    CutRight(u32),
    /// Keeps only the data between the ends of a pair marker (after the user confirms).
    TrimToPair(u32),
    /// Moves the view so that a marker is at its centre; the zoom does not change.
    ScrollToMarker(u32),
    /// Sets the zoom and the position so that a pair fills the view with room for its marks.
    FitToPair(u32),
    /// Replaces a pair marker by two single markers at its ends.
    SplitPair(u32),
    /// Replaces two single markers by one pair marker between them.
    MakePair {
        /// One single marker.
        first: u32,
        /// The other single marker.
        second: u32,
    },
    /// Removes one marker.
    RemoveMarker(u32),
    /// Removes every marker.
    RemoveAllMarkers,
    /// Turns snapping of markers to transitions on or off.
    SetSnap(bool),
    /// Adds an instance of a registered decoder with default options and no channels yet.
    AddDecoder {
        /// The decoder id.
        decoder: String,
    },
    /// Replaces the setup of an instance in one step (validated as a whole).
    ConfigureDecoder {
        /// The instance.
        id: u32,
        /// The new setup.
        setup: Setup,
    },
    /// Assigns a channel (physical, constant or virtual) to a signal role or bus line of an
    /// instance, or none.
    SetDecoderChannel {
        /// The instance.
        id: u32,
        /// The signal role or bus line (`d3`).
        role: String,
        /// The channel, or none.
        channel: Option<la_decoders::ChannelRef>,
    },
    /// Fills a bus of an instance from its first line (FR-028). The lines after the first are
    /// replaced; filling stops at the most lines of the bus or at the first channel missing.
    FillBus {
        /// The instance.
        id: u32,
        /// The prefix of the bus (`d`).
        prefix: String,
        /// Which channels follow the first line.
        by: FillBy,
    },
    /// Sets one option of an instance.
    SetDecoderOption {
        /// The instance.
        id: u32,
        /// The option.
        option: String,
        /// The value.
        value: Value,
    },
    /// Renames a free input of an instance (decoder API 2.2, `specs/030-logic-expressions`): its roles
    /// `{from}.{n}` become `{to}.{n}` and its texts name it `to`, in one change. Refused like a text with issues,
    /// or with `decoder.input_in_use` for a name another input or an output has.
    RenameDecoderInput {
        /// The instance.
        id: u32,
        /// The name of the input.
        from: String,
        /// Its new name.
        to: String,
    },
    /// Removes a free input of an instance: its roles are cleared. Refused with `decoder.input_in_use` while a
    /// text names it.
    RemoveDecoderInput {
        /// The instance.
        id: u32,
        /// The name of the input.
        name: String,
    },
    /// Renames an instance (sanitized, at most 64 characters).
    RenameDecoder {
        /// The instance.
        id: u32,
        /// The new name.
        name: String,
    },
    /// Shows or hides the lane and overlays of an instance.
    ShowDecoderLane {
        /// The instance.
        id: u32,
        /// Whether they are shown.
        visible: bool,
    },
    /// Shows virtual channel `channel` of an instance as a lane, right under the instance's lane
    /// after its other shown channels, or removes that lane (spec 027, research R15).
    ShowVirtualChannel {
        /// The instance.
        id: u32,
        /// The index of the channel in the decoder's `virtual_channels`.
        channel: u8,
        /// Whether the lane is shown (`false` removes it).
        shown: bool,
    },
    /// Enters pick mode: the role `role` (a signal role or a bus line, `d3`) of instance `id` takes
    /// the channel of the next lane picked with [`Command::PickLane`]. Ignored for an unknown
    /// instance or role.
    BeginChannelPick {
        /// The instance.
        id: u32,
        /// The role.
        role: String,
    },
    /// In pick mode: assigns the channel of the lane at `LaneSlot` (as `FramePlan::order` gives
    /// it) to the waiting role, and leaves pick mode. A decoder's lane is refused
    /// (`decoder.pick_not_a_channel`), as is a channel the role cannot take; pick mode then stays.
    PickLane(crate::plan::LaneSlot),
    /// Leaves pick mode.
    CancelChannelPick,
    /// Renames, recolours, hides, shows or sets the height of the lane of a virtual channel.
    EditVirtualLane {
        /// The channel of the lane.
        channel: la_decoders::ChannelRef,
        /// What changes.
        edit: crate::presentation::LaneEdit,
    },
    /// Removes an instance and its results (asks first when other instances read from it).
    RemoveDecoder(u32),
    /// Makes the capture or another instance the input of an instance.
    StackDecoder {
        /// The instance.
        id: u32,
        /// Where it reads from.
        source: Source,
    },
    /// Sets, or clears with `None`, the instance that one input of a decoder with several item inputs reads.
    SetDecoderInput {
        /// The instance.
        id: u32,
        /// The input role (`tx`, `rx`).
        role: String,
        /// The instance it reads, or none.
        source: Option<u32>,
    },
    /// Starts a new pass of an instance that is not running.
    RunDecoder(u32),
    /// Stops the running pass of an instance within a second, keeping its results (incomplete).
    CancelDecoder(u32),
    /// Sets the memory limit of decoder results in bytes (for passes that start afterwards).
    SetDecoderMemoryLimit(u64),
    /// Chooses whether the results of the decoders are saved with the session.
    SetSaveDecoderResults(bool),
    /// Shows or hides the dots that mark the places where the signals were measured; remembered.
    SetShowSampleMarks(bool),
    /// Selects an annotation.
    SelectAnnotation {
        /// The instance.
        instance: u32,
        /// The annotation.
        annotation: AnnotationRef,
    },
    /// Moves the view to the selected, next or previous annotation.
    GoToAnnotation(AnnotationTarget),
    /// Clears the annotation selection.
    ClearAnnotationSelection,
    /// Saves to the current path.
    SaveSession,
    /// Saves to a new path.
    SaveSessionAs(PathBuf),
    /// Opens a session file.
    OpenSession(PathBuf),
    /// Queues files handed in from outside (the command line, the file association): each is
    /// opened as `OpenSession` in a tab of its own, in order, whenever tabs can be switched. A
    /// relative path is dropped. Never rejected while something runs: the queue waits.
    OpenFiles(Vec<PathBuf>),
    /// Tells the user which arguments of the command line were not understood (a warning).
    ReportUnknownArguments(Vec<String>),
    /// Cancels a running save or load.
    CancelOperation,
    /// Answers a question about unsaved data.
    Decide(Decision),
    /// Chooses the language.
    SetLanguage(Language),
    /// Chooses the theme.
    SetTheme(Theme),
    /// Sets the interface scale in percent.
    SetUiScale(u16),
    /// Sets the memory limit of captures in bytes.
    SetMemoryLimit(u64),
    /// Remembers where the window is (written to the settings file when the application
    /// saves its settings, not on every move).
    SetWindowGeometry(crate::settings::WindowGeometry),
    /// Removes one notice.
    DismissNotice(NoticeId),
    /// Removes every notice.
    DismissAllNotices,
    /// Keeps the capture of the Capture tab in a new tab right after it (the `>>` button); the
    /// Capture tab becomes empty and stays shown.
    KeepCapture,
    /// Shows the tab with this id.
    ShowTab(u32),
    /// Shows the next tab (after the last, the first).
    NextTab,
    /// Shows the previous tab (before the first, the last).
    PreviousTab,
    /// Copies the channel settings (names, colours, visibility, heights and order, matched by the
    /// analyzer input), the decoders (which replace those of the target), or both, from one tab to
    /// another; the target is shown (read first when its capture is not in memory) and becomes
    /// unsaved. Markers, view and samples do not change.
    CopyToTab {
        /// The tab copied from.
        from: u32,
        /// The tab copied to.
        to: u32,
        /// What is copied.
        what: crate::tabs::CopyWhat,
    },
    /// Closes the tab with this id (not the Capture tab); an unsaved one is shown and asked about
    /// first. When the shown tab closes, its left neighbour is shown.
    CloseTab(u32),
    /// The window close button: closes without asking (`Quit` does the same). A running capture
    /// is stopped and kept, the unsaved tabs are kept for the next start; `closing_done` and
    /// `Changes::QUIT` follow when everything is written.
    RequestClose,
    /// Quits the application; the same as `RequestClose`.
    Quit,
    /// Provokes a panic inside the command executor (tests and failure checks only).
    #[cfg(feature = "test-support")]
    TestPanic,
    /// Fails with an error of this code (tests and failure checks only).
    #[cfg(feature = "test-support")]
    TestError(&'static str),
}

/// What `ScrollToEdge` follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeTarget {
    /// A channel: of the capture, or a shown virtual channel.
    Channel(la_decoders::ChannelRef),
    /// A bus, by id: the nearest change of any of its lines.
    Bus(u32),
}

/// The channels `MakeBus` makes a bus of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusFrom {
    /// The longest unbroken run of numbers of the channel's prefix that holds the channel.
    Run(la_decoders::ChannelRef),
    /// The selected lanes.
    Selection,
}

/// How `SelectLane` changes the selection of lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectLaneHow {
    /// The lane alone; it becomes the anchor.
    Replace,
    /// Adds or removes the lane; it becomes the anchor.
    Toggle,
    /// The channel lanes from the anchor to the lane; the anchor stays.
    Range,
}

/// The reason of an ignored save: the capture has no file yet, so a path is needed (the user
/// interface then asks for one and sends `SaveSessionAs`).
pub const NEEDS_PATH: &str = "needs_path";

impl Command {
    /// Whether the command must wait while a save or load runs: it would change what is being
    /// saved or replace what is being loaded.
    #[must_use]
    pub fn waits_for_operation(&self) -> bool {
        matches!(
            self,
            Command::StartCapture
                | Command::NewCapture
                | Command::KeepCapture
                | Command::ShowTab(_)
                | Command::NextTab
                | Command::PreviousTab
                | Command::CloseTab(_)
                | Command::CopyToTab { .. }
                | Command::SaveSession
                | Command::SaveSessionAs(_)
                | Command::OpenSession(_)
                | Command::RenameChannel { .. }
                | Command::SetChannelColour { .. }
                | Command::SetChannelVisible { .. }
                | Command::MoveChannel { .. }
                | Command::SetChannelHeight { .. }
                | Command::SetDecoderLaneHeight { .. }
                | Command::MoveLane { .. }
                | Command::ResetPresentation
                | Command::BeginPlacement(_)
                | Command::FixPlacement { .. }
                | Command::MoveMarkerEnd { .. }
                | Command::SetMarkerColour { .. }
                | Command::SetMarkerComment { .. }
                | Command::SetTimeOrigin(_)
                | Command::ResetTimeOrigin
                | Command::CutLeft(_)
                | Command::CutRight(_)
                | Command::TrimToPair(_)
                | Command::SplitPair(_)
                | Command::MakePair { .. }
                | Command::RemoveMarker(_)
                | Command::RemoveAllMarkers
                | Command::AddDecoder { .. }
                | Command::ConfigureDecoder { .. }
                | Command::SetDecoderChannel { .. }
                | Command::FillBus { .. }
                | Command::SetDecoderOption { .. }
                | Command::RenameDecoderInput { .. }
                | Command::RemoveDecoderInput { .. }
                | Command::RenameDecoder { .. }
                | Command::ShowDecoderLane { .. }
                | Command::ShowVirtualChannel { .. }
                | Command::EditVirtualLane { .. }
                | Command::PickLane(_)
                | Command::MakeBus { .. }
                | Command::UngroupBus(_)
                | Command::RenameBus { .. }
                | Command::SetBusMode { .. }
                | Command::FoldBus { .. }
                | Command::EditBus { .. }
                | Command::AssignBus { .. }
                | Command::RemoveDecoder(_)
                | Command::StackDecoder { .. }
                | Command::SetDecoderInput { .. }
                | Command::RunDecoder(_)
                | Command::Decide(Decision::Save | Decision::Discard)
        )
    }

    /// A short stable name for the log (never contains user text).
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Command::RefreshDevices => "refresh_devices",
            Command::SelectDevice(_) => "select_device",
            Command::DeviceAction(_) => "device_action",
            Command::DefineChain { .. } => "define_chain",
            Command::RemoveChain(_) => "remove_chain",
            Command::EditConfig(_) => "edit_config",
            Command::StartCapture => "start_capture",
            Command::StopCapture => "stop_capture",
            Command::NewCapture => "new_capture",
            Command::SetViewSize(_) => "set_view_size",
            Command::Zoom { .. } => "zoom",
            Command::ZoomStep(_) => "zoom_step",
            Command::Pan { .. } => "pan",
            Command::PanStep(_) => "pan_step",
            Command::PanFrom { .. } => "pan_from",
            Command::FitAll => "fit_all",
            Command::GoToStart => "go_to_start",
            Command::GoToEnd => "go_to_end",
            Command::ZoomToRange { .. } => "zoom_to_range",
            Command::SetFollowLatest(_) => "set_follow_latest",
            Command::RenameChannel { .. } => "rename_channel",
            Command::SetChannelColour { .. } => "set_channel_colour",
            Command::SetChannelVisible { .. } => "set_channel_visible",
            Command::MoveChannel { .. } => "move_channel",
            Command::ResetPresentation => "reset_presentation",
            Command::SetChannelHeight { .. } => "set_channel_height",
            Command::SetDecoderLaneHeight { .. } => "set_decoder_lane_height",
            Command::MoveLane { .. } => "move_lane",
            Command::SetSidePanel(_) => "set_side_panel",
            Command::SetUnsavedChoice(_) => "set_unsaved_choice",
            Command::SetPanelWidth(_) => "set_panel_width",
            Command::SetLegendWidth(_) => "set_legend_width",
            Command::ScrollToEdge { .. } => "scroll_to_edge",
            Command::MakeBus { .. } => "make_bus",
            Command::UngroupBus(_) => "ungroup_bus",
            Command::RenameBus { .. } => "rename_bus",
            Command::SetBusMode { .. } => "set_bus_mode",
            Command::FoldBus { .. } => "fold_bus",
            Command::EditBus { .. } => "edit_bus",
            Command::SelectLane { .. } => "select_lane",
            Command::ClearLaneSelection => "clear_lane_selection",
            Command::AssignBus { .. } => "assign_bus",
            Command::RemoveRecentFile(_) => "remove_recent_file",
            Command::ClearRecentFiles => "clear_recent_files",
            Command::BeginPlacement(_) => "begin_placement",
            Command::CancelPlacement => "cancel_placement",
            Command::FixPlacement { .. } => "fix_placement",
            Command::MoveMarkerEnd { .. } => "move_marker_end",
            Command::EndMarkerDrag => "end_marker_drag",
            Command::PlacementZoomTo { .. } => "placement_zoom_to",
            Command::SetMarkerColour { .. } => "set_marker_colour",
            Command::SetMarkerComment { .. } => "set_marker_comment",
            Command::SelectMarker(_) => "select_marker",
            Command::SetTimeOrigin(_) => "set_time_origin",
            Command::ResetTimeOrigin => "reset_time_origin",
            Command::CutLeft(_) => "cut_left",
            Command::CutRight(_) => "cut_right",
            Command::TrimToPair(_) => "trim_to_pair",
            Command::ScrollToMarker(_) => "scroll_to_marker",
            Command::FitToPair(_) => "fit_to_pair",
            Command::SplitPair(_) => "split_pair",
            Command::MakePair { .. } => "make_pair",
            Command::RemoveMarker(_) => "remove_marker",
            Command::RemoveAllMarkers => "remove_all_markers",
            Command::SetSnap(_) => "set_snap",
            Command::AddDecoder { .. } => "add_decoder",
            Command::ConfigureDecoder { .. } => "configure_decoder",
            Command::SetDecoderChannel { .. } => "set_decoder_channel",
            Command::FillBus { .. } => "fill_bus",
            Command::SetDecoderOption { .. } => "set_decoder_option",
            Command::RenameDecoderInput { .. } => "rename_decoder_input",
            Command::RemoveDecoderInput { .. } => "remove_decoder_input",
            Command::RenameDecoder { .. } => "rename_decoder",
            Command::ShowDecoderLane { .. } => "show_decoder_lane",
            Command::ShowVirtualChannel { .. } => "show_virtual_channel",
            Command::EditVirtualLane { .. } => "edit_virtual_lane",
            Command::BeginChannelPick { .. } => "begin_channel_pick",
            Command::PickLane(_) => "pick_lane",
            Command::CancelChannelPick => "cancel_channel_pick",
            Command::RemoveDecoder(_) => "remove_decoder",
            Command::StackDecoder { .. } => "stack_decoder",
            Command::SetDecoderInput { .. } => "set_decoder_input",
            Command::RunDecoder(_) => "run_decoder",
            Command::CancelDecoder(_) => "cancel_decoder",
            Command::SetDecoderMemoryLimit(_) => "set_decoder_memory_limit",
            Command::SetSaveDecoderResults(_) => "set_save_decoder_results",
            Command::SetShowSampleMarks(_) => "set_show_sample_marks",
            Command::SelectAnnotation { .. } => "select_annotation",
            Command::GoToAnnotation(_) => "go_to_annotation",
            Command::ClearAnnotationSelection => "clear_annotation_selection",
            Command::SaveSession => "save_session",
            Command::SaveSessionAs(_) => "save_session_as",
            Command::OpenSession(_) => "open_session",
            Command::OpenFiles(_) => "open_files",
            Command::ReportUnknownArguments(_) => "report_unknown_arguments",
            Command::CancelOperation => "cancel_operation",
            Command::Decide(_) => "decide",
            Command::SetLanguage(_) => "set_language",
            Command::SetTheme(_) => "set_theme",
            Command::SetUiScale(_) => "set_ui_scale",
            Command::SetMemoryLimit(_) => "set_memory_limit",
            Command::SetWindowGeometry(_) => "set_window_geometry",
            Command::DismissNotice(_) => "dismiss_notice",
            Command::DismissAllNotices => "dismiss_all_notices",
            Command::KeepCapture => "keep_capture",
            Command::ShowTab(_) => "show_tab",
            Command::NextTab => "next_tab",
            Command::PreviousTab => "previous_tab",
            Command::CloseTab(_) => "close_tab",
            Command::CopyToTab { .. } => "copy_to_tab",
            Command::RequestClose => "request_close",
            Command::Quit => "quit",
            #[cfg(feature = "test-support")]
            Command::TestPanic => "test_panic",
            #[cfg(feature = "test-support")]
            Command::TestError(_) => "test_error",
        }
    }
}

/// The parts of the state a command or a poll changed; a shell redraws only those.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Changes(u32);

impl Changes {
    /// Nothing changed.
    pub const NONE: Changes = Changes(0);
    /// The device list or the selection.
    pub const DEVICES: Changes = Changes(1 << 0);
    /// The device configuration draft or its problems.
    pub const CONFIG: Changes = Changes(1 << 1);
    /// The capture shown.
    pub const CAPTURE: Changes = Changes(1 << 2);
    /// Progress of a capture, save or load.
    pub const PROGRESS: Changes = Changes(1 << 3);
    /// The visible window.
    pub const WINDOW: Changes = Changes(1 << 4);
    /// Channel names, colours, order or visibility.
    pub const PRESENTATION: Changes = Changes(1 << 5);
    /// The markers.
    pub const MARKERS: Changes = Changes(1 << 6);
    /// The notices.
    pub const NOTICES: Changes = Changes(1 << 7);
    /// The settings.
    pub const SETTINGS: Changes = Changes(1 << 8);
    /// What the application is busy with.
    pub const ACTIVITY: Changes = Changes(1 << 9);
    /// A question about unsaved data appeared or was answered.
    pub const DECISION: Changes = Changes(1 << 10);
    /// The language.
    pub const LANGUAGE: Changes = Changes(1 << 11);
    /// The theme or the interface scale.
    pub const THEME: Changes = Changes(1 << 12);
    /// The application should close.
    pub const QUIT: Changes = Changes(1 << 13);
    /// Decoder instances, their state, results or the annotation selection.
    pub const DECODERS: Changes = Changes(1 << 14);
    /// The tab row: tabs added, removed, shown, renamed or marked.
    pub const TABS: Changes = Changes(1 << 15);

    /// Whether nothing changed.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether every part of `other` is in `self`.
    #[must_use]
    pub fn contains(self, other: Changes) -> bool {
        self.0 & other.0 == other.0
    }

    /// Adds the parts of `other`.
    pub fn insert(&mut self, other: Changes) {
        self.0 |= other.0;
    }
}

impl BitOr for Changes {
    type Output = Changes;

    fn bitor(self, rhs: Changes) -> Changes {
        Changes(self.0 | rhs.0)
    }
}

/// What happened to a command.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The command ran; these parts of the state changed.
    Done(Changes),
    /// Unsaved data would be lost: the command waits for a [`Decision`].
    NeedsDecision(Guarded),
    /// The command is not valid in the current state; nothing changed.
    Ignored(&'static str),
    /// The command failed; the notice says why.
    Failed(NoticeId),
}

/// How often the shell should call `poll`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    /// Something runs: about every 50 ms.
    Fast,
    /// Nothing runs: about twice a second (device hot-plug).
    Slow,
}
