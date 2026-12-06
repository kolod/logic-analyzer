---

description: "Task list for tabs for working with several captures at once"
---

# Tasks: Tabs for working with several captures at once

**Input**: Design documents from `/specs/026-capture-tabs/`

**Prerequisites**: plan.md, spec.md (with clarifications), research.md (R1–R12), data-model.md,
contracts/host-api-tabs.md, contracts/tabs-file.md, quickstart.md

**Tests**: Included. Constitution III: every host rule gets a failing test first in `crates/host/tests/tabs.rs` (and the
existing `unsaved_guard.rs` is updated for the new close semantics before the code changes). UI tests follow the
existing style at the end of `crates/app/src/app.rs`.

**Organization**: Phase 2 builds the tab strip inside the host (the swap design, R1) with no visible change; then one
phase per user story. US1–US3 are all P1 and together form the MVP (tabs that keep, open, save and close safely, with
residency and restore, since closing now depends on them).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US5

## Phase 1: Setup

- [X] T001 Read `crates/host/src/state.rs`, `shell.rs`, `sessions.rs`, `capture.rs`, `decoders.rs` and list in
  `specs/026-capture-tabs/research.md` (new section "R1 field list") every `State` field and every `Shell` field, marked
  *per tab* (moves into `Document`) or *global*; include `DecoderState` split (instances/results per tab, catalogue/limits
  global) and where `pending_decision` and `operation` belong; this list drives T005
- [X] T002 [P] Add the new i18n keys of contracts/host-api-tabs.md (Text, notices) and the questions (`CloseTab`,
  `ClearCaptureTab`, `CloseFailed`, `OverwriteOpenFile`) in English to `resources/i18n/en/ui.ftl` and
  `resources/i18n/en/errors.ftl`, then the five other languages in `resources/i18n/{de,fr,es,ja,uk}/` (same keys), and run
  `cargo test -p la-i18n` (parity test)

## Phase 2: Foundational (blocks every story)

- [X] T003 Write `crates/host/tests/tabs.rs` with the first failing tests: a new shell has one tab, the Capture tab, shown,
  `tabs_locked == false`; `State::tabs` lists it with the label "Capture"; a capture goes into it; existing behaviour of
  one capture is unchanged (re-run `session_scenarios.rs` and `capture_scenarios.rs` as the regression net)
- [X] T004 Create `crates/host/src/tabs.rs`: `TabId(u32)`, `TabKind::{Capture, Kept}`, `Document` (the per-tab fields of the
  T001 list, plus `session_path`, `temp_path`, `resident`, `description`), `TabStrip { order, shown, recent, parked,
  next_id }`, `TabView { id, kind, label, tooltip, unsaved, resident, loading }`; `TabStrip::new()` with the Capture tab;
  functions `park(&mut State) -> Document` and `unpark(&mut State, Document)` that move the per-tab fields between `State`
  and a `Document` with `std::mem::take`/`swap` (no sample copy); unit tests that park→unpark is the identity on every field;
  register the module in `crates/host/src/lib.rs`
- [X] T005 Add to `State` in `crates/host/src/state.rs`: `tabs: Vec<TabView>`, `shown_tab: u32`, `tabs_locked: bool`,
  `closing_done: bool`, `Activity::Closing { done, total }`, `Changes::TABS` (and the `Versions` counter); keep the shown
  document's fields where they are and document them as "the shown tab"; add `TabStrip` to `Shell` in
  `crates/host/src/shell.rs` and a `refresh_tabs(&mut self)` that rebuilds `State::tabs` (labels and tooltips localized:
  `tabs.capture`, file name, or the capture description) after every command that can change them; make T003 pass
- [X] T006 Add `tabs_locked` computation in `crates/host/src/shell.rs`: true while `running` is some or an `operation` runs
  (R2); test in `crates/host/tests/tabs.rs`

**Checkpoint**: the host has a strip with one tab; nothing visible changed; every existing test passes.

## Phase 3: User Story 1 - Keep a capture and make the next one (Priority: P1) 🎯 MVP part 1

**Goal**: `>>` keeps the capture in its own tab; tabs can be shown; every capture goes into the Capture tab.

**Independent Test**: quickstart S2.

- [X] T007 [US1] Tests first in `crates/host/tests/tabs.rs`: `KeepCapture` with data moves the document (capture,
  presentation, markers, window, decoders, unsaved, file) into a new tab right after the Capture tab and leaves the Capture
  tab empty and shown; ignored when the Capture tab is empty or a capture runs; `ShowTab`, `NextTab`, `PreviousTab` swap
  and wrap, change nothing in either tab, and are ignored while `tabs_locked`; `StartCapture` from another tab shows the
  Capture tab first and asks (guarded) only if the Capture tab is unsaved
- [X] T008 [US1] Add `Command::{KeepCapture, ShowTab(u32), NextTab, PreviousTab}` in `crates/host/src/command.rs` and
  implement them in `crates/host/src/shell.rs` using `park`/`unpark` (T004); decoders of the tab being hidden are cancelled
  and their finished results kept, unfinished ones restarted on show (R2, `crates/host/src/decoders.rs`)
- [X] T009 [US1] In `crates/host/src/capture.rs` and `shell.rs`: `StartCapture`/`NewCapture` first show the Capture tab
  (swap), then follow today's guarded path; make T007 pass
- [X] T010 [US1] Create `crates/app/src/tab_bar.rs`: the row above the status line (Capture tab, `>>` button with tooltip
  `tabs.keep`, other tabs in a horizontal `scrollable`), each tab a button with label, unsaved mark and tooltip from
  `TabView`; disabled look when `tabs_locked`; messages `TabClicked(u32)`, `KeepCapture`; wire it into the layout and
  `update` in `crates/app/src/app.rs`
- [X] T011 [US1] App tests at the end of `crates/app/src/app.rs`: the row shows one tab at start; after a capture and
  `KeepCapture` two tabs; clicking a tab sends `ShowTab`

**Checkpoint**: keep and compare captures (S2).

## Phase 4: User Story 2 - Open and save files in tabs (Priority: P1) 🎯 MVP part 2

**Goal**: files open in new tabs; Save acts on the shown tab only.

**Independent Test**: quickstart S3.

- [X] T012 [US2] Tests first in `crates/host/tests/tabs.rs`: `OpenSession` opens in a new tab at the end and shows it,
  never guarded and never touching other tabs; opening a path already open shows that tab; `SaveSession` writes only the
  shown tab and clears only its unsaved mark; `SaveSessionAs` onto a path open in another tab raises
  `Guarded::OverwriteOpenFile`; the Capture tab saved to a file stays the Capture tab
- [X] T013 [US2] Implement in `crates/host/src/sessions.rs` and `shell.rs`: open into a new document (park the shown one,
  create a fresh document, start the existing `LoadOperation` into it); the duplicate-path check; the `OverwriteOpenFile`
  decision in `crates/host/src/command.rs`; update `crates/host/tests/unsaved_guard.rs` and `session_scenarios.rs` where
  they expected "open replaces the capture"; make T012 pass
- [X] T014 [US2] In `crates/app/src/app.rs`: the window title follows the shown tab (already from state); the question
  dialog handles `OverwriteOpenFile`; test that **Open** adds a tab

**Checkpoint**: several files open side by side; saving is per tab (S3).

## Phase 5: User Story 3 - Close tabs and the program without losing data (Priority: P1) 🎯 MVP part 3

**Goal**: close/clear tabs with the question; two tabs in memory; temp files; restore at start; close without questions.

**Independent Test**: quickstart S4, S5, S7.

- [X] T015 [US3] Tests first in `crates/host/tests/tabs.rs` for closing tabs: `CloseTab` on a clean tab closes; on an
  unsaved one raises `Guarded::CloseTab(id)` and Save/Discard/Cancel do what they say (remembered answer applies);
  `CloseTab` of the Capture tab is ignored; `ClearCaptureTab` empties it (guarded when unsaved)
- [X] T016 [US3] Implement `Command::{CloseTab(u32), ClearCaptureTab}` and `Guarded::{CloseTab(u32), ClearCaptureTab}` in
  `crates/host/src/command.rs` and `shell.rs`; closing the shown tab shows its left neighbour; make T015 pass
- [X] T017 [US3] Tests first for residency in `crates/host/tests/tabs.rs` (session file-system harness): after showing
  four tabs in turn and letting operations finish, at most two documents are resident; a clean file tab is unloaded without
  writing; an unsaved tab is written to `tab-<id>.lasession` in the tabs folder, then unloaded; showing an unloaded tab
  loads it and everything (channels, names, markers, view, decoders, unsaved mark) is as before; a failed temp write keeps
  the tab resident and adds `host.tab_unload_failed` once
- [X] T018 [US3] Implement residency in `crates/host/src/tabs.rs` and `sessions.rs`: the recent list, the unload after a
  show (R3) using a background `SaveOperation` to the temp path (the operation queue: an unload runs when no user operation
  runs, and never blocks `apply`), drop of data when done, load-on-show with the existing progress and Cancel; the tabs
  folder from `directories::ProjectDirs::data_local_dir()` with the fallback (R4), injectable in `ShellConfig` (add
  `tabs_dir` and set it in `for_user()`/`for_tests()` in `crates/host/src/shell.rs`); temp files deleted on save to a user
  file, discard, clear and close; make T017 pass
- [X] T019 [US3] Tests first for persistence and restore in `crates/host/tests/tabs.rs`: `tabs.json` is written after every
  strip change with the fields of contracts/tabs-file.md; a new shell on the same folder restores order, shown tab, files,
  temp files and unsaved marks; a damaged or other-version `tabs.json` gives an empty Capture tab and
  `host.tabs_file_damaged`; a missing temp or user file gives that tab empty with `host.tab_restore_failed` and the others
  restored; orphan `tab-*.lasession` files are deleted
- [X] T020 [US3] Implement `tabs.json` read/write (serde, versioned, atomic through the session file system) and the
  restore in `Shell::new` (`crates/host/src/tabs.rs`, `shell.rs`): unloaded documents from the entries, the shown one loaded
  in the background; make T019 pass
- [X] T021 [US3] Tests first for closing the program in `crates/host/tests/tabs.rs` and update
  `crates/host/tests/unsaved_guard.rs`: `RequestClose` and `Quit` never raise a question; a running capture is stopped and
  kept; every resident unsaved tab is written to its temp file; `Activity::Closing` then `closing_done == true`; a failed
  write raises `Guarded::CloseFailed { tabs }` where `Save` runs Save/Save as for them, `Discard` closes anyway, `Cancel`
  returns to normal; the remembered close answer is not consulted
- [X] T022 [US3] Implement the new close in `crates/host/src/shell.rs` (remove `Guarded::Close`/`Quit` from
  `crates/host/src/command.rs`, stop consulting the close choice in `crates/host/src/settings.rs` for closing); make T021
  pass
- [X] T023 [US3] In `crates/app/src/app.rs`: `CloseRequested` sends `RequestClose` and the app exits only when
  `closing_done` (replace the old exit after the question); the question dialog handles `CloseTab`, `ClearCaptureTab`,
  `CloseFailed` (buttons Save / Close anyway / Cancel); update the existing close test near `app.update(Message::CloseRequested)`
- [X] T024 [US3] The tab menu in `crates/app/src/tab_bar.rs`: a cog button on each tab and a right click open a small menu
  (drawn with the app's existing pop-up/overlay approach) with **Close** (not on Capture) and **Clear** (Capture only);
  messages map to `CloseTab`/`NewCapture` (no separate `ClearCaptureTab`, see research R1 notes); app test

**Checkpoint**: the MVP: keep, open, save, close tabs and the program; restart restores; memory bounded (S2–S5, S7).

## Phase 6: User Story 4 - Copy channel settings and decoders between tabs (Priority: P2)

**Goal**: **Copy →** Decoders (replace) / Channel settings / All settings to another tab.

**Independent Test**: quickstart S6.

- [X] T025 [US4] Tests first in `crates/host/tests/tabs.rs`: `CopyToTab { ChannelSettings }` copies name, colour, enabled,
  height, order by analyzer input, leaving target-only channels; `Decoders` replaces the target's decoders with the
  source's setups and runs them; a decoder with a missing channel reports it; `All` does both; markers, zoom and samples are
  unchanged; the target becomes unsaved; an unloaded target is loaded first and then changed
- [X] T026 [US4] Implement `Command::CopyToTab { from, to, what: CopyWhat }` in `crates/host/src/command.rs`, `shell.rs` and
  `tabs.rs` (presentation copy by input number in `crates/host/src/presentation.rs`; decoder setups via
  `crates/host/src/decoders.rs`); make T025 pass
- [X] T027 [US4] Add **Copy →** with the three submenus listing the other tabs to the tab menu in
  `crates/app/src/tab_bar.rs` (disabled when there is no other tab); app test

## Phase 7: User Story 5 - Find your way among the tabs (Priority: P3)

**Goal**: labels, tooltips, keyboard, many tabs.

**Independent Test**: quickstart S8.

- [X] T028 [US5] Add shortcuts next tab `Ctrl+Tab` and `Ctrl+PageDown`, previous `Ctrl+Shift+Tab` and `Ctrl+PageUp`, close
  tab `Ctrl+W` to `crates/host/src/shortcuts.rs` (its conflict test must pass) and handle them in `crates/app/src/app.rs`;
  verify by hand that iced delivers `Ctrl+Tab` on Windows and Debian and record the result in research R8
- [X] T029 [US5] Labels in `crates/host/src/tabs.rs`: Capture / file name / `tabs.unsaved_capture` with rate and length
  formatted by the localizer; tooltip with the full path or settings; test with two languages in `crates/host/tests/tabs.rs`
- [X] T030 [US5] Many tabs: the scrollable row keeps the shown tab visible (scroll to it on show) in
  `crates/app/src/tab_bar.rs`; app test with twelve tabs

## Phase 8: Polish & Cross-Cutting

- [X] T031 [P] Update `docs/host-api.md` to version 3.0 from contracts/host-api-tabs.md (commands, state, guarded
  decisions, notices, close semantics in "Compatibility") and set `HOST_API_VERSION = "3.0"` in `crates/host/src/lib.rs`;
  `cargo test -p la-host --test host_api_doc`
- [X] T032 [P] Update `docs/user-guide.md`: a section "Tabs" (the row, `>>`, the menu, copying, keyboard) and "Saving and
  opening" (files open in tabs, Save is per tab, closing keeps unsaved tabs and restores them, only two tabs in memory,
  where the temp files are)
- [X] T033 [P] Update `roadmap.md` (row 026; 025 marked postponed) and `README.md` if it describes the single-capture
  window
- [ ] T034 Run the gate: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo test --workspace --all-features`, `cargo deny --all-features check`; run the program and walk quickstart S2–S8 by
  hand with the simulated device, recording results in `specs/026-capture-tabs/quickstart.md` (automated part done; the walk-through by hand is still open, see quickstart "Results")
- [ ] T035 Measure SC-002 (tab switch time) and SC-007 (memory with six large files) and record them in quickstart.md

## Dependencies & Execution Order

- Phase 1 → Phase 2 → US1 → US2 → US3 → US4 → US5 → Polish. The host files (`shell.rs`, `command.rs`, `tabs.rs`) are shared
  by every story, so the stories run one after another; inside a story the test task comes first.
- US3 is the largest; T017–T018 (residency) need T013 (open into a new tab); T021–T022 (close) need T018 and T020.
- UI tasks (T010, T014, T023, T024, T027, T030) follow their host tasks.

### Parallel opportunities

- T001 with T002.
- T031, T032, T033 together at the end (and drafts of T032 while US4/US5 are built).

## Implementation Strategy

- **MVP** = Phases 1–5 (US1–US3): keeping captures, files in tabs, safe closing with residency and restore. The close
  change makes residency and restore mandatory parts of the MVP: without them closing would lose unsaved tabs.
- Then US4 (copy) and US5 (keyboard, labels), then documents and the measurements.
- Keep every existing test green after each task; the swap design (R1) is meant to leave single-tab behaviour identical.
