# Implementation Plan: Parallel bus decoder

**Branch**: `029-parallel-bus-decoder` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/029-parallel-bus-decoder/spec.md`

## Summary

A **Parallel** decoder reads any parallel bus over channels, physical or virtual: data, address (separate or latched
on ALE), strobes and control lines. It makes one cycle per sampling edge, with direction, space, address and data. It
reports the lines that change on the edge that samples them, and strobes of two directions active together. Presets
fill the lines and their levels for the common buses, and channels named like the lines are assigned when the decoder
is added. One `parallel` item per cycle feeds the decoders above (031). A generator makes every preset on the virtual
device, a backpack through the expander included.

The technical approach (details in [research.md](research.md)):

1. **One decoder `parallel`**: buses `d` and `a`, seven strobes and five control lines, all through decoder API 2.0
   roles (R1). Each strobe has a level option and an edge option (R2).
2. **Presets and names in the descriptor (decoder API 2.1)**, applied by the host when the decoder is added and when
   the preset option changes (R3, R4).
3. **How each role was assigned** in `Setup::filled`, kept in `DECO` 4. Version 3 is still written when nothing was
   filled, so such files open in older builds (R5).
4. **Cycles from strobe edges, levels by indexed lookup**: the cost of a cycle is bounded by the lines, not by their
   toggles (R6). The same-sample check is the same on physical and virtual lines (R13).
5. **The `parallel` item**: 16 bytes, under a contract (R8).
6. **A generator per preset**; for the backpack it hands the pin states to the expander's generator (R10).
7. **Host API 5.2**, additive (R12).

## Technical Context

**Language/Version**: Rust, stable; MSRV 1.85 as recorded in the workspace. No `let` chains outside `la-app`.

**Primary Dependencies**: no new crate. Crates involved:
- `la-decoders`: descriptor 2.1, the decoder, its generator, `DECO` 4, the test reader;
- `la-host`: recognition by names, presets, `filled`, the picker mark;
- `la-app`: the "found by its name" mark in the picker (a note on the row, drawn by 029: 027 had kept the flag only), the preset in the options;
- `la-i18n` resources.

**Storage**: `DECO` version 4, written only when a role was filled ([contracts/api-changes.md](contracts/api-changes.md)).
`DANN` stores `parallel` items like any other.

**Testing**: `cargo test`:
- unit tests of `normalise` and of the matching;
- host tests of the presets and of `filled` through every way of assigning a role;
- `DECO` 4 round trips, version 3 output, hostile payloads;
- decoder tests over recorded signals built by an independent bus model (as for UART in 020), for each rule (CS, ALE, no strobe, gaps, not-known lines, unstable, overlap);
- round trips of the generator for every preset, the backpack through I2C and the expander;
- the item layout against its contract;
- `descriptors.rs` checks the 2.1 rules for every built-in decoder; `version_guard` the descriptor of `parallel`;
- `iced_test`: the preset choice fills the picker and marks it.

**Target Platform**: Windows 10/11 (x86_64) and Debian 13 (x86_64, aarch64). No platform-specific code.

**Project Type**: desktop-app (UI-independent core crates + UI shell).

**Performance Goals**: per edge at most 1.5 times the I2C decoder (SC-004), measured by a new bench `decode_parallel`
with a 16-line data and 16-line address bus; a cycle costs O(lines × log N).

**Constraints**:
- no panic on any input; checked arithmetic, no indexing on external data;
- 76 channels at most per instance (under 96), 32 bits of data and of address;
- the limits of instances (8) and of depth (4) are kept (R11).

**Scale/Scope**:
- 1 decoder, 1 generator, 1 test reader;
- 2 minor contract versions (decoder API 2.1, host API 5.2) and `DECO` 4;
- about 60 message keys in six languages (roles, options, choices, presets, annotations).

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**:
  - the decoder runs isolated like every decoder; a fault ends its pass, never the application;
  - `DECO` 4 is validated before use; a bad filled block drops the section's record as for any bad record, never the
    file; version 3 stays readable and is still written when it suffices.
- [x] **II. Hardware**: not affected; the decoder reads channels of any device.
- [x] **III. Test-First**: the decoder tests, round trips and `DECO` 4 tests are written before their code.
- [x] **IV. Architecture**:
  - the decoder declares roles, names and presets; the host matches names and applies presets; the app draws;
  - decoder API 2.1 and host API 5.2 are documented in `docs/decoder-api.md` and `docs/host-api.md` in the same merge.
- [x] **V. Simplicity**:
  - no new crate; presets are option values plus names, no scripting;
  - no width check and no glitch filter (clarified out of scope).
- [x] **VI. Observability**: errors are annotations at their place; the host logs which roles a preset filled
  (role names only).
- [x] **VII. Localization**: every label, choice, preset and annotation word in six languages; values (`0x5A`) and
  line names are not translated.
- [x] **VIII. Rendering**: the lane uses the existing block drawing with hexagons and activity; nothing new is drawn
  per sample.
- [x] **IX. Decoding**:
  - stackable: `parallel` items under a contract;
  - annotations in the lane and on the strobe channel;
  - tests with recorded signals from an independent bus model, malformed and truncated input included.
- [x] **X. Export**: `parallel` annotations are exported like any others.
- [x] **XI. Virtual device**: a generator for every preset; the backpack is generated through I2C and the expander;
  round trips for each; errors can be planted.
- [x] **XII. Original design & third-party code**: no code from sigrok's parallel decoder; bus behaviour from public
  datasheets.
- [x] **Platforms**: no OS-specific code.

**Post-design re-check**: all gates pass. No change to the spec was needed.

## Project Structure

### Documentation (this feature)

```text
specs/029-parallel-bus-decoder/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R14
├── data-model.md        # Phase 1: types and their rules
├── quickstart.md        # Phase 1: validation scenarios
├── contracts/
│   ├── parallel-decoder.md
│   ├── parallel-items.md
│   └── api-changes.md   # decoder API 2.1, host API 5.2, DECO 4
├── checklists/
│   └── requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/decoders/
├── src/descriptor.rs           # Signal::names, Bus::names, Preset, presets, preset_option; rules
├── src/setup.rs                # Setup::filled
├── src/persist/deco.rs         # DECO 4: flag bit 2 and the filled block; writes 3 when it suffices
├── src/decoders/parallel/      # NEW: mod.rs (descriptor, options, presets), cycle.rs (the pass), text.rs (lane text)
├── src/generators/parallel.rs  # NEW: cycles per preset; the pin source for the expander
├── src/generators/pcf8574.rs   # an optional pin source in place of its pattern
├── src/testing.rs              # parallel_reader: a test decoder that reads `parallel` items
├── src/registry.rs             # registers parallel; checks the 2.1 rules
├── benches/decode_parallel.rs  # NEW
└── tests/parallel.rs, parallel_items.rs, parallel_round_trip.rs, persist_v4.rs   # NEW
    tests/descriptors.rs, version_guard.rs                                        # 2.1 rules, parallel

crates/host/
├── src/recognise.rs            # NEW: normalise, fill_by_names
├── src/decoders.rs             # AddDecoder fills by names; SetDecoderOption applies the preset; assignments clear `filled`
├── src/channels.rs             # ChannelChoice::recognised from `filled`
├── src/lib.rs                  # HOST_API_VERSION 5.2
└── tests/recognise.rs, presets.rs                                                # NEW

crates/app/
└── src/app.rs                  # nothing new to draw beyond the mark; iced_test of the preset

resources/i18n/{en,de,fr,es,ja,uk}/   # decoder, roles, options, presets, annotations
docs/decoder-api.md (2.1), docs/host-api.md (5.2), docs/decoders/parallel.md, docs/user-guide.md (Parallel)
```

**Structure Decision**: the existing layout. The decoder lives in its own module like I2C and the expander; the
recognition of names is one new host module. No new crate.

## Complexity Tracking

| Choice | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| `DECO` 4 for `filled` | the next preset must know which roles the user chose (clarification Q3, SC-005) | not saving it makes every role "by hand" after a reopen, so a preset change would stop working there |
| A pin source in the expander's generator | the backpack preset must be generated through I2C (Principle XI) | no generator for the backpack would leave story 3 without a round trip |
| 18 options | each strobe has its own level and edge (FR-002) | merged options read badly in the generic panel; presets set them, so the user rarely touches them |
