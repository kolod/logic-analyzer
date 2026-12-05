# Quickstart: validating the installer

Windows 10/11 desktop session. Prerequisites: the Rust toolchain of the repository and Inno Setup 6 or 7
(`winget install JRSoftware.InnoSetup`).

## S1. The quick check (user story 3)

```text
pwsh scripts/check-installer.ps1
```

Expected: seven lines `[ok]` (prerequisites, build, pack, install, reinstall, start, uninstall), then `PASS`, exit
code 0, under 3 minutes with a warm build. Afterwards `<temp>\la-installer-check\...` holds only the logs, and
"Installed apps" has no "Logic Analyzer (installer check)".

## S2. The installer alone, then by hand (user stories 1 and 2)

```text
pwsh scripts/check-installer.ps1 -InstallerOnly
```

Run the file it prints (`target\installer-out\logic-analyzer-check-<version>.exe`). Expected: no administrator
prompt, the pages in the system language, a Start menu entry "Logic Analyzer (installer check)" with the icon.
Start it from the menu: the main window opens, the simulated device can capture. Run the same installer again:
it replaces in place, still one entry in "Installed apps". Remove it from "Installed apps": the folder and the
shortcut are gone, `%APPDATA%\logic-analyzer\config\settings.json` is still there.

## S3. The real product

Make the real installer (the check builds the test product; the real one has no `TestBuild`):

```text
cargo build --release -p la-app
iscc /DAppVersion=<version> /DSourceExe=target\release\logic-analyzer.exe /Otarget\installer-out installer\logic-analyzer.iss
```

Expected: `logic-analyzer-setup-<version>.exe`; the product is "Logic Analyzer", with a desktop shortcut offered.

## S4. Silent installation by hand (FR-009)

```text
logic-analyzer-setup-<version>.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /DIR="C:\Temp\Logic Analyzer ü" /LOG=C:\Temp\setup.log
echo %ERRORLEVEL%
```

Expected: no window, exit code 0, the program in the folder with the space and the non-Latin letter, a log file.

## S5. Deliberate breaks (success criterion SC-005)

| Break | Expected |
|---|---|
| remove `ISCC.exe` from `PATH` and the default folders | step `prerequisites` fails, exit 10, the message says how to get Inno Setup |
| put a file name that does not exist in the `[Files]` section | step `pack` fails, exit 12, the compiler's message is shown |
| `-NoBuild` with no earlier build | step `build` fails, exit 11, "no executable, run without -NoBuild" |
| start the installer of an older version over a newer one, silent | exit code 9, nothing changed |
| start the installed program and keep it running during the second install | interactive: Setup lists the program and asks to close it; silent: Setup stops with exit code 5 and changes nothing (the program does not close by itself when Windows asks, see research R6) |

## S6. Languages

On a machine (or with the system display language set to) German, French, Spanish, Japanese, Ukrainian, run the
installer from S2: the pages are in that language; in any other language they are in English.

## S7. Static checks (run by CI)

```text
cargo test -p la-app --test installer_files
```

Expected: pass on Windows and on Debian 13 (it only reads files).

## Recorded results (2026-12-03, development machine, Windows 11, Inno Setup 7.1.0)

| Measure | Result |
|---|---|
| installer size | 6.4 MB (quick build), 6.3 MB (release); the executable is 16.6 MB |
| clean build, `quick` / `release` | 34.7 s / 36.6 s |
| rebuild after touching one file, `quick` / `release` | 1.9 to 2.8 s / 5.1 to 5.3 s |
| whole check, clean build folder | 44.2 s |
| whole check, warm build | 9.7 s (release profile: 9.6 s) |
| silent install, reinstall, uninstall | 1.0 s each |
| the installed program shows its window | after 0.1 s |

Checked by hand (test product, `/DIR` with a space and a non-Latin letter): install exit 0, one uninstall entry
with name, version and publisher, a Start menu shortcut, the program starts; the same version again: exit 0, one
entry; a newer version over it: exit 0, `DisplayVersion` is the new one; an older version over a newer one, silent:
exit 9, nothing changed; uninstall: exit 0, the folder, the entry and the shortcut are gone. Install over a running
program: the application does not exit when Restart Manager asks, so Setup stops after 5 s with exit 5 and changes
nothing, and the uninstaller leaves the locked executable (research R6). Not exercised: the wizard pages and the
question of the interactive downgrade warning (a person should look at them once, with the system language set to
each of the six languages, S6).

The checks of S5 gave: a bogus `-Iscc` path: exit 10; `-Release -NoBuild` with no release build: exit 11; a file that
does not exist in `[Files]`: exit 12 with the compiler's message; `-InstallerOnly`, `-NoReinstall` and `-NoUninstall` do
what the contract says. With a copy of the application running during the check, the copy kept running and the list
of uninstall entries and of Start menu entries was the same before and after (FR-013).
