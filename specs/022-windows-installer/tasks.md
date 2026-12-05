---

description: "Task list for the Windows installer and the quick installer check"
---

# Tasks: Windows installer and a quick installer check

**Input**: Design documents from `/specs/022-windows-installer/`

**Prerequisites**: plan.md, spec.md, research.md (R1–R14), data-model.md, contracts/installer-cli.md,
contracts/check-script.md, quickstart.md

**Tests**: Included. Constitution III requires tests first: the static test (T003) is written before the installer
script and must fail first. The end-to-end proof is the check script itself (US3) and the quickstart scenarios.

**Organization**: grouped by user story. Phase 2 makes the installer script exist and compile, which every story
needs. US1 is the MVP (an installer that installs and uninstalls). US3 (the check script) comes after US1 and US2
because it exercises both.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US4

All paths are relative to the repository root. Inno Setup 7 is at `C:\Program Files\Inno Setup 7` (`ISCC.exe` is the
command-line compiler, `ISIDE.exe` the editor; the help is `ISetup.chm`). On Windows a running application blocks
linking: build into a separate target folder (`CARGO_TARGET_DIR=target/installer`), and run
`cargo test -p la-app --test installer_files` for the static test.

## Phase 1: Setup

- [X] T001 Add the `[profile.quick]` section to `Cargo.toml` (`inherits = "release"`, `opt-level = 1`, `debug = false`, `incremental = true`, `codegen-units = 256`) under the release profile, with a comment that it is for the installer check and that `panic = "unwind"` is inherited on purpose (constitution Principle I)
- [X] T002 [P] Create the folders `installer/` and `scripts/` entries as needed; confirm that `/target` in `.gitignore` already covers `target/installer` and `target/installer-out` (FR-017) and that no installer file can be committed by accident; add `*.exe` under `installer/` to `.gitignore` only if `git status` would show an output there

## Phase 2: Foundational (blocks every story)

- [X] T003 Write the static test `crates/app/tests/installer_files.rs` first and watch it fail (the script does not exist yet). It reads `installer/logic-analyzer.iss` as text and asserts (research R9): the script stops with `#error` when `AppVersion` is not defined; it has a fixed `AppId` GUID and a different GUID for the `TestBuild` product; no literal version number appears (the only version comes from `AppVersion`); `[Languages]` names exactly the six languages of `la-i18n` (read the list from the `la_i18n` language type and map each tag to its Inno translation: English `compiler:Default.isl`, `German`, `French`, `Spanish`, `Japanese`, `Ukrainian`); the icon it names (`crates/app/assets/icon/app.ico`) and `LICENSE` exist; `PrivilegesRequired=lowest`; `CloseApplications=yes`; `OutputBaseFilename` differs between the product and the test product; the file contains no tab characters and ends with a newline. Use `std::fs`, no new dependency; tests may use `unwrap`/`expect` (constitution Section 2)
- [X] T004 Create `installer/logic-analyzer.iss` with the skeleton so that T003's structural checks can pass: the `#ifndef AppVersion` / `#error` guard, `#ifndef SourceExe` guard, the `TestBuild` define switching `AppId`, `AppName`, `DefaultDirName`, `DefaultGroupName`, `OutputBaseFilename` (`logic-analyzer-setup-{#AppVersion}` and `logic-analyzer-check-{#AppVersion}`), `[Setup]` with `PrivilegesRequired=lowest`, `PrivilegesRequiredOverridesAllowed=dialog`, `DefaultDirName={autopf}\{#AppName}`, `LicenseFile=..\LICENSE`, `SetupIconFile=..\crates\app\assets\icon\app.ico`, `UninstallDisplayIcon={app}\logic-analyzer.exe`, `AppVersion`, `AppPublisher`, `AppPublisherURL`, `OutputDir=..\target\installer-out`, `Compression=lzma2`, `SolidCompression=yes`, `ArchitecturesInstallIn64BitMode=x64compatible`, `ArchitecturesAllowed=x64compatible`, `WizardStyle=modern`, `CloseApplications=yes`, `RestartApplications=no`, `ShowLanguageDialog=auto`, `UsePreviousLanguage=no`; `[Languages]` with the six languages; `[Files]` with `{#SourceExe}` and `..\LICENSE`. Comments in English, a header explaining the defines and the exit codes (contracts/installer-cli.md)
- [X] T005 Run `cargo test -p la-app --test installer_files` until it passes; then compile the script once by hand with `& "C:\Program Files\Inno Setup 7\ISCC.exe" /DAppVersion=0.0.0 /DSourceExe=<any existing exe> installer\logic-analyzer.iss` and fix any directive that Inno Setup 7 rejects (check against `ISetup.chm`; keep the script valid for version 6 where it costs nothing)

**Checkpoint**: the script compiles with Inno Setup 7 and the static test passes.

## Phase 3: User Story 1 - Install the application like any other program (Priority: P1) 🎯 MVP

**Goal**: one installer that installs for the current user without elevation, adds a Start menu entry with the icon,
appears in "Installed apps", and uninstalls cleanly keeping the person's data.

**Independent Test**: quickstart S2 and S3 (install, start from the Start menu, uninstall, data still there).

- [X] T006 [US1] Add `[Icons]` to `installer/logic-analyzer.iss`: the Start menu shortcut `{group}\{#AppName}` to `{app}\logic-analyzer.exe`; add `[Tasks]` with `desktopicon` (unchecked by default, not in the `TestBuild` product) and the matching `{autodesktop}` icon; the `[Run]` entry to start the program after the interactive install (`postinstall skipifsilent nowait`)
- [X] T007 [US1] Give the uninstall entry its data in `installer/logic-analyzer.iss`: `UninstallDisplayName={#AppName}`, `AppPublisher` taken from the `authors` of `crates/app/Cargo.toml` or, if there is none, "Logic Analyzer project", `AppPublisherURL` and `AppSupportURL` set to the repository URL; verify that nothing in `[UninstallDelete]` touches `%APPDATA%` or `%LOCALAPPDATA%` outside `{app}` (research R7)
- [X] T008 [US1] Build the product by hand per quickstart S3 (done with the test product and the quick build, so that nothing of the real installation was touched; the real product differs only by its id, name and the desktop shortcut, and it compiles) (`cargo build --release -p la-app` into `target/installer`, then `ISCC.exe /DAppVersion=<from cargo metadata> /DSourceExe=...`) and install it for the current user: no elevation prompt, the program in `%LOCALAPPDATA%\Programs\Logic Analyzer`, the Start menu entry with the icon, the entry in "Installed apps", the program starts and the simulated device captures; uninstall and confirm that the folder and the shortcut are gone and `%APPDATA%\logic-analyzer\config\settings.json` is untouched. Write the findings (and the sizes and times) into `specs/022-windows-installer/quickstart.md` under "Times to record"
- [X] T009 [US1] Verify the languages (quickstart S6): start the installer with `/LANG=german`, `french`, `spanish`, `japanese`, `ukrainian` and check that the pages are translated, that the language is chosen from the system language by default and falls back to English for another one; confirm that the licence page shows the GPL text. *Done as far as a script can: the six translation files compile in and `/LANG=` is accepted; the wizard pages themselves were not looked at, so a person should open the installer once in each language (quickstart S6).*

**Checkpoint**: a person can install, use and remove the program (the MVP).

## Phase 4: User Story 2 - Upgrade or reinstall over an existing installation (Priority: P2)

**Goal**: the same or a newer version replaces the old one in place with one "Installed apps" entry; an older
version warns; a running program is closed with consent.

**Independent Test**: quickstart S2 (second run), S4 and the downgrade and running-program rows of S5.

- [X] T010 [US2] Extend the static test `crates/app/tests/installer_files.rs` first: the script has an `InitializeSetup` function with the downgrade rule, reads `DisplayVersion` from the uninstall key of the same `AppId`, and uses an explicit exit code 9 in silent mode (Inno Setup uses 0 to 8 itself) (assert on the text of the function); watch it fail
- [X] T011 [US2] Add the `[Code]` section to `installer/logic-analyzer.iss` (research R6): `CompareVersionStrings(A, B)` that splits on dots and compares numerically (so `0.10.0` is above `0.9.0`); `InitializeSetup` that reads `DisplayVersion` from `HKCU` (and `HKLM` for an all-users install) `Software\Microsoft\Windows\CurrentVersion\Uninstall\{#SetupSetting("AppId")}_is1`, and when the installed version is higher asks "a newer version is installed, continue?" (default No) in interactive mode, and in silent mode shows nothing and calls `Abort` after setting `ExitCode := 4`; keep the function free of anything that can raise on a missing key. Make T010 pass
- [X] T012 [US2] Verify by hand (quickstart S5): install version `0.0.1` and then `0.0.2` over it (compile twice with different `/DAppVersion=`): one "Installed apps" entry, `DisplayVersion` is `0.0.2`, a setting changed in between is kept; then `0.0.1` over `0.0.2` interactive (the question appears, No stops) and silent (exit code 9, nothing changed); start the program and run the installer: interactive Setup asks to close it, silent Setup stops with exit code 5 and changes nothing (the application does not exit when Restart Manager asks); cancel half-way and confirm that nothing stays and no entry was added. Record the results in `specs/022-windows-installer/quickstart.md`

**Checkpoint**: upgrade, reinstall and downgrade behave as the contract says.

## Phase 5: User Story 3 - Check the whole installation path with one command (Priority: P2)

**Goal**: `scripts/check-installer.ps1` builds (quick), packs (test product), installs silently, reinstalls, starts
the installed program, uninstalls, and reports pass or fail with a step name and an exit code.

**Independent Test**: quickstart S1 and the breaks of S5.

- [X] T013 [US3] Create `scripts/check-installer.ps1` with the parameter block and the step runner from `contracts/check-script.md`: `[CmdletBinding()]` with `-Release`, `-NoBuild`, `-InstallerOnly`, `-Keep`, `-NoReinstall`, `-Iscc`, `-WorkDir`; `Set-StrictMode -Version Latest`; `$ErrorActionPreference = 'Stop'`; a `Invoke-Step` helper that times a step, prints `[ok]`/`[FAIL]` lines (plain text, no colour when output is redirected), keeps the exit code of the first failed step (10–16) and stops later steps; the repository root found from `$PSScriptRoot`; the work folder `<temp>\la-installer-check\<random>` unless `-WorkDir` is given; a header comment in English naming the contract
- [X] T014 [US3] Implement the steps `prerequisites` (find `cargo`; find `ISCC.exe` in the order of the contract: `-Iscc`, `PATH`, `Program Files\Inno Setup 7`, `Program Files (x86)\Inno Setup 6`, `%LOCALAPPDATA%\Programs\Inno Setup 7` and `6`; read the version with `cargo metadata --no-deps --format-version 1` and `ConvertFrom-Json`, package `la-app`; fail with exit 10 and the line `winget install JRSoftware.InnoSetup` when a tool is missing) and `build` (`cargo build --profile quick -p la-app`, or `--release` with `-Release`, with `CARGO_TARGET_DIR` set to `target/installer` for the child process only; `-NoBuild` checks that the executable exists; exit 11) in `scripts/check-installer.ps1`; the output names the profile used (FR-014)
- [X] T015 [US3] Implement the step `pack` (run `ISCC.exe` with `/DAppVersion=`, `/DSourceExe=`, `/DTestBuild`, `/O<target/installer-out>` on `installer/logic-analyzer.iss`; capture its output to `<WorkDir>\logs\pack.log`; check that `logic-analyzer-check-<version>.exe` exists; exit 12) and the `-InstallerOnly` early end that prints the path (exit 0) in `scripts/check-installer.ps1`
- [X] T016 [US3] Implement the steps `install` and `reinstall` (research R11, R12): run the installer with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /CLOSEAPPLICATIONS /DIR="<WorkDir>\app" /LOG="<WorkDir>\logs\install.log"`, wait for it, require exit code 0 and `<WorkDir>\app\logic-analyzer.exe` (exit 13); the second run over the first, then count the uninstall keys of the test product under `HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall` (exactly one; exit 14); skipped by `-NoReinstall` in `scripts/check-installer.ps1`. The paths with spaces and non-Latin letters must work: build the argument list as an array, never by string concatenation
- [X] T017 [US3] Implement the step `start` (research R10): `Start-Process` the installed executable with `-PassThru`, poll `MainWindowHandle` for up to 15 s, then watch 3 s more that `HasExited` stays false; fail with exit 15 and the exit code if the process ended or no window appeared; close with `CloseMainWindow()`, wait 5 s, then `Stop-Process -Id` (the id it started, never by name) in `scripts/check-installer.ps1`
- [X] T018 [US3] Implement the step `uninstall` in a `finally` block (research R11): when the install happened and not `-Keep`, run `<WorkDir>\app\unins000.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`, then check that the folder and the uninstall key are gone (exit 16, but never replace the exit code of an earlier failure; print the cleanup failure); with `-Keep` print the folder and the uninstaller command; always print the final `PASS` or `FAIL (step <name>)` and the total time, in `scripts/check-installer.ps1`
- [X] T019 [US3] Run the check (quickstart S1) and fix what it finds; then run every break of quickstart S5 and confirm the step name and the exit code in each (missing `ISCC.exe` → 10, a missing file in `[Files]` → 12, `-NoBuild` without a build → 11); record the time of a warm and of a clean run and of the quick versus the release build in `specs/022-windows-installer/quickstart.md` (SC-004)
- [X] T020 [US3] Confirm that the check leaves the machine as it found it (FR-013): before and after, compare the list of uninstall keys and the processes named `logic-analyzer`, with the developer's own copy running during the check; it must still be running and no real key must change

**Checkpoint**: one command proves the installer path in minutes; failures name their step.

## Phase 6: User Story 4 - The documentation says how to install and how to build the installer (Priority: P3)

**Goal**: a user can install from the README; a developer can build the installer and run the check.

**Independent Test**: someone follows the README only (quickstart S1–S3).

- [X] T021 [P] [US4] Update `README.md`: a section "Installing on Windows" (download the installer, run it, per-user without administrator rights, where the program goes, how to remove it, the unsigned-installer SmartScreen note, and the pointer to `docs/drivers/weact.md` for the USB driver, FR-010), and a section "Building the installer" (install Inno Setup with `winget install JRSoftware.InnoSetup`; the real installer commands of quickstart S3; the output folder `target/installer-out`; `pwsh scripts/check-installer.ps1` and its switches; the recorded times from T019); update the status paragraph only if it lists what exists
- [X] T022 [P] [US4] Update `docs/user-guide.md`: after installing, where the program, the settings (`%APPDATA%\logic-analyzer\config\settings.json`) and the logs are, and that uninstalling keeps them (FR-016, research R7); check the file for an existing Windows section to extend instead of adding a new one
- [X] T023 [P] [US4] Update `CONTRIBUTING.md` with one short paragraph on the installer check (when to run it, the prerequisite, the command) next to the build and test section; keep the English-only rule (section 3)
- [X] T024 [P] [US4] Update `docs/third-party-notices.md`: Inno Setup is a build tool; the setup stub embedded in every installer it builds is covered by the Inno Setup licence, which allows distributing those installers; no code of it is in the repository (constitution Principle XII); record the version used

## Phase 7: Polish & Cross-Cutting

- [X] T025 Run the whole gate locally as CI does: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features`, `cargo deny --all-features check` (the pre-push hook does the same); the new `[profile.quick]` must not change the `release` or `dev` builds
- [X] T026 Run quickstart S1–S7 end to end once more on a clean build folder (`cargo clean -p la-app` is enough) and tick each scenario; fix anything that differs from the contracts or update the contract in the same commit
- [ ] T027 *(open until the commit: roadmap.md is updated and no installer output is staged)* Confirm the commit subjects follow CONTRIBUTING.md section 5 with scopes (for example `build(installer): ...`, `ci(installer): ...`, `test(app): ...`, `docs: ...`) and that no installer output file is staged (`git status`); update the status of `specs/022-windows-installer/spec.md` and `roadmap.md` if it lists this feature

## Dependencies & Execution Order

- Phase 1 first (T001 and T002 are independent). Phase 2: T003 → T004 → T005 in order. Every story needs Phase 2.
- US1 (T006–T009) needs Phase 2; T006 and T007 edit the same file, so they run one after the other; T008 needs both;
  T009 needs T008's installer.
- US2 (T010–T012) needs the script from Phase 2 and follows US1 (same file, and T012 uses the product built in T008).
- US3 (T013–T020) needs US1 and US2 complete, because the check installs, reinstalls and relies on the version
  rule; T013 → T014 → T015 → T016 → T017 → T018 are one file in order; T019 and T020 need all of them.
- US4 (T021–T024) can start once T008 and T019 have produced the real commands and times; the four tasks edit
  different files and run in parallel.
- Polish last.

### Parallel opportunities

- T001 with T002.
- T021, T022, T023, T024 together.
- While US3's script is written (T013–T018), the documents of US4 can be drafted, then filled with the times from
  T019.

## Implementation Strategy

- **MVP**: Phases 1 and 2 and US1 (T001–T009): a working installer, installed and removed by hand. Stop and
  validate there.
- **Next**: US2 (upgrade rules), then US3 (the check) which turns the manual validation of US1 and US2 into one
  command, then US4 (documents).
- Every script change is checked against `ISCC.exe` of Inno Setup 7 at once; the static test guards the shape of
  the file on every operating system in CI.

## Notes

- Windows-only parts live in `installer/` and `scripts/`; the only Rust files are the new static test and the
  `Cargo.toml` profile, so Debian builds and tests are unaffected.
- The check builds the test product (`/DTestBuild`); the real product is built by hand (T008, quickstart S3) and
  is what a release would publish. Publishing it from CI is a later feature.
