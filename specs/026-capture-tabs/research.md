# Research: tabs for several captures

## R1. Where a tab's data live: the swap design

- **Decision**: a `Document` struct holds every per-capture field that `State` has today: `capture`, `progress`,
  `presentation`, `markers`, `window`, `auto_fit`, `session_path`, `session_extras`, `unsaved`, the decoder instances and
  results (`DecoderState` minus the global catalogue and limits), `placement`, `snap_zoom`, `drag`, `pending_decision` when
  it concerns the capture. The shown document's fields stay in `State` where they are; the other documents live in
  `TabStrip`. Showing tab *k* swaps the current fields into the strip slot of the shown tab and moves slot *k*'s fields into
  `State` (`std::mem::swap`/`take`, no copy of sample data: snapshots are reference-counted).
- **Rationale**: about 200 commands and the whole plan builder read `state.capture`, `state.presentation`, ...; turning
  them into `state.tabs[shown].capture` everywhere would be a large, risky rewrite for no user value. The swap keeps them
  unchanged and makes "the shown tab" the only one commands act on, which is exactly FR-002/FR-005.
- **Alternatives**: an indexed `Vec<Document>` with accessors (cleaner long-term, much larger change now; can be done later
  behind the same API); one `Shell` per tab (duplicates devices, settings, notices and the decoder runtime).

### R1 field list

`State` (`crates/host/src/state.rs`):

| Field | Kind | Note |
|---|---|---|
| `version`, `versions` | global | bumped by every change, as today |
| `activity` | global | a capture or a cut runs in the shown tab only (R2) |
| `unsaved` | per tab | |
| `view_size` | global | the window's size in pixels |
| `window`, `auto_fit` | per tab | the zoom and position |
| `devices`, `selected_device`, `device_action` | global | |
| `config`, `config_problems` | global | the next capture's settings; an open tab does not change them on show |
| `capture`, `progress` | per tab | `progress` is `None` in every parked tab (switching is locked while a capture runs) |
| `presentation`, `markers` | per tab | |
| `placement`, `snap_zoom`, `drag` | per tab | gestures under way; reset to `None` on park |
| `session_path`, `session_extras` | per tab | |
| `operation` | global | the one save/load/cut (switching locked while it runs) |
| `snap`, `follow_latest` | global | preferences of the view, not of a capture |
| `pending_decision` | global | a question about the shown tab; switching is refused while one is open |
| `notices`, `settings`, `language`, `side_panel` | global | |
| `decoders.catalogue`, `.save_results`, `.limits` | global | |
| `decoders.instances`, `.refusal`, `.selection`, `.next_id`, `.kept` | per tab | |

`Shell` (`crates/host/src/shell.rs`): `state`, `localizer`, `config`, `settings_fs`, `registry`, `action`, `running`,
`operation`, `crop_hold`, `session_fs`, `test_failures` are global. `DecoderRuntime` (`decoders.rs`): `registry`, `budget`,
`deadlines`, `chunk_limits`, `thread_cap`, `pending_limit`, `loading` are global; `results` and `streams` are per tab and
move with the document when no job runs and nothing loads (`jobs` empty, `queue` empty); otherwise the runtime is cleared
on park and the decoders rerun on show (`restart_decoders`). `jobs` and `queue` never move.

### Implementation notes (deviations found while building)

- The `TabStrip` lives in `State` (a crate-private field), not in `Shell`: `apply` runs every command on a clone of the
  state and drops it when the command fails, so the strip rolls back together with the shown tab's fields. Parked
  documents are cheap to clone (snapshots are shared; decoder results stay in the shell).
- Decoder instance ids are per tab, while the decoder runtime is keyed by id, so the runtime is cleared on every switch
  and the shown tab's decoders run again (`restart_decoders`); results are not moved between tabs.
- `ClearCaptureTab` is not a separate command: the tab menu's **Clear** sends `NewCapture`, which already shows the
  Capture tab first and asks (`Guarded::NewCapture`) when it is unsaved.
- Showing a tab makes the next capture record the channels it shows (as opening a file always did); an empty tab shows
  the channels the next capture records.

## R2. Background work and tab switching

- **Decision**: switching tabs (show, next, previous, close of another tab is fine) is **not allowed while a capture runs
  or while a save, load or cut runs** (`Outcome::Ignored`, the tab row shows the tabs disabled with a tooltip). A new capture
  first shows the Capture tab. Decoders of a tab that is hidden or unloaded are cancelled; finished results stay in its
  document (and in its temp file when it is saved there); unfinished ones rerun when the tab is shown.
- **Rationale**: the acquisition, the session operation and the decoder runtime are single instances in the shell that
  write into "the shown capture"; keeping them bound to the shown tab avoids routing their results into parked documents.
  The spec requires the capture to land in the Capture tab and the window to switch there (US1 s3), which holds; it does
  not require browsing other tabs during a capture.
- **Recorded limitation**: browsing other tabs during a capture is a possible later improvement (it needs the running
  capture to update a parked document).

## R3. Residency: at most two captures in memory

- **Decision**: a most-recently-shown list; after every show, documents beyond the first two are unloaded:
  - clean and with a file → drop `capture` and decoder results, keep the rest of the metadata needed for the label (file
    path, capture description) and nothing else (the file is the copy; on show it is loaded again, and the view, names,
    markers and decoders come from the file as for **Open**);
  - unsaved (or a Capture tab with data and no file) → start a background save to its temp file
    (`SaveOperation`, the same writer as **Save**, atomic); when it finishes, drop the data; while it runs the document stays
    loaded (three may briefly be in memory);
  - a temp save fails → the document stays loaded, one notice (`host.tab_unload_failed`) per run, retried at the next
    unload.
  Showing an unloaded tab starts a `LoadOperation` from its temp file (if any) or its file, with the existing progress
  dialog and Cancel (Cancel shows the previous tab again).
- **As built (2026-12-06, user's request)**: every document keeps the `FramePlan` it showed when it was hidden
  (`Document::frame`, an `Arc`; computed once from the committed state, the cost of one plan). Showing an unloaded tab
  switches to it at once: the tab is shown without its capture while it is read, and `Shell::frame_plan` returns that
  frame (if the width is the same) until the capture is in. The tab keeps its own view (window, auto-fit) when read
  back, since a clean file does not record a zoom made in the tab. A tab restored at start has no frame (it is not kept
  in `tabs.json`) and takes the view of its file. The application shows no progress dialog for such a read unless it
  lasts longer than two seconds (`READING_QUIET`); then the dialog and its Cancel appear as for any load.
- **Unsaved state**: a document restored from a temp file is unsaved; one restored from its own file is clean.
- **Rationale**: FR-014, SC-007; reuses load/save, which already validate, report and run in the background.

## R4. Where the temporary files and the strip are

- **Decision**: `<local data dir>/tabs/` from `directories::ProjectDirs::from("", "", "logic-analyzer").data_local_dir()`
  (Windows `%LOCALAPPDATA%\logic-analyzer\data\tabs`, Debian `~/.local/share/logic-analyzer/tabs`); fallback
  `temp_dir()/logic-analyzer/tabs`. Files: `tabs.json` and `tab-<id>.lasession`, `<id>` a number unique within the strip.
  Written through the session file-system abstraction (temp + rename), so tests inject faults. Orphan `tab-*.lasession`
  files not named by `tabs.json` are deleted at start; a temp file is deleted when its tab is saved to a user file,
  discarded, cleared or closed.
- **Rationale**: FR-015; local (not roaming) data; separate from the config folder that holds `settings.json`.

## R5. Closing the program

- **Decision**: `Command::RequestClose` (and `Quit`) no longer raise `Guarded::Close`/`Quit`. They: stop a running capture
  (its data kept in the Capture tab), cancel decoders, then for every *loaded* unsaved document start its temp save; the
  state shows `Activity::Closing` with progress; when all have finished and `tabs.json` is written, the state says
  `closing_done = true` and the shell (`la-app`) exits. If any write failed, a decision `Guarded::CloseFailed { tabs }`
  offers **Save** (runs Save/Save as for those tabs one by one), **Close anyway** and **Cancel** (back to normal).
  Unloaded unsaved tabs are already in their temp files. The `close_choice` remembered answer in the settings is no longer
  consulted for closing (still for new capture, open-over, clear, close tab).
- **Rationale**: FR-006 and the clarification (A); the constitution's "unsaved capture preserved on close" is met by
  the temp files.
- **Host API**: semantics of `RequestClose`/`Quit` change → major version 3.0.

## R6. Restoring at start

- **Decision**: `Shell::new` reads `tabs.json`; an unknown version or a damaged file → start with an empty Capture tab and
  a warning notice (the temp files are left for one run, then cleaned as orphans). Each entry becomes an unloaded document
  (label from the stored description); the stored shown tab is loaded in the background (progress dialog), so the window
  appears at once. A missing/damaged temp file or a missing user file → the tab stays with an empty capture and a notice
  naming it (`host.tab_restore_failed`), so the person can see and close it.
- **Rationale**: FR-016, SC-008, spec edge cases.

## R7. Commands

| Command | Rule |
|---|---|
| `ShowTab(id)`, `NextTab`, `PreviousTab` | ignored during a capture or operation (R2); wrap at the ends |
| `KeepCapture` (`>>`) | Capture tab has data and no capture runs; inserts a new document right after it, holding the Capture tab's document; the Capture tab becomes empty (no file) and stays shown, ready for the next capture, as in Saleae Logic 1 |
| `CloseTab(id)` | not the Capture tab; unsaved → `Guarded::CloseTab(id)` (Save/Discard/Cancel, remembered answer applies); deletes the temp file |
| `ClearCaptureTab` | Capture tab only; unsaved → guarded like a new capture |
| `CopyToTab { from, to, what }` | `what` = `Decoders`, `ChannelSettings`, `All`; an unloaded target is loaded first (background) and the copy is applied when it is in memory; marks the target unsaved |
| `OpenSession(path)` | if a tab has that path → show it; else a new document at the right end, loaded there; never touches the Capture tab |
| `SaveSession`, `SaveSessionAs` | the shown tab; Save as onto a path open in another tab → `Guarded::OverwriteOpenFile` |

Channel settings are copied per analyzer input number (`Presentation` entries: name, colour, enabled, height, order);
decoders are copied as their `Setup` (options and channel assignments) and rerun on the target.

## R8. The tab row in `la-app`

- **Decision**: a row above the status line, as wide as the signals (the side panel runs from the menus down to the status
  line, which stays as wide as the window; user's decision on 2026-12-05): the Capture tab, the `>>` button, then the other tabs in a horizontal
  `scrollable`; each tab is a button with its label, an unsaved mark; a right click opens a
  small menu drawn by the app's existing overlay/popup approach (the same one used for other pop-ups), with **Close** /
  **Clear** and **Copy →** submenus listing the other tabs. Labels and tooltips come from the host (`TabView.label`,
  `TabView.tooltip`), formatted and localized there.
- **Shortcuts**: next tab `Ctrl+Tab` / `Ctrl+PageDown`, previous `Ctrl+Shift+Tab` / `Ctrl+PageUp`, close tab `Ctrl+W`;
  added to the host shortcut table (checked for conflicts by its test). **To verify** that iced delivers `Ctrl+Tab` on both
  systems; the PageUp/PageDown pair is the fallback.
- **As built**: the table holds one accelerator per entry, so it has `Ctrl+PageDown`/`Ctrl+PageUp` (shown in the View
  menu) and `Ctrl+W`; the app maps `Ctrl+Tab`/`Ctrl+Shift+Tab` onto those entries in `entry_for` (unit test
  `ctrl_tab_and_ctrl_page_keys_move_between_the_tabs_and_ctrl_w_closes_one`). The app reads keys from the window's event
  subscription, which sees `Tab` before any focus handling. The check by hand on Windows and Debian is part of the
  quickstart walk-through (T034).
- **Exit**: the app exits when the host reports `closing_done`, instead of after the old question.

## R9. The Capture tab and files

- The Capture tab can have a file (after Save as). `>>` moves the document with its file to the new tab and leaves the
  Capture tab without a file. A new capture into a Capture tab that has a file and no unsaved changes replaces it without a
  question (the file is untouched), as today.

## R10. Host API version and documents

- `HOST_API_VERSION` 2.8 → 3.0; `docs/host-api.md` gets the tab commands, `State::tabs`, `Activity::Closing`,
  `closing_done`, the new guarded decisions, the new notice codes, and the changed close semantics (in the compatibility
  section). The `host_api_doc` test keeps them in step.

## R11. Testing

- `crates/host/tests/tabs.rs`: keep/show/close/clear; capture always into the Capture tab; save acts on the shown tab only;
  open the same file twice; residency never above two after the unload operations finish; unsaved unload writes a temp
  file and reload restores everything; temp write failure keeps the tab loaded and reports once; restore of order, shown
  tab, unsaved marks; damaged `tabs.json`; missing temp file; close writes all and sets `closing_done`; close with a failing
  write raises `CloseFailed`; copy channel settings by input number; copy decoders replaces; orphan cleanup.
- `la-app`: the tab row renders the strip, the context menu messages map to the commands, the exit waits for `closing_done`.

## R12. Out of scope

Browsing tabs during a capture (R2), dragging tabs to reorder, several windows, restoring the zoom of a clean file tab
beyond what its file stores, the file association (feature 025).
