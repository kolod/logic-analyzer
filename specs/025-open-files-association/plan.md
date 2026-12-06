# Implementation Plan: Opening files from the command line and the `.lasession` association

**Branch**: `025-open-files-association` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/025-open-files-association/spec.md`

## Summary

`la-app` reads its command line into a **start request**: absolute file paths (relative ones resolved against the
folder it was started in) and the unknown options (R1). Before the window opens it takes an exclusive lock on
`<data dir>/instance.lock`: the copy that gets it is the **running copy** and listens on a per-user local socket; any
later start is a **second start** that hands its request to the running copy over that socket and ends (R2, R3). The
running copy queues requests and, on its tick, passes the paths to the host with a new command `OpenFiles` and brings
its window to the front (R5). The host opens queued files one at a time, whenever tabs can be switched, each in a tab
of its own through the existing open path (R4; host API 3.1). The Windows installer registers `.lasession` for the user
(R6); the Debian package installs the MIME type, its icon and a desktop entry that takes several files (R8). Both quick
checks verify the association after installing and its absence after removing (R9).

## Technical Context

**Language/Version**: Rust (workspace toolchain 1.100.0; `la-app` MSRV 1.92, `la-host` MSRV 1.85).

**Primary Dependencies**: existing: `iced` 0.14 (window tasks `latest`, `minimize`, `gain_focus`,
`request_user_attention`), `rfd` 0.18 (message box of a second start), `directories`, `serde_json`; **new**:
`interprocess` 2.4 in `la-app` (local sockets: named pipes on Windows, Unix sockets on Debian; justified in R3).
Packaging: Inno Setup 6 (Windows), `dpkg-deb` with the triggers of `shared-mime-info`, `desktop-file-utils` and
`hicolor-icon-theme` (Debian).

**Storage**: `<data dir>/instance.lock` (empty file, only locked); the socket (`\\.\pipe\logic-analyzer-<hash>` or
`$XDG_RUNTIME_DIR/logic-analyzer.sock`); nothing else new. Session format unchanged (feature 003).

**Testing**: `la-app` unit tests for the argument rules and the instance module (lock, hand-over, refusals, timeouts);
`la-host` integration tests `tests/open_files.rs` for the queue; static tests of the installer script and the package
files; `scripts/check-installer.ps1` and `scripts/check-package.sh` extended end to end; `host_api_doc` keeps
`docs/host-api.md` and `HOST_API_VERSION` in step; i18n parity for the new keys.

**Target Platform**: Windows 10/11 (per-user installation) and Debian 13.

**Project Type**: desktop-app (Rust workspace: core crates, `la-host` host API, `la-app` iced shell, packaging scripts).

**Performance Goals**: a file opened from outside while the program runs is shown within 2 s plus its reading time
(SC-006): hand-over < 100 ms, queue drained on the next tick (≤ 500 ms); a start without arguments is not slower (one
`try_lock` and one listener thread).

**Constraints**: never a second copy writing the tabs folder (FR-008, FR-008a); no tab changed or lost by an opening from
outside (Principle I); the request from another process is untrusted input (bounded size, absolute paths only, every
file still validated by the session loader); no panic paths; minimal isolated `unsafe` (one Windows call, R5); every new
text in six languages.

**Scale/Scope**: `crates/app/src/cli.rs` (~120 lines with tests), `crates/app/src/instance.rs` (~350 lines with tests),
changes in `main.rs` and `app.rs`; in `la-host` an open queue in `sessions.rs`/`shell.rs`, two commands, one state
field (~150 lines plus tests); installer script, `build-deb.sh`, desktop entry, MIME XML, both check
scripts and their static tests; `docs/host-api.md` (3.1), `docs/user-guide.md`, `README.md`, `packaging/windows/README.md`,
i18n catalogues.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: opening from outside only adds tabs (or shows one): nothing is asked and no tab
  is closed or overwritten (FR-008). One copy per user writes the tabs folder; a second start never runs as a second
  writer, even when the first does not answer (FR-008a). The request is validated (size, count, absolute paths) and each
  file goes through the existing validating loader; a damaged file gives its usual notice. The instance lock is released
  by the system after a crash. The one `unsafe` call (`AllowSetForegroundWindow`) is isolated with a `// SAFETY:` note.
- [x] **II. Hardware**: untouched.
- [x] **III. Test-First**: tests for the argument rules, the instance hand-over and the host queue are written first;
  the quick checks fail with a named step until the association is installed.
- [x] **IV. Architecture & contracts**: the decision of what to open and when lives in `la-host` (`OpenFiles`, the queue,
  `tabs_free`); the process-level integration (command line, lock, socket, window focus) lives in `la-app`, the
  platform shell. Host API 3.1, documented in `docs/host-api.md` in the same merge. Nothing blocks the UI thread (the
  listener is a thread; the queue is drained on the tick).
- [x] **V. Simplicity**: one new dependency, justified (R3); no argument parser, no async subscription, no D-Bus.
- [x] **VI. Observability**: every start request, hand-over, refusal and unknown option is logged; a second start that
  cannot hand over says what failed and what to do.
- [x] **VII. Localization**: the notice for unknown options and the message box of a second start in six languages; the
  file-type name in the installer and the MIME XML is English, as the program name (system integration text).
- [x] **VIII. Rendering**: untouched.
- [x] **IX. Decoding**: untouched; a file opened from outside starts its decoders as **File → Open** does.
- [x] **X. Export**: untouched.
- [x] **XI. Virtual device**: untouched.
- [x] **XII. Original design**: original icons and names (feature 022); no third-party code taken.

Re-check after design: all PASS. One new dependency, recorded in R3; no Complexity Tracking entry.

## Project Structure

### Documentation (this feature)

```text
specs/025-open-files-association/
├── plan.md
├── research.md                   # R1–R10
├── data-model.md                 # start request, instance, open queue, file-type registration
├── quickstart.md
├── contracts/
│   ├── command-line.md           # arguments of logic-analyzer
│   ├── instance-protocol.md      # lock, socket names, the one-line JSON exchange
│   ├── host-api-open-files.md    # OpenFiles, ReportUnknownArguments, State::queued_files (→ docs/host-api.md 3.1)
│   └── file-association.md       # Windows registry entries, Debian files, what the checks verify
├── checklists/requirements.md
└── tasks.md                      # /speckit-tasks
```

### Source Code (repository root)

```text
crates/app/
├── Cargo.toml              # + interprocess = "2.4"
├── src/main.rs             # start request → lock → hand over and exit, or run with the request
├── src/cli.rs              # new: argument rules (R1)
├── src/instance.rs         # new: lock, listener, client, queue, Windows foreground permission (R2, R3, R5)
├── src/app.rs              # takes the start request; drains the queue on Tick → OpenFiles + window to front
└── tests/
    ├── installer_files.rs  # + registry entries, ChangesAssociations, session.ico
    └── debian_package.rs   # + MIME XML, mimetype icons, %F
crates/host/
├── src/command.rs          # + OpenFiles(Vec<PathBuf>), ReportUnknownArguments(Vec<String>)
├── src/sessions.rs         # the open queue, opened from poll when tabs are free
├── src/state.rs            # + queued_files
├── src/lib.rs              # HOST_API_VERSION = "3.1"
└── tests/open_files.rs     # new
installer/logic-analyzer.iss          # [Registry] entries, session.ico, ChangesAssociations
packaging/linux/logic-analyzer.desktop     # Exec=logic-analyzer %F
packaging/linux/logic-analyzer-session.xml # icon name
packaging/windows/README.md           # association: done
scripts/build-deb.sh                  # installs the MIME XML and the mimetype icons
scripts/check-installer.ps1           # association steps
scripts/check-package.sh              # file-type steps
resources/i18n/*/ui.ftl, errors.ftl   # new keys
docs/host-api.md, docs/user-guide.md, README.md
```

**Structure Decision**: the process integration in two new `la-app` modules beside `main.rs`; the queue in the host's
`sessions.rs`, where opening already lives.

## Complexity Tracking

None.
