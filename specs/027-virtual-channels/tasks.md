---

description: "Task list for virtual channels and the I2C port expander"
---

# Tasks: Virtual channels and the I2C port expander

**Input**: Design documents from `/specs/027-virtual-channels/`

**Prerequisites**:
- plan.md, spec.md, research.md (R1–R16), data-model.md, quickstart.md;
- contracts/decoder-api-2.0.md, contracts/host-api-4.0.md, contracts/deco-section-3.md, contracts/vlan-section.md,
  contracts/pcf8574-decoder.md.

**Tests**: included. Constitution III and IX require tests first: each test task comes before the code that satisfies
it, and must fail first.

**Organization**: grouped by user story.
- **Phase 2** is the framework every story needs: derived channels in storage, `ChannelRef`, the reader, the sink,
  passes limited by sources, dependencies, persistence, and the API versions.
- **US1 is the MVP**: the expander, with its pins usable by another decoder through the existing chooser.
- **Order of the later stories**: US2 (show lanes) and US6 (consistency) are P1, and follow. Then the P2 stories: US3
  (picker), US4 (constants), US7 (generator). Then US5 (buses, P3).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US7, as in spec.md

All paths are relative to the repository root. On Windows a running application blocks linking: use
`--exclude la-app` and `cargo test -p la-app --bin logic-analyzer`. Python edit scripts must use
`read_bytes`/`write_bytes` (the files have CRLF line endings).

## Phase 1: Setup

- [X] T001 Create the module skeletons with module doc comments only:
  - `crates/storage/src/derived.rs` (`mod derived;` in `crates/storage/src/lib.rs`);
  - `crates/decoders/src/channel_ref.rs` (`pub mod channel_ref;` in `crates/decoders/src/lib.rs`);
  - `crates/decoders/src/decoders/pcf8574/mod.rs` and `text.rs` (`pub mod pcf8574;` in
    `crates/decoders/src/decoders/mod.rs`);
  - `crates/decoders/src/generators/pcf8574.rs` (`pub mod pcf8574;` in `crates/decoders/src/generators/mod.rs`);
  - `crates/host/src/channels.rs` and `crates/host/src/vlan_section.rs` (`mod` lines in `crates/host/src/lib.rs`);
  - `crates/app/src/channel_picker.rs` (`mod channel_picker;` in `crates/app/src/main.rs`).
- [X] T002 [P] Create the test files as empty modules with doc comments:
  - `crates/storage/tests/derived.rs`;
  - in `crates/decoders/tests/`: `channel_ref.rs`, `setup_refs.rs`, `reader_sources.rs`, `sink_levels.rs`,
    `derived_pass.rs`, `persist_v3.rs`, `pcf8574.rs`, `pcf8574_roundtrip.rs`, `spi_through_expander.rs`;
  - in `crates/host/tests/`: `virtual_channels.rs`, `virtual_sessions.rs`.
- [X] T003 [P] Enable the `drop_down` feature of `iced_aw` in `crates/app/Cargo.toml`. Check that `Cargo.lock` gains
  no new crate (`git diff Cargo.lock` shows no new `[[package]]`) and that `cargo deny check` passes.

## Phase 2: Foundational (blocks all stories)

**Purpose**:
- derived channels exist and are indexed;
- every setup refers to channels through `ChannelRef`;
- the reader and the sink handle all three kinds of channel;
- passes respect the watermarks of their sources;
- dependencies include virtual references;
- `DECO` 3 / `DANN` 2 are the only versions read.

Every existing decoder behaves as before, with its tests green.

### Derived channels in storage (R1, R2)

- [X] T004 Write failing tests in `crates/storage/tests/derived.rs`:
  - **model-based property test**: random sequences of `set_level` / `set_unknown` / `publish(watermark)`, checked
    against a naive `Vec` model for `level_at`, `transitions`, `next_transition`, `previous_transition` and
    `transition_count`;
  - **`viewport` against brute force**: for random windows and pixel counts, the same `PixelSummary`s as computed
    sample by sample, with `missing_data` set in capture gaps, in not-known ranges and beyond the watermark;
  - **snapshots**: a published snapshot never changes after later appends;
  - **levels**: an equal level adds no transition, and the first level after `set_unknown` always closes the
    not-known range (a transition only when the level differs, as rule 3 of the decoder API contract says);
  - **positions**: a position that goes back is refused with a typed error;
  - **memory**: the bytes reported grow with the transitions and match the block accounting of recorded channels.
- [X] T005 Move the per-channel parts of `Snapshot::level_at`, `viewport`, `next_transition`, `previous_transition`
  and `transitions` in `crates/storage/src/query.rs` into functions over `(&ChannelData, length, missing ranges)`.
  `Snapshot` calls them with the capture gaps. All existing storage tests and `benches/viewport.rs` must show
  unchanged results.
- [X] T006 Add an incremental append to `ChannelData` in `crates/storage/src/channel.rs`: push one transition, and
  seal a block when it is full, using the block layout that `CaptureRestorer` builds.
- [X] T007 Implement `DerivedChannels` and `DerivedSnapshot` in `crates/storage/src/derived.rs`, as data-model.md
  describes:
  - per channel: `ChannelData`, the initial level and the not-known ranges;
  - `watermark` and `ended`;
  - `publish()` as `Arc` snapshots;
  - queries through the T005 functions, where the missing ranges are the capture gaps passed in plus the not-known
    ranges plus `[watermark, ∞)`.

  Export the types from `crates/storage/src/lib.rs`, and make T004 pass.
- [X] T008 [P] Add a derived-channel case to `crates/storage/benches/viewport.rs` (the same transitions as the
  recorded case) and record it in `crates/storage/benches/baseline.json` (SC-004: within 10% of recorded).

### Channel references, descriptor, setup (R3–R6, decoder API 2.0)

- [X] T009 [P] Write failing tests in `crates/decoders/tests/channel_ref.rs`:
  - `ChannelRef` ordering and equality;
  - the identifier helpers: `{decoder}_{ordinal}.{name}`, `0` and `1`, and physical names through a callback;
  - `Physical` bounds checks.
- [X] T010 Implement `ChannelRef` and its helpers in `crates/decoders/src/channel_ref.rs`, and re-export it from
  `crates/decoders/src/lib.rs`.
- [X] T011 Write failing tests in `crates/decoders/tests/descriptors.rs`:
  - `virtual_channels`: name rules, uniqueness, at most 32;
  - `buses`: the prefix rules (letters, at most 8 bytes, unique), no signal role named `{prefix}{digits}`,
    `1 ≤ max ≤ 32`, `min ≤ max`, none for item readers;
  - at most 96 channels read in total;
  - `DECODER_API_VERSION == "2.0"`.
- [X] T012 Add `VirtualChannel`, `Bus`, `Descriptor::virtual_channels` and `Descriptor::buses` with their validation
  to `crates/decoders/src/descriptor.rs`.
  - Set `DECODER_API_VERSION` to `2.0` in `crates/decoders/src/lib.rs` and the `Version:` line of
    `docs/decoder-api.md`.
  - Add `buses: &[]` and `virtual_channels: &[]` to every existing descriptor: i2c, spi, uart, modbus and the
    descriptors in `crates/decoders/src/testing.rs`.
- [X] T013 Write failing tests in `crates/decoders/tests/setup_refs.rs`:
  - assignments by `ChannelRef` validate;
  - refused, each with its code (contracts/decoder-api-2.0.md, "Setup validation"):
    - a `Physical` index out of range;
    - a `Virtual` to a missing instance or an undeclared channel;
    - a reference to itself;
    - a cycle through two and through three instances, mixing item sources and virtual references;
    - a chain deeper than `MAX_STACK_DEPTH`;
    - a bus below `min`, above `max`, or with a gap (`D0`, `D2` without `D1`);
    - a role that is neither a signal nor a line `{prefix}{n}` with `n < max`;
  - `Setup::below()` lists item sources and virtual sources without duplicates;
  - `ordinal` is kept.
- [X] T014 Change `Setup` in `crates/decoders/src/setup.rs`:
  - `channels: BTreeMap<String, ChannelRef>`, with bus lines as ordinary roles (`D0`…), plus `ordinal`; no separate
    bus map;
  - `below()` over virtual references;
  - the validation rules of T013.

  Make every struct literal in the workspace compile (the decoders, `testing.rs`, the host, the app).
- [X] T015 Change `Target::Channel(u8)` to `Target::Channel(ChannelRef)` in `crates/decoders/src/model.rs`, and
  `Bounds` validation to check the reference against the setup's channels.
  - Update every decoder that targets an overlay: `crates/decoders/src/decoders/clocked_bits.rs`,
    `crates/decoders/src/decoders/i2c/bus.rs`, `uart`, `spi`, `modbus` and any other the compiler reports. They take
    the `ChannelRef` of the role from the setup.
  - All existing decoder tests stay green, with the same annotations on the same physical channels.

### Reading channels (R7)

- [X] T016 Write failing tests in `crates/decoders/tests/reader_sources.rs`:
  - a `SignalReader` over a recorded channel, a derived channel and a constant gives `level`, `edges` and `gaps_in`
    as contracts/decoder-api-2.0.md tabulates;
  - simultaneous edges come in role order, then line order;
  - `Edge::line` is 0 for single roles; for a bus line `Edge::role` is the prefix and `line` its number;
  - `bus_len(prefix)` counts the lines from `{prefix}0`, and `line_level` equals `level` of the line's role;
  - a derived channel is `Missing` at and beyond its watermark;
  - a constant is never `Missing` before the capture length.
- [X] T017 Implement `ChannelSource` (`Recorded` / `Derived` / `Constant`) and the generalized `SignalReader` in
  `crates/decoders/src/input.rs`:
  - `from_setup` takes the capture snapshot and a resolver from `InstanceId` to `DerivedSnapshot`;
  - `Edges` merges `TransitionIter`s of both storage kinds;
  - add `Edge::line`.

  Update every `Edge` pattern in the decoders so that the workspace compiles.

### Writing levels (R3)

- [X] T018 Write failing tests in `crates/decoders/tests/sink_levels.rs`:
  - `Sink::set_level` / `set_unknown` follow the rules 1–7 of contracts/decoder-api-2.0.md, "Publishing virtual
    channels";
  - an equal level stores nothing;
  - out-of-order and out-of-chunk writes are refused and counted;
  - an index beyond `virtual_channels` is refused;
  - memory is charged to the budget, and `Limit` is returned past it;
  - an overlay on a `Constant` is stored and counted as stored, and an overlay on a channel the setup does not read is
    refused.
- [X] T019 Implement `set_level` / `set_unknown` in `crates/decoders/src/run/sink.rs`, writing to a
  `DerivedChannels` owned by the sink (created from the descriptor's `virtual_channels`, absent when empty). Key
  overlays by `ChannelRef` in `Sink` and `Results`, and publish the derived snapshot with the coverage after each
  chunk.

### Passes limited by sources (R7, R8)

- [X] T020 Write failing tests in `crates/decoders/tests/derived_pass.rs`, with a test decoder of `testing.rs` that
  publishes channels and one that reads them:
  - the reader never gets a chunk beyond the source's watermark;
  - it catches up as the source grows;
  - with two sources it follows the lower one;
  - it ends `Complete` only when the capture is closed and both sources ended whole;
  - a source that is cut, fails or hits a limit ends the reader `Cut` at that source's watermark, flagged
    `decoder.source_incomplete`;
  - the results equal those of the same signal recorded on physical channels.
- [X] T021 Add to `crates/decoders/src/testing.rs`:
  - a decoder that publishes channels: it copies the edges of its input role to a virtual channel `Q`, which is a
    legal FR-003 producer;
  - a decoder with a bus `D` (min 1, max 8) that writes the bus value as a lane annotation at each edge.
- [X] T022 Implement the source limits in `crates/decoders/src/run/job.rs` and `crates/decoders/src/run/worker.rs`:
  - `JobSpec` gains `channel_sources: Vec<(InstanceId, DerivedSource)>`, where a `DerivedSource` is a handle that
    yields the latest `DerivedSnapshot`;
  - it also gains `channel_output: Option<DerivedSource>`; the sink owns the `DerivedChannels` and publishes to it
    after every chunk;
  - `Pass::advance` reads up to the lowest watermark;
  - the worker waits on sources like a growing capture;
  - the end rules of T020 apply.

  Make T020 pass.
- [X] T023 Make `stack_order` and `dependants` in `crates/decoders/src/stack.rs` use the new `Setup::below()`. Add
  tests to `crates/decoders/tests/stacking.rs`: an instance reading the virtual channels of two instances is ordered
  after both and is a dependant of both, and the old chains give the old order.

### Persistence (R12, contracts/deco-section-3.md)

- [X] T024 Write failing tests in `crates/decoders/tests/persist_v3.rs`:
  - **round trips**: `DECO` 3 with physical, constant and virtual references, forward virtual references, buses,
    ordinals and next ordinals; `DANN` 2 with the four kinds of target and `decoder_ver` in each block;
  - **canonical form**: re-encoding a loaded payload gives the same bytes;
  - **old and newer versions**:
    - `DECO` 1 and 2, and `DANN` 1, are read as `Rejection::TooOld`, a variant of its own so the host drops only the
      section;
    - newer versions are `Rejection::Newer`, as before;
  - **invalid**:
    - a `chref` with a bad tag;
    - an index out of range;
    - a virtual reference to itself or to a missing record;
    - a repeated ordinal;
    - an ordinal not below `next_ordinal`;
    - more than 96 role entries in a record;
    - roles not unique or not in ascending order;
    - for a known decoder, a role it does not declare, a bus line beyond `max`, or a gap in the lines of a bus;
    - bytes remaining;
  - an unknown decoder's raw record is written back unchanged;
  - **cycles and depth load** (contracts/deco-section-3.md): a payload whose virtual references close a cycle, or
    make a chain too deep, loads; the later reference (record order, then role order) is left unassigned; one
    `decoder.stack_cycle` / `decoder.stack_too_deep` is reported per instance; and the result is the same on every
    load.
- [X] T025 Implement `DECO` 3 in `crates/decoders/src/persist/deco.rs`:
  - write and read only version 3;
  - load in two steps: create every instance, then resolve the references;
  - return the next ordinals.
- [X] T026 Implement `DANN` 2 in `crates/decoders/src/persist/dann.rs` (targets as `ChannelRef`), and make T024 pass.
- [X] T027 [P] Add random-input tests for the `DECO` 3 and `DANN` 2 readers in `crates/decoders/tests/persist_v3.rs`,
  in the style of `crates/session/tests/fuzz.rs`: seeded random and mutated payloads, with no panic, every result
  either a value or a typed rejection, and accepted payloads re-encoding canonically.

### Host runtime (R5, R8)

- [X] T028 In `crates/host/src/decoders.rs`:
  - keep one `DerivedChannels` per instance that publishes channels (`DecoderRuntime::channels`, next to `streams`);
  - pass the derived sources to `JobSpec` when a pass starts;
  - an instance waits while a source has not started, as with item streams;
  - restart dependants through `Setup::below()`;
  - drop the derived channels of a removed instance.
- [X] T029 Give every instance an ordinal when it is added (`next ordinal per decoder id`, kept in the decoder state of
  the capture, and restored from and saved to `DECO` 3) in `crates/host/src/decoders.rs` and
  `crates/host/src/decoder_sessions.rs`. Add `InstanceView::identifier_prefix`.
- [X] T030 Raise `HOST_API_VERSION` to `4.0` in `crates/host/src/lib.rs` and the `Version:` line of `docs/host-api.md`.
  - Change `Command::SetDecoderChannel` to take `Option<ChannelRef>`.
  - Change `Shell::decoder_channels`, `recorded_channels` and `channels_are_recorded` to work with references.
  - Update `crates/app/src/app.rs` so the existing chooser still offers the physical channels (as `ChannelRef::Physical`)
    and the workspace builds. All existing host and app tests stay green.

**Checkpoint**: the workspace builds and every existing test passes on API 2.0 / 4.0, and files are saved as `DECO` 3.

## Phase 3: User Story 1 - Decode the pins of an I2C port expander (Priority: P1) 🎯 MVP

**Goal**: an expander decoder on I2C publishes P0–P7, and another decoder (SPI) reads them through the existing
chooser.

**Independent Test**: SPI bit-banged through a PCF8574 decodes, from SCL and SDA alone, to the same bytes as on
physical channels (SC-001).

- [X] T031 [US1] Check the edge at which the PCF8574 and PCF8574A outputs change after a written byte, against the
  NXP PCF8574/PCF8574A and TI PCF8574 datasheets (the output valid time and its reference edge). Record the result,
  with the datasheet sections, in `specs/027-virtual-channels/research.md` R9. If the reference is the falling edge
  of SCL at the end of the acknowledge, amend `contracts/pcf8574-decoder.md` (optional `scl` role) before T032.
- [X] T032 [P] [US1] Write failing tests in `crates/decoders/tests/pcf8574.rs` over hand-built I2C item streams (the
  contract of 008):
  - a write to 0x20 sets P0–P7 at the acknowledge edge (T031), with bit n on Pn;
  - writes to other addresses are ignored;
  - a NAK gives an error mark and no change;
  - a read sets the state at the acknowledge before the byte (`end − 1` of the item before it, T031);
  - a repeated equal state adds no transition;
  - several bytes in one transfer and a repeated start each make a state;
  - before the first state and after a gap, the pins are not known;
  - the chip option and the address give 0x38 + n for the PCF8574A;
  - 10-bit addresses are never its own;
  - lane texts long → short;
  - a truncated transaction at the end of the capture.
- [X] T033 [US1] Implement the descriptor and options of contracts/pcf8574-decoder.md in
  `crates/decoders/src/decoders/pcf8574/mod.rs`.
- [X] T034 [US1] Implement the run of the PCF8574 decoder (the arm/disarm state machine, `set_level` per pin,
  `set_unknown` on gaps, lane blocks and NAK marks) in `crates/decoders/src/decoders/pcf8574/mod.rs`, and its texts
  in `crates/decoders/src/decoders/pcf8574/text.rs`. Make T032 pass.
- [X] T035 [US1] Register `pcf8574` in `Registry::builtin` in `crates/decoders/src/registry.rs` (the decoder only; the
  generator comes in US7).
- [X] T036 [P] [US1] Write a failing test in `crates/decoders/tests/spi_through_expander.rs`:
  1. build the I2C signal of writes to a PCF8574 that bit-bang a known SPI byte sequence (P0 = SCK, P1 = MOSI,
     P2 = CS), as SCL/SDA samples;
  2. decode it with I2C → pcf8574 → SPI on `pcf8574_1.P0/P1/P2`;
  3. compare the bytes with the SPI decoder on the same SPI waveform recorded on physical channels (SC-001, US1-3).
- [X] T037 [US1] Make T036 pass through the real runtime path: `la_decoders::run` jobs with the derived sources wired
  as the host does. Fix what it reveals in `crates/decoders/src/run/worker.rs` or `crates/host/src/decoders.rs`.
- [X] T038 [US1] Implement `Shell::channel_choices(instance, role)` in `crates/host/src/channels.rs`
  (contracts/host-api-4.0.md):
  - groups, order, identifiers and names;
  - `used_by`;
  - no cycles;
  - recorded or unrecorded physical channels.

  Add tests in `crates/host/tests/virtual_channels.rs`:
  - the expander's P0–P7 are offered to an SPI role;
  - they are not offered to the expander itself;
  - a reading instance's channels are not offered back to its source;
  - names and identifiers are given for all three kinds of channel. This is the registry read through the host
    interface (FR-009).
- [X] T039 [US1] Feed the existing `pick_list` of signal roles in `crates/app/src/app.rs` from `channel_choices`
  (`Choice<Option<ChannelRef>>`, with the group as a label prefix until US3 replaces it). Add an `iced_test` test: add
  I2C, the expander and SPI, assign `pcf8574_1.P0`, and see the SPI decoder run.
- [X] T040 [P] [US1] Add the message keys of contracts/pcf8574-decoder.md, and the decoder-panel strings used so far,
  to `resources/i18n/en/*.ftl`, with translations in `de`, `fr`, `es`, `ja` and `uk`.

**Checkpoint**: US1 works end to end (quickstart scenario 1, steps 1–5, and scenario 2, steps 1–6, with the plain
chooser).

## Phase 4: User Story 2 - See a virtual channel as a signal (Priority: P1)

**Goal**: a virtual channel can be shown from the decoder's menu as a lane right under its decoder. It behaves like a
channel and is saved in the session.

**Independent Test**: show P0–P2, check their lanes against the derived transitions at every zoom, and save and
reopen them.

- [X] T041 [P] [US2] Write failing tests in `crates/host/tests/virtual_channels.rs`:
  - `ShowVirtualChannel` puts the lane right under the instance's lane, after its other shown channels, in channel
    order (clarification of 2026-12-15);
  - unchecking removes it, and assignments stay;
  - move, height, colour, hide and rename in the view work on `LaneSlot::Virtual`;
  - deleting the instance removes its lanes;
  - the frame plan's virtual lane summary equals `DerivedSnapshot::viewport`;
  - parts not yet decoded are missing;
  - **markers and measurements** (FR-018, US2-3):
    - a marker placed near an edge of a virtual lane snaps to that edge;
    - "next edge" and "previous edge" work on a virtual lane;
    - the time between two markers on its edges equals the distance between the `DerivedSnapshot` transitions;
    - nothing snaps beyond the watermark or inside a not-known range.
- [X] T042 [US2] Add `VirtualLane` and `Presentation::virtual_lanes` to `crates/host/src/presentation.rs`. Implement
  `Command::ShowVirtualChannel` and `Shell::virtual_channels(instance)` in `crates/host/src/command.rs` and
  `crates/host/src/shell.rs`.
- [X] T043 [US2] Add `LaneSlot::Virtual`, `FramePlan::virtual_lanes` (summary, overlays, name, identifier, colour,
  height, mark) and their placement to `crates/host/src/plan.rs`. Extend `move_lane` and the lane commands in
  `crates/host/src/decoders.rs`. Make edge snapping and edge navigation in `crates/host/src/snap.rs` and
  `crates/host/src/plan.rs` (next and previous transition) go through a lane source that is either the capture's
  channel or a `DerivedSnapshot` channel, keeping their fixed number of indexed probes. Make T041 pass.
- [X] T044 [P] [US2] Write failing tests for `VLAN` in `crates/host/tests/virtual_sessions.rs`:
  - round trip and canonical form;
  - a malformed payload is dropped with `host.virtual_lanes_invalid`, and the file still opens;
  - entries for unknown instances or channels are dropped, with one warning;
  - a newer version is kept and written back.
- [X] T045 [US2] Implement `crates/host/src/vlan_section.rs` (contracts/vlan-section.md), and read and write it in
  `crates/host/src/sessions.rs` after `DECO`. Make T044 pass, and add random-input tests for the `VLAN` reader in
  `crates/host/tests/virtual_sessions.rs`, in the style of T027.
- [X] T046 [US2] Draw virtual lanes in `crates/app/src/signal_view.rs` with the existing waveform code fed by the plan:
  the "virtual" mark beside the name, missing parts drawn as not known, and overlays on them.
- [X] T047 [US2] Add the decoder menu to the header of the decoder block in `crates/app/src/app.rs`: a button shown
  only when the instance publishes channels, opening a list of its virtual channels with check marks
  (`ShowVirtualChannel`). Add an `iced_test` test: check P0, see its lane under the expander, uncheck it, and the lane
  goes.
- [X] T048 [P] [US2] Add the menu and virtual-lane strings in all six languages under `resources/i18n/*/`.

**Checkpoint**: quickstart scenario 1 passes completely.

## Phase 5: User Story 6 - Keep the chain consistent (Priority: P1)

**Goal**: deleting, changing, failing, saving, reopening and copying never leave a chain wrong. Old files open without
their decoders and with invalid names cleared; only unreadable files are refused, cleanly.

**Independent Test**: the chain I2C → expander → SPI under every change of quickstart scenario 2, steps 11–16, and
scenario 3.

- [X] T049 [P] [US6] Write failing tests in `crates/host/tests/virtual_channels.rs`:
  - removing a source unassigns the roles that read it, makes the setup incomplete with `decoder.source_removed`
    naming it, and clears its results;
  - changing the expander's address re-decodes the SPI decoder;
  - a failing source (fault-injection decoder of `testing.rs`) ends its reader `Cut` with the reason shown;
  - one expander read by two decoders is decoded once (one job);
  - a new instance after a deletion gets the next ordinal, not the freed one.
- [X] T050 [US6] Implement the removal rule (unassign, not cascade, for virtual references; cascade stays for item
  sources), the single-writer rule and the reasons in `crates/host/src/decoders.rs`. Make T049 pass.
- [X] T051 [P] [US6] Write failing tests in `crates/host/tests/virtual_sessions.rs` (FR-010, R12):
  - a file with `DECO` 2 (and one with `DANN` 1) opens with its capture, `VIEW`, markers and `LAYT`, with no decoder
    instances and the warning `session.decoders_dropped`; saving it again writes no `DECO` 2 / `DANN` 1;
  - a temporary tab file (026) of the previous version with an unsaved capture and decoders is restored at start with
    its capture and the same warning; no capture is lost;
  - a file whose `VIEW` names two channels `CLK` and `clk`, or one `a.b`, opens with the second `clk` and `a.b`
    cleared (default labels) and the warning `session.channel_names_cleared` naming them; `0` and `1` are kept;
  - a file that cannot be read at all is refused; the tab is unchanged, other tabs are untouched, and there is no
    panic;
  - a file without `DECO` from an older version opens as before;
  - a file whose virtual references close a cycle (written by hand) opens with the later reference unassigned, the
    setup incomplete, and `decoder.stack_cycle` shown once for that instance (FR-012);
  - a full chain saved and reopened gives the same assignments, lanes and results (SC-005);
  - **results as a cache** (FR-040, R17), with the results saved:
    - all versions equal: the results are shown at once, flagged `loaded`, with no pass started (except instances
      whose virtual channels are read);
    - the `decoder_ver` of the I2C block lowered in the file: the results of I2C, the expander and SPI are all
      dropped and decoded again, the setups are kept, and one `session.results_outdated` names them;
    - only the SPI block outdated: I2C and the expander keep their results, SPI decodes again.
- [X] T052 [US6] Implement dropping old decoder sections, clearing invalid names, and accepting `DANN` blocks only
  by the version rule of R17 (transitively through `Setup::below()`), in `crates/host/src/sessions.rs`
  and `crates/host/src/decoder_sessions.rs` (also on the restore path of the tabs' temporary files), with localized
  warnings, and make T051 pass.
- [X] T053 [P] [US6] Write failing tests for renaming in `crates/host/tests/virtual_channels.rs`:
  - a name already used, ignoring case and including default labels, is refused with `channel.name_taken`;
  - a dot is refused with `channel.name_has_dot`;
  - `0` and `1` are accepted;
  - assignments follow a renamed channel;
  - identifiers shown change with the name;
  - renaming a decoder instance does not change the identifiers of its virtual channels, and the picker group and the
    virtual lanes take the new name (FR-007, edge case "A decoder renamed by the user").
- [X] T054 [US6] Implement the name rules in `crates/host/src/channels.rs` and the rename command, and make T053 pass.
- [X] T055 [P] [US6] Write failing tests in `crates/host/tests/tabs.rs`: copying decoders (and "All") to another tab
  rewrites virtual references to the copies, gives new ordinals there, unassigns references to instances not copied,
  and copies their shown virtual lanes (research R16).
- [X] T056 [US6] Implement the copy rules in `crates/host/src/tabs.rs`, and make T055 pass.
- [X] T057 [P] [US6] Add the new error messages (`decoder.virtual_channel_unknown`, `decoder.stack_cycle`,
  `decoder.source_incomplete`, `decoder.source_removed`, `channel.name_taken`, `channel.name_has_dot`,
  `decoder.stack_too_deep`, `session.decoders_dropped`, `session.channel_names_cleared`, `session.results_outdated`)
  in all six languages, and
  check that each says what happened and what to do (for example "add the decoders again").
  Done: `session.channel_names_cleared` and `session.results_outdated` are the notices
  `notice-channel-names-cleared` and `notice-results-outdated`, since they name channels and decoders
  (contracts/host-api-4.0.md).

**Checkpoint**: quickstart scenario 2 (with the plain chooser) and scenario 3 pass.

## Phase 6: User Story 3 - Choose a channel among many (Priority: P2)

**Goal**: the channel picker (grouped, filtered, with swatches, `used_by`, no cycles) and pick-a-lane mode.

**Independent Test**: on a capture with 32 physical and 24 virtual channels (three expanders), assign roles by
typing, by groups and by picking a lane.

- [X] T058 [P] [US3] Write failing host tests in `crates/host/tests/virtual_channels.rs`:
  - `BeginChannelPick` / `PickLane` on a channel lane and on a virtual lane assign the channel;
  - `PickLane` on a decoder lane is refused (`decoder.pick_not_a_channel`);
  - `CancelChannelPick` and a tab change leave pick mode;
  - the frame plan says `picking`.
- [X] T059 [US3] Implement `PickState`, `BeginChannelPick`, `PickLane` and `CancelChannelPick` in
  `crates/host/src/shell.rs` and `crates/host/src/command.rs`, and make T058 pass.
- [X] T060 [US3] Implement the picker widget in `crates/app/src/channel_picker.rs` on `iced_aw::DropDown`:
  - **closed**: swatch, name and dimmed identifier, or "not assigned";
  - **open**: a `text_input` filter (case-insensitive on name and identifier, Enter picks the first, Escape closes)
    and a `scrollable` of group titles and rows;
  - rows of other roles are dimmed, with "used by {role}";
  - the pick button beside it.
- [X] T061 [US3] Replace the signal-role `pick_list` of `crates/app/src/app.rs` with the picker. Add pick mode to
  `crates/app/src/signal_view.rs`: a crosshair, the lane under the pointer highlighted, a click sends `PickLane`, and
  Escape or a click outside the lanes sends `CancelChannelPick`.
- [X] T062 [US3] Add `iced_test` tests in `crates/app` for US3 acceptance scenarios 1–6:
  - the order of the groups;
  - the filter `p2`;
  - Enter and Escape;
  - a dimmed used row;
  - no cycle offered;
  - pick from a lane, and cancel.
- [X] T063 [P] [US3] Add the picker strings (group titles, "not assigned", "used by", the pick button's tooltip) in
  all six languages. Check that a long German label wraps the identifier under the name instead of cutting it.

**Checkpoint**: quickstart scenario 2 passes completely with the picker.

## Phase 7: User Story 4 - Tie a line to a constant level (Priority: P2)

**Goal**: `0` and `1`, in their own "Constants" group, assignable to any role.

**Independent Test**: an SPI decoder with its chip select on its active constant decodes as with an always-active
select.

- [X] T064 [P] [US4] Write failing tests:
  - in `crates/decoders/tests/reader_sources.rs`: a role on `Constant(false)` reads Low over the whole capture with no
    edges and no gaps, except beyond the end;
  - in `crates/decoders/tests/spi_through_expander.rs`: SPI with CS on the constant active level gives the same bytes
    as with CS held active on a physical channel;
  - in `crates/host/tests/virtual_channels.rs`: the "Constants" group is offered to every role, as its own group
    between "none" and the physical channels, and is not confused with a physical channel named `0`.
- [X] T065 [US4] Make T064 pass: the constants group and its labels in `crates/host/src/channels.rs`, and any reader
  detail in `crates/decoders/src/input.rs`.
  Done: the tests passed on what Phase 2 built (`ChoiceGroup::Constants`, constant levels in `SignalReader`); no
  code change was needed.

**Checkpoint**: US4 acceptance scenarios 1–3 pass.

## Phase 8: User Story 7 - Try it without hardware (Priority: P2)

**Goal**: a seeded, stacked generator for the expander, with a round trip.

**Independent Test**: 1 000 seeds × every chip and address: the decoded `P0`–`P7` equal `expected()` (SC-007).

- [X] T066 [US7] Extract `I2cFramer` (draw a given transaction into a frame) from
  `crates/decoders/src/generators/i2c.rs`. The I2C generator must give the same samples as before: compare with a
  fixture taken from the current code for several seeds, and keep its round-trip tests unchanged.
- [X] T067 [P] [US7] Write failing tests in `crates/decoders/tests/pcf8574_roundtrip.rs`:
  - **round trip** over 1 000 seeds and every chip and address: positions and levels of every transition of P0–P7, and
    the not-known range before the first state, equal `generators::pcf8574::expected`;
  - **reproducibility**: the same seed and settings give identical samples;
  - **planted errors**: errors on give writes to other addresses and NAKs that the decoder ignores or marks as the
    contract says;
  - **claims**: the stacked claim replaces the I2C claim on SCL and SDA.
- [X] T068 [US7] Implement the stacked generator and `expected()` in `crates/decoders/src/generators/pcf8574.rs`
  (contracts/pcf8574-decoder.md), and register it with `register_stacked_generator` in
  `crates/decoders/src/registry.rs`. Make T067 pass.
- [X] T069 [US7] Check the generator options in the decoder panel (`errors`, `error_rate`, inherited `startup`) in
  `crates/app/src/app.rs`, and add their strings in six languages if any are new.

**Checkpoint**: quickstart scenario 1 runs on the virtual device with the expander's own signal.

## Phase 9: User Story 5 - Choose any number of channels for a bus (Priority: P3)

**Goal**: bus roles in the setup: one picker per line, the next appears when one is chosen, the last is removable,
and the bus can be filled by following channels or by names.

**Independent Test**: with the test bus decoder, choose lines, remove the last, fill by names, save and reopen.

- [X] T070 [P] [US5] Write failing host tests in `crates/host/tests/virtual_channels.rs`:
  - `SetDecoderChannel` on a bus line (`D3`) appends when it is the next line, replaces an assigned one, clears only
    the last, and refuses beyond `max` or a gap with `decoder.bus_size`;
  - `FillBus { Following }` takes the channels after the first in display order, until `max` or the end;
  - `FillBus { Names }` follows `{prefix}{n+1}` (`D0` → `D1`…, `DB4` → `DB5`…), ignoring case, and stops at the
    first missing number;
  - both refuse when the first line is not set;
  - a bus survives saving and reopening.
- [X] T071 [US5] Implement the bus-line rules of `SetDecoderChannel` and `FillBus` in `crates/host/src/channels.rs`
  and `crates/host/src/command.rs`, `CatalogueEntry::buses` in `crates/host/src/decoders.rs`, and make T070 pass.
- [X] T072 [US5] Draw bus roles in the decoder block of `crates/app/src/app.rs`:
  - one picker per chosen line plus one for the next line, up to `max`;
  - a remove button on the last line;
  - "fill with following" and "fill by names" once the first line is set.
- [X] T073 [US5] Add the `iced_test` test of quickstart scenario 4 in `crates/app`, with the test bus decoder of
  `la_decoders::testing`.
- [X] T074 [P] [US5] Add the bus strings in all six languages.

**Checkpoint**: quickstart scenario 4 passes.

## Phase 10: Polish & Cross-Cutting Concerns

- [X] T075 [P] Update `docs/decoder-api.md` to 2.0 (contracts/decoder-api-2.0.md), with the new rule of the
  decoder version (research R17) in the descriptor table and in "Adding a decoder" of `CONTRIBUTING.md`:
  - new sections for channel references, buses, reading every kind of channel, chunks limited by sources, and
    publishing virtual channels;
  - overlays;
  - the versioning paragraph.
- [X] T076 [P] Update `docs/host-api.md` to 4.0 (contracts/host-api-4.0.md):
  - state, queries, commands, frame plan;
  - the `DECO`/`DANN` versions, `VLAN`, dropping old decoder sections, clearing names, refusing unreadable files;
  - saved results as a cache: the version rule of `DANN` blocks and `session.results_outdated` (research R17);
  - the Compatibility paragraph.
- [X] T077 [P] Write `docs/decoders/pcf8574.md` (what it reads, options, edges, lane, generator, limits), following
  the other files in `docs/decoders/`.
- [X] T078 [P] Update `docs/user-guide.md`:
  - virtual channels, and showing them;
  - the picker and pick mode, the constants, buses;
  - the expander;
  - the name rules;
  - that files saved before this version open without their decoders, which must be added again.
- [X] T079 Release notes are generated from the merged changes (024), and the maintainer edits them on the release
  page. Put a "Breaking" paragraph in the PR description of this feature, ready to paste: the decoders of sessions and
  temporary tab files saved by earlier versions are not carried over and must be added again; the captures, views and
  markers open as before (research R12).
- [X] T080 Update `roadmap.md`: mark 027 as merged once it is merged, and leave a note for 029–031 that
  `MAX_INSTANCES` / `MAX_STACK_DEPTH` must be revisited for the longer chains.
- [X] T081 Check every new message key in the six languages with the localization tests of `crates/i18n` (no missing
  key, plurals where counts appear).
- [X] T082 Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test --workspace` locally (`--exclude la-app` plus the la-app binary tests on Windows) and on Cubie through
  the pre-push hook. Run `cargo bench -p la-storage --bench viewport` and compare with the baseline (SC-004).
- [X] T083 Run quickstart scenarios 1–3 by hand on Windows and on Debian, and record the results in
  `specs/027-virtual-channels/quickstart.md`.
- [X] T084 Write `crates/decoders/tests/version_guard.rs` (FR-039, research R17): a table of `(decoder id, version,
  fingerprint)` for every built-in decoder (i2c, spi, uart, modbus, pcf8574), where the fingerprint is a stable hash
  (FNV-1a, not `DefaultHasher`) of the descriptor's interface and of the canonical `DANN` encoding of the decoder's
  results over fixed inputs (its generator for a few seeds), so it is the same on every platform and toolchain. The
  test fails with "raise the version of `{id}` and update the table" when the fingerprint differs and the version
  does not, and with "update the table" when the version differs. Check by hand that changing one annotation (its
  message key or a value) of the UART decoder makes it fail, then revert.

## Dependencies & Execution Order

### Phase dependencies

- **Setup (Phase 1)**: none.
- **Foundational (Phase 2)**: after Setup; blocks every story.
  - Inside it, the order is: storage (T004–T008), then references (T009–T015), then reader (T016–T017), then sink
    (T018–T019), then passes (T020–T023), then persistence (T024–T027), then host (T028–T030).
- **US1 (Phase 3)**: after Phase 2. This is the MVP.
- **US2 (Phase 4)** and **US6 (Phase 5)**: after US1, since both need the expander to exercise them. They are
  independent of each other and can run in parallel.
- **US3 (Phase 6)**: after US1 (it replaces US1's plain chooser). Its pick mode needs the lanes of US2 for virtual
  lanes only; channel lanes work without them.
- **US4 (Phase 7)**: after Phase 2 (the reader already supports constants). Its host test needs `channel_choices`
  (T038).
- **US7 (Phase 8)**: after US1 (it needs the decoder).
- **US5 (Phase 9)**: after Phase 2 and US3 (bus lines use the picker).
- **Polish (Phase 10)**: after the stories it documents.

### Within each story

Tests are written first and fail. Then come types and storage, then logic, then host, then UI, then strings.

## Parallel Example: User Story 1

```text
Together, after Phase 2:
  T032 [US1] PCF8574 tests over hand-built items   (crates/decoders/tests/pcf8574.rs)
  T036 [US1] SPI-through-expander test             (crates/decoders/tests/spi_through_expander.rs)
  T040 [US1] message keys                          (resources/i18n/*)
Then T033 → T034 → T035 (decoder), T037 (runtime path), T038 → T039 (host list, app chooser).
```

## Parallel Example: after US1

```text
Developer A: US2 (T041–T048) show virtual lanes
Developer B: US6 (T049–T057) consistency and sessions
Developer C: US7 (T066–T069) generator
```

## Implementation Strategy

### MVP first (US1)

1. Phase 1 and Phase 2: the framework on API 2.0 / 4.0, with every existing test green.
2. Phase 3: the expander, and SPI on its pins through the plain chooser.
3. **Stop and validate**: SC-001, and quickstart scenario 1, steps 1–5.

### Incremental delivery

1. Add US2: see the pins.
2. Add US6: integrity, sessions, names.
3. Add US3: the picker.
4. Add US4: constants.
5. Add US7: the generator.
6. Add US5: buses.
7. Do the polish.

Each step keeps the workspace green and can be merged on its own. The decoder API and host API majors land with
Phase 2, in the first merge.
