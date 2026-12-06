# Quickstart: validating the tabs

## S1. Automated

```text
cargo test -p la-host --test tabs
cargo test -p la-host --test host_api_doc
cargo test -p la-app
cargo test --workspace
```

## S2. Keep and compare (user story 1)

Start the program, capture with the simulated device, press `>>`, change the sample rate, capture again. Expected: two
tabs; clicking each shows its own capture, names and zoom instantly; the next capture goes into **Capture**; `>>` is
disabled while capturing and when **Capture** is empty.

## S3. Files (user story 2)

Open two session files: each opens in a new tab at the right; opening one again shows its tab. Rename a channel in one
and press Ctrl+S: only that file changes (check the modification times). Save **Capture** with Save as, capture again:
asked first only if it had unsaved changes.

## S4. Closing and restoring (user story 3, clarifications)

Make four tabs, two of them unsaved, one capture running. Close the program: no question; start it again: the four tabs
in the same order, the same one shown, the unsaved marks and data back, the running capture kept as stopped. Close an
unsaved tab: Save/Discard/Cancel. Check that `<data dir>/tabs` holds a temp file only for unsaved tabs, and none after
saving or closing them.

## S5. Memory (FR-014)

Open six large session files, show each in turn; the process memory stays near that of two captures; switching back to an
unloaded tab shows the progress dialog briefly and the tab exactly as it was (unsaved edits included).

## S6. Copy (user story 4)

Name channels and add an I²C decoder in one tab; on a fresh capture of the same bus choose **Copy → All settings**: same
names, same decoded results; the target is marked unsaved; markers and zoom unchanged.

## S7. Faults

Make the data folder read-only (or full) and close with an unsaved tab: the program names the tab and offers Save / Close
anyway / Cancel. Delete a temp file between runs: that tab restores empty with a message; the rest restore. Corrupt
`tabs.json`: an empty Capture tab and a warning.

## S8. Keyboard and languages (user story 5)

Ctrl+Tab / Ctrl+Shift+Tab (or Ctrl+PageDown / PageUp) cycle; Ctrl+W closes the shown tab; switch the language: the tab
row and menus follow.

## Results

### Automated gate (2026-12-05, Windows 11)

- `cargo fmt --all --check`: clean.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean (also `-p la-host -p la-app` without
  `test-support`).
- `cargo test --workspace --all-features`: 1812 passed, 0 failed. `crates/host/tests/tabs.rs` covers S2–S7 in the host
  (32 tests); the app tests cover the tab row, the tab menu (Close / Clear / Copy to), the close and close-failed dialogs,
  Ctrl+Tab and Ctrl+PageUp/PageDown, and scrolling to the shown tab with twelve tabs.
- `cargo deny --all-features check`: advisories, bans, licenses and sources ok.

### By hand

Not done yet: walking S2–S8 in the running program on Windows and Debian (including whether iced delivers Ctrl+Tab on
both, research R8), and the measurements of SC-002 (tab switch time) and SC-007 (memory with six large files).
