//! At most two captures in memory (`specs/026-capture-tabs/research.md` R3).
//!
//! After a tab is shown, the tabs that are not among the two most recently shown leave memory: a
//! clean tab with a file just drops its capture (the file is the copy); an unsaved one is first
//! written to its temporary file in the background. Showing such a tab reads it back.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use la_core::Error;
use la_session::{SaveOperation, Session};

use crate::capture::CaptureOrigin;
use crate::command::Changes;
use crate::notices::{NoticeContent, Severity};
use crate::shell::{Shell, now_seconds, report_into};
use crate::state::{State, Unsaved};
use crate::tabs::{Document, label_of, show};
use crate::window::ViewWindow;

/// How many tabs keep their capture in memory.
pub(crate) const RESIDENT: usize = 2;

/// A tab being written to its temporary file.
pub(crate) struct Unload {
    id: u32,
    path: PathBuf,
    op: SaveOperation,
}

impl Unload {
    /// Stops the write; the partial file is removed.
    pub(crate) fn cancel(self) {
        self.op.cancel();
        crate::tabs::discard_temp(Some(&self.path));
    }
}

/// The temporary file of tab `id`.
pub(crate) fn temp_path(dir: &Path, id: u32) -> PathBuf {
    dir.join(format!("tab-{id}.lasession"))
}

/// The tabs that should leave memory: resident, parked, not among the most recently shown.
fn candidates(state: &State) -> Vec<u32> {
    let keep: Vec<u32> = state.strip.recent.iter().take(RESIDENT).copied().collect();
    state
        .strip
        .order
        .iter()
        .copied()
        .filter(|id| !keep.contains(id))
        .filter(|id| {
            state
                .strip
                .parked
                .get(id)
                .is_some_and(|d| d.resident && !d.unload_failed)
        })
        .collect()
}

impl Shell {
    /// Whether a tab is being written to its temporary file.
    #[must_use]
    pub fn unloading(&self) -> bool {
        self.unload.is_some()
    }

    /// Lets the capture of `document` leave memory.
    fn drop_data(&self, document: &mut Document) {
        let (label, _) = label_of(
            &self.localizer,
            document.kind,
            document.session_path.as_deref(),
            document.capture.as_ref(),
            document.label.as_deref(),
            None,
        );
        document.label = Some(label);
        document.capture = None;
        document.progress = None;
        document.resident = false;
    }

    /// Ends a finished unload and starts the next one; drops clean captures at once.
    pub(crate) fn poll_residency(&mut self, state: &mut State) -> Changes {
        let mut changes = Changes::NONE;
        if let Some(outcome) = self.unload.as_ref().and_then(|u| u.op.outcome()) {
            if let Some(unload) = self.unload.take() {
                changes.insert(self.finish_unload(state, unload, outcome.map(|_| ())));
            }
        }
        for id in candidates(state) {
            let Some(document) = state.strip.parked.get(&id) else {
                continue;
            };
            // Nothing to keep: an empty tab, or a clean one whose file is the copy.
            let nothing_to_write = document.capture.is_none()
                || (document.unsaved == Unsaved::Clean && document.session_path.is_some());
            if nothing_to_write {
                let mut document = document.clone();
                self.drop_data(&mut document);
                state.strip.parked.insert(id, document);
                changes.insert(Changes::TABS);
            }
        }
        if self.unload.is_none() && self.operation.is_none() && self.running.is_none() {
            if let Some(id) = candidates(state).first().copied() {
                changes.insert(self.start_unload(state, id));
            }
        }
        changes
    }

    /// Starts writing tab `id` to its temporary file.
    fn start_unload(&mut self, state: &mut State, id: u32) -> Changes {
        let Some(document) = state.strip.parked.get(&id).cloned() else {
            return Changes::NONE;
        };
        // The data of the file are made from a copy of the state that shows that tab.
        let mut view = state.clone();
        let _ = crate::tabs::park(&mut view);
        crate::tabs::unpark(&mut view, document);
        let path = temp_path(&self.config.tabs_dir, id);
        let data = std::fs::create_dir_all(&self.config.tabs_dir)
            .map_err(|e| {
                crate::error::internal(format!("the folder of the tabs cannot be made: {e}"))
            })
            .and_then(|()| crate::sessions::session_data(self, &view));
        match data {
            Ok(data) => {
                #[cfg(feature = "test-support")]
                let op = la_session::harness::start_save_with(
                    Arc::clone(&self.session_fs),
                    path.clone(),
                    data,
                );
                #[cfg(not(feature = "test-support"))]
                let op = la_session::start_save(path.clone(), data);
                self.unload = Some(Unload { id, path, op });
                Changes::NONE
            }
            Err(e) => self.unload_failed(state, id, &e),
        }
    }

    fn finish_unload(
        &mut self,
        state: &mut State,
        unload: Unload,
        outcome: Result<(), Arc<Error>>,
    ) -> Changes {
        let Unload { id, path, .. } = unload;
        if let Err(e) = outcome {
            crate::tabs::discard_temp(Some(&path));
            return self.unload_failed(state, id, &e);
        }
        let still_out = candidates(state).contains(&id);
        if let Some(document) = state.strip.parked.get_mut(&id) {
            document.temp_path = Some(path);
            if still_out {
                let mut document = document.clone();
                self.drop_data(&mut document);
                state.strip.parked.insert(id, document);
            }
            return Changes::TABS;
        }
        if state.strip.shown == id {
            // Shown again meanwhile: the file is a copy that is rewritten before the next unload.
            state.strip.shown_temp = Some(path);
        } else {
            // The tab was closed meanwhile.
            crate::tabs::discard_temp(Some(&path));
        }
        Changes::NONE
    }

    /// The tab stays in memory; the user is told once per run.
    fn unload_failed(&mut self, state: &mut State, id: u32, error: &Error) -> Changes {
        tracing::warn!(target: "la_host", code = error.code(), detail = error.detail(), "a tab could not be written to its temporary file");
        if let Some(document) = state.strip.parked.get_mut(&id) {
            document.unload_failed = true;
        }
        // `poll` keeps the state only when something changed: the mark is a change of the row.
        if self.unload_reported {
            return Changes::TABS;
        }
        self.unload_reported = true;
        let error = crate::error::tab_unload_failed(error.detail().to_owned());
        report_into(state, Severity::Warning, &error);
        Changes::NOTICES | Changes::TABS
    }

    /// Shows a tab whose capture is not in memory, with the frame it showed last, and reads the
    /// capture from its temporary file or its file. A tab with neither is shown empty.
    pub(crate) fn show_unloaded(
        &mut self,
        state: &mut State,
        id: u32,
    ) -> Option<Result<crate::shell::Executed, crate::shell::Reject>> {
        let document = state.strip.parked.get(&id)?;
        if document.resident {
            return None;
        }
        let source = document
            .temp_path
            .clone()
            .or_else(|| document.session_path.clone());
        match source {
            Some(path) => {
                let started = self.begin_load(state, path, crate::sessions::LoadTarget::Tab(id));
                Some(started.map(|executed| match executed {
                    crate::shell::Executed::Changed(mut changes) => {
                        changes.insert(self.show_reading(state, id));
                        crate::shell::Executed::Changed(changes)
                    }
                    other => other,
                }))
            }
            None => {
                if let Some(document) = state.strip.parked.get_mut(&id) {
                    document.resident = true;
                }
                None
            }
        }
    }

    /// The capture of tab `id` was read: the tab is shown with it.
    pub(crate) fn apply_reloaded(
        &mut self,
        state: &mut State,
        id: u32,
        session: &Session,
        path: &Path,
    ) -> Changes {
        // The tab is shown while it is read (with its last frame), so it is read in place; another
        // one is shown first.
        let (file, unsaved, temp, mut changes) = if state.strip.shown == id {
            (
                state.session_path.clone(),
                state.unsaved,
                state.strip.shown_temp.clone(),
                Changes::TABS,
            )
        } else {
            let Some(document) = state.strip.parked.get(&id) else {
                return Changes::NONE;
            };
            let kept = (
                document.session_path.clone(),
                document.unsaved,
                document.temp_path.clone(),
            );
            if !show(state, id) {
                return Changes::NONE;
            }
            (kept.0, kept.1, kept.2, self.after_show(state))
        };
        // A tab shown in this run (it has a frame) stays where it was left: a clean file does not
        // keep a zoom of its tab. One restored at start takes the view of its file.
        let left = state
            .strip
            .shown_frame
            .is_some()
            .then_some((state.window, state.auto_fit));
        changes.insert(self.apply_loaded(state, session, path, false));
        state.strip.shown_is_resident();
        if let Some((window, auto_fit)) = left {
            let length = state.capture.as_ref().map_or(0, |c| c.snapshot.length());
            let limits = crate::shell::window_limits(length, crate::shell::plan_pixels(state));
            state.auto_fit = auto_fit;
            state.window = if auto_fit {
                ViewWindow::fit_all(&limits)
            } else {
                window.clamp(&limits)
            };
            changes.insert(Changes::WINDOW);
        }
        // Read from the temporary file, it is still the tab of its own file (or of none), with
        // the changes that are not saved.
        state.session_path = file.clone();
        state.unsaved = unsaved;
        state.strip.shown_temp = temp;
        if let Some(capture) = &mut state.capture {
            capture.origin = file.map_or(CaptureOrigin::Acquired, CaptureOrigin::File);
        }
        // A copy that waited for this tab.
        if let Some(copy) = self.pending_copy.take() {
            if copy.to == id {
                changes.insert(self.apply_copy(state, &copy));
            }
        }
        changes
    }

    /// Reading tab `id` back was cancelled: the tab shown before it is shown again (it is in
    /// memory); tab `id` stays out of memory with its last frame.
    pub(crate) fn reload_cancelled(&mut self, state: &mut State, id: u32) -> Changes {
        if state.strip.shown != id {
            return Changes::NONE;
        }
        let Some(previous) = state.strip.recent.get(1).copied() else {
            return Changes::NONE;
        };
        if !show(state, previous) {
            return Changes::NONE;
        }
        self.after_show(state)
    }

    /// The capture of tab `id` could not be read: the tab is shown empty, with a notice naming it.
    pub(crate) fn reload_failed(&mut self, state: &mut State, id: u32, error: &Error) -> Changes {
        tracing::warn!(target: "la_host", code = error.code(), detail = error.detail(), "a tab could not be read back");
        let mut changes = if state.strip.shown == id {
            // Its last frame goes: the tab is empty now.
            state.strip.shown_is_resident();
            crate::tabs::discard_temp(state.strip.shown_temp.take().as_deref());
            if state.session_path.is_none() {
                state.unsaved = Unsaved::Clean;
            }
            Changes::TABS
        } else {
            let Some(document) = state.strip.parked.get_mut(&id) else {
                return Changes::NONE;
            };
            document.resident = true;
            document.capture = None;
            crate::tabs::discard_temp(document.temp_path.take().as_deref());
            if document.session_path.is_none() {
                document.unsaved = Unsaved::Clean;
            }
            if !show(state, id) {
                return Changes::NONE;
            }
            self.after_show(state)
        };
        let label = state
            .tabs
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.label.clone())
            .unwrap_or_default();
        state.notices.add(
            Severity::Warning,
            NoticeContent::info("notice-tab-restore-failed", Some(label)),
            now_seconds(),
        );
        changes.insert(Changes::NOTICES);
        changes
    }
}
