---

description: "Task list for opening files from the command line and the .lasession association"
---

# Tasks: Opening files from the command line and the `.lasession` association

**Input**: Design documents from `/specs/025-open-files-association/`

**Prerequisites**: plan.md, spec.md (with clarifications of 2026-12-06), research.md (R1–R10), data-model.md,
contracts/command-line.md, contracts/instance-protocol.md, contracts/host-api-open-files.md,
contracts/file-association.md, quickstart.md

**Tests**: Included. Constitution III: the argument rules, the host queue and the instance hand-over get failing tests
first; the static tests of the installer script and the package files are extended before the files change.

**Organization**: Phase 2 builds what every story needs: the host's open queue (`OpenFiles`, host API 3.1) and the
argument rules. Then US2 (command line, P1) before US1 (double click, P1), because a double click is a start with a file
argument; US3 (a running copy, P2) adds the single copy; US4 (checks and documentation, P3) closes. US2 + US1 form the
MVP: with the program closed, files open from the terminal and by double click.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US4

## Phase 1: Setup

- [X] T001 Add `interprocess = { version = "2.4", default-features = false }` to `[dependencies]` of
  `crates/app/Cargo.toml`, run `cargo build -p la-app` and `cargo deny check` (licence `0BSD OR Apache-2.0` must pass
  with the existing `deny.toml`; if `0BSD` alone is reported, record why `Apache-2.0` applies, do not widen the policy)
- [X] T002 [P] Add the new English strings to `resources/i18n/en/ui.ftl` (`notice-unknown-option` with `$text`:
  what was not understood and that the files were opened anyway;
  `instance-unreachable-title`, `instance-unreachable-body`: the program is already running but does not answer; close
  it or end it in the task manager, then try again; `status-files-waiting` with `$count`, plural forms), then the same keys
  in `resources/i18n/{de,fr,es,ja,uk}/`; run `cargo test -p la-i18n` (parity)

## Phase 2: Foundational (blocks every story)

- [X] T003 Write `crates/host/tests/open_files.rs` with failing tests (use `common::TempDir`, `finished_shell`,
  `save_as`-style helpers as in `crates/host/tests/tabs.rs`): `OpenFiles([a, b, c])` opens three tabs at the end in that
  order and `c` is shown after `wait_operation` per file; `OpenFiles([a])` when `a` is already open shows its tab and adds
  none; `OpenFiles([missing, b])` gives the usual open error notice for `missing` and still opens `b`; `OpenFiles` while a
  capture runs returns `Done`, `State::queued_files` counts the paths, nothing opens until the capture ends, then they
  open; a relative path is dropped (`Ignored` when it was the only one); an empty list is `Ignored`; with
  `persist_tabs` on and a restored shown tab being read, the queue waits for that read; `ReportUnknownArguments(["-x"])`
  adds a warning notice `notice-unknown-option` naming `-x`; `Quit` empties the queue
- [X] T004 Add `Command::OpenFiles(Vec<PathBuf>)` and `Command::ReportUnknownArguments(Vec<String>)` to
  `crates/host/src/command.rs` (doc comments, `name()` entries `open_files` / `report_unknown_arguments`, and whatever
  exhaustive lists the crate keeps, e.g. the guard/lock classification near `Command::ShowTab`)
- [X] T005 Add `open_queue: VecDeque<PathBuf>` to `Shell` and `pub queued_files: usize` to `State`
  (`crates/host/src/shell.rs`, `crates/host/src/state.rs`); handle `OpenFiles` (keep absolute paths, log and drop relative
  ones, `Ignored` when nothing is queued or the program is closing) and `ReportUnknownArguments` (sanitized, at most 10
  names) in the command dispatch of `crates/host/src/shell.rs`
- [X] T006 In `crates/host/src/sessions.rs` add `poll_open_queue(&mut self, state)`: when `tabs_free(state)`, no
  `self.operation`, no `pending_decision` and the queue is not empty, pop the first path and call `open_session`; a
  `Reject` is logged and the next path is tried on the next poll; keep `state.queued_files` equal to the queue length;
  call it from `Shell::poll` after `poll_operation`; empty the queue when closing starts (`crates/host/src/closing.rs`)
  and on `Quit`; make T003 pass
- [X] T007 Bump `HOST_API_VERSION` to `"3.1"` in `crates/host/src/lib.rs` and document `OpenFiles`,
  `ReportUnknownArguments`, `State::queued_files`, the `notice-unknown-option` notice and the queue rules of
  contracts/host-api-open-files.md in `docs/host-api.md` (version line, command table, state table, error table); run
  `cargo test -p la-host --test host_api_doc` (or the test that compares the document with the code)
- [X] T008 [P] Write `crates/app/src/cli.rs` with `pub struct StartRequest { pub paths: Vec<PathBuf>, pub unknown:
  Vec<String> }` and `pub fn parse(args: impl IntoIterator<Item = OsString>, cwd: &Path) -> StartRequest` per
  contracts/command-line.md (first argument = program name skipped by the caller, not by `parse`; `--` ends options;
  other `-…` are unknown; relative paths joined to `cwd`), with unit tests first: none, one, several in order, relative,
  `--` then `-file`, unknown `-x` and `--help`, a path with spaces and `Ж`, and (on Unix) a non-UTF-8 `OsString`; register
  `mod cli;` in `crates/app/src/main.rs`

**Checkpoint**: the host opens queued files in tabs; the application can describe its command line.

## Phase 3: User Story 2 — Open a file named on the command line (P1)

**Goal**: `logic-analyzer a.lasession b.lasession` starts with both files in tabs (the last shown); a bad file or an
unknown option gives a message and the program still starts; no argument behaves as before.

**Independent test**: quickstart S2.

- [X] T009 [US2] Write a failing test in the test module of `crates/app/src/app.rs`: an `App` built with a
  `StartRequest` of two saved sessions (use the existing `app_with_capture`-style helpers and a temporary folder) has, after
  ticks until no operation runs, both files in tabs with the second shown; one built with `unknown: ["-x"]` shows the
  `notice-unknown-option` notice; one built with an empty request has the same tabs as today's `App::new`
- [X] T010 [US2] Give `App::new` the start request (a field set before `iced::application(...)` runs, e.g. through a
  closure `move || App::new_with(request)` in `crates/app/src/main.rs`); after the shell is created send
  `Command::ReportUnknownArguments` when `unknown` is not empty and `Command::OpenFiles` when `paths` is not empty
  (`crates/app/src/app.rs`); log the start request (count of paths, the unknown options); make T009 pass
- [X] T011 [US2] Show `status-files-waiting` in the status line while `State::queued_files > 0` (`crates/app/src/app.rs`,
  status bar); check at the minimum window size in German that it fits (snapshot test
  `every_screen_renders_in_every_language_at_the_minimum_window_size` with `LA_SNAPSHOT_DIR`)

**Checkpoint**: files open from a terminal (with the program not running).

## Phase 4: User Story 1 — Open a saved session by double-clicking it (P1)

**Goal**: after installing, `.lasession` files show as Logic Analyzer sessions with their icon, "Open with" lists the
program, a double click starts it with the file in a tab; uninstalling removes the association.

**Independent test**: quickstart S3 and S5.

- [X] T012 [P] [US1] Extend `crates/app/tests/installer_files.rs` with failing checks of `installer/logic-analyzer.iss`:
  `ChangesAssociations=yes`; `session.ico` installed to `{app}`; the `[Registry]` lines of contracts/file-association.md
  for the normal build (ProgID `LogicAnalyzer.Session`, `DefaultIcon`, `shell\open\command` with `"%1"`, `.lasession`
  default with `uninsdeletevalue`, `OpenWithProgids`) and, under `#ifdef TestBuild`, ProgID `LogicAnalyzerCheck.Session`
  with only `OpenWithProgids` (no `.lasession` default)
- [X] T013 [US1] Add `ChangesAssociations=yes`, the `session.ico` file and the `[Registry]` section (with `#ifdef
  TestBuild` alternatives) to `installer/logic-analyzer.iss`, per contracts/file-association.md; make T012 pass
- [X] T014 [P] [US1] Extend `crates/app/tests/debian_package.rs` with failing checks: `packaging/linux/logic-analyzer.desktop`
  has `Exec=logic-analyzer %F` and the `MimeType=` line; `packaging/linux/logic-analyzer-session.xml` names the icon
  `application-x-logic-analyzer-session`; `scripts/build-deb.sh` installs the XML to
  `usr/share/mime/packages/logic-analyzer.xml` and every `session-<n>.png` and `session.svg` to
  `usr/share/icons/hicolor/<n>x<n>/mimetypes/application-x-logic-analyzer-session.png` (`scalable/.../.svg`)
- [X] T015 [US1] Change `Exec=` to `%F` in `packaging/linux/logic-analyzer.desktop`, the icon name in
  `packaging/linux/logic-analyzer-session.xml`, and add the `put` lines to `scripts/build-deb.sh`; build the package
  (`bash scripts/build-deb.sh`) and run `lintian` through the existing step; make T014 pass
- [X] T016 [US1] Update `packaging/windows/README.md`: the association is registered (ProgID, icon, command), with a
  pointer to contracts/file-association.md

**Checkpoint**: MVP: with the program closed, files open from a terminal and by double click on both systems.

## Phase 5: User Story 3 — Opening a file while the program is already running (P2)

**Goal**: one copy per user; a second start hands its files to the running window, which opens them in tabs (or shows
their tabs), queues them while busy, and comes to the front; a second start that cannot hand over says so and starts no
second copy.

**Independent test**: quickstart S4.

- [X] T017 [US3] Write `crates/app/src/instance.rs` tests first (module `tests`, each with its own temporary data folder
  and a unique socket name passed through an `InstanceConfig { data_dir, socket_name }`): the first `acquire` is
  `Running`; a second `acquire` in the same process is `Second` (the lock is per open file description, so open the file
  anew); `Second::hand_over(paths)` returns `Ok` and the request appears in `Running::take_requests()`; `hand_over(vec![])`
  arrives as a request with no paths; with the closing flag set the answer is `closing`; a request with `v: 2`, a
  relative path, more than 1 000 paths or a 2 MiB line is answered `error` and not queued; a client that connects and
  writes nothing does not block a later `hand_over`; after the `Running` value is dropped a new `acquire` is `Running`
  (and on Unix a stale socket file is replaced); `paths_bytes` round-trips a non-UTF-8 path on Unix
- [X] T018 [US3] Implement `crates/app/src/instance.rs` per contracts/instance-protocol.md and data-model.md:
  `InstanceConfig::for_user()` (data folder from `directories::ProjectDirs`, FNV-1a hash for the Windows pipe name,
  `$XDG_RUNTIME_DIR` on Unix), `acquire()` with `File::try_lock`, the listener thread (`interprocess` sync
  `ListenerOptions`), one short-lived thread per connection with a 2 s bounded read, the queue (≤ 64), the closing flag,
  `Second::hand_over` with connect retries (5 s) and an answer timeout (5 s, helper thread + `recv_timeout`), and
  `wait_for_lock(timeout)` for the `closing` answer; no `unwrap`/`expect`/indexing outside tests; every refusal logged;
  make T017 pass; register `mod instance;` in `crates/app/src/main.rs`
- [X] T019 [US3] Add the Windows foreground permission in `crates/app/src/instance.rs`: a `#[cfg(windows)]` private module
  with `extern "system" { fn AllowSetForegroundWindow(process_id: u32) -> i32; }` (`ASFW_ANY = u32::MAX`), called by
  `hand_over` before connecting, with a `// SAFETY:` comment and the crate's `#[allow(unsafe_code, reason = …)]` pattern
  as in `prefer_newest_picture` in `crates/app/src/main.rs`
- [X] T020 [US3] Wire the start in `crates/app/src/main.rs`: parse the start request (T008) → `instance::acquire` →
  `Second`: `hand_over`; `Ok` → exit 0 without a window; `closing` → `wait_for_lock` then continue as `Running`; failure
  → `rfd::MessageDialog` with `instance-unreachable-title`/`-body` in the language of the settings (load `Settings` as
  `main` already does for the window place, build a `la_i18n` localizer for that language) and exit 1;
  `Running` → pass it with the request into the `App`
- [X] T021 [US3] In `crates/app/src/app.rs` keep the `Running` instance; on every `Message::Tick` take its requests: for
  each, send `Command::OpenFiles(paths)` when not empty, and return the task `window::latest()` → `window::minimize(id,
  false)` → `window::gain_focus(id)` (check the iced 0.14 signatures with Context7 before writing it; fall back to
  `window::request_user_attention` if focusing is refused); set the instance's closing flag when the host starts closing
  (`Activity::Closing` or the `Quit` path); add an app test that pushes a request into a test instance and sees the
  `OpenFiles` effect (a new tab) after a tick
- [ ] T022 [US3] Run quickstart S4 by hand on Windows: unsaved capture + double click (no second window, file in a new
  tab), minimized window restored, a file during a long capture opens afterwards, `logic-analyzer` again only brings the
  window forward, a killed copy does not leave a stale lock; record the outcome in `specs/025-open-files-association/quickstart.md`
  (Results)

**Checkpoint**: one window per user, files from outside go into its tabs.

## Phase 6: User Story 4 — The checks and the documentation cover it (P3)

**Goal**: the quick checks verify the association after install and its absence after removal; the user guide and the
README describe opening by double click and from the command line.

**Independent test**: run both checks; read "Saving and opening" in the user guide.

- [X] T023 [P] [US4] Add the association steps to `scripts/check-installer.ps1` per contracts/file-association.md (after
  install: ProgID, open command naming the installed exe with `"%1"`, `DefaultIcon` file exists, `OpenWithProgids`; after
  uninstall: ProgID key and the `OpenWithProgids` value gone), each a named step that fails the check; update the static
  expectations in `crates/app/tests/installer_files.rs` if it checks the step list; run `pwsh scripts/check-installer.ps1`
- [X] T024 [P] [US4] Add the file-type steps to `scripts/check-package.sh` (after install: the XML, the `globs2` line for
  `*.lasession`, `mimeinfo.cache` lists `logic-analyzer.desktop`, the 48×48 mimetype icon; after remove: all gone), each
  a named step; make sure the container installs `shared-mime-info`, `desktop-file-utils` and `hicolor-icon-theme` (as
  dependencies pulled by the package or explicitly in the check); update `crates/app/tests/debian_package.rs` if it checks
  the step list; run `bash scripts/check-package.sh`
- [X] T025 [P] [US4] Update `docs/user-guide.md` "Saving and opening": double click and "Open with", several files at
  once, the command line (`logic-analyzer FILE…`, `--`, relative paths, unknown options), and what happens when the program
  is already running (files go into its tabs, it comes to the front, files wait while a capture runs, the message when it
  does not answer)
- [X] T026 [P] [US4] Update `README.md` install sections (Windows installer, Debian package): `.lasession` files open with
  the program by double click; and the line about the association in "what the installer does"

## Phase 7: Polish & cross-cutting

- [X] T027 Update `roadmap.md` row 025 (done: what was built, host API 3.1) and `specs/025-open-files-association/plan.md`
  if anything changed during implementation (an "As built" note in research.md for each such change)
- [X] T028 Run the full gate: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D
  warnings`, `cargo test --workspace --all-features`, `cargo deny check`; fix what fails
- [ ] T029 Walk quickstart S2, S3, S5 and S6 by hand on Windows 11 and Debian 13 (installed builds) and record the results
  in `specs/025-open-files-association/quickstart.md`

## Dependencies & execution order

- Phase 1 → Phase 2 → US2 → US1 → US3 → US4 → Polish.
- US1 needs US2 (a double click is a start with a file argument). US3 needs US2 (it hands a start request over) and is
  independent of US1. US4's checks need US1's files; its documentation needs US2 and US3.
- Inside Phase 2: T003 before T004–T006; T007 after T004–T006; T008 is independent.
- Inside US3: T017 before T018; T019 after T018; T020 after T018 and T010; T021 after T020.

## Parallel opportunities

- T001 and T002 (different files).
- T008 alongside T003–T007 (application vs host).
- In US1: T012 with T014 (different test files); then T013 with T015.
- In US4: T023, T024, T025, T026 (different files).

## Implementation strategy

1. **MVP (US2 + US1)**: Phase 1, Phase 2, US2, US1 → with the program closed, files open from the terminal and by double
   click; ship-ready except that a second start would run a second copy, so do not release before US3.
2. **US3**: the single copy, the hand-over and the window to the front; this is what makes double clicks safe with the
   shared tabs folder of feature 026.
3. **US4 and polish**: checks, documentation, the gate, the walk-through by hand.
