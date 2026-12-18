# Implementation Plan: Virtual channels and the I2C port expander

**Branch**: `027-virtual-channels` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/027-virtual-channels/spec.md`

## Summary

A decoder can publish **virtual channels**: levels it derives from what it decodes, which every other decoder reads
through the same `SignalReader` as recorded channels, and which the signal view can draw as lanes. The first decoder
that publishes them is the **I2C port expander** (PCF8574/PCF8574A, pins P0 to P7) on top of the I2C decoder.

The technical approach (details in [research.md](research.md)):

1. **Storage** (`la-storage`): a growable set of *derived channels* built from the same indexed transition blocks as a
   recorded channel. Readers get immutable `Arc` snapshots with the same queries (`level_at`, `transitions`,
   `viewport`), so the rendering bound of Principle VIII holds by construction. It adds not-known ranges and a
   watermark (R1, R2).
2. **Channel references** (`la-decoders`, decoder API **2.0**): `ChannelRef = Physical(index) | Constant(level) |
   Virtual { instance, channel }` replaces `u8` in setups and overlay targets. It adds:
   - the descriptor fields `virtual_channels` and `buses`;
   - `Sink::set_level` / `set_unknown`;
   - `Edge::line` and the bus calls of `SignalReader`;
   - chunks limited by the watermarks of the source instances (R3, R4, R6, R7).
3. **Dependencies** (`la-decoders`, `la-host`): virtual references count as dependencies, for order, restart, depth and
   cycles. Deleting a source unassigns the roles that read it. One writer per source instance serves every reader
   (R8).
4. **The PCF8574 decoder and its stacked generator** (`la-decoders`), over the I2C items of 008. The I2C generator's
   frame drawing is factored into `I2cFramer` (R9, R10).
5. **Sessions**:
   - `DECO` 3 (references, bus lines as ordinary roles, ordinals) and `DANN` 2 (overlay targets, decoder versions)
     are the only decoder versions read. Older decoder sections are dropped and the rest of the file opens without
     decoders, so no capture is lost.
   - A new `VLAN` section keeps the shown virtual lanes.
   - Repeated channel names (or names with a dot) in a file are cleared with a warning (R12, R13).
   - Saved results are a cache: `DANN` 2 stores each decoder's version, and results are used only when that decoder
     and every decoder below it have the same version; a test guards that every change of a decoder's results raises
     its version (R17).
6. **Host API 4.0** (`la-host`):
   - the channel picker's list, computed in the core;
   - pick mode and bus filling;
   - showing a virtual channel under its decoder's lane;
   - name rules;
   - copying to another tab (R14, R15, R16).
7. **UI** (`la-app`):
   - a channel picker built on `iced_aw::DropDown` (grouped, filtered, with swatches);
   - the decoder menu with the virtual channels;
   - pick mode in the signal view;
   - virtual lanes drawn by the existing signal canvas (R14, R15).

## Technical Context

**Language/Version**: Rust, stable; MSRV 1.85 as recorded in the workspace; no new language features.

**Primary Dependencies**: no new crate. The feature `drop_down` of `iced_aw` 0.14.1 is enabled; that crate is already
a dependency of `la-app`, and the feature adds no crate. Existing crates involved:
- `la-storage`: derived channels;
- `la-decoders`: framework, PCF8574, generator, persistence;
- `la-host`: runtime, presentation, frame plan, commands, sections;
- `la-app`: picker, menu, pick mode, virtual lanes;
- `la-i18n` resources.

**Storage**: session file sections:
- `DECO` v3, `DANN` v2, `VLAN` v1 (new);
- `VIEW` and `LAYT` unchanged in format, though `VIEW` names are now checked for duplicates.

Virtual channel levels are never saved; they are decoded again (contracts/deco-section-3.md).

**Testing**: `cargo test`:
- unit and property tests of derived channels: random append sequences against a naive model, viewport against
  brute force;
- reader tests over the three channel kinds and bus lines;
- pass tests with sources that grow, end, are cut and fail;
- persistence round trips and hostile payloads for `DECO` 3, `DANN` 2 and `VLAN`, including seeded random-input tests for
  `DECO` 3 and `VLAN`, in the style of `crates/session/tests/fuzz.rs`;
- PCF8574 on hand-built items, with every edge case of the spec;
- a 1 000-seed round trip of the generator;
- SPI through an expander compared with SPI on physical channels;
- host end-to-end tests (picker list, cycles, removal, copy to tab, old and invalid sessions);
- `iced_test` UI tests;
- the viewport benchmark extended with a derived channel.

**Target Platform**: Windows 10/11 (x86_64) and Debian 13 (x86_64, aarch64). No platform-specific code.

**Project Type**: desktop-app (UI-independent core crates + UI shell).

**Performance Goals**:
- a derived channel's viewport costs the same probes as a recorded one with the same transitions, within 10% of the
  frame time (SC-004);
- the PCF8574 decodes at a constant cost per I2C item;
- a reader on virtual channels adds O(log N) per chunk to find its window;
- one million expander states decode in the background, with no interface pause above 100 ms.

**Constraints**:
- no panic on any input;
- checked arithmetic, and no indexing on external data;
- derived transitions are charged to the decoder memory budget (8 bytes + block overhead each);
- at most 32 virtual channels per instance, 32 lines per bus, and 96 channels read per instance;
- `MAX_INSTANCES` (8) and `MAX_STACK_DEPTH` (4) are unchanged, and are enough for the chain I2C → expander → reader.
  029–031 revisit them.

**Scale/Scope**:
- 2 contract majors (decoder API 2.0, host API 4.0);
- 1 new decoder and generator;
- 3 section formats;
- 1 new widget;
- about 40 message keys in six languages;
- every built-in decoder touched mechanically (`u8` → `ChannelRef` in overlays).

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**:
  - every length, index and reference read from a file or a decoder is checked;
  - the `DECO` 3 / `VLAN` readers validate before they allocate, as the existing sections do;
  - a file that cannot be read changes nothing (the tab stays as it was) and never panics;
  - derived channels are separate from the capture, which no decoder can change;
  - a source that fails or is cut ends its readers `Cut`, never failed;
  - fault containment of 007 is unchanged.

  Decoder sections of the previous version are dropped, never the file (clarifications of 2026-12-15). The unsaved
  captures in the temporary tab files (026) of the previous version are therefore restored after the update, and only
  their decoders must be added again.
- [x] **II. Hardware**: not affected. No driver changes.
- [x] **III. Test-First**:
  - the storage, reader, pass, persistence and PCF8574 tests are written before their code (the tasks order them so);
  - property tests for derived channels, and random-input tests for the new sections;
  - every built-in decoder's existing tests stay green after the `ChannelRef` change;
  - fmt + clippy + test in CI.
- [x] **IV. Architecture**:
  - the logic is in `la-storage`, `la-decoders` and `la-host`. The picker list, cycle exclusion, name rules, bus
    filling and lane placement are host functions, and `la-app` only draws them.
  - The contract changes are documented and versioned (decoder API 2.0, host API 4.0) and implemented in the shell in
    the same merge.
  - Decoding stays in background workers, and stays cancellable.
  - Derived channel memory is bounded by the decoder budget.
- [x] **V. Simplicity**:
  - no new crate;
  - one storage structure is reused rather than a second index;
  - no general expression engine (that is 030);
  - buses are declared now with one test decoder because the setup, persistence and UI must carry them before 029.
    This is a requirement of the spec (FR-026 to FR-029), not speculation.
- [x] **VI. Observability**:
  - the new error codes are localized, and each says what failed and what to do (the name is taken; the source was
    removed; the decoders of an old file were not carried over);
  - passes log metadata only (instance, counts, positions), never levels.
- [x] **VII. Localization**:
  - every new string has keys in en, de, fr, es, ja and uk;
  - identifiers (`pcf8574_1.P0`) are not translated, and group titles are;
  - the bit strings are not locale-formatted;
  - long German labels fit the picker, which wraps the identifier under the name.
- [x] **VIII. Rendering**:
  - virtual lanes use the same blocks, rank index and viewport code, with not-known ranges checked by binary search
    (O(log R) per column boundary, shared cursor);
  - the existing viewport benchmark gains a derived-channel case with a recorded baseline.
- [x] **IX. Decoding**:
  - faults of the expander are contained like any decoder;
  - overlays on virtual channels stay indexed per lane (they use the same store);
  - the PCF8574 is tested with malformed and truncated I2C streams (NAKs, cut transactions, gaps, other addresses).
- [x] **X. Export**: not affected. Decoded log export (009) does not exist yet. The PCF8574 produces annotations that
  the future export will read like any other, and exporting virtual channels as signals is out of scope.
- [x] **XI. Virtual device**: the PCF8574 has a seeded stacked generator with a 1 000-seed round trip (SC-007).
  Simulated captures keep their existing labelling.
- [x] **XII. Original design & third-party code**:
  - no code is reused;
  - the PCF8574 behaviour comes from the public datasheets (NXP, TI), read for timing only;
  - no Saleae design, names or visuals: the picker and menu follow this application's own panel style.
- [x] **Platforms**: no OS-specific code. Device access instructions are untouched.

**Post-design re-check**: all gates still pass. `/speckit-analyze` found that refusing whole old files would lose the
unsaved captures of the previous version's temporary tab files (Principle I). The design now drops only the old
decoder sections (R12).

## Project Structure

### Documentation (this feature)

```text
specs/027-virtual-channels/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R16
├── data-model.md        # Phase 1: types and their rules
├── quickstart.md        # Phase 1: validation scenarios
├── contracts/
│   ├── decoder-api-2.0.md
│   ├── host-api-4.0.md
│   ├── deco-section-3.md   # DECO v3 and DANN v2
│   ├── vlan-section.md
│   └── pcf8574-decoder.md  # decoder and generator
├── checklists/
│   └── requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/storage/
├── src/derived.rs              # NEW: DerivedChannels (writer), DerivedSnapshot (reader), not-known, watermark
├── src/query.rs                # viewport/level code moved into functions shared with derived.rs
├── src/channel.rs              # ChannelData gains an incremental append used by derived.rs
├── tests/derived.rs            # NEW: model-based and viewport tests
└── benches/viewport.rs         # + derived channel case, baseline.json updated

crates/decoders/
├── src/channel_ref.rs          # NEW: ChannelRef, identifiers' structure, validation helpers
├── src/descriptor.rs           # VirtualChannel, Bus, validation
├── src/setup.rs                # channels: ChannelRef (bus lines as roles), ordinal, below(), checks
├── src/input.rs                # SignalReader over ChannelSource (recorded/derived/constant), buses, Edge::line
├── src/model.rs                # Target::Channel(ChannelRef)
├── src/run/sink.rs             # set_level/set_unknown, overlays keyed by ChannelRef, budget
├── src/run/job.rs              # chunk end limited by source watermarks; Cut on a cut source
├── src/run/worker.rs           # JobSpec: channel sources in, DerivedChannels out; waiting on sources
├── src/stack.rs                # stack_order/dependants with virtual references
├── src/persist/deco.rs         # DECO v3 only
├── src/persist/dann.rs         # DANN v2 only
├── src/decoders/pcf8574/       # NEW: mod.rs (descriptor, run), text.rs
├── src/decoders/{i2c,spi,uart,modbus,clocked_bits}.rs  # Target/assignments through ChannelRef
├── src/generators/i2c.rs       # I2cFramer extracted (output unchanged)
├── src/generators/pcf8574.rs   # NEW: stacked generator, expected()
├── src/registry.rs             # pcf8574 + its stacked generator
├── src/testing.rs              # test decoder with a bus and one that publishes channels
└── tests/                      # setup_refs, reader_sources, derived_pass, persist_v3, pcf8574,
                                # pcf8574_roundtrip, spi_through_expander (all NEW)

crates/host/
├── src/decoders.rs             # channels map (writers per instance), start/restart with channel sources,
│                               # remove unassigns, channel_choices, ordinals
├── src/channels.rs             # NEW: identifiers, name rules, choices, bus filling
├── src/presentation.rs         # virtual_lanes
├── src/plan.rs                 # LaneSlot::Virtual, virtual lane plans, picking
├── src/vlan_section.rs         # NEW
├── src/command.rs, shell.rs    # new commands, pick state
├── src/sessions.rs, decoder_sessions.rs  # dropping old decoder sections, clearing names, VLAN, DECO/DANN versions
├── src/tabs.rs                 # copy with reference rewriting
└── tests/virtual_channels.rs, tests/virtual_sessions.rs  # NEW

crates/app/
├── Cargo.toml                  # iced_aw feature drop_down
├── src/channel_picker.rs       # NEW: the picker widget
├── src/app.rs                  # decoder block: pickers, bus rows, menu of virtual channels; pick mode
└── src/signal_view.rs          # virtual lanes, the mark, crosshair and highlight in pick mode

resources/i18n/{en,de,fr,es,ja,uk}/   # new keys (pcf8574, picker groups, menu, errors)
docs/decoder-api.md, docs/host-api.md, docs/decoders/pcf8574.md (NEW), docs/user-guide.md
```

**Structure Decision**: the existing workspace layout. The feature adds modules to four existing crates, and no new
crate.

## Complexity Tracking

| Choice | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| Decoder API and host API majors (2.0, 4.0) | an assignment can no longer be a channel number; overlays must target virtual channels | keeping `u8` and mapping virtual channels to numbers above the capture's channels would make numbers change meaning when instances are added or removed, and break FR-007 |
| Bus roles with no built-in user | FR-026 to FR-029 require them in this feature so that 029 and 030 only add decoders | deferring them would change `DECO` and the decoder API again in 029 |
