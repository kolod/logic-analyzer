# Implementation Plan: Logic expressions

**Branch**: `030-logic-expressions` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/030-logic-expressions/spec.md`

## Summary

A **Logic expressions** decoder computes channels from channels by formulas in a VHDL subset (logic operators,
slices compared with constants, `when … else`), one output per formula. The outputs are virtual channels: other
decoders read them, and they show as lanes as soon as they exist. Inputs the formulas name are added and filled from
the channels of the same names; the user can change them. A text with errors is refused with every error and its
place, so the last valid outputs stay. A generator drives the free inputs with random levels.

The technical approach (details in [research.md](research.md)):

1. **One decoder `logic`** that publishes channels through the sink of 027 (R1).
2. **Decoder API 2.2**: text options (R2), channels decided by the setup with remapping by name in the host (R3), a
   check of texts by the decoder (R4), free input roles `{name}.{line}` (R7).
3. **A hand-written parser** of the subset, with every issue and its place (R5), and an evaluation compiled to steps
   over three-valued bits, run at the input edges (R6).
4. **Inputs filled by names** with the matching of 029 (R8).
5. **A generator** on the free physical lines (R9).
6. **The block in the shell**: a text editor, Apply, Ctrl+Enter, leaving the field, the issues, the inputs (R10).
7. **Host API 5.3**, `DECO` 5 (R11).

## Technical Context

**Language/Version**: Rust, stable; MSRV 1.85 as recorded in the workspace. No `let` chains outside `la-app`.

**Primary Dependencies**: no new crate. Crates involved:
- `la-decoders`: descriptor 2.2, text values, the decoder (parser, compiler, run), its generator, `DECO` 5;
- `la-host`: text refusals with issues, free inputs (filling, renaming, removing), the remapping of readers, lanes and
  bus lines by name, the lanes of new outputs;
- `la-app`: the formula editor, Apply, Ctrl+Enter, leaving the field, the issues, the input list;
- `la-i18n` resources.

**Storage**: `DECO` version 5, written only when a record holds a text value
([contracts/api-changes.md](contracts/api-changes.md)). `VLAN` and the other sections do not change.

**Testing**: `cargo test`:
- parser and lexer tests for every rule and issue ([contracts/language.md](contracts/language.md));
- the evaluation against a reference interpreter written separately in the tests, on synthetic captures with gaps and
  virtual inputs not known (SC-001);
- host tests of applying, refusing, filling, renaming, removing, the remapping and its notice, the lanes;
- `DECO` 5 round trips, older versions still written, hostile text values;
- generator round trips; `descriptors.rs` for the 2.2 rules; `version_guard` for `logic`;
- `iced_test` of the editor.

**Target Platform**: Windows 10/11 (x86_64) and Debian 13 (x86_64, aarch64). No platform-specific code.

**Project Type**: desktop-app (UI-independent core crates + UI shell).

**Performance Goals**: per input edge at most twice the I2C decoder per edge (SC-004), measured by a new bench
`decode_logic` with 16 formulas over 16 input lines.

**Constraints**:
- no panic on any input, the text included; checked arithmetic, no indexing on external data; the parser bounded in
  depth (parentheses at most 64 deep) and in issues (200);
- 32 outputs, 96 input lines, 32 lines in one input, 16 000 bytes of text, names of 16 bytes (R12);
- the limits of instances (8) and of depth (4) are kept.

**Scale/Scope**:
- 1 decoder with a parser and a compiler, 1 generator;
- 2 minor contract versions (decoder API 2.2, host API 5.3) and `DECO` 5;
- about 30 message keys in six languages (the decoder, the editor, 16 issues, a notice).

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**:
  - the parser and the run are bounded and never panic; a text is checked before it is applied, and a refused text
    changes nothing;
  - `DECO` 5 is validated before use; a text that does not pass keeps the record raw, never fails the file; older
    versions are still written when they suffice.
- [x] **II. Hardware**: not affected; the decoder reads channels of any device.
- [x] **III. Test-First**: the language, evaluation and host tests are written before their code; the reference
  interpreter is independent of the compiler.
- [x] **IV. Architecture**:
  - the decoder parses and checks its text and publishes its channels; the host applies, remaps and fills; the shell
    edits and shows;
  - decoder API 2.2 and host API 5.3 are documented in `docs/decoder-api.md` and `docs/host-api.md` in the same merge.
- [x] **V. Simplicity**: no new crate; a small parser for a small language; no memory (clarified); text options and
  free inputs are general, not special cases of this decoder.
- [x] **VI. Observability**: the issues name their place; the host logs that a text was refused and how many issues,
  never the text.
- [x] **VII. Localization**: every issue, label and notice in six languages; the keywords of the language stay those of
  VHDL in every language (an assumption of the spec).
- [x] **VIII. Rendering**: outputs are virtual channels drawn by the existing lanes; nothing new per sample.
- [x] **IX. Decoding**: stackable through its channels; tests with recorded and synthetic signals, gaps and not-known
  levels included; no annotation of its own is needed (FR-017).
- [x] **X. Export**: the outputs are channels; export of channels is not changed by this feature.
- [x] **XI. Virtual device**: a generator on the free inputs, reproducible from the seed; the round trip is the
  outputs against a reference evaluation (clarified Q3); no error to plant, a formula has no invalid output.
- [x] **XII. Original design & third-party code**: the grammar follows the public VHDL standard; no code from VHDL
  tools.
- [x] **Platforms**: no OS-specific code.

**Post-design re-check**: all gates pass. The spec was amended where the design settled it: FR-017 (no lane mark,
since a text with errors is never applied), FR-010 and an edge case (an output may share a name with a channel of the
capture, R13).

## Project Structure

### Documentation (this feature)

```text
specs/030-logic-expressions/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R14
├── data-model.md        # Phase 1: types and their rules
├── quickstart.md        # Phase 1: validation scenarios
├── contracts/
│   ├── language.md      # the grammar, types, values and issues
│   ├── logic-decoder.md # the descriptor, the run, the host behaviour, the generator
│   └── api-changes.md   # decoder API 2.2, host API 5.3, DECO 5
├── checklists/
│   └── requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/decoders/
├── src/descriptor.rs           # OptionKind::Text, TextIssue, FreeInputs, check_text, channels_of, free_inputs; rules
├── src/setup.rs                # Value::Text; validation of text values and free input roles
├── src/input.rs                # free inputs read as buses `{name}.`
├── src/run/                    # the channel count from channels_of
├── src/persist/deco.rs         # DECO 5: the Text tag; writes 4 or 3 when they suffice
├── src/decoders/logic/         # NEW: mod.rs (descriptor), lexer.rs, parser.rs, compile.rs (steps), run.rs (the pass)
├── src/generators/logic.rs     # NEW: random walks on the free lines
├── src/registry.rs             # registers logic and its generator last; checks the 2.2 rules
├── benches/decode_logic.rs     # NEW
└── tests/logic_language.rs, logic.rs, logic_round_trip.rs, persist_v5.rs   # NEW
    tests/descriptors.rs, version_guard.rs                                  # 2.2 rules, logic

crates/host/
├── src/decoders.rs             # text refusals with issues; channels_of; the remapping; lanes of new outputs
├── src/free_inputs.rs          # NEW: filling by names, RenameDecoderInput, RemoveDecoderInput
├── src/recognise.rs            # matching reused for free inputs
├── src/lib.rs                  # HOST_API_VERSION 5.3
└── tests/logic.rs              # NEW

crates/app/
└── src/app.rs, src/formula_editor.rs (NEW)   # the editor, Apply, Ctrl+Enter, leaving the field, issues, inputs

resources/i18n/{en,de,fr,es,ja,uk}/   # the decoder, the editor, the issues, the notice
docs/decoder-api.md (2.2), docs/host-api.md (5.3), docs/decoders/logic.md, docs/user-guide.md (Logic expressions)
```

**Structure Decision**: the existing layout. The decoder lives in its own module like Parallel; the free inputs are
one new host module. No new crate.

## Complexity Tracking

| Choice | Why Needed | Simpler Alternative Rejected Because |
|---|---|---|
| Channels decided by the setup, remapped by name | the number and names of the outputs are the user's (FR-001, FR-012) | references by name would break `DECO`, `VLAN` and decoder API 2.0; a fixed set of 32 channels would show 32 names the user did not write |
| Free input roles `{name}.{line}` | the inputs are named by the formulas (clarified Q2) | a new setup field for inputs adds a second path through validation, sessions and tabs |
| A parser of our own | precise, translated issues with places (FR-010), no dependency | a parser crate gives its own messages and adds a dependency |
| `DECO` 5 | a text value must be saved (FR-018) | an encoding of text in integer options is unreadable and fragile |
