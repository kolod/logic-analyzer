# Implementation Plan: Sample Point Marks

**Branch**: `018-sample-point-marks` | **Date**: 2026-12-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/018-sample-point-marks/spec.md`

## Summary

An optional layer of dots on the digital signal lines, one at each sample instant, switched by a
checkbox entry in the View menu. Which samples get a dot, and whether the layer is shown at all, is
decided by a small pure function in `la-host` from the frame plan the signal view already receives (no
new data is read from the capture); `la-app` only draws the dots it is given and shows the menu entry
with a tick. The setting is a new field of the persistent settings and a new host command, in the same
way as the existing marker-snap and "save decoder results" switches.

## Technical Context

**Language/Version**: Rust, stable; MSRV 1.85 for `la-host` and `la-storage` (nothing new needed).

**Primary Dependencies**: none new (`la-host`, `la-app`, `la-i18n`; iced canvas already used).

**Storage**: one new boolean in the settings file (`show_sample_marks`, default `false`). The settings
struct is `#[serde(default)]`, so older files load unchanged and the format version stays; a newer file
opened by an older build keeps the field in its unknown-fields map (existing behaviour). Nothing is
written to capture or session files (FR-011).

**Testing**: `cargo test`: unit tests of the pure function on hand-built `FramePlan`s (grid, edges,
all-or-nothing threshold at the exact boundary, empty/one-sample, dense/gap/beyond columns), settings
round trip and default, command test (`SetShowSampleMarks` changes state, persists, reports a view
change), menu-table test (entry exists, translated in six languages), canvas snapshot test of the
drawing; a Criterion bench next to `frame_plan`.

**Target Platform**: Windows 10/11 and Debian 13.

**Project Type**: desktop-app (UI-independent core crates + UI shell). Changes: `la-host`, `la-app`,
`resources/i18n`.

**Performance Goals**: with the layer on and shown, cost per frame is O(D) in the dots drawn,
D ≤ W / 14.4 per channel (W = view width in logical pixels), on top of the unchanged plan; with the layer
off or hidden, one comparison.

**Constraints**: no panic on any plan (saturating arithmetic); no change to the plan builder or its
cost; no new dependency; no change to any file format.

**Scale/Scope**: one new host module (about 100 lines), one setting, one command, one menu entry, one
drawing loop, one message key in six languages.

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: the function is total: positions use `u64`/`f64` with
  saturating or checked steps, a zero-length or empty plan gives no dots. Settings are written by the
  existing atomic save. Nothing touches captured data.
- [x] **II. Hardware**: not affected; works from the plan of any device's capture.
- [x] **III. Test-First**: tests for the function, setting and command are written first (see tasks);
  fmt + clippy + test run in CI as for every feature.
- [x] **IV. Architecture**: the rule (which sample, what threshold) lives in `la-host`, not in the UI;
  the UI draws. The command goes through the one host command path. No background work, no new memory.
- [x] **V. Simplicity**: no dependency; reuses the plan and the `ToggleSnap`-style menu path.
- [x] **VI. Observability**: the new command has a stable name in the command log (`set_show_sample_marks`);
  no user-facing error is possible.
- [x] **VII. Localization**: one new key `menu-view-sample-marks` in en/de/fr/es/ja/uk; the menu width
  with the long German text is checked; the tick is a symbol, not a word.
- [x] **VIII. Rendering**: the plan builder is untouched (O(log N + W…)); the layer adds O(D) with
  D bounded by the view width over a fixed spacing, independent of N. When the spacing is under the limit
  the function returns at once, so the zoomed-out cost is zero. A bench with a recorded baseline is added.
- [x] **IX. Decoding**: not affected (lanes carry no dots).
- [x] **X. Export**: not affected (FR-011).
- [x] **XI. Virtual device**: not affected; the virtual device's captures are used for the manual check.
- [x] **XII. Original design**: plain filled circles; no third-party code.
- [x] **Platforms**: no OS-specific code.

No violations; Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/018-sample-point-marks/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── host-interface.md
├── checklists/requirements.md
└── tasks.md              # by /speckit-tasks
```

### Source Code (repository root)

```text
crates/host/src/
├── sample_marks.rs       # NEW: pure function: dots of a channel from the plan, all-or-nothing rule
├── settings.rs           # show_sample_marks (default false)
├── command.rs            # Command::SetShowSampleMarks(bool) and its log name
├── shell.rs              # handle the command: state, persist, view-changed flag
├── state.rs              # State.show_sample_marks
├── shortcuts.rs          # Action::ToggleSampleMarks, entry ["menu-view","menu-view-sample-marks"]
├── lib.rs                # pub mod sample_marks
├── benches/sample_marks.rs  # NEW
└── tests/ (settings.rs, sample_marks.rs, commands)
crates/app/src/
├── signal_view.rs        # draw dots after the waveform of each channel; SIGNAL_WIDTH (1.6) and DOT_DIAMETER (3 × SIGNAL_WIDTH) consts
└── app.rs                # menu item with a tick; message and handler for the toggle
resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl   # menu-view-sample-marks
```

**Structure Decision**: the rule is in the UI-independent host crate (testable without a window); the
canvas code only turns the returned positions into circles.

## Complexity Tracking

None.
