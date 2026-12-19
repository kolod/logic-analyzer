# Implementation Plan: Channel buses

**Branch**: `028-channel-buses` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/028-channel-buses/spec.md`

## Summary

A user groups channels named alike (`D0` … `D7`, `pcf8574_1.P4` … `P7`) into a **bus**. It is shown as its lines under
a header, or as one lane with its value in hexadecimal. It is saved with the session, and a decoder's bus role is
filled from it in one step.

The technical approach (details in [research.md](research.md)):

1. **The bus is presentation** (`la-host`): `Presentation::buses`, with lines as `(bit, ChannelRef)`. A bit with no
   line, or with a physical channel that is not recorded, is missing and counts as 0. No decoder reads a bus (R1).
2. **One rule of names**, a pure function used to make a bus, to rename a channel, and to open a file. The run of one
   lane uses it too (R2).
3. **The place of a bus is derived from its lines**: `FramePlan::order()` groups them at bit 0's place, so the saved
   channel order (`VIEW`) and virtual slots (`VLAN`) are unchanged (R3).
4. **The value lane is combined from the segments of its line lanes**, already in the frame plan, so it makes no
   query of its own (R4, changed during implementation). The cost is bounded by lines × width (Principle VIII), and a brute-force test checks every column (R4).
5. **Markers and the jump to the next change** over all the lines, with n indexed lookups (R6).
6. **A lane selection and a lane menu**:
   - the selection is host state; the menu's entries are computed by the host;
   - the menu is drawn like the tab menu, with no new crate (R7, R8).
7. **Host API 5.0**: the bus commands, `AssignBus`, and changes to `MoveLane`, `ScrollToEdge`, `PickLane`,
   `RenameChannel`, `ShowVirtualChannel` and `RemoveDecoder` (R9, R10).
8. **A `BUSS` section**, version 1, non-critical, framed like `VLAN`, with room for later modes (R11, R15).

## Technical Context

**Language/Version**: Rust, stable; MSRV 1.85 as recorded in the workspace. No `let` chains outside `la-app`.

**Primary Dependencies**: no new crate and no new feature of a crate. Existing crates involved:
- `la-host`: presentation, rule, plan, commands, picker, `BUSS`;
- `la-app`: legend selection, lane menu, bus header and value lane, picker group;
- `la-i18n` resources.

`la-storage` and `la-decoders` are not changed.

**Storage**: a new optional session section `BUSS` v1 ([contracts/buss-section.md](contracts/buss-section.md)).
`VIEW`, `LAYT`, `VLAN`, `DECO` and `DANN` are unchanged.

**Testing**: `cargo test`:
- unit tests of the rule;
- a brute-force model test of the bus segments: random levels, gaps, not-known ranges, simultaneous and separate
  changes, missing lines;
- order tests;
- host end-to-end tests of every command and refusal;
- `BUSS` round trips, hostile payloads, and a seeded random-input test;
- `iced_test` tests of the menu, the selection, the header and the picker group;
- the `frame_plan` benchmark gains a 16-line bus case.

**Target Platform**: Windows 10/11 (x86_64) and Debian 13 (x86_64, aarch64). No platform-specific code.

**Project Type**: desktop-app (UI-independent core crates + UI shell).

**Performance Goals**:
- **As a value**: a 16-line bus takes no more frame time than its 16 lines drawn one by one (SC-003). It is n viewport
  queries plus O(n·W) to combine them.
- **Snapping** on a bus: n ≤ 32 indexed lookups per pointer move.
- **Grouping** the order: O(lanes).

**Constraints**:
- no panic on any input;
- checked arithmetic, and no indexing on external data;
- at most 64 buses per capture (the `BUSS` limit), 32 bits per bus, and a channel in at most one bus;
- `MakeBus` and the bus edits never touch setups or decoding (FR-024).

**Scale/Scope**:
- 1 contract major (host API 5.0) and 1 new section format;
- about 10 new commands and 6 changed;
- 1 new menu overlay and a header row;
- about 25 message keys in six languages.

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**:
  - every byte of `BUSS` is checked, and the reader validates before it allocates;
  - a malformed section is dropped, never the file, and the capture always opens;
  - a bus never changes recorded data or a setup.

  A line that disappears (an instance removed, a channel not recorded) is handled with a notice, never silently.
- [x] **II. Hardware**: not affected.
- [x] **III. Test-First**:
  - the rule, segment, order and `BUSS` tests are written before their code (the tasks order them so);
  - a model test for the segments, and random input for the section;
  - fmt + clippy + test in CI.
- [x] **IV. Architecture**:
  - the rule, the grouping of the order, the segments, the selection, the menu's entries and the picker list are in
    `la-host`. `la-app` only draws them and sends commands;
  - host API 5.0 is documented in `docs/host-api.md`, and the shell is updated in the same merge;
  - no decoder API change.
- [x] **V. Simplicity**:
  - no new crate, and no second index of transitions;
  - the place of a bus is derived from what is already saved;
  - the menu reuses the pattern of the tab menu;
  - binary and decimal are out of scope, and only a mode byte leaves room for them.
- [x] **VI. Observability**:
  - each refusal names the channel and the reason;
  - notices name the buses changed;
  - the commands log metadata only.
- [x] **VII. Localization**:
  - new keys in en, de, fr, es, ja and uk, with plurals for counts;
  - values (`0x3F`) and short forms (`D[7:0]`) are not translated;
  - default labels follow the language, and so do default bus names.
- [x] **VIII. Rendering**:
  - the value lane uses the indexed viewport of each line, so the cost is bounded by lines and width;
  - activity is drawn where a column holds more than one change;
  - unknown and gaps are never drawn as values;
  - the benchmark covers it (SC-003).
- [x] **IX. Decoding**: not affected. A bus fills a role only through the existing setup path.
- [x] **X. Export**: not affected.
- [x] **XI. Virtual device**: every scenario runs on the virtual device, and nothing new is simulated.
- [x] **XII. Original design & third-party code**:
  - no code is reused;
  - the crossed bus shape and `0x` values are general conventions of waveform viewers and datasheets, drawn in this
    application's own style.
- [x] **Platforms**: no OS-specific code.

**Post-design re-check**: all gates pass. Two points changed the spec, with the owner's agreement (2026-12-19;
FR-031 narrowed, FR-032 added):
- **R13**: FR-031 is narrowed, because the legend stays operated with the mouse (the gap of 006 recorded in
  `shortcut_coverage`). The lane menu, once open, and the picker are keyboard operated.
- **R7**: a plain click on a channel name now selects it, and a second click on a selected name renames it.

## Project Structure

### Documentation (this feature)

```text
specs/028-channel-buses/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R15
├── data-model.md        # Phase 1: types and their rules
├── quickstart.md        # Phase 1: validation scenarios
├── contracts/
│   ├── host-api-5.0.md
│   └── buss-section.md
├── checklists/
│   └── requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/host/
├── src/buses.rs                # NEW: Bus, BusLine, BusMode, bus_rule, the run of one lane, default names,
│                               #      grouping of the order, bus_segments, lane menu entries, bus choices
├── src/presentation.rs         # buses, next_bus_id; reset and resize drop lines
├── src/plan.rs                 # LaneSlot::Bus, BusPlan, BusSegment, order() groups buses
├── src/snap.rs                 # zone and edges over the lines of a bus
├── src/channels.rs             # rename checks against buses; bus_choices
├── src/state.rs                # LaneSelection
├── src/command.rs, shell.rs    # new and changed commands (host API 5.0)
├── src/decoders.rs             # RemoveDecoder takes lines out; ShowVirtualChannel refusal; AssignBus
├── src/buss_section.rs         # NEW: BUSS v1 reader and writer
├── src/sessions.rs             # write and read BUSS after VLAN; notices
├── src/tabs.rs                 # copy buses with the channel settings
├── benches/frame_plan.rs       # + a 16-line bus case, baseline updated
└── tests/bus_rule.rs, bus_segments.rs, bus_order.rs, buses.rs, buss_section.rs   # NEW
    tests/shortcut_coverage.rs  # new commands listed

crates/app/
├── src/signal_view.rs          # selection with Ctrl/Shift, highlight, right press opens the lane menu,
│                               # bus header row (fold arrow, name, short form, missing lines), value lane
├── src/lane_layout.rs          # LaneKind::Bus header and value lane heights
├── src/lane_menu.rs            # NEW: the lane menu overlay (like tab_bar::Menu)
├── src/channel_picker.rs       # the Buses group rows
└── src/app.rs                  # messages, menu state, AssignBus from the picker

resources/i18n/{en,de,fr,es,ja,uk}/   # new keys
docs/host-api.md (5.0), docs/user-guide.md (buses, selection, click on a name)
```

**Structure Decision**: the existing workspace layout. One new module in `la-host` holds the bus logic, and one in
`la-app` holds the menu. No new crate.

## Complexity Tracking

| Choice | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| Host API major (5.0) | `LaneSlot` gains `Bus`, `ScrollToEdge` takes a bus, and existing commands gain refusals | keeping 4.0 would hide breaking changes from other shells, against Principle IV |
| A lane selection in the host | "Make a bus" from chosen lanes, and Shift ranges, need the lane order and identifiers | a selection only in `la-app` would put the rule's input and the range logic in the UI, where it cannot be tested without it |
