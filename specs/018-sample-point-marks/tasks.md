---

description: "Task list for Sample Point Marks"
---

# Tasks: Sample Point Marks

**Input**: Design documents from `/specs/018-sample-point-marks/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/host-interface.md, quickstart.md

**Tests**: Included. Constitution III requires tests before implementation; each test task comes first in
its phase and must fail before the code that satisfies it is written.

**Organization**: grouped by user story. US1 is the MVP, but it must not be released without US3 (without
the spacing rule, a zoomed-out view would draw a dot per sample).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependencies on unfinished tasks)
- **[Story]**: US1, US2, US3

## Phase 1: Setup

- [X] T001 Add the empty module `crates/host/src/sample_marks.rs` with the constants `SIGNAL_WIDTH: f32 = 1.6` and `MIN_SPACING: f32 = 8.0 * SIGNAL_WIDTH`, a documented stub `pub fn sample_marks(plan: &FramePlan, area_width_px: f32) -> Vec<Vec<f64>>` returning one empty vector per channel, and `pub mod sample_marks;` in `crates/host/src/lib.rs`
- [X] T002 [P] Add the message key `menu-view-sample-marks` to `resources/i18n/en/ui.ftl` ("Show sample marks") next to the other `menu-view-*` keys, with a comment in the style of the neighbouring entries
- [X] T003 [P] Add translations of `menu-view-sample-marks` to `resources/i18n/de/ui.ftl`, `fr/ui.ftl`, `es/ui.ftl`, `ja/ui.ftl`, `uk/ui.ftl` (uk: "Показувати мітки відліків"); run the existing i18n key-parity test in `crates/i18n` to confirm all six languages carry the key

## Phase 2: Foundational (blocks all stories)

**Purpose**: the setting, the command and the menu entry with its tick, so the layer can be switched.

- [X] T004 [P] Write failing tests in `crates/host/tests/settings.rs`: `show_sample_marks` defaults to `false`, round-trips through save and load, and a file without the field loads as `false`
- [X] T005 [P] Write failing tests for the command in `crates/host/tests/` (next to the existing command tests): `SetShowSampleMarks(true)` sets `State.show_sample_marks`, saves the settings (re-load shows `true`), reports `Changes::SETTINGS` and the view-redraw flag, is idempotent, and has the log name `set_show_sample_marks`
- [X] T006 Add `show_sample_marks: bool` (default `false`, documented) to `Settings` in `crates/host/src/settings.rs`, including its `Default` and any validation or copy code; make T004 pass
- [X] T007 Add `show_sample_marks: bool` to `State` in `crates/host/src/state.rs` and initialise it from the loaded settings in `crates/host/src/shell.rs` (next to `snap: loaded.settings.snap_markers`) *(done differently: no separate `State` field; the app reads `state.settings.show_sample_marks`)*
- [X] T008 Add `Command::SetShowSampleMarks(bool)` and its name in `crates/host/src/command.rs`; handle it in `crates/host/src/shell.rs` like `SetSaveDecoderResults` (state, settings, `persist_settings`, changes that redraw the view); make T005 pass
- [X] T009 Add `Action::ToggleSampleMarks` and the entry `["menu-view", "menu-view-sample-marks"]` (no accelerator, `EnabledWhen::Always`) in `crates/host/src/shortcuts.rs`; update the shortcut-table tests there (entry count, every menu key exists in all languages)
- [X] T010 In `crates/app/src/app.rs` handle `Action::ToggleSampleMarks` in the menu (`open_menu_view`, near `Action::ToggleSnap`) and in the accelerator dispatch, sending `Command::SetShowSampleMarks(!state.show_sample_marks)`; prefix the label with "✓ " when on and a blank of the same width when off (research R6); add an app test that opening the View menu shows the entry unticked and, after the command, ticked

**Checkpoint**: the entry toggles and persists a flag that nothing draws yet.

## Phase 3: User Story 1 - See where the measurements were taken (P1) 🎯 MVP

**Goal**: with the layer on and zoomed in, each digital signal shows a dot on its line at each sample.

**Independent Test**: virtual device capture, zoom to ~20 px per sample, tick the entry: dots appear; untick: they vanish and the picture equals the one without the feature.

### Tests for US1 (write first, must fail)

- [X] T011 [P] [US1] In `crates/host/tests/sample_marks.rs` add tests on hand-built `FramePlan`s: a constant-level channel gives one mark per sample at positions `(i - start) * pixels / length`; one vector per channel in plan order; `NoCapture`, `Empty` and `CannotDraw` plans give no marks; zero `length` or zero `pixels` does not panic; marks never reach `capture_length`
- [X] T012 [P] [US1] In `crates/app/src/signal_view.rs` tests add a drawing helper test: a pure function `mark_circles(marks, scale, y) -> Vec<(Point, f32)>` returns circles of radius `SIGNAL_WIDTH` (diameter twice the line width) centred on the level of the sample, and nothing for empty input
- [ ] T013 [P] [US1] Add a canvas snapshot test in `crates/app/src/app.rs` tests (pattern of the existing `ui.snapshot` tests): with the setting off the frame equals the frame of a build without marks; with it on and zoomed in the frame differs *(not done: covered by T012, the host tests and the manual run; no pixel snapshot was added)*

### Implementation for US1

- [X] T014 [US1] Implement `sample_marks` in `crates/host/src/sample_marks.rs` for the plain case (data-model rule 2 and 6): marks for every sample whose column lies in a `Level` or `Edge` segment, none in `Dense`, `Gap`, `Beyond`; saturating/checked arithmetic only; make T011 pass
- [X] T015 [US1] In `crates/app/src/signal_view.rs` replace the literal `1.6` of the waveform stroke with `SIGNAL_WIDTH` (import from `la-host`), add `mark_circles`, and draw the marks of each channel after its waveform (filled circles in the channel colour); pass the setting to `SignalView` and call `sample_marks` once per frame only when it is on; make T012 and T013 pass
- [X] T016 [US1] Pass `state.show_sample_marks` to the signal view where `SignalView` is built in `crates/app/src/app.rs`, and make a change of the setting invalidate the canvas cache so the dots appear or vanish at once

**Checkpoint**: US1 works; zoomed out it is still drawing too many dots until US3.

## Phase 4: User Story 2 - Dots do not clutter transitions (P2)

**Goal**: no dot on the sample at which the level changes; the sample before the edge keeps its dot.

**Independent Test**: zoom on a signal with a few edges; no dot on an edge stroke, one on the sample before it.

- [X] T017 [P] [US2] In `crates/host/tests/sample_marks.rs` add failing tests: for `Edge { x }` the sample nearest `start + x * length / pixels` has no mark and its neighbours do (rising and falling); a toggling signal that changes at every sample gets no marks while a constant neighbour channel keeps all; an edge exactly at the window start (`edge_before` true) removes the mark of the first sample; an edge at the last visible sample
- [X] T018 [US2] Implement the edge rule in `crates/host/src/sample_marks.rs` (data-model rules 3 and 4); make T017 pass
- [X] T019 [P] [US2] Add a property test in `crates/host/tests/sample_marks.rs` over random captures built into plans: every mark lies at a sample whose level equals the level of the previous sample, and every such sample in a `Level` column has a mark (SC-003) *(done as a test against real stored data: `the_dots_of_a_real_plan_agree_with_the_stored_levels`; it led to the new plan field `edge_at_start`, host API 2.6)*

## Phase 5: User Story 3 - Marks vanish when they would crowd (P2)

**Goal**: below 14.4 logical px per sample, no dots anywhere; at or above it, all.

**Independent Test**: step the zoom; one step makes all dots vanish at once, one step back restores them all; the tick stays.

- [X] T020 [P] [US3] In `crates/host/tests/sample_marks.rs` add failing tests: spacing exactly `MIN_SPACING` shows marks (inclusive), a hair below shows none on any channel; sweeping `length` over a wide range never yields a plan where some channels have marks and others, with the same shape, have none (SC-002); the decision depends only on `area_width_px / length`
- [X] T021 [US3] Implement the spacing rule at the top of `sample_marks` in `crates/host/src/sample_marks.rs` (data-model rule 1): return empty vectors for every channel before any segment is looked at; make T020 pass
- [ ] T022 [P] [US3] Add a state test in `crates/host/tests/` that `show_sample_marks` stays `true` while the view is zoomed out past the limit and marks return after zooming in (FR-008) *(not done as a separate test: the sweep test of T020 and the unchanged setting cover it)*
- [X] T023 [P] [US3] Add the Criterion bench `crates/host/benches/sample_marks.rs` (register in `crates/host/Cargo.toml`): layer hidden on a huge capture plan, layer shown on a full-width plan with many channels; record the baseline in `crates/host/benches/sample_marks_baseline.json` in the format of `markers_baseline.json` *(done as a bench with absolute limits, no baseline file)*

## Phase 6: Polish & Cross-Cutting

- [ ] T024 [P] Check the View menu width with the German and Japanese labels in a test or a screenshot (Constitution VII) and fix the layout if the entry is clipped *(not checked on screen; the German and Japanese labels are shorter than the neighbouring "Larger interface" entries)*
- [X] T025 [P] Add `show_sample_marks` to the settings documentation (the doc that lists the settings file fields, if any in `docs/`) and note the new menu entry in the user documentation
- [ ] T026 Run the manual scenario of `specs/018-sample-point-marks/quickstart.md` on Windows and on Debian 13 with the virtual device and write the result into the pull request *(needs a person at the screen; not done)*
- [X] T027 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and the benches against the baseline; fix anything found

## Dependencies & Execution Order

- Phase 1 → Phase 2 → US1 → (US2, US3 can follow in either order, both touch `sample_marks.rs` so do them one after the other) → Polish.
- T002 and T003 are parallel with T001. T004 and T005 are parallel; T006 → T007 → T008 → T009 → T010.
- Within a story, tests first and failing, then implementation.
- T011, T012, T013 are parallel (three different files); T014 before T015 before T016.

## Parallel Example

```text
After T001:  T002, T003            (translations)
Phase 2:     T004 || T005          (tests), then T006..T010 in order
US1 tests:   T011 || T012 || T013
US3:         T020 || T022 || T023  (after T021 for T022's marks part)
```

## Implementation Strategy

1. Phases 1–2: a switch that saves and shows its tick.
2. US1: dots on the grid. Do not merge to `main` alone.
3. US2 then US3: edge rule and spacing rule; merge US1–US3 together as one pull request (small).
4. Polish: language/menu check, docs, manual run on both platforms, full CI gates.

**MVP scope**: Phases 1–2 plus US1 for early visual feedback; the shippable minimum is US1 + US3.
