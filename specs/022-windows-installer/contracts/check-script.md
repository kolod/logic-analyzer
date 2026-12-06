# Contract: `scripts/check-installer.ps1`

```text
pwsh scripts/check-installer.ps1 [-Release] [-NoBuild] [-InstallerOnly] [-NoUninstall] [-NoClose] [-NoReinstall]
                                 [-Iscc <path>] [-WorkDir <path>]
```

Run from anywhere; the script finds the repository from its own location. It needs a Windows desktop session (the
installed program shows a window). It never waits for input.

## Parameters

| Parameter | Effect |
|---|---|
| `-Release` | builds the real `release` profile instead of `quick` |
| `-NoBuild` | reuses the executable of the chosen profile that is already in `target/installer`; fails the step if there is none |
| `-InstallerOnly` | stops after the installer is made (no install, no start); prints its path |
| `-NoUninstall` (alias `-Keep`) | does not uninstall at the end; prints the folder and the uninstaller to run |
| `-NoClose` | leaves the started program running and prints its process id; the program holds its files, so this also skips step 7 |
| `-NoReinstall` | skips the second installation over the first |
| `-Iscc <path>` | the Inno Setup compiler to use when it is not found on its own |
| `-WorkDir <path>` | where the test installation and the logs go (default: a new folder under the temp folder) |

## Steps

| # | Step | What it does | Fails when | Exit code |
|---|---|---|---|---|
| 1 | `prerequisites` | finds `cargo` and `ISCC.exe` (the `-Iscc` path, then `PATH`, then `Program Files\Inno Setup 7`, `Program Files (x86)\Inno Setup 6`, `%LOCALAPPDATA%\Programs\Inno Setup 7` and `6`, newest first), reads the version from `cargo metadata` | a tool is missing; the message says how to get it (`winget install JRSoftware.InnoSetup`) | 10 |
| 2 | `build` | `cargo build --profile quick -p la-app` (or `--release`) with `CARGO_TARGET_DIR=target/installer` | the build fails (its output is shown) | 11 |
| 3 | `pack` | `ISCC.exe /DAppVersion=<v> /DSourceExe=<exe> /DTestBuild /O<out> installer/logic-analyzer.iss` | the compiler fails; the file is not produced | 12 |
| 4 | `install` | silent install into `<WorkDir>\app Ж` (a name with a space and a non-Latin letter, built in the script so that it stays ASCII) with `/LOG` | the installer's exit code is not 0; the program file is missing after it | 13 |
| 5 | `reinstall` | the same installer over the first install; checks exactly one uninstall key of the test product | exit code not 0; zero or two keys | 14 |
| 6 | `start` | starts the installed program, waits up to 15 s for a window, watches 3 s more, closes it by its process id | the process exits, or no window appears | 15 |
| 7 | `uninstall` | silent uninstall; checks that the folder and the key are gone | the uninstaller fails; something remains | 16 |
| 4a | `association` | (spec 025, after step 5) the file type `LogicAnalyzerCheck.Session` is registered: its open command is `"<install dir>\logic-analyzer.exe" "%1"`, its icon file exists, `.lasession\OpenWithProgids` lists it | something is missing or different | 17 |
| 7a | `association-gone` | (spec 025, after step 7) the file type and the `OpenWithProgids` value are gone | one remains | 18 |

`-InstallerOnly` ends after step 3 (exit 0). `-NoUninstall` skips step 7. `-NoReinstall` skips step 5. Step 7 runs, in a
`finally`, whenever step 4 happened, whatever happened between; a failure of an earlier step keeps its own exit code
even if the cleanup also fails (the cleanup failure is printed).

## Output

One line per step: `[ok] build            41.2 s  (profile quick)` / `[FAIL] pack  3.1 s  <reason>  log: <path>`; at the end
`PASS` or `FAIL (step <name>)` and the total time. The logs of the installer and the build are in `<WorkDir>\logs`.
The text is English, plain (no colour codes when the output is redirected).

## Guarantees

- It never touches an installation, a Start menu entry or an uninstall key of the real product (the test product
  has its own identity, see [installer-cli.md](installer-cli.md)).
- It never stops a program by name; only the process it started.
- Exit code 0 only if every step that was meant to run passed.
