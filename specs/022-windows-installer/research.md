# Research: Windows installer and a quick installer check

No `NEEDS CLARIFICATION` remained in the plan; these are the decisions and the facts they rest on.

## R1. Inno Setup as the installer tool

- **Decision**: Inno Setup (6 or 7), compiled with `ISCC.exe`. Version 7 is the one on the development machine
  (`C:\Program Files\Inno Setup 7`).
- **Rationale**: it is what was asked for, the script is declarative, per-user installs, silent mode, a log, an
  uninstaller and the "Installed apps" entry come from it with a few lines. Distributing the installers it builds is
  allowed by its licence; it adds nothing to the application.
- **Alternatives**: NSIS (more manual, scripting by labels); WiX/MSI (heavier, only needed for group policy);
  a portable zip (kept as a possible extra, not what was asked).
- **Verified**: Inno Setup 7 is installed with `ISCC.exe`, `ISIDE.exe` and the translations `German`, `French`,
  `Spanish`, `Japanese`, `Ukrainian` in its `Languages` folder. Version 7 is a major release; if a directive
  differs from version 6 the implementation follows the 7 documentation (`ISetup.chm`) and the script is kept
  compatible with 6 where it costs nothing.

## R2. Per-user installation

- **Decision**: `PrivilegesRequired=lowest` with `PrivilegesRequiredOverridesAllowed=dialog`, default folder
  `{autopf}\Logic Analyzer` (for a non-administrator this is `%LOCALAPPDATA%\Programs\Logic Analyzer`), the uninstall
  entry under `HKCU`. The person may choose "for all users" in the dialog, which asks for elevation; the silent mode
  and the check use `/CURRENTUSER`.
- **Rationale**: no administrator prompt (SC-001), nothing for a locked-down account to refuse. The program has no
  service, driver or machine-wide setting that would need more.
- **Alternatives**: machine-wide only (needs elevation for no benefit).

## R3. The identity of the product

- **Decision**: a fixed `AppId` GUID in the script (never changes, so upgrades find the old installation); the name
  "Logic Analyzer"; the publisher from the repository owner's name as written in `Cargo.toml` authors (if there is none,
  "Logic Analyzer project"); the URL of the repository; the version from `/DAppVersion=`.
- **Test build**: with `/DTestBuild` the `AppId` is another GUID, the name is "Logic Analyzer (installer check)",
  the default folder and the Start menu group carry the same suffix, and there is no desktop shortcut. Windows sees a
  different product, so the check cannot overwrite or remove the real installation.
- **Rationale**: FR-005 and FR-013. A define is checked at compile time: the `.iss` stops with `#error` when
  `AppVersion` is not given, so a hard-coded version cannot creep in.

## R4. Where the version comes from

- **Decision**: `cargo metadata --no-deps --format-version 1`, the package `la-app`, field `version`. It is the
  value `env!("CARGO_PKG_VERSION")` that the About text of the application shows (`crates/app/src/app.rs`).
- **Rationale**: one source, no parsing of TOML by regular expression. The workspace has no shared version, each
  crate has its own; the application's is the one the person sees.
- **Alternative**: read the version from the built executable's resource: rejected, `build.rs` embeds only the icon.

## R5. Languages of the installer

- **Decision**: `[Languages]` lists English (default), German, French, Spanish, Japanese, Ukrainian from the
  translation files shipped with Inno Setup (`compiler:Default.isl`, `compiler:Languages\German.isl`, `French.isl`,
  `Spanish.isl`, `Japanese.isl`, `Ukrainian.isl`). With `ShowLanguageDialog=auto` Inno picks the language of the
  system and falls back to English.
- **Rationale**: FR-006 without translating anything ourselves. The installer's pages are standard text; it adds
  no application string, so the string budget and parity tests are not involved.
- **Risk and handling**: all five files exist in Inno Setup 7. If one is missing in another version, the compile fails; the
  static test (R9) and the check script catch it. The licence page stays English (a legal text).

## R6. Upgrade, reinstall, downgrade, running program

- **Upgrade and repair**: the same `AppId` makes Inno replace the files in place and keep one uninstall entry.
- **Downgrade warning**: a few lines of Pascal Script in `InitializeSetup`: read `DisplayVersion` from the
  uninstall key of the same `AppId`; if it is higher than `AppVersion`, ask "a newer version is installed, continue?"
  and, in silent mode, stop with a distinct exit code (no question can be asked). Version comparison splits on dots
  and compares numbers, so `0.10.0` is above `0.9.0`.
- **Running program**: `CloseApplications=yes` (Restart Manager) lists the program and asks to close it;
  `RestartApplications=no`. Measured with the quick build: the application does not exit when Restart Manager asks
  (it ends the session request but keeps running), so a silent install over a running program stops after 5 s with
  exit code 5 and changes nothing, and the uninstaller leaves the locked executable. This is the safe outcome (nothing is
  killed, so no unsaved capture is lost, constitution Principle I); the person closes the program and repeats.
- **Exit codes**: Inno Setup already uses 0 to 8 (4 is a fatal error during the installation), so the downgrade stop
  uses 9.

## R7. What the uninstaller keeps

- **Decision**: it removes only what the installer put (`{app}` and the shortcuts). The settings are in
  `%APPDATA%\logic-analyzer\config\settings.json` and the logs in a per-user folder (`ShellConfig::for_user`), both
  outside `{app}`, and Inno never removes what it did not install.
- **Rationale**: FR-004, SC-002. Offering "remove my settings too" is out of scope.

## R8. The quick build

- **Decision**: a custom profile in the workspace `Cargo.toml`:

  ```toml
  [profile.quick]
  inherits = "release"
  opt-level = 1
  debug = false
  incremental = true
  codegen-units = 256
  ```

  built with `cargo build --profile quick -p la-app` into `CARGO_TARGET_DIR=target/installer`. `panic = "unwind"` is
  inherited, as the constitution requires.
- **Rationale**: the release profile of this workspace builds with default thin local LTO and `opt-level = 3`; at
  `opt-level = 1` with incremental builds a change is rebuilt several times faster while the program is still a
  working Windows executable with the icon. The script prints which profile it used (FR-014). `-Release` switches to
  the real release build (also into its own folder).
- **Alternative**: a debug build: rejected, it needs a different set of runtime libraries on some machines and is far
  slower to start, so it does not prove what a user gets.
- **Measured** (development machine, 2026-12-03, `target/installer`): a clean build takes 34.7 s with `quick` and
  36.6 s with `release`, so for a clean build the profile makes almost no difference here; after touching one source
  file a rebuild takes 1.9 to 2.8 s with `quick` and 5.1 to 5.3 s with `release`, so the profile pays in the edit and
  check cycle. The whole check takes 44 s from a clean build folder and 9.7 s with a warm build (SC-004 is met with
  a wide margin). The profile is kept for the repeated runs.

## R9. How the installer script is tested

- **Decision**: a Rust test file, `crates/app/tests/installer_files.rs`, that reads `installer/logic-analyzer.iss`
  and checks, without Inno: the script stops without `AppVersion` (`#error`), has a valid fixed `AppId` and a different
  test id, lists the six languages in the same set as `la-i18n` supports, names the executable and the icon that exist
  in the repository, and contains no literal version. It runs on both operating systems in CI.
- **Rationale**: Constitution III; the end-to-end proof is the check script, which needs Windows and Inno and is
  therefore not part of CI yet.

## R10. How the check starts and judges the installed program

- **Decision**: after the silent install the script starts the installed executable, waits up to 15 seconds for a
  top-level window, then keeps watching for 3 more seconds; the program passes if the process is alive and has a main
  window; it is then closed (`CloseMainWindow`, then `Stop-Process` after 5 seconds) and the script waits for it to
  exit. A process that exits early, or never shows a window, fails the "start" step with its exit code.
- **Note**: the application keeps its settings in a Windows known folder, which a changed environment variable does not
  move; so the check does not change the settings and the program is only started and closed, which is how a person
  would first use it. If a first start writes `settings.json` it is the same file the developer's own copy uses, and the
  content is the same defaults the program writes anyway.
- **Alternatives**: a `--version` flag on the application (no such flag exists and the feature must not change the
  application).

## R11. Isolation of the test installation

- **Decision**: the test installation goes to `<temp>\la-installer-check\<random>\app`, with `/CURRENTUSER /DIR=...`
  and the test product identity from R3. The script always uninstalls it in a `finally` block with the uninstaller of
  that folder, then checks that the folder and the uninstall key are gone, unless `-Keep` was given. A program that the
  script started is stopped by its process id, never by name, so the developer's own running copy is not touched.
- **Rationale**: FR-013.

## R12. Upgrade is part of the check

- **Decision**: the default run installs the same package twice (the second over the first) and checks that there is
  exactly one uninstall key of the test product and that the program still starts; `-NoReinstall` skips the second
  install.
- **Rationale**: SC-003 asks for it in every run, and it costs seconds.

## R13. Documentation and the driver

- **Decision**: the README gets "Installing on Windows" (download, run, where it goes, how to remove, the device
  driver pointer to `docs/drivers/weact.md`) and "Building the installer" (Inno Setup via
  `winget install JRSoftware.InnoSetup`, the script, the output path, the quick check). The user guide gets the
  places of the program, the settings and the logs after installing. `CONTRIBUTING.md` mentions the check.
- **Rationale**: FR-010, FR-016; the constitution requires the driver instructions to exist per operating system and
  they already do.

## R14. Out of scope, recorded

Signing, publishing a release asset in CI, an update check, the `lasession` file association, a Debian package, a
portable zip. Each can be added without changing what is built here.
