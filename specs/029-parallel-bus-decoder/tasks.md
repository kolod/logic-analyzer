---

description: "Task list for the Parallel bus decoder"
---

# Tasks: Parallel bus decoder

**Input**: Design documents from `/specs/029-parallel-bus-decoder/`

**Prerequisites**:
- plan.md, spec.md (FR-001 to FR-023, FR-009a), research.md (R1–R14), data-model.md, quickstart.md;
- contracts/parallel-decoder.md, contracts/parallel-items.md, contracts/api-changes.md.

**Tests**: included. Constitution III requires tests first: each test task comes before the code that satisfies it,
and must fail first.

**Organization**: grouped by user story.
- **Phase 2** is what every story needs: decoder API 2.1, `Setup::filled` and `DECO` 4, the recognition of names in
  the host, and the descriptor of `parallel`.
- **US1 is the MVP**: an HD44780 wired directly, read through the preset and the names.
- **Order of the later stories**: US2 (address, CS, a preset changed; P1). Then the P2 stories: US5 (errors), US4
  (ALE), US6 (generator), US3 (backpack, which needs the generator). Then US7 (no strobe, P3).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US7, as in spec.md

All paths are relative to the repository root.
- **Linking on Windows**: a running application blocks linking. Use `--exclude la-app` and
  `cargo test -p la-app --bin logic-analyzer`.
- **MSRV**: it is 1.85. No `if let … &&` chains outside `la-app`.
- **Edit scripts**: Python edit scripts must use `read_bytes`/`write_bytes`. The files have LF line endings.
- **Clippy**: no `arithmetic_side_effects` or `indexing_slicing` outside tests; use checked or saturating operations
  and `.get()`.

## Phase 1: Setup

- [X] T001 Create the module skeletons with module doc comments only:
  - `crates/decoders/src/decoders/parallel/mod.rs`, `cycle.rs`, `text.rs` (`pub mod parallel;` in
    `crates/decoders/src/decoders/mod.rs`);
  - `crates/decoders/src/generators/parallel.rs` (`pub mod parallel;` in `crates/decoders/src/generators/mod.rs`);
  - `crates/host/src/recognise.rs` (`pub mod recognise;` in `crates/host/src/lib.rs`).
- [X] T002 [P] Create the test files as empty modules with doc comments:
  - `crates/decoders/tests/parallel.rs`, `parallel_items.rs`, `parallel_round_trip.rs`, `persist_v4.rs`;
  - `crates/host/tests/recognise.rs`, `presets.rs`.

## Phase 2: Foundational (blocks all stories)

**Purpose**: the API that lets a decoder declare names and presets, the setup that remembers how each role was
assigned, its session format, the matching in the host, and the descriptor of `parallel`.

### Decoder API 2.1 (R3, R4, R12)

- [X] T003 [P] Extend `crates/decoders/tests/descriptors.rs`: every built-in descriptor and every fixture of
  `testing.rs` passes the 2.1 rules of data-model.md; hand-made descriptors that break each rule are refused by
  `Registry::register` (a preset option that is not a `Choice`, a preset whose values are not its choices, a preset
  naming an unknown role or option, a name longer than 8 bytes, `preset_option` set with no presets).
- [X] T004 Add to `crates/decoders/src/descriptor.rs`: `Signal::names`, `Bus::names`, `Preset`,
  `Descriptor::presets`, `Descriptor::preset_option`, with doc comments. Give every existing descriptor empty lists
  and `None`: `crates/decoders/src/decoders/{clocked_bits,i2c/mod,modbus/mod,pcf8574/mod,spi/mod,uart/mod}.rs`,
  `crates/decoders/src/testing.rs`, and the test descriptors in `crates/decoders/tests/{chunking,deco_section,
  derived_pass,descriptors,final_through,reader_sources,setup_refs}.rs` and `crates/app/src/app.rs`. Check the rules
  in `Registry::register` (`crates/decoders/src/registry.rs`). Set `DECODER_API_VERSION` to `"2.1"` in
  `crates/decoders/src/lib.rs`.
- [X] T005 [P] Update `docs/decoder-api.md` to 2.1: the version line, `Signal::names`, `Bus::names`, presets, the
  `{role}_level` convention, and that a decoder never reads names while decoding. `decoder_api_doc.rs` passes.

### How each role was assigned (R5)

- [X] T006 [P] Write `crates/decoders/tests/persist_v4.rs`:
  - a setup with `filled` roles encodes as `DECO` 4 and decodes equal;
  - a setup with no filled role encodes as version 3, byte for byte as before;
  - version 3 payloads still decode, with `filled` empty;
  - hostile payloads are refused with `Rejection::Invalid`: bit 2 set and a count of 0, a filled role not in the
    channels block, roles out of order or repeated, bits 3..7 set, a count past the payload;
  - a version above 4 is `Rejection::Newer`.
- [X] T007 Add `Setup::filled: BTreeSet<String>` in `crates/decoders/src/setup.rs` (cleared when a role is cleared),
  and `DECO` 4 in `crates/decoders/src/persist/deco.rs` (flag bit 2, the filled block, version 3 when no record has
  one), as in contracts/api-changes.md. T006 passes.

### Names in the host (R4)

- [X] T008 [P] Write `crates/host/tests/recognise.rs` for `recognise::normalise` and `recognise::fill_by_names`:
  - `normalise`: `/RD`, `nWR`, `~CS`, `CS#`, `WE_n`, `OE'` are active low with the bare names; `R/W` → `RW`; `IO/M` →
    `IOM`; case ignored; `nibble` and `EN` are left as they are;
  - single roles: one match assigns; two matches leave the role empty; a constant or a channel already used by
    another role of the instance is no candidate;
  - buses: a run of `D0` … `D7` fills `d0` … `d7`; `D4` … `D7` fills `d0` … `d3`; a bus of 028 named `D` gives its
    lines; two runs with names of the bus leave it empty;
  - virtual channels match by their names (`P4`), renamed lanes by the new name;
  - an active-low match sets `{role}_level` to `low` when the option exists.
- [X] T009 Implement `crates/host/src/recognise.rs`: `normalise(name) -> (String, bool)` and
  `fill_by_names(setup, descriptor, channels, preset) -> Fill { channels, options }`. It reads the channel registry
  of `crates/host/src/channels.rs` and the buses of `crates/host/src/buses.rs`. T008 passes.

### The `parallel` descriptor (R1, R2)

- [X] T010 Write the descriptor in `crates/decoders/src/decoders/parallel/mod.rs` as in contracts/parallel-decoder.md:
  the buses with their names, the twelve signals with their names, the eighteen options, the seven presets and
  `preset_option`. `create` validates a setup (`d0` assigned; buses with no gap) and returns a `Run` that does nothing
  yet. Register it in `Registry::builtin` (`crates/decoders/src/registry.rs`). Add its labels, choices and preset
  names to `resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl`.
- [X] T011 [P] Add `parallel` to `crates/decoders/tests/version_guard.rs` at version 1. Its case uses a signal made
  by hand until the generator of T029, and `IN_PROGRESS` lets it produce nothing until T015.

**Checkpoint**: the workspace builds and is green; Parallel can be added and configured but decodes nothing.

## Phase 3: User Story 1 - Read the writes to a display wired to a microcontroller (Priority: P1) 🎯 MVP

**Goal**: with channels named `D0` … `D7`, `E`, `RS`, `RW`, adding Parallel with the preset HD44780 direct shows one
cycle at each fall of E.

**Independent Test**: quickstart scenario 1 on hand-made captures.

### Tests for User Story 1

- [X] T012 [P] [US1] Write the E-strobe tests in `crates/decoders/tests/parallel.rs` over recorded signals built by an
  independent bus model in `crates/decoders/tests/common/parallel.rs` (as the UART tests of 020 do; Constitution IX),
  truncated input included:
  - 8-bit writes and reads with E, R/W and RS: one cycle per fall of E, direction from R/W, data, the level of RS;
  - 4-bit (`d0` … `d3` on D4 … D7): data width 4;
  - `e_edge = start` samples at the rise, with the levels from the edge on (FR-009a);
  - E without R/W: direction not known;
  - a pulse cut by the end of the capture or by a gap of E gives no cycle; a data line in a gap or not yet known at
    the edge makes the data not known.
- [X] T013 [P] [US1] Write `crates/decoders/tests/parallel_items.rs`: the 16 bytes of each cycle of T012's captures
  against contracts/parallel-items.md (direction, space, strobe, flags, data and width, control masks), `start` and
  `end`, and `end` never decreasing.
- [X] T014 [P] [US1] Write `crates/host/tests/presets.rs`, part 1: adding Parallel to a capture whose channels are
  named `D0` … `D7`, `E`, `RS`, `RW` fills every role, puts them in `Setup::filled`, and the picker's choices mark
  them `recognised`; setting the preset `hd44780` sets `e_level`, `e_edge`, `rw_read`.

### Implementation for User Story 1

- [X] T015 [US1] Implement the pass for the E strobe in `crates/decoders/src/decoders/parallel/cycle.rs`: walk the
  edges of the strobe roles only, keep the start of each pulse, take the levels at the sampling edge by indexed
  lookup (R6), and emit the cycle as a lane annotation, an edge arrow on the strobe channel, and a `parallel` item.
  `final_through` is the start of the pulse in progress. Dense cycles are drawn as activity by the shared lane drawing
  (FR-017); a test in `parallel.rs` checks that a thousand cycles in one pixel's span keep every annotation. T012 and
  T013 pass. Remove `parallel` from `IN_PROGRESS` in `crates/decoders/tests/version_guard.rs` and update its
  fingerprint.
- [X] T016 [US1] Implement the lane text in `crates/decoders/src/decoders/parallel/text.rs`, the four levels of R9,
  with the message keys `ann-parallel-*` in the six `ui.ftl` files.
- [X] T017 [US1] In `crates/host/src/decoders.rs`: `AddDecoder` runs `fill_by_names` with no preset;
  `SetDecoderOption` on the preset option sets the preset's options and fills the empty roles. In
  `crates/host/src/channels.rs`: `ChannelChoice::recognised` is `filled.contains(role)` for the assigned channel.
  T014 passes.
- [ ] T018 [US1] In `crates/app/src/app.rs`, `iced_test` tests: choosing the preset HD44780 direct in the options
  of a Parallel instance fills the pickers and shows their mark; the preset is chosen with the keyboard as well
  (Tab to the option, arrows, Enter), as the other options are (FR-023).
  Done: the mark ("found by name", `channel-picker-recognised`, which 027 had not drawn after all) and its test.
  Open: the keyboard. The options are `pick_list`s, which iced 0.14 does not focus with Tab nor step with the
  arrows, so no decoder's options are reached with the keyboard today; FR-023 holds only in that sense.

**Checkpoint**: US1 works on its own: quickstart scenario 1 with a hand-made capture.

## Phase 4: User Story 2 - Read a memory or processor bus with an address (Priority: P1)

**Goal**: reads and writes with their addresses for the presets memory and i8080, CS respected, and a preset changed
without losing the roles chosen by hand.

**Independent Test**: quickstart scenario 2.

### Tests for User Story 2

- [X] T019 [P] [US2] Add to `crates/decoders/tests/parallel.rs`:
  - `/RD` and `/WR` (low, end): reads and writes with the address of `a` and the data;
  - `iord` and `iowr`: space I/O; `io_m` with `io_m_io`: memory or I/O;
  - CS inactive at the sampling edge: no cycle; CS that changes during the pulse: its level at the edge counts;
  - address widths from 1 to 32, data widths from 1 to 32;
  - a missing middle line assigned to the constant `0`.
- [X] T020 [P] [US2] Add to `crates/host/tests/presets.rs`, part 2 (clarification Q3):
  - roles filled by the preset `memory`, then the preset `i8080`: the filled roles are cleared and filled again;
  - a role assigned by hand (`SetDecoderChannel`, `AssignBus`, `PickLane`, `FillBus`) leaves `filled` and is kept by
    any later preset;
  - a filled role changed by hand counts as by hand;
  - clearing a role takes it out of `filled`;
  - a session saved with a preset, roles filled and roles by hand reopens with the same preset, channels, options and
    `filled` (SC-005).

### Implementation for User Story 2

- [X] T021 [US2] Extend `crates/decoders/src/decoders/parallel/cycle.rs` with `rd`, `wr`, `iord`, `iowr`, the
  address bus, `cs`, `io_m`, and the direction and space table of R7. T019 passes. (Written with T015: T019 passed
  with no change.)
- [X] T022 [US2] In `crates/host/src/decoders.rs`: applying a preset clears the roles in `filled` before filling; every
  path that assigns or clears a role by hand removes it from `filled` (`SetDecoderChannel`, `AssignBus`, `FillBus`,
  `PickLane`, `ConfigureDecoder`). T020 passes. (The clearing is in `recognise::apply_preset`, done with T017.)

**Checkpoint**: US1 and US2 work; quickstart scenario 2, steps 1–5.

## Phase 5: User Story 5 - See what is wrong on the bus (Priority: P2)

**Goal**: `unstable` and `overlap` errors at their place, on physical and virtual lines, and no width check.

**Independent Test**: captures with faults at known places; each reported once, nothing else.

- [X] T023 [P] [US5] Add to `crates/decoders/tests/parallel.rs`:
  - a data or address line changing in the same sample as an end edge: `unstable` naming the line, the value
    before the edge; for a start edge, the value after;
  - a line changing in the same sample as the end of ALE: `unstable` on the latch (moved to T025: ALE comes with
    T026);
  - `rd` and `wr` active together: one `overlap` at its start; cycles inside it have direction not known;
  - a strobe pulse of one sample makes a normal cycle (clarification Q2);
  - the same captures with the lines as virtual channels of a test decoder report the same (R13);
  - captures without faults report no error.
- [X] T024 [US5] Implement the checks in `crates/decoders/src/decoders/parallel/cycle.rs` (row 1, error flag in the
  item), with the messages `ann-parallel-unstable` and `ann-parallel-overlap` in the six `ui.ftl` files. T023 passes.

## Phase 6: User Story 4 - Read a bus with the address multiplexed on the data (Priority: P2)

**Goal**: i8051: the low address latched at the end of ALE, the high part from `a`, PSEN as a program read.

**Independent Test**: an i8051 capture of code fetches and data reads and writes.

- [X] T025 [P] [US4] Add to `crates/decoders/tests/parallel.rs`:
  - ALE then `/PSEN`: a program read at `latched | a << 8`;
  - ALE then `/RD`, ALE then `/WR`: data memory;
  - a strobe with no ALE since the last cycle: address not known;
  - two ALE pulses before a strobe: the second counts;
  - an address wider than 32 bits: the low 32 and the flag `address truncated`;
  - the preset `i8051` fills `d` from `AD0` … `AD7` and `a` from `A8` … `A15` (in `crates/host/tests/presets.rs`).
  - a line changing in the same sample as the end of ALE: `unstable` on the latch (from T023).
- [X] T026 [US4] Implement ALE and PSEN in `crates/decoders/src/decoders/parallel/cycle.rs`. T025 passes.

## Phase 7: User Story 6 - Try a bus on the virtual device (Priority: P2)

**Goal**: a generator for every preset on physical lines, with errors that can be planted, and the round trip through
a decoder above.

**Independent Test**: generate, decode and compare for each preset.

- [X] T027 [P] [US6] Add `testing::parallel_reader` to `crates/decoders/src/testing.rs`: a test decoder that reads
  `parallel` items and annotates each with its bytes in hexadecimal; its stacked generator gives Parallel a list of
  cycles from a seed.
- [X] T028 [P] [US6] Write `crates/decoders/tests/parallel_round_trip.rs`, for every preset but the backpack:
  - the cycles decoded equal the cycles generated (count, order, direction, space, address, data);
  - with `parallel_reader` above, its content goes down and comes back equal;
  - with errors on, each planted error is reported once at its place, and nothing else.
- [X] T029 [US6] Implement `crates/decoders/src/generators/parallel.rs`: frames of fixed length, one cycle each, a
  pure function of the seed and the frame; the preset's strobe, level and edge; the claim of the role channels;
  errors `unstable` and `overlap`; register it in `crates/decoders/src/registry.rs` (plain and stacked). The case of
  `parallel` in `crates/decoders/tests/version_guard.rs` uses the generator instead of its signal made by hand. T028
  passes.

## Phase 8: User Story 3 - Read a display through an I2C backpack (Priority: P2)

**Goal**: the backpack preset assigns `P0`, `P1`, `P2`, `P4` … `P7` of one expander, the cycles come through, and the
generator makes them through I2C.

**Independent Test**: quickstart scenario 3.

- [X] T030 [P] [US3] Add to `crates/host/tests/presets.rs`: the preset `hd44780_backpack` with one `pcf8574`
  instance maps `rs ← P0`, `rw ← P1`, `e ← P2`, `d0` … `d3` ← `P4` … `P7`, all in `filled`; with two instances, those
  roles stay empty; a role reassigned by hand is kept.
- [X] T031 [P] [US3] Add to `crates/decoders/tests/parallel_round_trip.rs`: I2C → expander → Parallel with the
  backpack preset: the generated cycles come back equal, with no `unstable`; firmware that changes the data in the
  same write as the fall of E gives `unstable` on each such cycle.
- [X] T032 [US3] Implement the preset's own names on virtual channels of one instance in
  `crates/host/src/recognise.rs`. T030 passes.
- [X] T033 [US3] Add an optional pin source to `crates/decoders/src/generators/pcf8574.rs` (its frames write the
  given states instead of its pattern), and have `crates/decoders/src/generators/parallel.rs` give it the states of
  its cycles when its lines are pins of that instance (data with E high, then E low with the same data). The
  existing `pcf8574_roundtrip.rs` stays green. T031 passes.

## Phase 9: User Story 7 - Read a set of pins with no strobe (Priority: P3)

- [X] T034 [P] [US7] Add to `crates/decoders/tests/parallel.rs`: with no strobe, each change of any line is a cycle
  with the values after it, direction not known; with `settle` set, changes within it make one cycle with the values
  at its end; `final_through` holds back the pending change.
- [X] T035 [US7] Implement the mode without a strobe in `crates/decoders/src/decoders/parallel/cycle.rs` (merged edges
  of all lines). T034 passes.

## Phase 10: Polish & Cross-Cutting Concerns

- [X] T036 [P] Write `crates/decoders/benches/decode_parallel.rs` (a 16-line data and 16-line address bus with `/RD`
  and `/WR`) and compare per edge with `decode_i2c` (SC-004); record the result in research.md.
- [X] T037 [P] Write `docs/decoders/parallel.md`: roles and their names, options, presets, the lane, the errors, and
  the item contract of contracts/parallel-items.md.
- [X] T038 [P] Update `docs/host-api.md` to 5.2 (`AddDecoder`, `SetDecoderOption` on the preset option,
  `Setup::filled`, `ChannelChoice::recognised`) and set `HOST_API_VERSION` to `"5.2"` in `crates/host/src/lib.rs`.
- [ ] T039 [P] Add a Parallel section to `docs/user-guide.md`: adding it, presets, names found, the mark, changing a
  preset, the errors, the backpack.
- [ ] T040 Check every new key in the six languages with the localization tests of `crates/i18n`.
- [ ] T041 Run the whole check:
  - `cargo fmt --all --check`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - `cargo +1.85 check --workspace --exclude la-app --all-targets --all-features`;
  - `cargo test --workspace --exclude la-app` and `cargo test -p la-app --bin logic-analyzer`;
  - Debian through the pre-push hook.
- [ ] T042 Run quickstart scenarios 1–3 by hand on Windows and on Debian, and record the results in
  `specs/029-parallel-bus-decoder/quickstart.md`.
- [ ] T043 After the merge, mark 029 as merged in `roadmap.md`.

---

## Dependencies & Execution Order

### Phase dependencies

- **Setup (Phase 1)**: no dependencies.
- **Foundational (Phase 2)** depends on Setup and blocks every story. Within it: T003 → T004; T006 → T007;
  T008 → T009 (after T004 and T007); T010 after T004.
- **US1 (Phase 3)** depends on Phase 2. It is the MVP.
- **US2 (Phase 4)** depends on US1 (the pass and the preset path).
- **US5 (Phase 5)** depends on US2 (the read and write strobes it checks).
- **US4 (Phase 6)** depends on US2.
- **US6 (Phase 7)** depends on US2; it is easier after US5 and US4, so the generator covers every preset at once.
- **US3 (Phase 8)** depends on US6 (the generator) and US1.
- **US7 (Phase 9)** depends on US1.
- **Polish** comes after every story.

### Within each story

The tests are written first and fail first. Decoder code comes before host code, host before app, and the message
keys come with the code that uses them.

## Parallel Example: Phase 2

```text
T003 descriptor rules tests   T006 DECO 4 tests   T008 recognise tests   T005 decoder-api.md
```

## Parallel Example: User Story 1

```text
T012 E-strobe tests   T013 item layout tests   T014 presets part 1
```

## Implementation Strategy

### MVP first (US1)

1. Setup and Foundational.
2. US1: the E strobe, the lane, the items, names and the HD44780 preset.
3. Stop and validate: quickstart scenario 1 with a hand-made capture.

### Incremental delivery

1. **US2**: address, read and write strobes, CS, preset changes.
2. **US5**: errors.
3. **US4**: ALE and PSEN.
4. **US6**: the generator.
5. **US3**: the backpack through I2C.
6. **US7**: no strobe.
7. **Polish**.

Each step leaves the workspace green, and is committed after the user's approval.
