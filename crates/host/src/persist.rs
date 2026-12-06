//! `tabs.json`: the tabs of a run, restored at the next start
//! (`specs/026-capture-tabs/contracts/tabs-file.md`, research R4, R6).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::notices::{NoticeContent, Severity};
use crate::shell::{Shell, now_seconds, report_into};
use crate::state::{State, Unsaved};
use crate::tabs::{Document, TabKind, TabStrip};

/// The version of the file this program writes and reads.
const VERSION: u32 = 1;
/// The name of the file in the folder of the tabs.
pub(crate) const FILE: &str = "tabs.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Capture,
    Kept,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    id: u32,
    kind: Kind,
    file: Option<PathBuf>,
    temp: Option<String>,
    unsaved: bool,
    label: String,
    /// The number of a kept tab without a file ("Untitled 2"); absent in files of older runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    untitled: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct TabsFile {
    version: u32,
    shown: u32,
    next_id: u32,
    tabs: Vec<Entry>,
}

/// The name of a temporary file inside the folder, if `path` is one there.
fn temp_name(dir: &Path, path: Option<&Path>) -> Option<String> {
    let path = path?;
    (path.parent() == Some(dir))
        .then(|| path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .flatten()
}

/// Whether `name` is a plain file name of a temporary tab file.
fn is_temp_name(name: &str) -> bool {
    name.starts_with("tab-")
        && name.ends_with(".lasession")
        && !name.contains(['/', '\\'])
        && !name.contains("..")
}

/// What the file says about the tabs of `state`.
fn describe(state: &State, dir: &Path) -> TabsFile {
    let strip = &state.strip;
    let tabs = state
        .tabs
        .iter()
        .map(|view| {
            let (file, temp) = if view.id == strip.shown {
                (state.session_path.clone(), strip.shown_temp.as_deref())
            } else {
                strip.parked.get(&view.id).map_or((None, None), |d| {
                    (d.session_path.clone(), d.temp_path.as_deref())
                })
            };
            Entry {
                id: view.id,
                kind: match view.kind {
                    TabKind::Capture => Kind::Capture,
                    TabKind::Kept => Kind::Kept,
                },
                temp: temp_name(dir, temp),
                unsaved: view.unsaved,
                // Without a file, the settings of the capture (the tooltip) are what describes it.
                label: if file.is_none() {
                    view.tooltip.clone()
                } else {
                    view.label.clone()
                },
                untitled: strip.untitled.get(&view.id).copied(),
                file,
            }
        })
        .collect();
    TabsFile {
        version: VERSION,
        shown: strip.shown,
        next_id: strip.next_id,
        tabs,
    }
}

/// Reads and checks the file; `Ok(None)` when there is none.
fn read(dir: &Path) -> Result<Option<TabsFile>, String> {
    let text = match std::fs::read_to_string(dir.join(FILE)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("the file cannot be read: {e}")),
    };
    let file: TabsFile =
        serde_json::from_str(&text).map_err(|e| format!("the file is not valid: {e}"))?;
    if file.version != VERSION {
        return Err(format!("version {} is not known", file.version));
    }
    let first_is_capture = file.tabs.first().is_some_and(|t| t.kind == Kind::Capture);
    let one_capture = file.tabs.iter().filter(|t| t.kind == Kind::Capture).count() == 1;
    let mut ids: Vec<u32> = file.tabs.iter().map(|t| t.id).collect();
    ids.sort_unstable();
    ids.dedup();
    let unique = ids.len() == file.tabs.len();
    let ids_below_next = file.tabs.iter().all(|t| t.id < file.next_id);
    let temps_plain = file
        .tabs
        .iter()
        .all(|t| t.temp.as_deref().is_none_or(is_temp_name));
    if !(first_is_capture && one_capture && unique && ids_below_next && temps_plain) {
        return Err("the list of tabs is not consistent".to_owned());
    }
    Ok(Some(file))
}

impl Shell {
    /// Writes `tabs.json` when what it would say changed (atomically: a temporary file, then a
    /// rename). A failure is logged; the next change tries again.
    pub(crate) fn write_tabs_file(&mut self, state: &State) {
        if !self.config.persist_tabs {
            return;
        }
        let dir = self.config.tabs_dir.clone();
        let file = describe(state, &dir);
        let Ok(text) = serde_json::to_string_pretty(&file) else {
            return;
        };
        if self.tabs_written.as_deref() == Some(text.as_str()) {
            return;
        }
        let written = std::fs::create_dir_all(&dir).and_then(|()| {
            let part = dir.join(format!("{FILE}.part"));
            std::fs::write(&part, text.as_bytes())?;
            std::fs::rename(&part, dir.join(FILE))
        });
        match written {
            Ok(()) => self.tabs_written = Some(text),
            Err(e) => {
                tracing::warn!(target: "la_host", error = %e, "the list of tabs could not be written");
            }
        }
    }

    /// Restores the tabs of the previous run into `state` (research R6): every tab is there, not
    /// in memory; the one that was shown is read in the background. Returns whether the files of
    /// the folder that no tab names may be deleted.
    pub(crate) fn restore_tabs(&mut self, state: &mut State) -> bool {
        let dir = self.config.tabs_dir.clone();
        let file = match read(&dir) {
            Ok(Some(file)) => file,
            Ok(None) => return true,
            Err(detail) => {
                report_into(
                    state,
                    Severity::Warning,
                    &crate::error::tabs_file_damaged(detail),
                );
                // The temporary files stay for this run; they are cleaned at the next start.
                return false;
            }
        };
        let mut strip = TabStrip::new();
        strip.order.clear();
        strip.recent.clear();
        strip.next_id = file.next_id;
        let mut documents: Vec<Document> = Vec::new();
        for entry in &file.tabs {
            let kind = match entry.kind {
                Kind::Capture => TabKind::Capture,
                Kind::Kept => TabKind::Kept,
            };
            let mut document = Document::empty(entry.id, kind, state.view_size.pixels);
            document.session_path = entry.file.clone();
            document.temp_path = entry.temp.as_ref().map(|name| dir.join(name));
            document.unsaved = if entry.unsaved {
                Unsaved::Dirty
            } else {
                Unsaved::Clean
            };
            document.label = Some(entry.label.clone());
            let source = document
                .temp_path
                .clone()
                .or_else(|| document.session_path.clone());
            let has_data = entry.unsaved || entry.file.is_some();
            match source {
                Some(path) if path.is_file() => document.resident = false,
                _ if !has_data => document.resident = true,
                _ => {
                    // Its data are gone (a temporary file or the user's file is missing): the tab
                    // stays, empty, with a notice naming it.
                    document.temp_path = None;
                    document.resident = true;
                    if document.session_path.is_none() {
                        document.unsaved = Unsaved::Clean;
                    }
                    state.notices.add(
                        Severity::Warning,
                        NoticeContent::info(
                            "notice-tab-restore-failed",
                            Some(self.entry_name(entry)),
                        ),
                        now_seconds(),
                    );
                }
            }
            if let Some(number) = entry.untitled {
                strip.untitled.insert(entry.id, number);
            }
            strip.order.push(entry.id);
            documents.push(document);
        }
        let shown = if strip.order.contains(&file.shown) {
            file.shown
        } else {
            strip.order.first().copied().unwrap_or(0)
        };
        strip.shown = shown;
        strip.recent = vec![shown];
        let mut shown_document = None;
        for document in documents {
            if document.id == shown {
                shown_document = Some(document);
            } else {
                strip.parked.insert(document.id, document);
            }
        }
        state.strip = strip;
        if let Some(document) = shown_document {
            let source = (!document.resident)
                .then(|| {
                    document
                        .temp_path
                        .clone()
                        .or_else(|| document.session_path.clone())
                })
                .flatten();
            crate::tabs::unpark(state, document);
            if let Some(path) = source {
                let _ = self.begin_load(state, path, crate::sessions::LoadTarget::Tab(shown));
            }
        }
        true
    }

    /// The name of a tab of the file as its row shows it.
    fn entry_name(&self, entry: &Entry) -> String {
        use la_i18n::{Args, Key};
        if let Some(name) = entry.file.as_deref().and_then(Path::file_name) {
            if entry.kind == Kind::Kept {
                return name.to_string_lossy().into_owned();
            }
        }
        match (entry.kind.clone(), entry.untitled) {
            (Kind::Capture, _) => self
                .localizer
                .message(&Key::from_static("tabs-capture"), &Args::new()),
            (Kind::Kept, Some(number)) => self.localizer.message(
                &Key::from_static("tabs-untitled"),
                &Args::new().uint("number", u64::from(number)),
            ),
            (Kind::Kept, None) => entry.label.clone(),
        }
    }

    /// Deletes the temporary files of the folder that no tab names.
    pub(crate) fn remove_orphans(&self, state: &State) {
        let dir = &self.config.tabs_dir;
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut named: Vec<PathBuf> = state
            .strip
            .parked
            .values()
            .filter_map(|d| d.temp_path.clone())
            .collect();
        named.extend(state.strip.shown_temp.clone());
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if is_temp_name(&name) && !named.contains(&path) {
                crate::tabs::discard_temp(Some(&path));
            }
        }
    }
}
