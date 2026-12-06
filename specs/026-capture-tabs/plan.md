# Implementation Plan: Tabs for working with several captures at once

**Branch**: `026-capture-tabs` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/026-capture-tabs/spec.md`

## Summary

The host (`la-host`) gets a **tab strip**: an ordered list of documents, the leftmost being the permanent **Capture**
tab. Every document owns what today is the single capture of `State` (capture, presentation, markers, view window,
decoders and their results, session path, unsaved state, extras). The shown document's fields stay where they are in
`State` (so the hundreds of commands that act on "the capture" keep working unchanged); the other documents are parked
in the strip and swapped in when shown (research R1). At most two documents hold their capture in memory (the shown one
and the most recently shown other); the rest are unloaded: a clean document with a file keeps only its metadata, an
unsaved one is first written to a temporary session file in the program's data folder (R3, R4). The strip is persisted
in `tabs.json` beside the temporary files and restored at start (R6). Closing the program no longer asks: it stops a
running capture, writes every unsaved loaded document to its temporary file and the strip, then exits; only a failed write
asks (R5). New commands: show/next/previous tab, `>>` (keep the capture), close, clear, copy channel settings/decoders
between tabs (R7). The UI (`la-app`) draws the tab row above the status line with the `>>` button, a context menu per tab (right click) and a
right-click menu (R8). The host API version becomes **3.0** (the close semantics change).

## Technical Context

**Language/Version**: Rust (workspace toolchain 1.100.0; `la-app` MSRV as today).

**Primary Dependencies**: existing only: `iced` 0.14 (and `iced_aw`) in `la-app`; `la-session` (session format, atomic
writes, load/save operations with progress and cancel); `directories` (already used for the settings folder). No new
crate.

**Storage**: `.lasession` files (unchanged format, feature 003) for user files and for temporary files;
`<data dir>/tabs/tabs.json` (the strip, versioned JSON, atomic write) and `<data dir>/tabs/tab-<id>.lasession`, where
`<data dir>` is the per-user local data directory of `logic-analyzer` (R4).

**Testing**: `la-host` unit and integration tests with the session file-system harness (fault injection for failed temp
writes, restore from damaged/missing files, the two-in-memory rule, close without questions); `la-app` tests of the tab row
and its menu messages (existing test style in `app.rs`); `host_api_doc` test keeps `docs/host-api.md` and
`HOST_API_VERSION` in step; i18n completeness test for the new keys.

**Target Platform**: Windows 10/11 and Debian 13, as before.

**Project Type**: desktop-app (Rust workspace: core crates, `la-host` host API, `la-app` iced shell).

**Performance Goals**: showing a loaded tab < 0.2 s (a swap, no I/O, SC-002); `apply`/`poll` stay < 100 ms (host API rule
2): unloading and loading run as background operations with the existing progress dialog.

**Constraints**: no change to the session format (FR-012); atomic temp writes (Principle I); bounded memory: two
documents' captures (SC-007); no panic paths; every new text in six languages; host API change documented in the same
merge.

**Scale/Scope**: a new `tabs` module in `la-host` (~800 lines with tests), changes in `shell.rs`, `sessions.rs`,
`command.rs`, `state.rs`, `capture.rs` (capture into the Capture tab), `settings.rs` (the close-time remembered answer no
longer used at close); a tab-row view and messages in `la-app` (~400 lines); `docs/host-api.md`, `docs/user-guide.md`,
i18n catalogues.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: unsaved data are never dropped: unloading an unsaved tab writes it first
  (atomically, through the existing session writer); closing writes every unsaved tab and only exits when that succeeded,
  otherwise it asks; a crash leaves the last written temp files and strip; a damaged temp file is refused by the existing
  validating loader and reported, the other tabs restore. Closing a single tab, clearing and overwriting the Capture tab
  keep the existing Save/Discard/Cancel question.
- [x] **II. Hardware**: drivers untouched; a capture still goes through the same acquisition, into the Capture tab.
- [x] **III. Test-First**: host tests for every rule of the data model are written before the module; fault-injection
  tests for the temp writes and the restore.
- [x] **IV. Architecture & contracts**: all tab logic lives in `la-host`; the UI only sends commands and reads the strip
  view. The host API contract changes (new commands and state, changed close semantics) → version 3.0, documented in
  `docs/host-api.md` in the same merge. Loading/unloading are background operations (no blocking). Memory becomes more
  bounded (two captures).
- [x] **V. Simplicity**: no new dependency; the swap design keeps existing commands unchanged (R1) instead of rewriting
  them for an indexed document; temp files reuse the session format and writer.
- [x] **VI. Observability**: unload/load/restore/close steps are logged with tab ids; failures are notices with codes.
- [x] **VII. Localization**: tab labels, menus, questions and notices in six languages; capture-settings labels formatted
  by the host.
- [x] **VIII. Rendering**: only the shown tab is planned and drawn; the plan bound is unchanged.
- [x] **IX. Decoding**: decoders stay contained; a tab's decoders are cancelled when it is hidden or unloaded and rerun
  when shown if their results were not complete (R2); results are kept in the document.
- [x] **X. Export**: acts on the shown tab, unchanged.
- [x] **XI. Virtual device**: unchanged; the tests use it.
- [x] **XII. Original design**: Saleae Logic 1 is a behaviour reference only; no design or code copied.

Re-check after design: all PASS. No Complexity Tracking entry.

## Project Structure

### Documentation (this feature)

```text
specs/026-capture-tabs/
├── plan.md
├── research.md          # R1–R12
├── data-model.md        # Document, TabStrip, TabView, residency, tabs.json
├── quickstart.md
├── contracts/
│   ├── host-api-tabs.md # commands, state, events, close semantics (→ docs/host-api.md 3.0)
│   └── tabs-file.md     # tabs.json and the temp files
└── tasks.md
```

### Source Code (repository root)

```text
crates/host/src/
├── tabs.rs              # new: Document, TabStrip, residency (LRU of 2), persistence of tabs.json
├── state.rs             # + tabs: TabStripView; per-document fields documented as "the shown tab"
├── command.rs           # + ShowTab, NextTab, PreviousTab, KeepCapture (>>), CloseTab, CopyToTab
├── shell.rs             # swap on show; restore at start; close without questions
├── sessions.rs          # open → new tab / existing tab; save acts on the shown tab; temp save/load operations
├── capture.rs           # a new capture goes into the Capture tab (shown first)
├── settings.rs          # remembered answer no longer consulted at close
└── lib.rs               # HOST_API_VERSION = "3.0"
crates/host/tests/tabs.rs  # new integration tests
crates/app/src/
├── app.rs               # tab row, messages, shortcuts, exit after the host says closing is done
└── tab_bar.rs           # new: the tab row view (labels, >>, context menu, scrolling)
crates/i18n/             # new keys in the six catalogues
docs/host-api.md         # version 3.0
docs/user-guide.md       # tabs section; "Saving and opening" updated
```

**Structure Decision**: the logic in a new `la-host` module beside `sessions.rs`; the view in a new `la-app` module beside
`side_panel.rs`.

## Complexity Tracking

None.
