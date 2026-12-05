# Data Model: Windows installer and a quick installer check

There is no application data model; this feature has three things with fields and states.

## Installer package (input of the compiler)

| Field | Source | Rule |
|---|---|---|
| `AppVersion` | `cargo metadata`, package `la-app` | required; the script stops with an error without it; digits and dots |
| `SourceExe` | the build output of the chosen profile | required; must exist |
| `OutputDir` | `target/installer-out` | created if missing |
| `TestBuild` | the check script | optional flag; changes the id, the name, the folder and the Start menu group, and removes the desktop shortcut |
| `AppId` | fixed in the script | two GUIDs: the product and the test product; never changed |
| Languages | Inno translations | English, German, French, Spanish, Japanese, Ukrainian |
| Licence | `LICENSE` | shown as the licence page |
| Icon | `crates/app/assets/icon/app.ico` | installer, shortcuts and the uninstall entry |

Output: `logic-analyzer-setup-<AppVersion>.exe` (the test product: `logic-analyzer-check-<AppVersion>.exe`).

## Installation (what exists on the machine after the installer)

- Program folder `{app}`: `logic-analyzer.exe`, `LICENSE`, `unins000.exe`, `unins000.dat`.
- Start menu: one shortcut to the program; one to the uninstaller is not added (Windows lists it).
- Desktop shortcut: only if the person chose it.
- Uninstall key: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{AppId}_is1` with the name, version,
  publisher, icon and the uninstall command.
- **Not part of it** (never created, never removed by the installer): `%APPDATA%\logic-analyzer\config\settings.json`,
  the logs, the captures and session files of the person.

States and transitions:

```text
absent --install--> installed(N)
installed(N) --install N or N+1--> installed(N or N+1)      one uninstall key, settings kept
installed(N+1) --install N--> [warning] --confirmed--> installed(N)    silent mode: stop, exit code 9
installed(N) --uninstall--> absent                          settings and captures kept
any --cancel or failure--> unchanged                        Inno rolls back
```

## Quick check run (output of the script)

| Field | Meaning |
|---|---|
| `Step` | `prerequisites`, `build`, `pack`, `install`, `reinstall`, `start`, `uninstall` |
| `Result` | passed, failed, skipped |
| `Seconds` | the time the step took |
| `Detail` | the reason, and the log path, when failed |
| Exit code | 0 all passed; otherwise the code of the first failed step ([contracts/check-script.md](contracts/check-script.md)) |

Validation rules: a step runs only if every earlier step passed; `uninstall` always runs once an install
happened (unless `-Keep`), whatever the result of the steps between.
