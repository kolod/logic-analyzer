# Contract: the installer

The file `logic-analyzer-setup-<version>.exe` (the test product: `logic-analyzer-check-<version>.exe`). The command
line is the standard one of Inno Setup; this document fixes what the project relies on.

## Interactive

- Starts for the current user, without elevation. A dialog may offer "for all users" (elevation then).
- Pages: language (only when the system language is not decided), licence, folder, shortcuts (the desktop one is off
  by default), summary, progress, finish (offers to start the program).
- Language: the system language when it is English, German, French, Spanish, Japanese or Ukrainian, else English.

## Silent

```text
logic-analyzer-setup-<version>.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /CLOSEAPPLICATIONS ^
    /DIR="<folder>" /LOG="<file>"
```

| Switch | Effect |
|---|---|
| `/VERYSILENT` | no window at all; never waits for input |
| `/SUPPRESSMSGBOXES` | questions take their default answer (a downgrade stops, see below) |
| `/NORESTART` | never restarts the computer |
| `/CURRENTUSER` | installs for the current user without elevation |
| `/CLOSEAPPLICATIONS` | asks Windows (Restart Manager) to close a running program that holds files; a program that does not close stops the installation (code 5) before any file is changed |
| `/DIR=` | the target folder (spaces and non-Latin letters allowed, quoted) |
| `/LOG=` | writes the log of the installation to the file |
| `/TASKS=desktopicon` | adds the desktop shortcut (default: none) |

## Exit codes

| Code | Meaning |
|---|---|
| 0 | installed, or upgraded, or repaired |
| 1 | Setup failed to initialize |
| 2 | cancelled before the installation started |
| 3 | a fatal error while preparing the installation |
| 4 | a fatal error during the installation (rolled back; see the log) |
| 5 | cancelled or aborted during the installation; in silent mode also: files are in use and the program that holds them did not close (nothing was changed) |
| 7, 8 | the preparation found that the installation cannot go on (8: a restart is needed) |
| 9 | a newer version is installed and the installer is silent (nothing was changed) |

Codes 0 to 8 are the codes of Inno Setup itself; 9 is raised by the project's version rule (`ExitProcess(9)`
in `InitializeSetup`, because Pascal Script cannot choose Setup's exit code). The check script treats anything but 0 as a failure.

## What it writes

- The program folder: `logic-analyzer.exe`, `LICENSE`, the uninstaller.
- A Start menu shortcut "Logic Analyzer" (the test product: "Logic Analyzer (installer check)").
- The uninstall key in `HKCU` with the name, the version (`DisplayVersion`), the publisher, the icon.

It writes nothing else: no service, no driver, no file association, no change to `PATH`, nothing in `%APPDATA%`.

## Uninstall

`<folder>\unins000.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART` (or "Installed apps"). It removes exactly what was
installed and keeps the settings, the logs and the captures. Exit code 0 on success.

## Upgrade rules

- Same `AppId`, same or higher `AppVersion`: replace in place, one uninstall key, settings kept.
- Lower `AppVersion` than installed: interactive, a question with "No" as default; silent, exit code 9.
- The version order is numeric per dotted part (`0.10.0` is above `0.9.0`).
