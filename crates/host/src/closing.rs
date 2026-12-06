//! Closing the program without questions (`specs/026-capture-tabs/research.md` R5): a running
//! capture is stopped and kept, every unsaved tab in memory is written to its temporary file, the
//! list of tabs is written, then `closing_done` says the application may exit. A write that fails
//! raises `Guarded::CloseFailed`.

use std::collections::VecDeque;
use std::path::PathBuf;

use la_session::SaveOperation;

use crate::command::{Changes, Decision, Guarded};
use crate::residency::temp_path;
use crate::shell::{Executed, Reject, Shell};
use crate::state::{Activity, State, Unsaved};

/// Closing under way.
pub(crate) struct Closing {
    /// The tabs still to write; `None` until the capture and the user's save have ended.
    queue: Option<VecDeque<u32>>,
    total: u32,
    done: u32,
    failed: Vec<u32>,
    current: Option<(u32, PathBuf, SaveOperation)>,
}

impl Shell {
    /// `RequestClose` and `Quit`.
    pub(crate) fn request_close(&mut self, state: &mut State) -> Result<Executed, Reject> {
        if self.closing.is_some() || state.closing_done {
            return Err(Reject::Ignored(crate::error::INVALID_COMMAND));
        }
        // A question that is open is dropped: closing asks nothing.
        state.pending_decision = None;
        // Files handed in from outside are not opened any more.
        self.clear_open_queue(state);
        if let Some(run) = &self.running {
            run.acquisition.stop();
        }
        // A load or a cut is abandoned; a save of the user's file is let finish.
        if let Some(operation) = &self.operation {
            if !matches!(operation, crate::sessions::Operation::Save { .. }) {
                operation.cancel();
            }
        }
        if let Some(unload) = self.unload.take() {
            unload.cancel();
        }
        self.clear_decoder_runtime();
        self.closing = Some(Closing {
            queue: None,
            total: 0,
            done: 0,
            failed: Vec::new(),
            current: None,
        });
        state.activity = Activity::Closing { done: 0, total: 0 };
        let changes = Changes::ACTIVITY | Changes::DECISION | self.poll_closing(state);
        Ok(Executed::Changed(changes))
    }

    /// Moves closing on; `QUIT` once everything is written.
    pub(crate) fn poll_closing(&mut self, state: &mut State) -> Changes {
        let Some(mut closing) = self.closing.take() else {
            return Changes::NONE;
        };
        let mut changes = Changes::NONE;
        // The capture ends and the save of the user's file finishes first.
        if self.running.is_some() || self.operation.is_some() {
            closing_activity(state, &closing);
            self.closing = Some(closing);
            return Changes::ACTIVITY;
        }
        if closing.queue.is_none() {
            let mut queue: VecDeque<u32> = VecDeque::new();
            if state.capture.is_some() && state.unsaved != Unsaved::Clean {
                queue.push_back(state.strip.shown);
            }
            for id in &state.strip.order {
                let resident_unsaved = state
                    .strip
                    .parked
                    .get(id)
                    .is_some_and(|d| d.resident && d.capture.is_some() && d.is_unsaved());
                if resident_unsaved {
                    queue.push_back(*id);
                }
            }
            closing.total = u32::try_from(queue.len()).unwrap_or(u32::MAX);
            closing.queue = Some(queue);
            changes.insert(Changes::ACTIVITY);
        }
        if let Some((id, path, op)) = closing.current.take() {
            match op.outcome() {
                None => closing.current = Some((id, path, op)),
                Some(outcome) => {
                    closing.done = closing.done.saturating_add(1);
                    changes.insert(Changes::ACTIVITY);
                    match outcome {
                        Ok(_) => set_temp(state, id, path),
                        Err(e) => {
                            tracing::warn!(target: "la_host", code = e.code(), detail = e.detail(), "a tab could not be kept for the next start");
                            crate::tabs::discard_temp(Some(&path));
                            closing.failed.push(id);
                        }
                    }
                }
            }
        }
        if closing.current.is_none() {
            let next = closing.queue.as_mut().and_then(VecDeque::pop_front);
            if let Some(id) = next {
                match self.start_temp_write(state, id) {
                    Ok((path, op)) => closing.current = Some((id, path, op)),
                    Err(e) => {
                        tracing::warn!(target: "la_host", code = e.code(), detail = e.detail(), "a tab could not be kept for the next start");
                        closing.done = closing.done.saturating_add(1);
                        closing.failed.push(id);
                    }
                }
                changes.insert(Changes::ACTIVITY);
            }
        }
        let finished =
            closing.current.is_none() && closing.queue.as_ref().is_some_and(VecDeque::is_empty);
        if !finished {
            closing_activity(state, &closing);
            self.closing = Some(closing);
            return changes;
        }
        state.activity = Activity::Idle;
        self.write_tabs_file(state);
        if closing.failed.is_empty() {
            state.closing_done = true;
            changes.insert(Changes::QUIT | Changes::ACTIVITY | Changes::TABS);
        } else {
            state.pending_decision = Some(Guarded::CloseFailed {
                tabs: closing.failed,
            });
            changes.insert(Changes::DECISION | Changes::ACTIVITY);
        }
        changes
    }

    /// Starts writing tab `id` (shown or not) to its temporary file.
    fn start_temp_write(
        &mut self,
        state: &State,
        id: u32,
    ) -> Result<(PathBuf, SaveOperation), la_core::Error> {
        let data = if id == state.strip.shown {
            crate::sessions::session_data(self, state)?
        } else {
            let document = state
                .strip
                .parked
                .get(&id)
                .cloned()
                .ok_or_else(|| crate::error::internal("the tab to keep is gone"))?;
            let mut view = state.clone();
            let _ = crate::tabs::park(&mut view);
            crate::tabs::unpark(&mut view, document);
            crate::sessions::session_data(self, &view)?
        };
        std::fs::create_dir_all(&self.config.tabs_dir).map_err(|e| {
            crate::error::tab_unload_failed(format!("the folder of the tabs cannot be made: {e}"))
        })?;
        let path = temp_path(&self.config.tabs_dir, id);
        #[cfg(feature = "test-support")]
        let op = la_session::harness::start_save_with(
            std::sync::Arc::clone(&self.session_fs),
            path.clone(),
            data,
        );
        #[cfg(not(feature = "test-support"))]
        let op = la_session::start_save(path.clone(), data);
        Ok((path, op))
    }

    /// The answer to `Guarded::CloseFailed`: `Discard` closes anyway, `Cancel` goes back, `Save`
    /// shows the first of those tabs and saves it (asking for a name when it has no file).
    pub(crate) fn decide_close_failed(
        &mut self,
        state: &mut State,
        tabs: Vec<u32>,
        decision: Decision,
    ) -> Result<Executed, Reject> {
        state.pending_decision = None;
        match decision {
            Decision::Cancel => Ok(Executed::Changed(Changes::DECISION)),
            Decision::Discard => {
                state.closing_done = true;
                Ok(Executed::Changed(Changes::DECISION | Changes::QUIT))
            }
            Decision::Save => {
                let Some(first) = tabs.first().copied() else {
                    return Ok(Executed::Changed(Changes::DECISION));
                };
                let mut changes = Changes::DECISION;
                if first != state.strip.shown {
                    if let Executed::Changed(shown) = self.show_tab(state, first)? {
                        changes.insert(shown);
                    }
                }
                let path = state
                    .session_path
                    .clone()
                    .ok_or(Reject::Ignored(crate::command::NEEDS_PATH))?;
                if let Executed::Changed(started) = self.begin_save(state, path)? {
                    changes.insert(started);
                }
                Ok(Executed::Changed(changes))
            }
        }
    }
}

impl Shell {
    /// Puts a question on screen as if a command had raised it (tests of the dialogs).
    #[cfg(feature = "test-support")]
    pub fn force_decision(&mut self, guarded: Guarded) {
        self.state.pending_decision = Some(guarded);
        self.state.version = self.state.version.saturating_add(1);
    }
}

/// The activity while closing, with how far it has come.
fn closing_activity(state: &mut State, closing: &Closing) {
    state.activity = Activity::Closing {
        done: closing.done,
        total: closing.total,
    };
}

/// Notes the temporary file of tab `id`.
fn set_temp(state: &mut State, id: u32, path: PathBuf) {
    if id == state.strip.shown {
        state.strip.shown_temp = Some(path);
    } else if let Some(document) = state.strip.parked.get_mut(&id) {
        document.temp_path = Some(path);
    }
}
