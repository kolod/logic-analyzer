//! Tabs: several captures in one window (feature 026, `specs/026-capture-tabs/research.md` R1).
//!
//! The shown tab's data stay in [`State`] where every command already reads them; the other tabs
//! are parked in the [`TabStrip`] as [`Document`]s. Showing a tab swaps the two (no sample data is
//! copied: snapshots are shared).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::capture::{CaptureView, ProgressView};
use crate::command::Changes;
use crate::command::Guarded;
use crate::decoders::{InstanceView, Refusal, Selection};
use crate::error;
use crate::markers::{End, Markers, Placement, SavedView};
use crate::plan::FramePlan;
use crate::presentation::Presentation;
use crate::sessions::LoadTarget;
use crate::shell::window_limits;
use crate::shell::{Executed, Reject, Shell, plan_pixels, sync_presentation};
use crate::state::Activity;
use crate::state::{State, Unsaved};
use crate::window::ViewWindow;

/// What a tab is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabKind {
    /// The first tab: every new capture goes into it.
    Capture,
    /// A capture kept with `>>` or a file opened in its own tab.
    Kept,
}

/// One tab as the user interface shows it (`docs/host-api.md`, tabs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabView {
    /// Unique within the strip; never reused while the program runs.
    pub id: u32,
    /// The Capture tab or another.
    pub kind: TabKind,
    /// The short label (localized).
    pub label: String,
    /// The longer text of the tooltip (the file's full path, or the capture's settings).
    pub tooltip: String,
    /// Whether the tab holds changes that are not saved.
    pub unsaved: bool,
    /// Whether its capture is in memory.
    pub resident: bool,
    /// Whether its capture is being loaded.
    pub loading: bool,
}

/// What `CopyToTab` copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyWhat {
    /// The decoders: they replace those of the target.
    Decoders,
    /// Names, colours, visibility, heights and order of the channels, matched by input number.
    ChannelSettings,
    /// Both.
    All,
}

/// What a copy takes from its source tab.
#[derive(Debug, Clone)]
pub(crate) struct CopySource {
    pub(crate) to: u32,
    what: CopyWhat,
    presentation: Presentation,
    /// The channels the source capture recorded, if it is in memory.
    recorded: Option<la_devices::ChannelSet>,
    instances: Vec<InstanceView>,
}

/// The per-tab part of the state of one tab that is not shown.
#[derive(Debug, Clone)]
pub(crate) struct Document {
    pub(crate) id: u32,
    pub(crate) kind: TabKind,
    pub(crate) unsaved: Unsaved,
    pub(crate) window: ViewWindow,
    pub(crate) auto_fit: bool,
    pub(crate) capture: Option<CaptureView>,
    pub(crate) progress: Option<ProgressView>,
    pub(crate) presentation: Presentation,
    pub(crate) markers: Markers,
    pub(crate) placement: Option<Placement>,
    pub(crate) snap_zoom: Option<SavedView>,
    pub(crate) drag: Option<(u32, End)>,
    pub(crate) session_path: Option<PathBuf>,
    pub(crate) session_extras: Vec<la_session::Section>,
    pub(crate) instances: Vec<InstanceView>,
    pub(crate) refusal: Option<Refusal>,
    pub(crate) selection: Option<Selection>,
    pub(crate) next_id: u32,
    pub(crate) next_ordinals: BTreeMap<String, u32>,
    pub(crate) kept: Vec<crate::decoder_sessions::Kept>,
    /// Its temporary file, once written (`research.md` R3, R4).
    pub(crate) temp_path: Option<PathBuf>,
    /// Whether the capture is in memory.
    pub(crate) resident: bool,
    /// The label kept while the capture is not in memory.
    pub(crate) label: Option<String>,
    /// Writing its temporary file failed; not tried again until a tab is shown.
    pub(crate) unload_failed: bool,
    /// The frame it showed when it was hidden, ready to draw: shown at once when it is shown again
    /// while its capture is read back.
    pub(crate) frame: Option<Arc<FramePlan>>,
}

impl Document {
    /// An empty tab.
    pub(crate) fn empty(id: u32, kind: TabKind, view_pixels: u32) -> Self {
        Document {
            id,
            kind,
            unsaved: Unsaved::Clean,
            window: ViewWindow::fit_all(&window_limits(0, view_pixels)),
            auto_fit: true,
            capture: None,
            progress: None,
            presentation: Presentation::default(),
            markers: Markers::new(),
            placement: None,
            snap_zoom: None,
            drag: None,
            session_path: None,
            session_extras: Vec::new(),
            instances: Vec::new(),
            refusal: None,
            selection: None,
            next_id: 0,
            next_ordinals: BTreeMap::new(),
            kept: Vec::new(),
            temp_path: None,
            resident: true,
            label: None,
            unload_failed: false,
            frame: None,
        }
    }

    /// Whether data would be lost by discarding it.
    pub(crate) fn is_unsaved(&self) -> bool {
        self.unsaved != Unsaved::Clean
    }
}

/// The tabs of the window, in order (`data-model.md`).
#[derive(Debug, Clone)]
pub(crate) struct TabStrip {
    /// The ids, the Capture tab first.
    pub(crate) order: Vec<u32>,
    /// The id whose data are in `State`.
    pub(crate) shown: u32,
    /// Most recently shown first.
    pub(crate) recent: Vec<u32>,
    /// Every tab except the shown one.
    pub(crate) parked: BTreeMap<u32, Document>,
    /// What the shown tab is, besides the fields that stay in `State`.
    pub(crate) shown_kind: TabKind,
    /// The temporary file of the shown tab.
    pub(crate) shown_temp: Option<PathBuf>,
    pub(crate) next_id: u32,
    /// The number of each kept tab that has had no file ("Untitled 2"); it stays with the tab.
    pub(crate) untitled: BTreeMap<u32, u32>,
    /// Whether the capture of the shown tab is in memory (`false` while it is read back).
    pub(crate) shown_resident: bool,
    /// While the shown tab is read back: its label, kept from when it was not in memory.
    pub(crate) shown_label: Option<String>,
    /// While the shown tab is read back: the frame it showed last, drawn until its capture is in.
    pub(crate) shown_frame: Option<Arc<FramePlan>>,
}

impl Default for TabStrip {
    fn default() -> Self {
        Self::new()
    }
}

impl TabStrip {
    /// One tab: the empty Capture tab, shown.
    pub(crate) fn new() -> Self {
        TabStrip {
            order: vec![0],
            shown: 0,
            recent: vec![0],
            parked: BTreeMap::new(),
            shown_kind: TabKind::Capture,
            shown_temp: None,
            next_id: 1,
            untitled: BTreeMap::new(),
            shown_resident: true,
            shown_label: None,
            shown_frame: None,
        }
    }

    /// The shown tab's capture is in memory: what stood in for it is let go.
    pub(crate) fn shown_is_resident(&mut self) {
        self.shown_resident = true;
        self.shown_label = None;
        self.shown_frame = None;
    }

    /// The id of the Capture tab.
    pub(crate) fn capture_id(&self) -> u32 {
        self.order.first().copied().unwrap_or(0)
    }

    /// A new id.
    pub(crate) fn allocate(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Whether `id` is a tab of the strip.
    pub(crate) fn contains(&self, id: u32) -> bool {
        self.order.contains(&id)
    }

    /// Notes that `id` was shown (most recent first).
    pub(crate) fn touch(&mut self, id: u32) {
        self.recent.retain(|r| *r != id);
        self.recent.insert(0, id);
    }

    /// Takes `id` out of the strip (not the shown tab).
    pub(crate) fn remove(&mut self, id: u32) -> Option<Document> {
        self.order.retain(|o| *o != id);
        self.recent.retain(|r| *r != id);
        self.untitled.remove(&id);
        self.parked.remove(&id)
    }

    /// Gives every kept tab without a file a number of its own, the smallest one no tab has.
    /// Returns whether a number was given.
    pub(crate) fn number_untitled(&mut self, without_file: &[u32]) -> bool {
        let mut given = false;
        for id in without_file {
            if self.untitled.contains_key(id) {
                continue;
            }
            let mut number = 1;
            while self.untitled.values().any(|n| *n == number) {
                number = number.saturating_add(1);
            }
            self.untitled.insert(*id, number);
            given = true;
        }
        given
    }

    /// The tab after (`forward`) or before the shown one, wrapping.
    pub(crate) fn neighbour(&self, forward: bool) -> Option<u32> {
        if self.order.len() < 2 {
            return None;
        }
        let at = self.order.iter().position(|o| *o == self.shown)?;
        let next = if forward {
            self.order.get(at.saturating_add(1)).or(self.order.first())
        } else {
            at.checked_sub(1)
                .and_then(|i| self.order.get(i))
                .or(self.order.last())
        };
        next.copied()
    }
}

/// Moves the shown tab's fields out of `state`, leaving empty ones (no sample data are copied).
pub(crate) fn park(state: &mut State) -> Document {
    state.pick = crate::state::PickState::None;
    let strip = &mut state.strip;
    let id = strip.shown;
    let kind = strip.shown_kind;
    let temp_path = strip.shown_temp.take();
    let empty_window = ViewWindow::fit_all(&window_limits(0, state.view_size.pixels));
    Document {
        id,
        kind,
        unsaved: std::mem::replace(&mut state.unsaved, Unsaved::Clean),
        window: std::mem::replace(&mut state.window, empty_window),
        auto_fit: std::mem::replace(&mut state.auto_fit, true),
        capture: state.capture.take(),
        progress: state.progress.take(),
        presentation: std::mem::take(&mut state.presentation),
        markers: std::mem::replace(&mut state.markers, Markers::new()),
        // A gesture under way does not survive a switch of tabs.
        placement: state.placement.take().and(None),
        snap_zoom: state.snap_zoom.take().and(None),
        drag: state.drag.take().and(None),
        session_path: state.session_path.take(),
        session_extras: std::mem::take(&mut state.session_extras),
        instances: std::mem::take(&mut state.decoders.instances),
        refusal: state.decoders.refusal.take(),
        selection: state.decoders.selection.take(),
        next_id: std::mem::take(&mut state.decoders.next_id),
        next_ordinals: std::mem::take(&mut state.decoders.next_ordinals),
        kept: std::mem::take(&mut state.decoders.kept),
        temp_path,
        resident: std::mem::replace(&mut strip.shown_resident, true),
        label: strip.shown_label.take(),
        unload_failed: false,
        frame: strip.shown_frame.take(),
    }
}

/// Puts `document`'s fields into `state` as the shown tab (the fields there are replaced).
pub(crate) fn unpark(state: &mut State, document: Document) {
    state.strip.shown = document.id;
    state.strip.shown_kind = document.kind;
    state.strip.shown_temp = document.temp_path;
    // A tab not in memory is shown with its last frame and its label until it is read back.
    state.strip.shown_resident = document.resident;
    if document.resident {
        state.strip.shown_label = None;
        state.strip.shown_frame = None;
    } else {
        state.strip.shown_label = document.label;
        state.strip.shown_frame = document.frame;
    }
    state.unsaved = document.unsaved;
    state.window = document.window;
    state.auto_fit = document.auto_fit;
    state.capture = document.capture;
    state.progress = document.progress;
    state.presentation = document.presentation;
    state.markers = document.markers;
    state.placement = document.placement;
    state.snap_zoom = document.snap_zoom;
    state.drag = document.drag;
    state.session_path = document.session_path;
    state.session_extras = document.session_extras;
    state.decoders.instances = document.instances;
    state.decoders.refusal = document.refusal;
    state.decoders.selection = document.selection;
    state.decoders.next_id = document.next_id;
    state.decoders.next_ordinals = document.next_ordinals;
    state.decoders.kept = document.kept;
    let id = state.strip.shown;
    state.strip.touch(id);
}

/// Shows tab `id`: the shown tab is parked and `id` takes its place. `false` if `id` is not a
/// parked tab.
pub(crate) fn show(state: &mut State, id: u32) -> bool {
    if id == state.strip.shown || !state.strip.parked.contains_key(&id) {
        return false;
    }
    let Some(next) = state.strip.parked.remove(&id) else {
        return false;
    };
    let current = park(state);
    state.strip.parked.insert(current.id, current);
    unpark(state, next);
    // A tab whose temporary file could not be written is tried again.
    for document in state.strip.parked.values_mut() {
        document.unload_failed = false;
    }
    true
}

/// The label and the tooltip of a tab.
pub(crate) fn label_of(
    localizer: &la_i18n::Localizer,
    kind: TabKind,
    session_path: Option<&std::path::Path>,
    capture: Option<&CaptureView>,
    stored: Option<&str>,
    untitled: Option<u32>,
) -> (String, String) {
    use la_i18n::{Args, Key};
    if let Some(path) = session_path {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        // The leftmost tab is always called Capture (FR-009); its file is in the tooltip.
        let label = match kind {
            TabKind::Capture => localizer.message(&Key::from_static("tabs-capture"), &Args::new()),
            TabKind::Kept => name,
        };
        return (label, path.display().to_string());
    }
    let capture_label = |c: &CaptureView| {
        let args = Args::new()
            .trusted(
                "rate",
                &localizer.format_frequency(c.snapshot.sample_rate_hz() as f64),
            )
            .trusted(
                "length",
                &crate::status::samples_text(localizer, c.snapshot.length()),
            );
        localizer.message(&Key::from_static("tabs-unsaved-capture"), &args)
    };
    let described = capture
        .map(capture_label)
        .or_else(|| stored.map(str::to_owned));
    match kind {
        TabKind::Capture => {
            let label = localizer.message(&Key::from_static("tabs-capture"), &Args::new());
            let tooltip = described.unwrap_or_else(|| label.clone());
            (label, tooltip)
        }
        // A kept tab without a file is "Untitled N"; its settings are in the tooltip.
        TabKind::Kept => match untitled {
            Some(number) => {
                let label = localizer.message(
                    &Key::from_static("tabs-untitled"),
                    &Args::new().uint("number", u64::from(number)),
                );
                let tooltip = described.unwrap_or_else(|| label.clone());
                (label, tooltip)
            }
            None => {
                let label = described.unwrap_or_default();
                (label.clone(), label)
            }
        },
    }
}

/// The tab row as the user interface shows it.
pub(crate) fn views(
    state: &State,
    localizer: &la_i18n::Localizer,
    loading: Option<u32>,
) -> Vec<TabView> {
    let strip = &state.strip;
    strip
        .order
        .iter()
        .filter_map(|id| {
            if *id == strip.shown {
                let (label, tooltip) = label_of(
                    localizer,
                    strip.shown_kind,
                    state.session_path.as_deref(),
                    state.capture.as_ref(),
                    strip.shown_label.as_deref(),
                    strip.untitled.get(id).copied(),
                );
                return Some(TabView {
                    id: *id,
                    kind: strip.shown_kind,
                    label,
                    tooltip,
                    unsaved: state.unsaved != Unsaved::Clean,
                    resident: strip.shown_resident,
                    loading: loading == Some(*id),
                });
            }
            let document = strip.parked.get(id)?;
            let (label, tooltip) = label_of(
                localizer,
                document.kind,
                document.session_path.as_deref(),
                document.capture.as_ref(),
                document.label.as_deref(),
                strip.untitled.get(id).copied(),
            );
            Some(TabView {
                id: *id,
                kind: document.kind,
                label,
                tooltip,
                unsaved: document.is_unsaved(),
                resident: document.resident,
                loading: loading == Some(*id),
            })
        })
        .collect()
}

/// Whether `a` and `b` name the same file.
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// The tab whose file is `path`, if any.
pub(crate) fn tab_with_path(state: &State, path: &std::path::Path) -> Option<u32> {
    if state
        .session_path
        .as_deref()
        .is_some_and(|p| same_file(p, path))
    {
        return Some(state.strip.shown);
    }
    state.strip.order.iter().copied().find(|id| {
        state
            .strip
            .parked
            .get(id)
            .and_then(|d| d.session_path.as_deref())
            .is_some_and(|p| same_file(p, path))
    })
}

/// Before `path` is replaced by the shown tab: the other tab that has it keeps its data without
/// the file (and is then unsaved).
pub(crate) fn detach_path(state: &mut State, path: &std::path::Path) -> Changes {
    let shown = state.strip.shown;
    let Some(id) = tab_with_path(state, path).filter(|id| *id != shown) else {
        return Changes::NONE;
    };
    if let Some(document) = state.strip.parked.get_mut(&id) {
        document.session_path = None;
        if document.unsaved == Unsaved::Clean {
            document.unsaved = Unsaved::Dirty;
        }
        if let Some(capture) = &mut document.capture {
            capture.origin = crate::capture::CaptureOrigin::Acquired;
        }
    }
    Changes::TABS
}

/// The channel settings of `source` onto `target`, by input number: each channel both have takes
/// the source's name, colour and height (and its visibility when it is in `visibility`), and the
/// common channels take the source's order; channels only the target has keep their settings and
/// come after them.
fn copy_channels(
    target: &mut Presentation,
    source: &Presentation,
    visibility: &la_devices::ChannelSet,
) {
    let mut ordered = Vec::with_capacity(target.channels.len());
    for style in &source.channels {
        if let Some(at) = target.channels.iter().position(|c| c.index == style.index) {
            let mut copied = target.channels.remove(at);
            copied.name = style.name.clone();
            copied.colour = style.colour;
            if visibility.contains(style.index) {
                copied.visible = style.visible;
            }
            copied.height = style.height;
            ordered.push(copied);
        }
    }
    ordered.append(&mut target.channels);
    target.channels = ordered;
}

/// Deletes the temporary file of a tab that is closed or no longer needs it.
pub(crate) fn discard_temp(path: Option<&std::path::Path>) {
    if let Some(path) = path {
        if let Err(e) = std::fs::remove_file(path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(target: "la_host", error = %e, "a temporary tab file could not be deleted");
            }
        }
    }
}

/// What showing another tab changes.
pub(crate) fn show_changes() -> Changes {
    Changes::CAPTURE
        | Changes::PROGRESS
        | Changes::WINDOW
        | Changes::PRESENTATION
        | Changes::MARKERS
        | Changes::DECODERS
        | Changes::CONFIG
        | Changes::TABS
}

/// Copies of `instances` for the tab whose next id and next ordinals are given (research R16):
/// each copy gets the tab's next id and the next ordinal of its decoder, so that no number the tab
/// gave before is given again. References to a copied instance (a source, an input, a virtual
/// channel) are rewritten to its copy; references to an instance that is not copied are removed,
/// which leaves the role unassigned (a source becomes the capture). Returns the copies, without
/// results, and the id of each copy by the id of its original.
pub(crate) fn renumber(
    instances: &[InstanceView],
    next_id: &mut u32,
    next_ordinals: &mut BTreeMap<String, u32>,
) -> (Vec<InstanceView>, BTreeMap<u32, u32>) {
    let mut ids = BTreeMap::new();
    for instance in instances {
        ids.insert(instance.id, *next_id);
        *next_id = next_id.saturating_add(1);
    }
    let copies = instances
        .iter()
        .map(|instance| {
            let mut copy = fresh_instance(instance);
            copy.id = ids.get(&instance.id).copied().unwrap_or(copy.id);
            let setup = &mut copy.setup;
            setup.instance = copy.id;
            let next = next_ordinals.entry(setup.decoder.clone()).or_insert(1);
            setup.ordinal = *next;
            *next = next.saturating_add(1);
            if let la_decoders::setup::Source::Instance(below) = setup.source {
                setup.source = ids
                    .get(&below)
                    .map_or(la_decoders::setup::Source::Capture, |copy| {
                        la_decoders::setup::Source::Instance(*copy)
                    });
            }
            setup.inputs = std::mem::take(&mut setup.inputs)
                .into_iter()
                .filter_map(|(role, below)| ids.get(&below).map(|copy| (role, *copy)))
                .collect();
            setup.channels = std::mem::take(&mut setup.channels)
                .into_iter()
                .filter_map(|(role, channel)| match channel {
                    la_decoders::ChannelRef::Virtual { instance, channel } => {
                        ids.get(&instance).map(|copy| {
                            (
                                role,
                                la_decoders::ChannelRef::Virtual {
                                    instance: *copy,
                                    channel,
                                },
                            )
                        })
                    }
                    other => Some((role, other)),
                })
                .collect();
            copy
        })
        .collect();
    (copies, ids)
}

/// A decoder instance set up as `instance`, without results.
fn fresh_instance(instance: &InstanceView) -> InstanceView {
    InstanceView {
        id: instance.id,
        setup: instance.setup.clone(),
        state: crate::decoders::InstanceState::Waiting,
        ready: instance.ready,
        covered: 0,
        length: 0,
        incomplete: false,
        outdated: false,
        loaded: false,
        fault: None,
        annotations: 0,
        refused: 0,
    }
}

impl Shell {
    /// `CopyToTab`.
    pub(crate) fn copy_to_tab(
        &mut self,
        state: &mut State,
        from: u32,
        to: u32,
        what: CopyWhat,
    ) -> Result<Executed, Reject> {
        if from == to || !state.strip.contains(from) || !state.strip.contains(to) {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        if !self.tabs_free(state) {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        let source = if from == state.strip.shown {
            CopySource {
                to,
                what,
                presentation: state.presentation.clone(),
                recorded: state.capture.as_ref().map(|c| c.description.enabled_mask()),
                instances: state.decoders.instances.clone(),
            }
        } else {
            let document = state
                .strip
                .parked
                .get(&from)
                .ok_or(Reject::Ignored(error::INVALID_COMMAND))?;
            // A tab restored at start and never shown knows nothing about its channels yet.
            if !document.resident && document.presentation.channels.is_empty() {
                return Err(Reject::Ignored(error::INVALID_COMMAND));
            }
            CopySource {
                to,
                what,
                presentation: document.presentation.clone(),
                recorded: document
                    .capture
                    .as_ref()
                    .map(|c| c.description.enabled_mask()),
                instances: document.instances.clone(),
            }
        };
        let mut changes = Changes::NONE;
        if to != state.strip.shown {
            if let Some(started) = self.show_unloaded(state, to) {
                let started = started?;
                self.pending_copy = Some(source);
                return Ok(started);
            }
            if !show(state, to) {
                return Err(Reject::Ignored(error::INVALID_COMMAND));
            }
            changes.insert(self.after_show(state));
        }
        changes.insert(self.apply_copy(state, &source));
        Ok(Executed::Changed(changes))
    }

    /// Applies a copy to the shown tab.
    pub(crate) fn apply_copy(&mut self, state: &mut State, source: &CopySource) -> Changes {
        let mut changes = Changes::TABS;
        // The ids the copied instances took, for the virtual lines of the buses.
        let mut copied_ids: Option<BTreeMap<u32, u32>> = None;
        if matches!(source.what, CopyWhat::ChannelSettings | CopyWhat::All) {
            // Visibility only where both captures recorded the channel: a channel the source did
            // not record says nothing about one the target did.
            let both = match (source.recorded, state.capture.as_ref()) {
                (Some(recorded), Some(capture)) => {
                    recorded.and(&capture.description.enabled_mask())
                }
                _ => la_devices::ChannelSet::default(),
            };
            copy_channels(&mut state.presentation, &source.presentation, &both);
            if state.capture.is_some() {
                state.config.enabled_channels = state
                    .presentation
                    .visible_mask()
                    .and(&crate::shell::device_channel_mask(state));
                crate::shell::revalidate(state);
            }
            changes.insert(Changes::PRESENTATION | Changes::CONFIG);
        }
        if matches!(source.what, CopyWhat::Decoders | CopyWhat::All) {
            self.clear_decoder_runtime();
            for instance in &state.decoders.instances {
                state.presentation.forget_decoder(instance.id);
            }
            // The copies take the target's next ids and ordinals (research R16).
            let (copies, ids) = renumber(
                &source.instances,
                &mut state.decoders.next_id,
                &mut state.decoders.next_ordinals,
            );
            state.decoders.instances = copies;
            state.decoders.kept.clear();
            state.decoders.selection = None;
            state.decoders.refusal = None;
            for (id, height) in &source.presentation.decoder_heights {
                if let Some(copy) = ids.get(id) {
                    state.presentation.set_decoder_height(*copy, *height);
                }
            }
            // The shown virtual lanes of the copied instances, placed as if shown one by one.
            for lane in &source.presentation.virtual_lanes {
                let la_decoders::ChannelRef::Virtual { instance, channel } = lane.channel else {
                    continue;
                };
                let Some(copy) = ids.get(&instance) else {
                    continue;
                };
                let mut lane = lane.clone();
                lane.channel = la_decoders::ChannelRef::Virtual {
                    instance: *copy,
                    channel,
                };
                self.add_virtual_lane(state, lane);
            }
            if state.capture.is_some() {
                self.restart_decoders(state);
            }
            copied_ids = Some(ids);
            changes.insert(Changes::DECODERS | Changes::PRESENTATION);
        }
        // The buses come with the channel settings: their virtual lines only with the instances.
        if matches!(source.what, CopyWhat::ChannelSettings | CopyWhat::All) {
            let presentation = &mut state.presentation;
            let channels: Vec<u8> = presentation.channels.iter().map(|c| c.index).collect();
            let map = |channel: la_decoders::ChannelRef| match channel {
                la_decoders::ChannelRef::Physical(index) => {
                    channels.contains(&index).then_some(channel)
                }
                la_decoders::ChannelRef::Virtual { instance, channel } => copied_ids
                    .as_ref()
                    .and_then(|ids| ids.get(&instance))
                    .map(|copy| la_decoders::ChannelRef::Virtual {
                        instance: *copy,
                        channel,
                    }),
                la_decoders::ChannelRef::Constant(_) => None,
            };
            presentation.buses.clear();
            for bus in &source.presentation.buses {
                let mut copy = bus.clone();
                copy.lines = bus
                    .lines
                    .iter()
                    .filter_map(|line| {
                        map(line.channel).map(|channel| crate::buses::BusLine {
                            bit: line.bit,
                            channel,
                        })
                    })
                    .collect();
                if copy.lines.len() < 2 {
                    continue;
                }
                copy.id = presentation.next_bus_id.max(1);
                presentation.next_bus_id = copy.id.saturating_add(1);
                presentation.buses.push(copy);
            }
            changes.insert(Changes::PRESENTATION);
        }
        if state.capture.is_some() {
            state.unsaved = Unsaved::Dirty;
        }
        changes
    }

    /// `CloseTab`: closes a tab; an unsaved one is shown first and asked about.
    pub(crate) fn close_tab(&mut self, state: &mut State, id: u32) -> Result<Executed, Reject> {
        if id == state.strip.capture_id() || !state.strip.contains(id) || !self.tabs_free(state) {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        if id != state.strip.shown {
            let unsaved = state
                .strip
                .parked
                .get(&id)
                .is_some_and(Document::is_unsaved);
            if !unsaved {
                if let Some(document) = state.strip.remove(id) {
                    discard_temp(document.temp_path.as_deref());
                }
                return Ok(Executed::Changed(Changes::TABS));
            }
            // The question is asked with the tab on screen (`apply` reports what showing it
            // changed).
            show(state, id);
            self.after_show(state);
        }
        if state.unsaved != Unsaved::Clean {
            return Ok(Executed::Needs(Guarded::CloseTab(id)));
        }
        Ok(Executed::Changed(self.close_shown_tab(state, id)?))
    }

    /// Closes the shown tab `id` and shows its left neighbour.
    pub(crate) fn close_shown_tab(
        &mut self,
        state: &mut State,
        id: u32,
    ) -> Result<Changes, Reject> {
        if state.strip.shown != id || id == state.strip.capture_id() {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        let at = state
            .strip
            .order
            .iter()
            .position(|o| *o == id)
            .ok_or(Reject::Ignored(error::INVALID_COMMAND))?;
        let left = state
            .strip
            .order
            .get(at.saturating_sub(1))
            .copied()
            .ok_or(Reject::Ignored(error::INVALID_COMMAND))?;
        let next = state
            .strip
            .parked
            .remove(&left)
            .ok_or(Reject::Ignored(error::INVALID_COMMAND))?;
        let closed = park(state);
        discard_temp(closed.temp_path.as_deref());
        state.strip.order.retain(|o| *o != id);
        state.strip.recent.retain(|r| *r != id);
        state.strip.untitled.remove(&id);
        unpark(state, next);
        Ok(self.after_show(state))
    }

    /// `OpenSession`: shows the tab that has the file, or reads it into a new tab at the end.
    pub(crate) fn open_session(
        &mut self,
        state: &mut State,
        path: PathBuf,
    ) -> Result<Executed, Reject> {
        if let Some(id) = tab_with_path(state, &path) {
            if id == state.strip.shown {
                return Ok(Executed::Changed(Changes::NONE));
            }
            return self.show_tab(state, id);
        }
        if !self.tabs_free(state) {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        self.begin_load(state, path, LoadTarget::NewTab)
    }

    /// A new empty tab at the end of the row, shown (the file read for it is applied next).
    pub(crate) fn open_new_tab(&mut self, state: &mut State) -> Changes {
        let current = park(state);
        state.strip.parked.insert(current.id, current);
        let id = state.strip.allocate();
        state.strip.order.push(id);
        unpark(
            state,
            Document::empty(id, TabKind::Kept, state.view_size.pixels),
        );
        self.remember_frame(state);
        self.clear_decoder_runtime();
        show_changes()
    }

    /// Whether tabs may be switched now (`research.md` R2).
    pub(crate) fn tabs_free(&self, state: &State) -> bool {
        self.running.is_none()
            && self.operation.is_none()
            && state.activity == Activity::Idle
            && state.pending_decision.is_none()
    }

    /// Shows tab `id` (the decoders of the tab that is hidden stop; those of the shown one run
    /// again on its capture).
    pub(crate) fn show_tab(&mut self, state: &mut State, id: u32) -> Result<Executed, Reject> {
        if !self.tabs_free(state)
            || id == state.strip.shown
            || !state.strip.parked.contains_key(&id)
        {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        // A tab whose capture left memory is read back first (it is shown when it is read).
        if let Some(started) = self.show_unloaded(state, id) {
            return started;
        }
        if !show(state, id) {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        Ok(Executed::Changed(self.after_show(state)))
    }

    /// Fits the view of the tab just shown to the window, makes the next capture record the
    /// channels it shows (as opening a file does) and restarts its decoders.
    pub(crate) fn after_show(&mut self, state: &mut State) -> Changes {
        self.remember_frame(state);
        if state.capture.is_some() {
            state.config.enabled_channels = state
                .presentation
                .visible_mask()
                .and(&crate::shell::device_channel_mask(state));
            crate::shell::revalidate(state);
        } else {
            // An empty tab shows the channels the next capture records.
            sync_presentation(state);
            crate::shell::sync_visibility(state);
        }
        let length = state.capture.as_ref().map_or(0, |c| c.snapshot.length());
        let limits = window_limits(length, plan_pixels(state));
        state.window = if state.auto_fit {
            ViewWindow::fit_all(&limits)
        } else {
            state.window.clamp(&limits)
        };
        self.clear_decoder_runtime();
        if state.capture.is_some() {
            self.restart_decoders(state);
        }
        show_changes()
    }

    /// The tab that was on screen before the command (its frame is the one drawn now) and is
    /// hidden in `state` keeps that frame, so that it can be drawn at once when it is shown again
    /// while its capture is read back. The cost is one frame plan (constitution Principle VIII).
    pub(crate) fn remember_frame(&self, state: &mut State) {
        let previous = self.state.strip.shown;
        if previous == state.strip.shown {
            return;
        }
        if let Some(document) = state.strip.parked.get_mut(&previous) {
            document.frame = Some(Arc::new(self.frame_plan(self.state.view_size)));
        }
    }

    /// Shows tab `id`, whose capture is being read back: its last frame is drawn until the
    /// capture is in (`apply_reloaded`). Its presentation is left as it was: the file brings it.
    pub(crate) fn show_reading(&mut self, state: &mut State, id: u32) -> Changes {
        if !show(state, id) {
            return Changes::NONE;
        }
        self.remember_frame(state);
        // The next capture records the channels it shows, as for a tab in memory.
        state.config.enabled_channels = state
            .presentation
            .visible_mask()
            .and(&crate::shell::device_channel_mask(state));
        crate::shell::revalidate(state);
        self.clear_decoder_runtime();
        show_changes()
    }

    /// Before a new capture: shows the Capture tab if another one is shown.
    pub(crate) fn show_capture_tab_to_start(
        &mut self,
        state: &mut State,
    ) -> Result<Changes, Reject> {
        let capture = state.strip.capture_id();
        if state.strip.shown == capture {
            return Ok(Changes::NONE);
        }
        if !self.tabs_free(state)
            || state.selected_device.is_none()
            || !state.config_problems.is_empty()
            || !show(state, capture)
        {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        Ok(self.after_show(state))
    }

    /// `>>`: the capture of the Capture tab moves into a new tab right after it.
    pub(crate) fn keep_capture(&mut self, state: &mut State) -> Result<Executed, Reject> {
        let capture = state.strip.capture_id();
        if !self.tabs_free(state) || state.strip.shown != capture || state.capture.is_none() {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        let mut kept = park(state);
        kept.id = state.strip.allocate();
        kept.kind = TabKind::Kept;
        // What is on screen now is the kept capture.
        kept.frame = Some(Arc::new(self.frame_plan(self.state.view_size)));
        // The Capture tab stays ready for the next capture: the same channel names and decoders.
        state.presentation = kept.presentation.clone();
        state.decoders.instances = kept.instances.iter().map(fresh_instance).collect();
        state.decoders.next_id = kept.next_id;
        state.decoders.next_ordinals = kept.next_ordinals.clone();
        sync_presentation(state);
        let id = kept.id;
        state.strip.order.insert(1, id);
        let at = 1.min(state.strip.recent.len());
        state.strip.recent.insert(at, id);
        state.strip.parked.insert(id, kept);
        self.clear_decoder_runtime();
        Ok(Executed::Changed(show_changes()))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

    use super::*;
    use crate::{Shell, ShellConfig};

    fn shell() -> (Shell, PathBuf) {
        let dir = std::env::temp_dir().join(format!("la-host-tabs-unit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        (Shell::new(ShellConfig::for_tests(&dir)), dir)
    }

    #[test]
    fn park_then_unpark_gives_back_every_field() {
        let (shell, dir) = shell();
        let mut state = shell.state().clone();
        state.unsaved = Unsaved::Dirty;
        state.auto_fit = false;
        state.window = ViewWindow {
            start: 5,
            length: 7,
        };
        state.session_path = Some(dir.join("x.lasession"));
        state.presentation.set_height(0, 40);
        state.decoders.next_id = 9;
        state.strip.shown_temp = Some(dir.join("tab-0.lasession"));
        let before = state.clone();
        let document = park(&mut state);
        assert_eq!(state.unsaved, Unsaved::Clean);
        assert!(state.session_path.is_none());
        assert_eq!(state.decoders.next_id, 0);
        unpark(&mut state, document);
        assert_eq!(state.unsaved, before.unsaved);
        assert_eq!(state.auto_fit, before.auto_fit);
        assert_eq!(state.window, before.window);
        assert_eq!(state.session_path, before.session_path);
        assert_eq!(state.presentation, before.presentation);
        assert_eq!(state.markers, before.markers);
        assert_eq!(state.decoders, before.decoders);
        assert_eq!(state.strip.shown, before.strip.shown);
        assert_eq!(state.strip.shown_temp, before.strip.shown_temp);
        assert_eq!(state.placement, before.placement);
        assert_eq!(state.drag, before.drag);
    }

    fn instance(id: u32, decoder: &str, ordinal: u32) -> InstanceView {
        let mut setup = la_decoders::setup::Setup::new(id, decoder);
        setup.ordinal = ordinal;
        InstanceView {
            id,
            setup,
            state: crate::decoders::InstanceState::Finished,
            ready: true,
            covered: 9,
            length: 9,
            incomplete: false,
            outdated: false,
            loaded: true,
            fault: None,
            annotations: 3,
            refused: 0,
        }
    }

    #[test]
    fn copies_get_new_numbers_and_references_to_what_is_not_copied_are_removed() {
        use la_decoders::ChannelRef;
        use la_decoders::setup::Source;
        let mut reader = instance(7, "spi", 4);
        // An instance that is not among the copies: its references go.
        reader.setup.source = Source::Instance(99);
        reader.setup.inputs.insert("data".into(), 99);
        reader.setup.channels.insert(
            "clk".into(),
            ChannelRef::Virtual {
                instance: 99,
                channel: 0,
            },
        );
        reader.setup.channels.insert(
            "mosi".into(),
            ChannelRef::Virtual {
                instance: 5,
                channel: 1,
            },
        );
        reader
            .setup
            .channels
            .insert("cs".into(), ChannelRef::Physical(3));
        let source = instance(5, "pcf8574", 1);
        let mut next_id = 20;
        let mut ordinals = BTreeMap::from([("pcf8574".to_owned(), 3)]);
        let (copies, ids) = renumber(&[source, reader], &mut next_id, &mut ordinals);
        assert_eq!(ids, BTreeMap::from([(5, 20), (7, 21)]));
        assert_eq!(next_id, 22);
        assert_eq!(
            ordinals,
            BTreeMap::from([("pcf8574".to_owned(), 4), ("spi".to_owned(), 2)])
        );
        let (expander, spi) = (&copies[0], &copies[1]);
        assert_eq!((expander.id, expander.setup.instance), (20, 20));
        assert_eq!(expander.setup.ordinal, 3);
        assert_eq!((spi.id, spi.setup.ordinal), (21, 1));
        assert_eq!(spi.setup.source, Source::Capture);
        assert!(spi.setup.inputs.is_empty());
        assert_eq!(spi.setup.channels.get("clk"), None);
        assert_eq!(
            spi.setup.channels.get("mosi"),
            Some(&ChannelRef::Virtual {
                instance: 20,
                channel: 1
            })
        );
        assert_eq!(spi.setup.channels.get("cs"), Some(&ChannelRef::Physical(3)));
        // Without results.
        assert_eq!((spi.annotations, spi.covered, spi.loaded), (0, 0, false));
    }

    #[test]
    fn neighbours_wrap() {
        let mut strip = TabStrip::new();
        assert_eq!(strip.neighbour(true), None);
        strip.order = vec![0, 3, 4];
        strip.shown = 4;
        assert_eq!(strip.neighbour(true), Some(0));
        assert_eq!(strip.neighbour(false), Some(3));
        strip.shown = 0;
        assert_eq!(strip.neighbour(false), Some(4));
    }
}
