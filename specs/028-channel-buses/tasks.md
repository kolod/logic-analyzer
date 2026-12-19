---

description: "Task list for channel buses"
---

# Tasks: Channel buses

**Input**: Design documents from `/specs/028-channel-buses/`

**Prerequisites**:
- plan.md, spec.md (FR-001 to FR-032), research.md (R1–R15), data-model.md, quickstart.md;
- contracts/host-api-5.0.md and contracts/buss-section.md.

**Tests**: included. Constitution III requires tests first: each test task comes before the code that satisfies it,
and must fail first.

**Organization**: grouped by user story.
- **Phase 2** is what every story needs: the bus type, the rule of names, buses in the presentation, the grouping of
  the lane order, the plan types, and the API version.
- **US1 is the MVP**: make a bus from the run of one lane, and show it as lines or as a value.
- **Order of the later stories**: US2 (selection and ungroup) and US4 (session) are P1, and follow. Then the P2
  stories, US3 (picker) and US5 (virtual lines). Then US6 (markers, P3).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US6, as in spec.md

All paths are relative to the repository root.
- **Linking on Windows**: a running application blocks linking. Use `--exclude la-app` and
  `cargo test -p la-app --bin logic-analyzer`.
- **MSRV**: it is 1.85. No `if let … &&` chains outside `la-app`.
- **Edit scripts**: Python edit scripts must use `read_bytes`/`write_bytes`. The files have LF line endings.

## Phase 1: Setup

- [X] T001 Create the module skeletons with module doc comments only:
  - `crates/host/src/buses.rs` (`pub mod buses;` in `crates/host/src/lib.rs`);
  - `crates/host/src/buss_section.rs` (`pub mod buss_section;`);
  - `crates/app/src/lane_menu.rs` (`mod lane_menu;` in `crates/app/src/main.rs`).
- [X] T002 [P] Create the test files as empty modules with doc comments, in `crates/host/tests/`:
  - `bus_rule.rs`;
  - `bus_segments.rs`;
  - `bus_order.rs`;
  - `buses.rs`;
  - `buss_section.rs`.

## Phase 2: Foundational (blocks all stories)

**Purpose**: the bus as data, its rule, its place among the lanes, and the plan types. The value segments and the
drawing belong to US1, and the section to US4.

### The rule of names (R2)

- [X] T003 [P] Write `crates/host/tests/bus_rule.rs`. It calls `bus_rule` on `(ChannelRef, identifier)` lists and
  checks:
  - **accepted**:
    - `D0`–`D7`, low 0 and width 8;
    - `A8`–`A15`, low 8 and width 8;
    - `DB4`–`DB7`;
    - `d0`, `D1` (prefix case folded);
    - `A0`–`A12` with `A14` (width 15, bit 13 missing);
    - `pcf8574_1.P4`–`P7`;
    - default labels `Channel 0`–`Channel 3`;
  - **refused**, with the channel named:
    - `D1` with `D01` is `Repeat`;
    - `D0`, `D1`, `A2` is `OtherPrefix`;
    - `CLK` is `NoNumber`;
    - a number past `u32` is `NoNumber`;
    - `D0` with `D40` is `TooWide`;
    - one channel is `TooFew`;
    - a channel already in a bus is `InBus`;
    - physical `P4` with virtual `pcf8574_1.P5` is `OtherPrefix`.

  It also checks the run of one lane:
  - `D3` among `D0`–`D7` gives all eight;
  - `D3` among `D0`–`D3` and `D5`–`D7` gives `D0`–`D3`;
  - a run stops at a span of 32;
  - a run leaves out a channel in a bus.
- [X] T004 Implement in `crates/host/src/buses.rs`:
  - `Bus`, `BusLine`, `BusMode` (`Lines`, `Hex`, `Other(u8)`), `BusLines`, `BusRefusal` and `BusRefusalReason` (data-model.md);
  - `split_number(identifier) -> Option<(prefix, u32)>`, a checked parse;
  - `bus_rule(&[(ChannelRef, String)], in_bus: impl Fn(ChannelRef) -> bool)`;
  - `run_of(clicked, shown: &[(ChannelRef, String)], in_bus)`.

  Use the name key of `crates/host/src/channels.rs` for prefixes. T003 passes.
- [X] T005 [P] Implement `default_bus_name(prefix, low, width, taken: impl Fn(&str) -> bool)` in
  `crates/host/src/buses.rs` (R5):
  - strip a trailing space, `_` or `-`;
  - on a clash, use `{prefix}[{high}:{low}]`;
  - after that, ` 2`, ` 3` …

  Add its unit tests in the same file.

### Buses in the presentation and the order (R1, R3)

- [X] T006 [P] Write `crates/host/tests/bus_order.rs`. On a hand-built `Presentation` with buses, it checks
  `FramePlan::order()`:
  - a bus as lines and unfolded is at the place of its lowest-numbered present line, with its lines after it in bit
    order, even when another lane was moved between them;
  - folded, only `LaneSlot::Bus`;
  - as a value, only `LaneSlot::Bus`;
  - a bus with its bit 0 missing (channel flag off) sits at its next present line;
  - two buses, decoder lanes and virtual lanes keep their places.
- [X] T007 Add `buses: Vec<Bus>` and `next_bus_id: u32` to `Presentation` in `crates/host/src/presentation.rs`:
  - `ResetPresentation` clears them;
  - `resize` drops physical lines past the channel count, then ungroups buses with fewer than two lines and reports
    their ids;
  - add `Presentation::bus_of(ChannelRef) -> Option<u32>` and `bus_mut(id)`.
- [X] T008 Add the plan types to `crates/host/src/plan.rs`:
  - `LaneSlot::Bus(usize)`;
  - `BusPlan` and `BusSegment` (data-model.md);
  - `FramePlan::buses`.

  Make `FramePlan::order()` group the buses after `lane_order` (R3), through a function in
  `crates/host/src/buses.rs`. Fill `FramePlan::buses` in `Shell::frame_plan` (`crates/host/src/shell.rs`), with:
  - name, short form `D[7:0]`, missing lines, mode, folded, resolved colour, height;
  - no segments yet.

  Fix every exhaustive `match` on `LaneSlot` in `la-host` and `la-app`, so it compiles: a bus lane draws nothing yet.
  T006 passes.

### Commands, state and the API version (R9)

- [X] T009 Add to `crates/host/src/command.rs`:
  - the new commands of contracts/host-api-5.0.md, with their doc comments;
  - `BusFrom`, `SelectLaneHow` and `EdgeTarget`.

  Change `ScrollToEdge` to take `target: EdgeTarget`. Update its callers in `la-host` and `la-app` and the tests
  `crates/host/tests/scroll_to_edge.rs`. Give each new command a log name, and the
  `waits_for_operation` classification of its kind. Add `LaneSelection` to `crates/host/src/state.rs` with
  `State::lane_selection`. Each new command does nothing yet in `crates/host/src/shell.rs`.

  Update `crates/host/tests/shortcut_coverage.rs`:
  - `AssignBus` joins `FOCUSABLE_CONTROLS`;
  - the other new commands join `MOUSE_ONLY_BY_DESIGN`, with the reason of R13.
- [X] T010 Raise `docs/host-api.md` to version 5.0. Document:
  - every new and changed command, from contracts/host-api-5.0.md;
  - `Shell::lane_menu`, `Shell::bus_choices`, `LaneSelection`, `Presentation::buses`, `BusPlan` and `LaneSlot::Bus`;
  - the compatibility paragraph of 5.0.

  `crates/host/tests/host_api_doc.rs` passes.

**Checkpoint**: buses can be put in the presentation by hand and are ordered. Nothing makes them yet.

---

## Phase 3: User Story 1 - Read a parallel bus as a value (Priority: P1) 🎯 MVP

**Goal**: make a bus from the run of one lane through its context menu, and show it as lines (folded or not) or as a
value with crossed changes.

**Independent Test**:
1. on a capture with `D0`–`D7` carrying a known byte sequence, make a bus and show it as a value;
2. compare the values and their columns with the sequence at several zooms.

### Tests for User Story 1

- [X] T011 [P] [US1] Write `crates/host/tests/bus_segments.rs`, a model test of `bus_segments`:
  - **inputs**: per-line lane segments (`Segment`, as `build_plan` makes them) from random levels, with:
    - gaps of the capture;
    - not-known ranges;
    - lines that change in the same sample and in different samples of one column;
    - missing lines;
  - **model**: brute force sample by sample, giving for every column `Value`, `Change` (one position), `Dense`,
    `Unknown` or `Beyond`;
  - **checks**:
    - segments are contiguous and cover every column;
    - no value is given where a present line is not known;
    - a missing line counts 0.

  Run at least 2 000 seeds (SC-001).
- [X] T012 [P] [US1] Add tests to `crates/host/tests/buses.rs` for the run path:
  - `MakeBus { from: Run(D3) }` on `D0`–`D7`:
    - makes one bus of eight;
    - its lines are together after `D0` in `FramePlan::order()`;
    - its mode is `Lines`, unfolded;
    - its name is `D`;
  - a second run of the same prefix is named `D[7:4]`;
  - every refusal of the rule comes back as the command's refusal, with the channel;
  - `SetBusMode` and `FoldBus` change the order as in T006;
  - `EditBus` colour and height (`Visible` is ignored);
  - `ResetPresentation` removes the buses;
  - `MoveLane` from a bus position moves the bus, and from a line position is refused with `bus.line_moved`;
  - `Shell::lane_menu` on a channel lane offers "Make a bus", disabled with the reason when the run is `TooFew`, and
    on a bus offers the bus actions.
- [X] T013 [P] [US1] Add a test to `crates/host/benches/frame_plan.rs`: a 16-line bus as a value next to the same 16
  lines one by one, over the same capture and zoom levels. Record the baseline in `crates/host/benches/baseline.json`.

### Implementation for User Story 1

- [X] T014 [US1] Implement `bus_segments` in `crates/host/src/buses.rs` (R4):
  - it takes the segments of the lane of each present line, already in the frame plan (R4, as changed);
  - it uses checked arithmetic only.

  In `Shell::frame_plan`, for a bus shown as a value, fill `BusPlan::segments` from them (`edge_before` and
  `edge_after` are filled by T008).

  T011 passes.
- [X] T015 [US1] Implement in `crates/host/src/shell.rs`, with helpers in `crates/host/src/buses.rs`:
  - **`MakeBus { from: Run }`**: run, rule, default name, new id. It moves the lines together after bit 0 through the
    existing order operations (channel order and virtual slots), and reports refusals with the localized reason;
  - **`SetBusMode`, `FoldBus` and `EditBus`**;
  - **`MoveLane` on a bus position**: it moves bit 0's line to the target and the others after it;
  - **`MoveLane` on a line position**: refused;
  - **`Shell::lane_menu`**.

  T012 passes (except the selection part, in US2).
- [X] T016 [P] [US1] Add the message keys of US1 to `resources/i18n/{en,de,fr,es,ja,uk}/`:
  - the menu entries Make a bus, Show as a value, Show as lines, Fold and Unfold;
  - the six refusals of the rule, with the channel and the reason;
  - `bus.line_moved`;
  - the header's missing lines, with a plural.

  The localization tests of `crates/i18n` pass.
- [X] T017 [US1] Write `crates/app/src/lane_menu.rs`, the lane menu overlay, after `crates/app/src/tab_bar.rs`'s menu:
  - entries from `Shell::lane_menu`, and a disabled entry shows its reason as a tooltip;
  - the arrow keys, Enter and Escape;
  - a click outside closes it.

  In `crates/app/src/signal_view.rs`, a right press on the legend of a channel lane, a virtual lane or a bus header
  sends `Message::LaneMenu(slot)`. A right press on a marker keeps opening its actions. Wire it in
  `crates/app/src/app.rs`.
- [X] T018 [US1] Draw buses in `crates/app/src/signal_view.rs` and `crates/app/src/lane_layout.rs`:
  - **the header row**: fold arrow (as lines), name, short form and missing lines, in the bus colour;
  - **the value lane**: the crossed shape at each `Change`, hatched `Dense` as for a channel, dimmed `Unknown`, and
    the value `0x…` with `ceil(width / 4)` digits centred in a `Value` segment when it fits, otherwise cut or left
    out;
  - the fold arrow sends `FoldBus`;
  - a drag of the header moves the bus (`MoveLane`);
  - dragging the border sets its height;
  - **a drag of a line of a bus**: it does not start a move.
- [X] T019 [US1] Add `iced_test` tests in `crates/app/src/app.rs`:
  - a right click on `D3` opens the menu, and "Make a bus" makes the bus;
  - the header shows `D` and `D[7:0]`;
  - "Show as a value" leaves one lane, whose text holds `0x`;
  - the fold arrow folds.

**Checkpoint**: US1 works. A port can be read as a value.

---

## Phase 4: User Story 2 - Make a bus from the lines chosen (Priority: P1)

**Goal**: select lanes with click, Ctrl+click and Shift+click, make a bus from exactly those (gaps allowed, missing
lines at 0), and ungroup.

**Independent Test**: select `D4`–`D7` among `D0`–`D7`, make a bus of four (values `0x0`–`0xF`), ungroup, and check
that the four lanes are separate and in place.

### Tests for User Story 2

- [X] T020 [P] [US2] Add tests to `crates/host/tests/buses.rs`:
  - **`SelectLane`**:
    - `Replace`, `Toggle` and `Range` across decoder lanes and bus headers, which are skipped;
    - the anchor;
    - the selection is cleared by `ClearLaneSelection`, a capture, `ResetPresentation`, `MakeBus`, and the removal of
      a selected virtual lane;
  - **`MakeBus { from: Selection }`**:
    - exactly the selection;
    - `A0`–`A12` with `A14` gives width 15, bit 13 missing, and the value with bit 13 at 0;
    - refusals name the channel;
  - **`lane_menu`**: "Make a bus" uses the selection when the clicked lane is in it, else the run;
  - **`UngroupBus`**: the lines stay in place and order, with their own names, colours and heights;
  - **a physical line not recorded at run time** (its channel switched off, then a capture): it stays in the bus as
    missing, its bit counts 0, and the next capture that records it brings it back (FR-027).
- [X] T021 [P] [US2] Add tests to `crates/host/tests/buses.rs` for renames:
  - `RenameChannel` of a line to `CLK` is refused with `bus.line_rename`, and the name stays;
  - `D3` to `d3` passes;
  - a channel renamed to a bus name is refused with `bus.name_taken`;
  - `RenameBus` to a channel's name is refused;
  - `RenameBus` with a dot is refused;
  - `RenameBus` to empty gives the default back;
  - a default-named bus follows a change of language.

### Implementation for User Story 2

- [X] T022 [US2] Implement in `crates/host/src/shell.rs` and `crates/host/src/buses.rs`:
  - `SelectLane` and `ClearLaneSelection`, and clearing the selection where T020 says;
  - `MakeBus { from: Selection }`;
  - `UngroupBus`.

  T020 passes.
- [X] T023 [US2] Implement `RenameBus`, and the bus checks of `RenameChannel` (R5), in `crates/host/src/channels.rs`
  and `crates/host/src/shell.rs`. T021 passes.
- [X] T024 [P] [US2] Add the message keys of US2 to `resources/i18n/{en,de,fr,es,ja,uk}/`:
  - Ungroup and Rename;
  - `bus.line_rename`, `bus.name_taken` and `bus.name_has_dot`.
- [X] T025 [US2] Selection in the legend in `crates/app/src/signal_view.rs` (R7, FR-032):
  - follow the modifiers from `keyboard::Event::ModifiersChanged`;
  - a press on a name sends `SelectLane` with `Replace`, `Toggle` (Ctrl) or `Range` (Shift);
  - a second plain click on a selected name starts the rename, and Ctrl and Shift never do;
  - a drag of a name still moves the lane;
  - selected lanes are drawn highlighted;
  - Escape clears the selection when no placement or pick is running.

  The header of a bus starts its rename in place (`RenameBus`).
- [X] T026 [US2] Update the `iced_test` tests in `crates/app/src/app.rs` and `crates/app/src/signal_view.rs` that
  rename by a single click: they now click twice. Add tests:
  - Shift+click selects a range;
  - Ctrl+click toggles a lane;
  - "Make a bus" on a selection;
  - "Ungroup".

**Checkpoint**: US1 and US2 work.

---

## Phase 5: User Story 4 - Keep buses with the capture (Priority: P1)

**Goal**: buses are saved in the session, in tab files and in tab copies, and come back as they were. Lines that
cannot come back are dropped with one notice.

**Independent Test**: save a session with buses in every state, reopen it, and compare.

### Tests for User Story 4

- [X] T027 [P] [US4] Write `crates/host/tests/buss_section.rs`:
  - **round trip** of every flag, mode (`Other(7)` kept), colour form and line kind, a missing bit, and a width of 32;
  - **hostile payloads** rejected without panic:
    - truncated at every byte;
    - counts past the limits;
    - bits out of order or `>= width`;
    - an unknown kind or colour tag;
    - reserved bits set;
    - a channel twice;
    - a name with a dot or over 256 bytes;
  - **a seeded random-input test** in the style of `crates/session/tests/fuzz.rs`;
  - **canonical form**: an accepted payload re-encodes to the same bytes;
  - **a damaged section**: a file with it opens with no buses, `session.section_ignored` and the capture intact
    (FR-029).
- [X] T028 [P] [US4] Add session tests to `crates/host/tests/buses.rs`:
  - **save and open**: names, lines, places, modes, folded, colour and height come back;
  - **tab copy and restored tab**: the buses come along;
  - **dropped virtual line**: a virtual line whose instance is gone from `DECO` is dropped, and a bus left with one
    line is dropped, with one `notice-buses-changed`;
  - **unrecorded physical line**: it stays as missing;
  - **broken rule**: a rule broken by the names in the file drops that bus;
  - **newer `BUSS`**: kept and written back, with `notice-buses-newer`;
  - **old file**: a file without `BUSS` opens with no buses and no notice.

### Implementation for User Story 4

- [X] T029 [US4] Implement `crates/host/src/buss_section.rs`, as in contracts/buss-section.md. T027 passes.
- [X] T030 [US4] Write `BUSS` after `VLAN` and read it after `VLAN` in `crates/host/src/sessions.rs`:
  - check the buses against the capture and the instances;
  - run the rule again;
  - give the ids;
  - raise the notices.

  Keep a newer section as bytes. Copy the buses with the channel settings in `crates/host/src/tabs.rs`, with virtual
  lines mapped as `VLAN` lanes are. T028 passes.
- [X] T031 [P] [US4] Add the message keys `notice-buses-changed` and `notice-buses-newer`, with plurals, to
  `resources/i18n/{en,de,fr,es,ja,uk}/`.

**Checkpoint**: buses survive saving, reopening and tabs.

---

## Phase 6: User Story 3 - Give a bus to a decoder in one step (Priority: P2)

**Goal**: the picker of the first line of a bus role lists the buses, and a choice or a pick fills the role.

**Independent Test**: with a bus of eight and the test bus decoder, choose the bus in line 0's picker, and check that
lines 0–7 are the bus's channels.

### Tests for User Story 3

- [X] T032 [P] [US3] Add tests to `crates/host/tests/buses.rs`, with the test bus decoder of
  `la_decoders::testing`:
  - **`bus_choices` lists**:
    - the bus for line 0;
    - nothing for line 3 or for a single-channel role;
    - not a bus with a line that would close a cycle;
  - **`AssignBus`**:
    - fills bit 0 to line 0;
    - a missing line gives `Constant(false)`;
    - the lines after the bus are cleared;
    - a bus wider than `max` fills to `max`, with `bus-lines-left-out`;
  - **`PickLane(Bus)`**:
    - for line 0 it fills the role;
    - for a single role, on a value lane, it is refused with `bus.pick_value_lane`;
  - **no effect on setups**: ungrouping or renaming the bus later leaves the setup as it is (FR-024);
  - **same result**: choosing the bus gives the same setup as choosing its lines one by one (SC-006).

### Implementation for User Story 3

- [X] T033 [US3] Implement `Shell::bus_choices` and `AssignBus` in `crates/host/src/channels.rs` and
  `crates/host/src/decoders.rs`, through the same `edit_decoder` path as `FillBus`. Implement `PickLane` on a bus
  position in `crates/host/src/shell.rs`. T032 passes.
- [X] T034 [US3] Add the group **Buses** to `crates/app/src/channel_picker.rs`:
  - after the physical channels, with swatch, name and `{n} lines`;
  - only for line 0 of a bus role;
  - a choice sends `AssignBus`.

  Add the keys (the group title, `{n} lines` with a plural, `bus-lines-left-out` and `bus.pick_value_lane`) to
  `resources/i18n/{en,de,fr,es,ja,uk}/`.
- [X] T035 [US3] Add an `iced_test` test in `crates/app/src/app.rs`, scenario 4 of quickstart.md:
  - the group appears for line 0 and not for line 3;
  - choosing it fills lines 0–7.

**Checkpoint**: buses fill decoder roles.

---

## Phase 7: User Story 5 - Make a bus of virtual channels (Priority: P2)

**Goal**: buses of shown virtual lanes. A line in a bus cannot be unchecked, and removing the decoder removes its
lines.

**Independent Test**: on an expander capture with P4–P7 shown, make a bus, and compare its values with the high nibble
of the bytes written.

### Tests for User Story 5

- [X] T036 [P] [US5] Add tests to `crates/host/tests/buses.rs`, on a finished I2C + PCF8574 shell (helpers of
  `crates/host/tests/virtual_channels.rs` moved to `crates/host/tests/common/`):
  - a bus of `pcf8574_1.P4`–`P7` is named `pcf8574_1.P`, with P4 as bit 0;
  - its value equals the high nibble of each byte written;
  - its value is `Unknown` before the first write;
  - `ShowVirtualChannel { shown: false }` on P5 is refused with `bus.line_in_bus`;
  - `RemoveDecoder` of the expander removes the bus with one notice;
  - a physical `P4` and a virtual `pcf8574_1.P5` are refused as `OtherPrefix`.

### Implementation for User Story 5

- [X] T037 [US5] Implement the refusal of `ShowVirtualChannel` and the removal of lines on `RemoveDecoder` (with the
  rule of fewer than two lines and one notice) in `crates/host/src/decoders.rs` and `crates/host/src/shell.rs`. Make
  the decoder menu of `crates/app/src/app.rs` show the refusal. T036 passes.
- [X] T038 [P] [US5] Add the keys `bus.line_in_bus` and the notice of buses removed with a decoder to
  `resources/i18n/{en,de,fr,es,ja,uk}/`.

**Checkpoint**: buses work for the chain of 029–031.

---

## Phase 8: User Story 6 - Measure on a bus (Priority: P3)

**Goal**: markers snap to the changes of a bus, and the end arrows jump to the next change.

**Independent Test**: place markers on a bus lane, and check that they snap to the changes and measure the times of
the lines' edges.

### Tests for User Story 6

- [X] T039 [P] [US6] Add tests to `crates/host/tests/buses.rs`:
  - **placing a marker** on a bus lane near a change snaps to the edge of the line that changed;
  - **crowded**: two changes within the radius make it crowded;
  - **`ScrollToEdge { target: Bus }`**:
    - jumps to the earliest next change over the lines;
    - jumps to the latest previous change;
    - skips edges next to gaps;
  - **edge arrows**: `edge_before` and `edge_after` of `BusPlan` follow the lines.

### Implementation for User Story 6

- [X] T040 [US6] Implement in `crates/host/src/snap.rs`:
  - the snapping zone over the lines of a bus;
  - `ScrollToEdge` with `EdgeTarget::Bus`.

  Route the marker placement on a bus lane in `crates/host/src/marker_ops.rs`. In `crates/app/src/signal_view.rs`,
  the end arrows of a bus lane send `ScrollToEdge` with the bus. T039 passes.

**Checkpoint**: every story works.

---

## Phase 9: Polish & Cross-Cutting Concerns

- [X] T041 [P] Document buses in `docs/user-guide.md`:
  - making a bus from one lane and from a selection;
  - the rule and missing lines;
  - showing as lines or as a value;
  - rename rules;
  - the picker group;
  - the session.

  Rewrite "Editing a channel in the legend" for the click that selects and the second click that renames (FR-032).
- [X] T042 [P] Check every new key in the six languages with the localization tests of `crates/i18n` (plurals where
  counts appear). Check that long German entries fit the lane menu.
- [X] T043 Run the whole check:
  - `cargo fmt --all --check`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - `cargo +1.85 check --workspace --exclude la-app --all-targets --all-features`;
  - `cargo test --workspace`, locally (`--exclude la-app` plus the la-app binary tests on Windows) and on Cubie
    through the pre-push hook;
  - `cargo bench -p la-host --bench frame_plan`, compared with the baseline (SC-003).
- [X] T046 Feedback from the manual run (FR-033, FR-034, case-sensitive buses): bus names and the prefix of the
  rule keep their case in `crates/host/src/buses.rs`; `SetLegendWidth` and `Settings::legend_width` in
  `crates/host/src/{command,shell,settings}.rs` (host API 5.1); the legend's edge is dragged, Tab goes on to the next
  channel and a click on another name switches the edit in `crates/app/src/{signal_view,app,lane_layout,decoder_view}.rs`;
  tests in `crates/host/tests/{buses,bus_rule,side_panel}.rs` and the app; `docs/user-guide.md`, `docs/host-api.md`.
- [ ] T044 Run quickstart scenarios 1–3 by hand on Windows and on Debian, and record the results in
  `specs/028-channel-buses/quickstart.md`.
- [ ] T045 After the merge, mark 028 as merged in `roadmap.md`.

---

## Dependencies & Execution Order

### Phase dependencies

- **Setup (Phase 1)**: no dependencies.
- **Foundational (Phase 2)** depends on Setup and blocks every story. Within it:
  - T003 → T004;
  - T006 → T007 → T008;
  - T009 → T010.
- **US1 (Phase 3)** depends on Phase 2. It is the MVP.
- **US2 (Phase 4)** depends on US1: the menu, and the move of lines when a bus is made.
- **US4 (Phase 5)** depends on Phase 2. It can run beside US1 and US2, but its tests use buses made by commands, so
  it is best after US2.
- **US3 (Phase 6)** depends on US1.
- **US5 (Phase 7)** depends on US2 (selection of virtual lanes).
- **US6 (Phase 8)** depends on US1.
- **Polish** comes after every story.

### Within each story

The tests are written first and fail first. Host code comes before the app, and the message keys come with the code
that uses them.

## Parallel Example: Phase 2

```text
T003 bus_rule tests          T006 bus_order tests        T009 commands + shortcut_coverage
T005 default_bus_name        (after T004)                (independent files)
```

## Parallel Example: User Story 1

```text
T011 bus_segments model test   T012 buses.rs run tests   T013 frame_plan bench case   T016 message keys
```

## Implementation Strategy

### MVP first (US1)

1. Setup and Foundational.
2. US1: make a bus from a run, show it as a value, and draw it.
3. Stop and validate: quickstart scenario 1, steps 1–5.

### Incremental delivery

1. **US2**: selection, gaps and ungroup.
2. **US4**: the session, so buses can be used day to day.
3. **US3**: the picker.
4. **US5**: virtual lines.
5. **US6**: markers.
6. **Polish**.

Each step leaves the workspace green, and is committed after the user's approval.
