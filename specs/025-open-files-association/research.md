# Research: opening files from the command line and the `.lasession` association

## R1. The command line

- **Decision**: `la-app` parses `std::env::args_os()` itself (no argument-parsing crate) into a **start request**:
  - every argument that does not start with `-` is a file path, kept as an `OsString` (non-UTF-8 names stay intact);
  - `--` ends the options: everything after it is a path, even if it starts with `-`;
  - any other argument starting with `-` is an **unknown option**: it is not opened, and it is reported (a notice and the
    log). There are no options yet (`--help`/`--version` would print to a console that the Windows GUI build does not
    have);
  - a relative path is made absolute against `std::env::current_dir()` of the process that was started, before it is used
    or handed to another copy (R3), so the folder of the *second* start counts.
- **Rationale**: FR-001, FR-002, FR-004; one rule set on both systems; nothing to add to the dependencies for a parser
  of two rules.
- **Alternatives**: `clap` (a large dependency for no option); `std::env::args()` (panics on non-UTF-8 arguments).

## R2. One copy per user: the instance lock

- **Decision**: at start, before the window opens, `la-app` opens `<data dir>/instance.lock` (the per-user local data
  folder that already holds `tabs/`) and tries `File::try_lock()` (exclusive, std since Rust 1.89; `la-app` MSRV is
  1.92). The copy that gets the lock is **the running copy**; it keeps the file open (and locked) until it exits. The
  system releases the lock when the process ends, also after a crash, so a stale lock cannot block the next start.
- A copy that does not get the lock is a **second start**: it hands its request to the running copy (R3) and ends.
- **Rationale**: FR-008; the tabs folder (`tabs.json`, `tab-<id>.lasession`, feature 026) is per user and must have one
  writer. A lock on a file in that same per-user folder is exactly "one copy per user", needs no name of the user, and
  survives crashes.
- **Alternatives**: a named mutex (Windows only); the listening socket as the lock (a stale Unix socket file after a crash
  makes "is it running?" ambiguous); a PID file (PIDs are reused; needs a liveness check).

## R3. Handing a request to the running copy: a local socket

- **Decision**: the running copy listens on a **local socket** with the `interprocess` crate (2.4, sync API):
  - Windows: a named pipe in the pipe namespace, named `logic-analyzer-<16 hex digits of a hash of the data folder
    path>` (the pipe namespace is machine-wide; the hash of the per-user folder makes the name per user). The default
    security of a pipe gives write access only to its creator, administrators and SYSTEM, so another user cannot send.
  - Debian: a socket file `logic-analyzer.sock` in `$XDG_RUNTIME_DIR` (per user, mode 0700), or in the data folder when
    that variable is not set. Not the abstract namespace: it has no permissions, so any local user could send. A stale
    socket file is removed by the copy that holds the lock before it listens.
  - A listener thread accepts connections; each connection is served by a short-lived thread with a bounded read
    (one line of at most 1 MiB, at most 1 000 paths, 2 s), so a client that hangs cannot block the others. A request
    that is valid is put into a queue shared with the application and answered `ok`; while the program is closing it is
    answered `closing`; anything invalid is answered `error` and logged.
  - The application drains the queue on its tick (it ticks at least every 500 ms, `Tick::Slow`), so no new
    asynchronous subscription is needed (SC-006 allows 2 s).
- The protocol (one JSON line each way) is in [contracts/instance-protocol.md](contracts/instance-protocol.md).
- **Second start**: it connects, retrying for up to 5 s (the running copy may hold the lock but not yet listen, for
  example when Explorer starts one process per selected file at the same moment), sends the request and waits up to 5 s
  for the answer (in a helper thread with `recv_timeout`: the sync stream has no timeout of its own).
  - `ok` → it ends with exit code 0 and opens no window;
  - `closing` → it waits for the lock (up to 2 minutes, polling `try_lock` every 100 ms) and then starts as the running
    copy with its own request (spec edge case "closing");
  - no answer, no listener, or `error` → it shows a short message box (R7) and ends without starting a second copy
    (FR-008a).
- **Dependency** (Principle V): `interprocess` 2.4.11 — cross-platform local sockets (named pipes on Windows, Unix
  domain sockets elsewhere) behind one safe API; maintained (regular releases since 2019), licence `0BSD OR Apache-2.0`
  (Apache-2.0 is in `deny.toml`), MSRV 1.75, no default features (no async runtime pulled in). The alternative without it
  is `unsafe` Win32 named-pipe code of our own.
- **Alternatives**: a TCP socket on `127.0.0.1` (std only, but any local user can connect, and some firewalls ask about
  it); an inbox folder polled for request files (std only, but the polling and the clean-up are more code and more
  failure modes than a socket); D-Bus (Linux only).

## R4. Opening the requested files: a queue in the host

- **Decision**: a new host command `OpenFiles(Vec<PathBuf>)` appends absolute paths to a queue in the `Shell`; `poll`
  opens the next one whenever tabs can be switched (`tabs_free`: no capture, save, load, cut or closing runs and no
  question is open), through the existing `OpenSession` path: the tab that already has the file is shown, otherwise the
  file is read into a new tab at the end, with the usual progress, errors and recent-files entry. One file at a time;
  the last one opened is the one shown (FR-004). A file that fails gets its usual notice and the queue goes on.
- The start request of the program itself goes through the same command, sent by `App::new` after the tabs of the
  previous run are restored (the restore reads the shown tab in the background, so the queue simply waits for it).
- A relative path in `OpenFiles` is ignored and logged (the application always sends absolute paths, R1).
- Unknown options are reported with a new command `ReportUnknownArguments(Vec<String>)` (a warning notice
  `notice-unknown-option` naming them).
- `State::queued_files` (the number waiting) lets the status line say that files are waiting while a capture runs.
- The host API version becomes **3.1** (additive).
- **Rationale**: FR-001, FR-004, FR-008 ("opened as soon as tabs can be switched"); the host already knows when that is;
  the UI stays a thin shell (Principle IV).
- **Alternatives**: the application retries `OpenSession` on each tick until it is not ignored (duplicates the host's
  rules in the UI and loses the order on a refusal).

## R5. Bringing the running window to the front

- **Decision**: when the application takes a request from the queue (with or without files) it runs
  `window::latest()` → `window::minimize(id, false)` (restores a minimized window) → `window::gain_focus(id)` (iced
  0.14; `gain_focus` has no effect on a minimized window, hence the first step). If the system refuses the focus, the
  task bar entry flashes (`window::request_user_attention`).
- On Windows a process may only take the foreground if the foreground process allows it: the **second start**, which
  Explorer started in the foreground, calls `AllowSetForegroundWindow(ASFW_ANY)` before it sends its request. That is one
  `extern "system"` call to `user32` in a small `#[cfg(windows)]` module with a `// SAFETY:` note (Principle I allows
  minimal, isolated `unsafe`); `user32` is already linked by the toolkit.
- **Rationale**: user story 3 ("comes to the front"), SC-006.
- **Alternatives**: no foreground permission (Windows then only flashes the task bar entry; acceptable as a fallback, not
  as the normal case).

## R6. The Windows file association

- **Decision**: the Inno Setup script registers, per user (`HKA` = `HKCU` with `PrivilegesRequired=lowest`), with
  `ChangesAssociations=yes`:
  - `Software\Classes\LogicAnalyzer.Session` = "Logic Analyzer session" (`uninsdeletekey`), with `DefaultIcon` =
    `{app}\session.ico` (the existing `crates/app/assets/icon/session.ico`, installed next to the program) and
    `shell\open\command` = `"{app}\logic-analyzer.exe" "%1"`;
  - `Software\Classes\.lasession` default value `LogicAnalyzer.Session` (`uninsdeletevalue`) and
    `Software\Classes\.lasession\OpenWithProgids\LogicAnalyzer.Session` (`uninsdeletevalue`).
  - The **test build** of the installer check (`TestBuild`) registers the ProgID `LogicAnalyzerCheck.Session` and only the
    `OpenWithProgids` entry, never the default of `.lasession`, so checking the installer does not change the developer's
    own association.
  - Explorer starts one process per selected file with `"%1"`; R2/R3 gather them into the running copy.
  - Windows may ask the user once which program opens `.lasession` when another program had it before; that is the
    system's rule (spec edge case).
- **Rationale**: FR-006, SC-001, SC-004; the names and the icon were prepared in `packaging/windows/README.md`.

## R7. Messages of a second start that cannot hand over

- **Decision**: a second start that cannot reach the running copy shows a native message box with `rfd::MessageDialog`
  (`rfd` is already a dependency of `la-app` for the file dialogs), in the language of the settings (read with the
  existing `Settings::load`, then `la_i18n`), and logs the reason. New keys: `instance-unreachable-title`,
  `instance-unreachable-body`.
- **Rationale**: FR-008a, Principle VI (say what failed and what to do: "close the other window or end it in the task
  manager").

## R8. The Debian file type

- **Decision**: `scripts/build-deb.sh` installs
  - `packaging/linux/logic-analyzer-session.xml` as `/usr/share/mime/packages/logic-analyzer.xml`;
  - the session icons `crates/app/assets/icon/session-<n>.png` (16…256) and `session.svg` as
    `/usr/share/icons/hicolor/<n>x<n>/mimetypes/application-x-logic-analyzer-session.png` (and `scalable/.../.svg`);
  - the XML names that icon (`<icon name="application-x-logic-analyzer-session"/>`) instead of the generic `session`;
  - the desktop entry uses `Exec=logic-analyzer %F`, so several selected files come as one start.
  The MIME database, the desktop database and the icon cache are updated by the dpkg triggers of `shared-mime-info`,
  `desktop-file-utils` and `hicolor-icon-theme`; `postinst`/`postrm` do not change. Removing the package removes the
  files, and the triggers update the databases again.
- **Rationale**: FR-007, SC-004; the Freedesktop shared-mime-info and desktop-entry rules.

## R9. The quick checks

- **Decision**:
  - `scripts/check-installer.ps1`: after installing the test build, it checks that `HKCU\Software\Classes\
    LogicAnalyzerCheck.Session\shell\open\command` names the installed executable with `"%1"`, that the `DefaultIcon`
    file exists, and that `.lasession\OpenWithProgids` lists the ProgID; after uninstalling, that the ProgID key and the
    `OpenWithProgids` value are gone; each as a named step (FR-009).
  - `scripts/check-package.sh`: after `apt install` of the package in the Debian 13 container, it checks that
    `/usr/share/mime/packages/logic-analyzer.xml` exists, that the MIME database maps `*.lasession` to
    `application/x-logic-analyzer-session` (`/usr/share/mime/globs2`) and that
    `/usr/share/applications/mimeinfo.cache` lists `logic-analyzer.desktop` for it; after `apt remove`, that all three
    are gone.
  - The static tests `crates/app/tests/installer_files.rs` and `debian_package.rs` check the script text (registry
    entries, `ChangesAssociations`, the `%F`, the installed paths).
- **Rationale**: FR-009, SC-004; the checks of features 022 and 023 are extended, not replaced.

## R10. Tests

- **Decision**:
  - `la-app` unit tests: the argument rules (R1), including `--`, unknown options, relative paths, non-UTF-8 names;
    the instance module (R2, R3) with a temporary data folder and socket name: first start gets the lock, a second
    hands over and its request arrives in the queue, `closing`, a malformed or oversized request is refused, a client
    that never writes does not block the next one, the lock is free again after the holder is dropped.
  - `la-host` integration tests (`tests/open_files.rs`): several files open in tabs in order and the last is shown; a
    file already open shows its tab; a missing or damaged file gives its notice and the others still open; files queued
    while a capture runs open when it ends; a relative path is ignored; the queue waits for the restore at start.
  - By hand (quickstart): double click, several selected files, a running copy, a minimized window, Windows and Debian.
- **Rationale**: Principle III.

## As built (2026-12-06)

- **Dependencies**: `interprocess` 2.4.11 (no default features) and `serde_json` (already in the workspace through
  `la-host`) in `la-app`. Two helpers of `interprocess`, `doctest-file` and `recvmsg`, are BSD Zero Clause only; `deny.toml`
  allows `0BSD` for these two crates by name, not in general. The data folder comes from `ShellConfig::for_user()` (the
  parent of the tabs folder), so `la-app` needs no `directories` of its own.
- **Unknown options** are a warning *notice* `notice-unknown-option` with the options as its text, not an error code:
  error texts take no arguments, and the names of the options are what the person needs to see. A second start logs its
  unknown options (it has no window); only its files are handed over.
- **The listener** uses the nonblocking mode of `interprocess` for accepting and for the streams: the listener thread polls
  every 50 ms and ends when the running copy is dropped, and each connection's read is bounded by 2 s without a helper
  thread. The 1 MiB limit is tested on the line reader itself (a client that writes 2 MiB to a server that has stopped
  reading would block in the test, not in the program).
- **The status line** shows "N files waiting" first after the activity, and its parts no longer wrap: at the smallest
  window, during a capture with every other part present, German needed two lines; the shorter text ("2 Dateien
  warten") fits, and a part that does not fit is cut at the right edge instead of making the bar taller.
- **The MIME XML** names the icon `application-x-logic-analyzer-session` and no longer has a `generic-icon` (the
  previous `session` was not an icon any theme has); the generic icon falls back to the one of `application/*`.
- **The checks**: `check-installer.ps1` has two new steps, `association` (17) and `association-gone` (18);
  `check-package.sh` has `file-type` (19) and `file-type-gone` (20), and installs `shared-mime-info` and
  `hicolor-icon-theme` in the container so their triggers run. The `start` step of the installer check fails with a hint
  when a Logic Analyzer of the user already runs: the test product then hands over to it and ends with 0.
- **Waiting for the restore at start** needs no code of its own: the read of the restored tab is an operation, and the
  queue opens nothing while one runs.
