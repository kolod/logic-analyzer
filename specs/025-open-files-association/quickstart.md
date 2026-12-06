# Quickstart: validating the opening of files from outside

## S1. Automated

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features      # cli, instance, open_files, installer/package static tests
cargo deny check                            # interprocess licence and advisories
pwsh scripts/check-installer.ps1            # Windows: + the association steps
bash scripts/check-package.sh               # Debian 13 or a container: + the file-type steps
```

Expected: everything passes; both checks list the association steps as passed.

## S2. Command line (user story 2)

1. Close the program. Save two sessions `a.lasession` and `b c Ж.lasession` in a folder; open a terminal there.
2. `logic-analyzer a.lasession` → the program starts; the tabs of the last run come back and `a.lasession` is a new tab at
   the end, shown.
3. Close; `logic-analyzer missing.lasession "b c Ж.lasession"` → the program starts, a message names `missing.lasession`,
   and `b c Ж.lasession` is open and shown.
4. Close; `logic-analyzer -x a.lasession` → `a.lasession` shows its existing tab; a notice says `-x` is unknown.
5. Close; `logic-analyzer` → starts exactly as before (only the restored tabs).

## S3. Double click (user story 1)

1. Install with the installer (Windows) or the package (Debian).
2. In the file manager a `.lasession` file shows as "Logic analyzer session" with the session icon; "Open with" lists
   Logic Analyzer.
3. With the program closed, double-click the file → it starts with the file in a tab, its name in the title.
4. Select three session files and open them together → one window, three new tabs, the last selected one shown (the
   order may follow the file manager).

## S4. A running copy (user story 3)

1. Start the program, make an unsaved capture.
2. Double-click a session file → no second window; the running window comes to the front with the file in a new tab;
   the unsaved capture is untouched in its tab.
3. Minimize the window and double-click another file → the window is restored and in front.
4. Start a long capture (or a large save) and double-click a file → the file opens when the capture ends; the status line
   says a file is waiting.
5. From a terminal run `logic-analyzer` again → the running window comes to the front; the terminal command ends at once.
6. End the running copy in the task manager / with `kill -9`, then double-click a file → a fresh start opens it (the lock
   is not stale).

## S5. Removing

1. Uninstall (Windows) or `sudo apt remove logic-analyzer` (Debian).
2. A `.lasession` file no longer names Logic Analyzer (type and "Open with"); the file itself is unchanged.

## S6. Languages

Set the language to Japanese, then Ukrainian; repeat S2 step 4 → the notice is translated. Make the running copy
unreachable (a debugger break on it) and double-click a file → the message box of the second start is in the chosen
language and says what to do.

## Results

Not run yet.
