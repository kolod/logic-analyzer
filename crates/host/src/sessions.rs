//! Saving and opening session files, in the background.
//!
//! A save or load runs on a worker of `la-session`; the shell watches it from `poll`. Nothing here
//! can lose data: a failed or cancelled save leaves the old file as it was and the capture
//! unsaved, a failed load leaves the capture on screen untouched, and a command that waited for
//! the user's decision about unsaved data runs only after the save it asked for succeeded.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use la_core::Error;
use la_session::{
    LoadLimits, LoadOperation, SaveOperation, Section, SectionTag, Session, SessionData,
};

use crate::capture::{CaptureOrigin, CaptureView};
use crate::command::{Changes, Guarded};
use crate::error;
use crate::markers::Markers;
use crate::notices::{NoticeContent, Severity};
use crate::settings::MAX_RECENT_FILES;
use crate::shell::{
    Executed, Reject, Shell, capture_limits, clear_capture, default_presentation,
    device_channel_mask, report_into, revalidate, window_limits,
};
use crate::state::{Activity, OperationKind, OperationView, State, Unsaved};
use crate::view_section::{self, Bounds, Decoded, ViewState};
use crate::window::ViewWindow;

/// One entry of the list of recent files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentFile {
    /// The path as it was remembered.
    pub path: PathBuf,
    /// Whether the file is there now.
    pub exists: bool,
}

/// The save or load the shell is watching.
pub(crate) enum Operation {
    /// Writing `path`; `then` is the command that waits for this save.
    Save {
        op: SaveOperation,
        path: PathBuf,
        then: Option<Guarded>,
    },
    /// Reading `path` into `target`.
    Load {
        op: LoadOperation,
        path: PathBuf,
        target: LoadTarget,
    },
    /// Building the cropped copy of the capture on screen.
    Crop {
        op: crate::marker_ops::CropOperation,
        plan: crate::command::CropPlan,
    },
}

/// Where a loaded session goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoadTarget {
    /// A new tab at the end of the row, shown once the file is read (`OpenSession`).
    NewTab,
    /// The tab with this id, whose capture was not in memory; shown once it is read.
    Tab(u32),
}

/// How an operation ended.
enum Done {
    Saved,
    Loaded(Arc<Session>),
    Cropped(la_storage::Snapshot),
    Failed(Arc<Error>),
}

impl Operation {
    pub(crate) fn cancel(&self) {
        match self {
            Operation::Save { op, .. } => op.cancel(),
            Operation::Load { op, .. } => op.cancel(),
            Operation::Crop { op, .. } => op.cancel(),
        }
    }

    fn kind(&self) -> OperationKind {
        match self {
            Operation::Save { .. } => OperationKind::Save,
            Operation::Load { .. } => OperationKind::Load,
            Operation::Crop { .. } => OperationKind::Crop,
        }
    }

    /// How far it has come, as `(done, total)`: bytes of the file, or steps of the copy.
    fn progress(&self) -> (u64, u64) {
        match self {
            Operation::Save { op, .. } => {
                let p = op.progress();
                (p.done_bytes, p.total_bytes)
            }
            Operation::Load { op, .. } => {
                let p = op.progress();
                (p.done_bytes, p.total_bytes)
            }
            Operation::Crop { op, .. } => op.progress(),
        }
    }

    fn outcome(&self) -> Option<Done> {
        match self {
            Operation::Save { op, .. } => op.outcome().map(|r| match r {
                Ok(_) => Done::Saved,
                Err(e) => Done::Failed(e),
            }),
            Operation::Load { op, .. } => op.outcome().map(|r| match r {
                Ok(session) => Done::Loaded(session),
                Err(e) => Done::Failed(e),
            }),
            Operation::Crop { op, .. } => op.outcome().map(|r| match r {
                Ok(snapshot) => Done::Cropped(snapshot),
                Err(e) => Done::Failed(e),
            }),
        }
    }
}

fn layout_tag() -> Option<SectionTag> {
    SectionTag::new(crate::layout_section::TAG).ok()
}

fn vlan_tag() -> Option<SectionTag> {
    SectionTag::new(crate::vlan_section::TAG).ok()
}

fn buss_tag() -> Option<SectionTag> {
    SectionTag::new(crate::buss_section::TAG).ok()
}

fn view_tag() -> Option<SectionTag> {
    SectionTag::new(view_section::TAG).ok()
}

/// The `VIEW` state of the screen, or `None` when everything is at its defaults (then the file
/// has no `VIEW` section at all).
fn view_state(state: &State) -> Option<ViewState> {
    let capture = state.capture.as_ref()?;
    let defaults = default_presentation(capture);
    let presentation = (state.presentation != defaults).then(|| state.presentation.clone());
    let window = (!state.auto_fit).then_some((state.window.start, state.window.length));
    if presentation.is_none()
        && state.markers.list.is_empty()
        && state.markers.origin == 0
        && window.is_none()
    {
        return None;
    }
    Some(ViewState {
        presentation,
        markers: state.markers.clone(),
        window,
        follow_latest: false,
    })
}

/// What to save for the capture on screen.
pub(crate) fn session_data(shell: &Shell, state: &State) -> Result<SessionData, Error> {
    let capture = state
        .capture
        .as_ref()
        .ok_or_else(|| error::internal("there is no capture to save"))?;
    let mut data = SessionData::new(capture.description.clone(), capture.snapshot.clone());
    for section in &state.session_extras {
        data = data.with_section(section.clone())?;
    }
    // The decoders: a section of a newer version that was kept is not replaced by ours.
    for section in shell.decoder_sections(state)? {
        if !state.session_extras.iter().any(|s| s.tag == section.tag) {
            data = data.with_section(section)?;
        }
    }
    // The heights of the signals: a newer LAYT section of the opened file is kept as it is.
    if let (Some(payload), Some(tag)) = (
        crate::layout_section::encode(&state.presentation),
        layout_tag(),
    ) {
        if !state.session_extras.iter().any(|s| s.tag == tag) {
            data = data.with_section(Section {
                tag,
                critical: false,
                payload,
            })?;
        }
    }
    // The shown virtual lanes: a newer VLAN section of the opened file is kept as it is.
    if let (Some(payload), Some(tag)) =
        (crate::vlan_section::encode(&state.presentation), vlan_tag())
    {
        if !state.session_extras.iter().any(|s| s.tag == tag) {
            data = data.with_section(Section {
                tag,
                critical: false,
                payload,
            })?;
        }
    }
    // The buses: a newer BUSS section of the opened file is kept as it is.
    if let (Some(payload), Some(tag)) =
        (crate::buss_section::encode(&state.presentation), buss_tag())
    {
        if !state.session_extras.iter().any(|s| s.tag == tag) {
            data = data.with_section(Section {
                tag,
                critical: false,
                payload,
            })?;
        }
    }
    if let (Some(view), Some(tag)) = (view_state(state), view_tag()) {
        // A newer VIEW section of the opened file is kept as it is; ours would replace it.
        if !state.session_extras.iter().any(|s| s.tag == tag) {
            data = data.with_section(Section {
                tag,
                critical: false,
                payload: view_section::encode(&view),
            })?;
        }
    }
    Ok(data)
}

impl Shell {
    /// Starts saving the capture on screen to `path`.
    pub(crate) fn begin_save(
        &mut self,
        state: &mut State,
        path: PathBuf,
    ) -> Result<Executed, Reject> {
        if self.operation.is_some()
            || self.running.is_some()
            || state.activity != Activity::Idle
            || state.capture.is_none()
        {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        let data = session_data(self, state).map_err(Reject::Failed)?;
        let then = state.pending_decision.clone();
        #[cfg(feature = "test-support")]
        let op =
            la_session::harness::start_save_with(Arc::clone(&self.session_fs), path.clone(), data);
        #[cfg(not(feature = "test-support"))]
        let op = la_session::start_save(path.clone(), data);
        self.operation = Some(Operation::Save { op, path, then });
        state.operation = Some(OperationView {
            kind: OperationKind::Save,
            done_bytes: 0,
            total_bytes: 0,
        });
        Ok(Executed::Changed(Changes::ACTIVITY))
    }

    /// Starts opening the session file `path`.
    pub(crate) fn begin_load(
        &mut self,
        state: &mut State,
        path: PathBuf,
        target: LoadTarget,
    ) -> Result<Executed, Reject> {
        if self.operation.is_some() || self.running.is_some() || state.activity != Activity::Idle {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        let limits = LoadLimits {
            storage: capture_limits(&state.settings),
            ..LoadLimits::default()
        };
        #[cfg(feature = "test-support")]
        let op = la_session::harness::start_load_with(
            Arc::clone(&self.session_fs),
            path.clone(),
            limits,
        );
        #[cfg(not(feature = "test-support"))]
        let op = la_session::start_load(path.clone(), limits);
        self.operation = Some(Operation::Load { op, path, target });
        state.operation = Some(OperationView {
            kind: OperationKind::Load,
            done_bytes: 0,
            total_bytes: 0,
        });
        Ok(Executed::Changed(Changes::ACTIVITY))
    }

    /// Carries on with the command that waited for a decision about unsaved data.
    pub(crate) fn continue_guarded(
        &mut self,
        state: &mut State,
        guarded: Guarded,
    ) -> Result<Changes, Reject> {
        let mut changes = Changes::NONE;
        match guarded {
            Guarded::NewCapture => {
                clear_capture(state);
                changes.insert(Changes::CAPTURE | Changes::PROGRESS | Changes::WINDOW);
            }
            Guarded::StartCapture => {
                // The decoders stay: they decode the new capture too.
                let kept = state.decoders.instances.clone();
                clear_capture(state);
                state.decoders.instances = kept;
                let Executed::Changed(started) = self.begin_capture(state)? else {
                    return Err(Reject::Ignored(error::INVALID_COMMAND));
                };
                changes.insert(started);
            }
            Guarded::RemoveDecoder(id) => {
                if let Executed::Changed(removed) = self.remove_with_dependants(state, id)? {
                    changes.insert(removed);
                }
            }
            // A cut is confirmed by `Decide(Discard)` and never waits for a save.
            Guarded::Crop(_) => {}
            // Answered in `decide`, never through a save.
            Guarded::CloseFailed { .. } => {}
            // Answered in `decide`, never through a save.
            Guarded::OverwriteOpenFile(_) => {}
            Guarded::CloseTab(id) => changes.insert(self.close_shown_tab(state, id)?),
        }
        Ok(changes)
    }

    /// Watches the running save or load; applies its end.
    pub(crate) fn poll_operation(&mut self, state: &mut State) -> Changes {
        let Some(operation) = &self.operation else {
            return Changes::NONE;
        };
        let mut changes = Changes::NONE;
        let (done_bytes, total_bytes) = operation.progress();
        let view = OperationView {
            kind: operation.kind(),
            done_bytes,
            total_bytes,
        };
        if state.operation != Some(view) {
            state.operation = Some(view);
            changes.insert(Changes::ACTIVITY);
        }
        let Some(done) = operation.outcome() else {
            return changes;
        };
        let Some(finished) = self.operation.take() else {
            return changes;
        };
        state.operation = None;
        changes.insert(Changes::ACTIVITY);
        match (finished, done) {
            (Operation::Save { path, then, .. }, Done::Saved) => {
                // Saved to a file of its own: its temporary copy is not needed any more.
                crate::tabs::discard_temp(state.strip.shown_temp.take().as_deref());
                state.unsaved = Unsaved::Clean;
                state.session_path = Some(path.clone());
                changes.insert(self.add_recent(state, &path));
                // The command that waited goes on only if the user still wants it.
                let waiting = then.filter(|g| state.pending_decision.as_ref() == Some(g));
                if let Some(guarded) = waiting {
                    state.pending_decision = None;
                    changes.insert(Changes::DECISION);
                    // The data is saved. If the command that waited then fails, the capture on
                    // screen stays as it was (like a refused command): only the message is new.
                    let saved_state = state.clone();
                    match self.continue_guarded(state, guarded) {
                        Ok(more) => changes.insert(more),
                        Err(rejected) => {
                            *state = saved_state;
                            match rejected {
                                Reject::Failed(e) => {
                                    report_into(state, Severity::Error, &e);
                                    changes.insert(Changes::NOTICES);
                                }
                                Reject::Named(e, text) => {
                                    crate::shell::report_named(
                                        state,
                                        Severity::Error,
                                        &e,
                                        Some(text),
                                    );
                                    changes.insert(Changes::NOTICES);
                                }
                                Reject::Ignored(_) => {}
                            }
                        }
                    }
                }
            }
            (Operation::Load { path, target, .. }, Done::Loaded(session)) => match target {
                LoadTarget::NewTab => {
                    changes.insert(self.open_new_tab(state));
                    changes.insert(self.apply_loaded(state, &session, &path, true));
                }
                LoadTarget::Tab(id) => {
                    changes.insert(self.apply_reloaded(state, id, &session, &path));
                }
            },
            (
                Operation::Load {
                    target: LoadTarget::Tab(id),
                    ..
                },
                Done::Failed(e),
            ) if e.code() != la_session::error::CANCELLED
                && e.code() != la_storage::error::CANCELLED =>
            {
                changes.insert(self.reload_failed(state, id, &e));
            }
            (
                Operation::Load {
                    target: LoadTarget::Tab(id),
                    ..
                },
                Done::Failed(_),
            ) => {
                changes.insert(self.reload_cancelled(state, id));
            }
            (Operation::Crop { plan, .. }, Done::Cropped(snapshot)) => {
                changes.insert(self.apply_crop(state, plan, snapshot));
            }
            (finished, Done::Failed(e)) => {
                // A cut that failed leaves the capture as it was.
                if matches!(finished, Operation::Crop { .. }) {
                    state.activity = Activity::Idle;
                    changes.insert(Changes::PROGRESS);
                }
                // A cancelled operation is the user's own doing: no message.
                if e.code() != la_session::error::CANCELLED
                    && e.code() != la_storage::error::CANCELLED
                {
                    report_into(state, Severity::Error, &e);
                    changes.insert(Changes::NOTICES);
                }
            }
            _ => {}
        }
        changes
    }

    /// Puts an opened session on screen.
    pub(crate) fn apply_loaded(
        &mut self,
        state: &mut State,
        session: &Session,
        path: &Path,
        recent: bool,
    ) -> Changes {
        let snapshot = session.snapshot();
        let bounds = Bounds {
            channels: snapshot.channels(),
            length: snapshot.length(),
        };
        let view = CaptureView::new(
            snapshot,
            session.description().clone(),
            CaptureOrigin::File(path.to_path_buf()),
            None,
        );
        let mut presentation = default_presentation(&view);
        let mut markers = Markers::new();
        let mut window = None;
        let mut extras: Vec<Section> = Vec::new();
        let mut notices = false;
        let deco_tag = SectionTag::new(crate::decoder_sessions::DECO_TAG).ok();
        let dann_tag = SectionTag::new(crate::decoder_sessions::DANN_TAG).ok();
        let mut deco_section: Option<&Section> = None;
        let mut vlan_section: Option<&Section> = None;
        let mut buss_section: Option<&Section> = None;
        let mut dann_section: Option<&Section> = None;
        let layout = layout_tag();
        let mut heights: Vec<(u8, u16)> = Vec::new();
        let mut decoder_heights: Vec<(u32, u16)> = Vec::new();
        for section in session.extras() {
            if Some(&section.tag) == layout.as_ref() {
                match crate::layout_section::decode(&section.payload, bounds.channels) {
                    Ok(crate::layout_section::Decoded::Heights { channels, decoders }) => {
                        heights = channels;
                        decoder_heights = decoders;
                    }
                    Ok(crate::layout_section::Decoded::Newer) => {
                        // Kept untouched; the capture shows with automatic heights.
                        extras.push(section.clone());
                        state.notices.add(
                            Severity::Info,
                            NoticeContent::Info {
                                key: "notice-layout-newer",
                                text: None,
                            },
                            crate::shell::now_seconds(),
                        );
                        notices = true;
                    }
                    Err(e) => {
                        // The invalid section is dropped: it is not written back.
                        report_into(state, Severity::Warning, &e);
                        notices = true;
                    }
                }
                continue;
            }
            if Some(&section.tag) == deco_tag.as_ref() {
                deco_section = Some(section);
                continue;
            }
            if Some(&section.tag) == dann_tag.as_ref() {
                dann_section = Some(section);
                continue;
            }
            if Some(&section.tag) == vlan_tag().as_ref() {
                vlan_section = Some(section);
                continue;
            }
            if Some(&section.tag) == buss_tag().as_ref() {
                buss_section = Some(section);
                continue;
            }
            if Some(&section.tag) != view_tag().as_ref() {
                extras.push(section.clone());
                continue;
            }
            match view_section::decode(&section.payload, bounds) {
                Ok(Decoded::View(v)) => {
                    if let Some(p) = v.presentation {
                        presentation = p;
                    }
                    markers = v.markers;
                    window = v.window;
                }
                Ok(Decoded::Newer) => {
                    // Kept untouched; the capture shows with defaults.
                    extras.push(section.clone());
                    state.notices.add(
                        Severity::Info,
                        NoticeContent::Info {
                            key: "notice-view-newer",
                            text: None,
                        },
                        crate::shell::now_seconds(),
                    );
                    notices = true;
                }
                Err(e) => {
                    // The invalid section is dropped: it is not written back.
                    report_into(state, Severity::Warning, &e);
                    notices = true;
                }
            }
        }
        for (channel, height) in heights {
            presentation.set_height(channel, height);
        }
        // Names an earlier version allowed and this one does not are cleared, with one warning.
        let cleared = crate::channels::clear_invalid_names(&mut presentation, &|index| {
            self.localizer().message(
                &la_i18n::Key::from_static("channel-default"),
                &la_i18n::Args::new().uint("number", u64::from(index)),
            )
        });
        if !cleared.is_empty() {
            state.notices.add(
                Severity::Warning,
                NoticeContent::Info {
                    key: "notice-channel-names-cleared",
                    text: Some(cleared.join(", ")),
                },
                crate::shell::now_seconds(),
            );
            notices = true;
        }
        let limits = window_limits(bounds.length, state.view_size.pixels);
        state.decoders.reset();
        state.capture = Some(view);
        state.presentation = presentation;
        // The one flag of a channel is also what the next capture records.
        // Even "none": then Start says that no channel is chosen, and the flags show it.
        state.config.enabled_channels = state
            .presentation
            .visible_mask()
            .and(&device_channel_mask(state));
        revalidate(state);
        state.markers = markers;
        state.placement = None;
        state.snap_zoom = None;
        state.drag = None;
        let (decoder_extras, decoder_notices, decoders_dropped) =
            self.apply_decoder_sections(state, deco_section, dann_section, bounds);
        // The heights of the lanes of the instances that were restored.
        for (instance, height) in decoder_heights {
            if state.decoders.instance(instance).is_some() {
                state.presentation.set_decoder_height(instance, height);
            }
        }
        extras.extend(decoder_extras);
        notices |= decoder_notices;
        // The shown virtual lanes, read against the instances DECO restored; with the decoders of
        // an earlier version they go too, without a warning of their own.
        if let Some(section) = vlan_section.filter(|_| !decoders_dropped) {
            notices |= self.apply_vlan_section(state, section, &mut extras);
        }
        // The buses, read against the channels of the capture and the instances restored.
        state.presentation.buses.clear();
        state.presentation.next_bus_id = 0;
        if let Some(section) = buss_section {
            notices |= self.apply_buss_section(state, section, bounds.channels, &mut extras);
        }
        state.session_extras = extras;
        match window {
            Some((start, length)) => {
                state.window = ViewWindow { start, length }.clamp(&limits);
                state.auto_fit = false;
            }
            None => {
                state.window = ViewWindow::fit_all(&limits);
                state.auto_fit = true;
            }
        }
        state.progress = None;
        state.activity = Activity::Idle;
        state.unsaved = Unsaved::Clean;
        state.pending_decision = None;
        state.session_path = Some(path.to_path_buf());
        let mut changes = Changes::CAPTURE
            | Changes::DECODERS
            | Changes::PROGRESS
            | Changes::WINDOW
            | Changes::PRESENTATION
            | Changes::MARKERS
            | Changes::DECISION;
        if notices {
            changes.insert(Changes::NOTICES);
        }
        if recent {
            changes.insert(self.add_recent(state, path));
        }
        changes
    }

    /// Restores the virtual lanes of a `VLAN` section: the lanes of instances and channels that
    /// exist. Whether a notice was added.
    fn apply_vlan_section(
        &self,
        state: &mut State,
        section: &Section,
        extras: &mut Vec<Section>,
    ) -> bool {
        match crate::vlan_section::decode(&section.payload) {
            Ok(crate::vlan_section::Decoded::Lanes(lanes)) => {
                let total = lanes.len();
                let kept: Vec<_> = lanes
                    .into_iter()
                    .filter(|lane| {
                        let la_decoders::ChannelRef::Virtual { instance, channel } = lane.channel
                        else {
                            return false;
                        };
                        state.decoders.instance(instance).is_some_and(|i| {
                            self.decoders
                                .registry
                                .get(&i.setup.decoder)
                                .is_some_and(|d| usize::from(channel) < d.published(&i.setup).len())
                        })
                    })
                    .collect();
                let dropped = total.saturating_sub(kept.len());
                state.presentation.virtual_lanes = kept;
                if dropped == 0 {
                    return false;
                }
                state.notices.add(
                    Severity::Warning,
                    NoticeContent::Info {
                        key: "notice-virtual-lanes-dropped",
                        text: Some(dropped.to_string()),
                    },
                    crate::shell::now_seconds(),
                );
                true
            }
            Ok(crate::vlan_section::Decoded::Newer) => {
                // Kept untouched; the capture shows without its virtual lanes.
                extras.push(section.clone());
                state.notices.add(
                    Severity::Info,
                    NoticeContent::Info {
                        key: "notice-virtual-lanes-newer",
                        text: None,
                    },
                    crate::shell::now_seconds(),
                );
                true
            }
            Err(e) => {
                // The invalid section is dropped: it is not written back.
                report_into(state, Severity::Warning, &e);
                true
            }
        }
    }

    /// Restores the buses of a `BUSS` section (contracts/buss-section.md): a line whose channel is
    /// not in the capture or whose instance or channel is not declared is dropped; an unrecorded
    /// physical line stays as missing; a bus that breaks the rule of names with the names restored,
    /// or that is left with fewer than two lines, is dropped. Whether a notice was added.
    fn apply_buss_section(
        &self,
        state: &mut State,
        section: &Section,
        channel_count: u8,
        extras: &mut Vec<Section>,
    ) -> bool {
        let buses = match crate::buss_section::decode(&section.payload) {
            Ok(crate::buss_section::Decoded::Buses(buses)) => buses,
            Ok(crate::buss_section::Decoded::Newer) => {
                // Kept untouched; the capture shows without its buses.
                extras.push(section.clone());
                state.notices.add(
                    Severity::Info,
                    NoticeContent::Info {
                        key: "notice-buses-newer",
                        text: None,
                    },
                    crate::shell::now_seconds(),
                );
                return true;
            }
            Err(e) => {
                // The invalid section is dropped: it is not written back.
                report_into(state, Severity::Warning, &e);
                return true;
            }
        };
        let exists = |channel: la_decoders::ChannelRef| match channel {
            la_decoders::ChannelRef::Physical(index) => index < channel_count,
            la_decoders::ChannelRef::Virtual { instance, channel } => {
                state.decoders.instance(instance).is_some_and(|i| {
                    self.decoders
                        .registry
                        .get(&i.setup.decoder)
                        .is_some_and(|d| usize::from(channel) < d.published(&i.setup).len())
                })
            }
            la_decoders::ChannelRef::Constant(_) => false,
        };
        let mut kept = Vec::new();
        let mut changed: Vec<String> = Vec::new();
        for mut bus in buses {
            let before = bus.lines.len();
            bus.lines.retain(|line| exists(line.channel));
            let identifiers: Vec<(la_decoders::ChannelRef, String)> = bus
                .lines
                .iter()
                .map(|l| (l.channel, self.channel_identifier_in(state, l.channel)))
                .collect();
            let prefix = identifiers
                .first()
                .and_then(|(_, i)| crate::buses::split_number(i))
                .map_or_else(String::new, |(prefix, _)| prefix.to_owned());
            let label = if bus.name.is_empty() {
                bus.short_form(&prefix)
            } else {
                bus.name.clone()
            };
            // The names must still make this bus, with each line at the bit its number gives.
            let holds = crate::buses::bus_rule(&identifiers, |_| false).is_ok_and(|rule| {
                rule.lines.iter().all(|line| {
                    let number = rule.low.saturating_add(u32::from(line.bit));
                    bus.lines.iter().any(|l| {
                        l.channel == line.channel
                            && bus.low.checked_add(u32::from(l.bit)) == Some(number)
                    })
                })
            });
            if !holds {
                changed.push(label);
                continue;
            }
            if bus.lines.len() != before {
                changed.push(label);
            }
            kept.push(bus);
        }
        let mut id = 0_u32;
        for bus in &mut kept {
            id = id.saturating_add(1);
            bus.id = id;
        }
        state.presentation.buses = kept;
        // With no bus, the look stays the default one.
        state.presentation.next_bus_id = if id == 0 { 0 } else { id.saturating_add(1) };
        if changed.is_empty() {
            return false;
        }
        state.notices.add(
            Severity::Warning,
            NoticeContent::Info {
                key: "notice-buses-changed",
                text: Some(changed.join(", ")),
            },
            crate::shell::now_seconds(),
        );
        true
    }

    /// Takes a file out of the list of recent files (the file itself stays); `None` when it is
    /// not listed.
    pub(crate) fn remove_recent(&mut self, state: &mut State, path: &Path) -> Option<Changes> {
        let text = path.to_string_lossy();
        let recent = &mut state.settings.recent_files;
        let before = recent.len();
        recent.retain(|r| r.as_str() != text);
        (recent.len() != before).then(|| Changes::SETTINGS | self.persist_settings(state))
    }

    /// Empties the list of recent files.
    pub(crate) fn clear_recent(&mut self, state: &mut State) -> Changes {
        state.settings.recent_files.clear();
        Changes::SETTINGS | self.persist_settings(state)
    }

    /// Remembers a file in the list of recent files and saves the settings.
    fn add_recent(&mut self, state: &mut State, path: &Path) -> Changes {
        let text = path.to_string_lossy().into_owned();
        let recent = &mut state.settings.recent_files;
        recent.retain(|r| *r != text);
        recent.insert(0, text);
        recent.truncate(MAX_RECENT_FILES);
        Changes::SETTINGS | self.persist_settings(state)
    }

    /// Writes the settings file; a failure becomes a warning (the choice stays in effect).
    /// Returns what changed besides the settings themselves.
    pub(crate) fn persist_settings(&self, state: &mut State) -> Changes {
        match state
            .settings
            .save(self.settings_fs.as_ref(), &self.config.settings_path)
        {
            Ok(()) => Changes::NONE,
            Err(e) => {
                report_into(state, Severity::Warning, &e);
                Changes::NOTICES
            }
        }
    }

    /// The recent files, newest first, each marked with whether it still exists.
    #[must_use]
    pub fn recent_files(&self) -> Vec<RecentFile> {
        self.state
            .settings
            .recent_files
            .iter()
            .map(|text| {
                let path = PathBuf::from(text);
                let exists = path.is_file();
                RecentFile { path, exists }
            })
            .collect()
    }

    /// Replaces the file system of saves and loads (tests: fault injection).
    #[cfg(feature = "test-support")]
    pub fn set_session_fs(&mut self, fs: Arc<dyn la_session::harness::FileSystem>) {
        self.session_fs = fs;
    }

    /// Makes the next cuts wait before they copy anything, until released (tests: a cut that is
    /// under way, so that cancelling it can be checked).
    #[cfg(feature = "test-support")]
    pub fn hold_crop(&self, hold: bool) {
        self.crop_hold
            .store(hold, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether a save or load is running.
    #[must_use]
    pub fn operation_running(&self) -> bool {
        self.operation.is_some()
    }
}

/// The most unknown arguments named in the notice; more are shown as "…".
const MAX_UNKNOWN_SHOWN: usize = 10;
/// The most characters kept of one unknown argument.
const MAX_UNKNOWN_CHARS: usize = 64;
/// The most files waiting in the open queue; more are dropped and logged.
const MAX_QUEUED_FILES: usize = 1000;

/// A warning naming the arguments of the command line that were not understood.
pub(crate) fn report_unknown_arguments(
    state: &mut State,
    arguments: &[String],
) -> Result<Executed, Reject> {
    if arguments.is_empty() {
        return Err(Reject::Ignored(error::INVALID_COMMAND));
    }
    let mut shown: Vec<String> = arguments
        .iter()
        .take(MAX_UNKNOWN_SHOWN)
        .map(|a| crate::sanitize::sanitize_text(a, MAX_UNKNOWN_CHARS))
        .collect();
    if arguments.len() > MAX_UNKNOWN_SHOWN {
        shown.push("…".to_owned());
    }
    let text = shown.join(" ");
    tracing::warn!(target: "la_host", arguments = %text, "unknown command-line arguments");
    state.notices.add(
        Severity::Warning,
        NoticeContent::info("notice-unknown-option", Some(text)),
        crate::shell::now_seconds(),
    );
    Ok(Executed::Changed(Changes::NOTICES))
}

impl Shell {
    /// Appends the absolute paths of `paths` to the open queue (`OpenFiles`).
    pub(crate) fn queue_files(
        &mut self,
        state: &mut State,
        paths: Vec<PathBuf>,
    ) -> Result<Executed, Reject> {
        if self.closing.is_some() || state.closing_done {
            tracing::info!(target: "la_host", count = paths.len(), "files handed in while closing: dropped");
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        let before = self.open_queue.len();
        for path in paths {
            if !path.is_absolute() {
                tracing::warn!(target: "la_host", "a relative path handed in from outside: dropped");
                continue;
            }
            if self.open_queue.len() >= MAX_QUEUED_FILES {
                tracing::warn!(target: "la_host", "the open queue is full: a file was dropped");
                break;
            }
            self.open_queue.push_back(path);
        }
        let added = self.open_queue.len().saturating_sub(before);
        if added == 0 {
            return Err(Reject::Ignored(error::INVALID_COMMAND));
        }
        tracing::info!(target: "la_host", added, waiting = self.open_queue.len(), "files queued to open");
        state.queued_files = self.open_queue.len();
        Ok(Executed::Changed(Changes::ACTIVITY))
    }

    /// Empties the open queue (closing).
    pub(crate) fn clear_open_queue(&mut self, state: &mut State) {
        if !self.open_queue.is_empty() {
            tracing::info!(target: "la_host", dropped = self.open_queue.len(), "the open queue is emptied: closing");
        }
        self.open_queue.clear();
        state.queued_files = 0;
    }

    /// Opens the next queued file when tabs can be switched.
    pub(crate) fn poll_open_queue(&mut self, state: &mut State) -> Changes {
        let mut changes = Changes::NONE;
        while self.closing.is_none() && self.tabs_free(state) {
            let Some(path) = self.open_queue.pop_front() else {
                break;
            };
            state.queued_files = self.open_queue.len();
            changes.insert(Changes::ACTIVITY);
            match self.open_session(state, path) {
                Ok(Executed::Changed(more)) => changes.insert(more),
                Ok(Executed::Needs(_)) => {
                    // Opening a file never asks (feature 026); kept safe if that changes.
                    tracing::warn!(target: "la_host", "a queued file needed a decision: skipped");
                }
                Err(Reject::Failed(failure)) => {
                    report_into(state, Severity::Error, &failure);
                    changes.insert(Changes::NOTICES);
                }
                Err(Reject::Named(failure, text)) => {
                    crate::shell::report_named(state, Severity::Error, &failure, Some(text));
                    changes.insert(Changes::NOTICES);
                }
                Err(Reject::Ignored(reason)) => {
                    tracing::warn!(target: "la_host", reason, "a queued file was not opened");
                }
            }
        }
        changes
    }
}
