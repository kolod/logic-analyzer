# Implementation Plan: Windows installer and a quick installer check

**Branch**: `022-windows-installer` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/022-windows-installer/spec.md`

## Summary

One Windows installer made with Inno Setup from the release executable, and one PowerShell script that proves the
whole path in minutes: build, pack, install silently, start the installed program, check it, uninstall.

The application is a single executable (the six languages are compiled in, the icon is embedded by `build.rs`), so
the installer carries one file, the licence and the icons. It installs **for the current user** (no administrator
prompt), registers in "Installed apps", upgrades in place under a fixed application id, and never touches the
settings and captures of the person (they live in `%APPDATA%\logic-analyzer\config` and outside the program folder).

Three decisions carry the design (details in [research.md](research.md)):

1. **The version comes from the crate.** The script reads it from `cargo metadata` (`la-app`, the same value the
   application shows in its About text) and passes it to the compiler as `/DAppVersion=`; the `.iss` refuses to
   compile without it. Nothing is typed twice (FR-005).
2. **A test build is a different product to Windows.** The check compiles the same `.iss` with `/DTestBuild`, which
   changes the application id, the name and the Start menu group and drops the desktop shortcut, so the check can
   install and remove its copy without touching an installation of the developer (FR-013).
3. **A `quick` cargo profile** (inherits `release`, `opt-level = 1`, no debug information, incremental, many codegen
   units) builds into its own target folder `target/installer`, so a running program or the editor's analyzer cannot
   lock it (as with `target/pre-push`), and the quick build is much faster than the release build while remaining a
   working executable.

## Technical Context

**Language/Version**: PowerShell 7 (the repository already runs `pwsh` scripts; the script also runs in Windows
PowerShell 5.1), Inno Setup 6 or 7 (7 is installed on the development machine; Pascal Script for the version rule), Rust stable only for the build it calls.

**Primary Dependencies**: Inno Setup compiler `ISCC.exe` (a build tool, not shipped code, see Constitution V);
`cargo`; nothing new in the Rust crates.

**Storage**: none in the application. The installer writes the program folder, the Start menu entries, the
uninstall key under `HKCU`. The settings (`settings.json`) and logs stay where the application puts them.

**Testing**: a Rust test in `la-app` that reads the installer script and the language resources (runs on both
operating systems in CI); the check script itself (it is the end-to-end test, on a Windows machine); the manual
scenarios of [quickstart.md](quickstart.md).

**Target Platform**: Windows 10/11, x86-64. Debian 13 is untouched.

**Project Type**: desktop-app (Rust workspace) with packaging files outside the crates.

**Performance Goals**: the quick check finishes in under 3 minutes with a warm build, under 15 from a clean one
(SC-004); the installer itself installs in under 30 seconds on a developer machine.

**Constraints**: no administrator rights; no driver is installed; the installer file is never committed; the
script never waits for input and returns a meaningful exit code; the check must not touch the real installation,
the real settings, or a running program of the developer.

**Scale/Scope**: one `.iss` file (about 100 lines), one script (about 250 lines), one Cargo profile, one test
file, README, user guide, third-party notice, `.gitignore`.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: the installer never deletes user data (settings, captures); an
  interrupted install leaves no half installation (Inno rolls back and registers last); the application code is
  not changed, so no new panic path. The script handles every external failure as a named step, never a stack
  trace.
- [x] **II. Hardware**: no driver, no device code is touched. The installer does not install WinUSB; the README
  keeps pointing to the device documentation (FR-010).
- [x] **III. Test-First**: the Rust test for the installer file and its languages is written before the file; the
  check script is run against deliberate breaks (quickstart S5) before it is accepted. fmt, clippy and test run in
  CI as before.
- [x] **IV. Architecture**: no application logic is added; packaging is outside the crates. No host API change.
- [x] **V. Simplicity**: one new build tool (Inno Setup), justified in research R1: free, actively maintained,
  permissive licence that allows distributing the installers it makes, no runtime dependency in the application. No
  new crate.
- [x] **VI. Observability**: the installer writes a log in silent mode; the script keeps the logs of every step
  and prints their location on failure; errors name the step and the cause.
- [x] **VII. Localization**: the installer's own pages are shown in the six languages through Inno's standard
  translations (research R5); the licence text stays English (the legal text); the script and the documents are
  English. No new application string.
- [x] **VIII. Rendering**: not affected.
- [x] **IX. Decoding**: not affected.
- [x] **X. Export**: not affected.
- [x] **XI. Virtual device**: not affected; the installed application still offers the simulated device, which
  the check relies on being startable without hardware.
- [x] **XII. Original design & third-party code**: no code is copied. The Inno Setup stub that is part of every
  installer it builds is covered by its licence; this is recorded in `docs/third-party-notices.md`. The icons are
  the project's own.
- [x] **Platforms**: Windows 10/11 gets an installer; Debian 13 is untouched and still built and tested by CI.
  The script and the installer are Windows-only and isolated in `installer/` and `scripts/`.

Re-check after design: unchanged, all PASS. No violation, so no Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/022-windows-installer/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── installer-cli.md     # the installer's silent mode, exit codes, what it writes
│   └── check-script.md      # the check script: parameters, steps, exit codes, output
├── checklists/requirements.md
└── tasks.md                 # by /speckit-tasks
```

### Source Code (repository root)

```text
installer/
└── logic-analyzer.iss           # the Inno Setup script (new)

scripts/
└── check-installer.ps1          # the quick check (new)

crates/app/tests/
└── installer_files.rs           # static checks of the .iss and its languages (new)

Cargo.toml                       # [profile.quick] (changed)
.gitignore                       # the installer output folder (changed)
README.md                        # install, build the installer, the check (changed)
docs/user-guide.md               # where the program and its data are after installing (changed)
docs/third-party-notices.md      # Inno Setup as a build tool (changed)
CONTRIBUTING.md                  # one line: how to run the check (changed)
```

**Structure Decision**: packaging lives beside the code in two new top-level places, `installer/` (what is
packed) and `scripts/` (how it is checked), so that no crate changes and the application is built exactly as it is
today. The output goes to `target/installer-out/`, which `/target` in `.gitignore` already covers (FR-017).

## Complexity Tracking

No violations.
