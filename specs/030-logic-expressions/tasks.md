---

description: "Task list for the Logic expressions decoder"
---

# Tasks: Logic expressions

**Input**: Design documents from `/specs/030-logic-expressions/`

**Prerequisites**:
- plan.md, spec.md (FR-001 to FR-021, FR-003a, FR-003b, FR-017a), research.md (R1–R14), data-model.md, quickstart.md;
- contracts/language.md, contracts/logic-decoder.md, contracts/api-changes.md.

**Tests**: included. Constitution III requires tests first: each test task comes before the code that satisfies it,
and must fail first.

**Organization**: grouped by user story.
- **Phase 2** is what every story needs: decoder API 2.2 (text options, channels from the setup, text checks, free
  inputs), `DECO` 5, and the descriptor of `logic`.
- **US1 is the MVP**: one formula with slices, `when … else` and the logic operators, its inputs filled by names, its
  output as a lane and a channel Parallel can read.
- **Order of the later stories**: US2 (errors; P1). Then the P2 stories: US3 (several outputs, remapping), US4 (inputs
  by hand). Then the P3 stories: US5 (not-known levels and gaps), US6 (generator).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US6, as in spec.md

All paths are relative to the repository root.
- **Linking on Windows**: a running application blocks linking. Use `--exclude la-app` and
  `cargo test -p la-app --bin logic-analyzer`.
- **MSRV**: it is 1.85. No `if let … &&` chains outside `la-app`.
- **Edit scripts**: Python edit scripts must use `read_bytes`/`write_bytes`. The files have LF line endings.
- **Clippy**: no `arithmetic_side_effects` or `indexing_slicing` outside tests; use checked or saturating operations
  and `.get()`. The parser works on `char_indices`, never on byte indexes of the text.

## Phase 1: Setup

- [X] T001 Create the module skeletons with module doc comments only:
  - `crates/decoders/src/decoders/logic/mod.rs`, `lexer.rs`, `parser.rs`, `compile.rs`, `run.rs` (`pub mod logic;` in
    `crates/decoders/src/decoders/mod.rs`);
  - `crates/decoders/src/generators/logic.rs` (`pub mod logic;` in `crates/decoders/src/generators/mod.rs`);
  - `crates/host/src/free_inputs.rs` (`pub mod free_inputs;` in `crates/host/src/lib.rs`);
  - `crates/app/src/formula_editor.rs` (`mod formula_editor;` in `crates/app/src/main.rs`).
- [X] T002 [P] Create the test files as empty modules with doc comments:
  - `crates/decoders/tests/logic_language.rs`, `logic.rs`, `logic_round_trip.rs`, `persist_v5.rs`;
  - `crates/decoders/tests/common/logic_reference.rs`: the reference interpreter of the formulas, written from
    contracts/language.md without using the decoder's parser or compiler (it is filled in T013);
  - `crates/host/tests/logic.rs`.

## Phase 2: Foundational (blocks all stories)

**Purpose**: the API that lets a decoder hold a text, check it, publish channels named by its setup and read inputs
with free names; the session format that saves the text; the descriptor of `logic`.

### Decoder API 2.2 (R2, R3, R4, R7, R11)

- [X] T003 [P] Extend `crates/decoders/tests/descriptors.rs`:
  - every built-in descriptor and every fixture of `testing.rs` passes the 2.2 rules of data-model.md;
  - hand-made descriptors that break each rule are refused by `Registry::register`: `channels_of` with a non-empty
    `virtual_channels`, `free_inputs` with signals or buses, a `Text` option with `max_bytes` 0 or above 65 536.
- [X] T004 Add to `crates/decoders/src/descriptor.rs`: `OptionKind::Text { max_bytes, multiline }`, `TextIssue`,
  `FreeInputs { max_lines, accepts }`, `Descriptor::check_text`, `Descriptor::channels_of`,
  `Descriptor::free_inputs`, and `Descriptor::published(&self, &Setup) -> Vec<String>` (from `channels_of`, else the
  names of `virtual_channels`), with doc comments. Give every existing descriptor `None`. Add the rules to
  `Descriptor::validate`. T003 passes.
- [X] T005 [P] Tests in `crates/decoders/src/setup.rs` (unit) for `Value::Text`: sanitised, refused above
  `max_bytes`, a control character refused (LF and TAB allowed when `multiline`), `check_text` called by validation
  and a text with issues refused with `decoder.text_invalid`; free input roles: `{name}.{line}` accepted when
  `accepts(name)`, a gap in the lines of one name refused with `decoder.bus_size`, more than `max_lines` refused;
  `ChannelRef::Virtual` checked against `published` of the other instance.
- [X] T006 Add `Value::Text` to `crates/decoders/src/setup.rs` and its validation, free input roles in
  `validate_channels` and `validate_buses`, and `published` for virtual channels (also in
  `crates/decoders/src/setup.rs:248` and `crates/host/src/sessions.rs`). T005 passes.
- [X] T007 Make the framework take the published channels from `Descriptor::published`:
  `Sink::set_virtual_channels` in `crates/decoders/src/run/job.rs`, the channel sources in `crates/host/src/decoders.rs`
  (`channel_output`, `virtual_channels`, `InstanceView::channels`), the picker in `crates/host/src/channels.rs`, the
  names in `crates/host/src/recognise.rs`. Existing tests stay green.
- [X] T008 [P] Free inputs in the reader, `crates/decoders/src/input.rs`: a free input `{name}.` is read as a bus with
  that prefix (`bus_len`, `line_level`, `Levels::line_around`), with unit tests.

### `DECO` 5 (R11)

- [X] T009 [P] Write `crates/decoders/tests/persist_v5.rs`:
  - a setup with a text round-trips byte for byte; the writer writes 5 only when a record has a text value, else 4 or
    3 as before;
  - version 5 with no record that needs it is `Invalid`; 6 is `Rejection::Newer`;
  - hostile text values (over 16 000 bytes, invalid UTF-8, control characters, a length past the end) give `Invalid`,
    never a panic;
  - a text that `check_text` refuses keeps the record raw with `decoder.options_skipped`.
- [X] T010 Implement `DECO` 5 in `crates/decoders/src/persist/deco.rs`: the value tag 3, its validation, the version
  choice. T009 passes.

### The descriptor of `logic` (R1)

- [X] T011 Write `crates/decoders/src/decoders/logic/mod.rs`: the descriptor of contracts/logic-decoder.md (option
  `formulas`, `free_inputs`, `channels_of`, `check_text` calling the parser of T016, which returns nothing until
  then), `create`; register it in `crates/decoders/src/registry.rs`; add its fingerprint to
  `crates/decoders/tests/version_guard.rs`.
- [X] T012 [P] Document decoder API 2.2 in `docs/decoder-api.md`: text options, `check_text` and `TextIssue`,
  `channels_of` and the remapping by name, free inputs; the version line.

**Checkpoint**: the workspace builds and every existing test passes; `logic` is registered and does nothing yet.

## Phase 3: User Story 1 - Make the chip select of a display on a processor bus (Priority: P1) 🎯 MVP

**Goal**: one formula with slices, `when … else` and the logic operators; its inputs filled by names; its output a
channel shown as a lane, read by Parallel.

**Independent Test**: quickstart scenario 1 on a synthetic capture: `CS_LCD` equals the reference interpreter at every
sample, and Parallel with `CS_LCD` as CS makes cycles only there.

### Tests for User Story 1

- [X] T013 [P] [US1] Fill `crates/decoders/tests/common/logic_reference.rs`: a direct interpreter of the language over
  levels given per sample (`fn eval(text, levels_at) -> Vec<Option<bool>>`), written from contracts/language.md.
- [X] T014 [P] [US1] Write the valid-text tests of `crates/decoders/tests/logic_language.rs`: every operator, the
  precedence of `not`, comparisons `=` and `/=` of slices with `"…"`, `b"…"` and `x"…"` (underscores included),
  of bits with `'0'` and `'1'`, `when … else` chained, comments, case ignored, the outputs in order of the text, the
  inputs with their widths.
- [X] T015 [P] [US1] Write the evaluation tests of `crates/decoders/tests/logic.rs`: on synthetic captures of
  100 000 samples with random inputs, every output equals the reference at every sample; each output edge lies on an
  input edge; inputs changing in one sample give no glitch; a formula with no input is a constant with no edge.

### Implementation for User Story 1

- [X] T016 [US1] Write `crates/decoders/src/decoders/logic/lexer.rs` (tokens of contracts/language.md, with line and
  column) and `parser.rs` (the grammar to a syntax tree with places; issues come in US2, a first error ends the parse
  for now). T014 passes for the parse.
- [X] T017 [US1] Write `crates/decoders/src/decoders/logic/compile.rs`: the syntax tree to `Program` (data-model.md),
  the steps over `Tri`, the dependants of each input line; `channels_of` returns the output names.
- [X] T018 [US1] Write `crates/decoders/src/decoders/logic/run.rs`: the pass of contracts/logic-decoder.md over the
  merged edges of the input lines with `Levels` (029), `set_level` at each change of an output; give the `logic` case
  of `crates/decoders/tests/version_guard.rs` a formula, empty its `NOT_RUN_YET` and update the fingerprint. T015
  passes.
- [X] T019 [P] [US1] Write the host tests of applying in `crates/host/tests/logic.rs`: `SetDecoderOption` with a valid
  text sets it and starts a pass; the inputs it names are added and filled by names (`A` from `A0` … `A15` or a bus
  `A` of 028, `E` from `E`), marked in `filled`; the outputs are offered in the pickers of other decoders in order; a
  lane is shown for each new output; Parallel with `logic_1.CS_LCD` as CS makes cycles only where it is high; a
  chain I2C → expander → `logic` → Parallel counts four levels, and a fifth instance on top is refused with
  `decoder.stack_too_deep` (FR-020).
- [X] T020 [US1] Implement in `crates/host/src/decoders.rs` and `crates/host/src/free_inputs.rs`: applying a text
  option, filling the new inputs by names with `recognise` (R8), the lanes of new outputs (R10). T019 passes.
- [X] T021 [US1] Write `crates/app/src/formula_editor.rs` and its use in the block of a `logic` instance in
  `crates/app/src/app.rs`: a `text_editor` of the draft, **Apply**, Ctrl+Enter through `key_binding`, the inputs with
  their pickers (read only for now), and an `iced_test` that typing and Ctrl+Enter applies the text.
- [X] T022 [US1] Add the message keys of the decoder and the editor (`decoder-logic-name`, `decoder-logic-description`,
  `decoder-logic-option-formulas`, `logic-apply`, `logic-inputs`) in the six languages under `resources/i18n/`.

**Checkpoint**: User Story 1 works on its own.

## Phase 4: User Story 2 - See at once what is wrong in a formula (Priority: P1)

**Goal**: every issue of contracts/language.md with its place, in six languages; a text with issues is refused and
changes nothing; the draft mark; leaving the field applies.

**Independent Test**: quickstart scenario 2.

- [X] T023 [P] [US2] Write the issue tests of `crates/decoders/tests/logic_language.rs`: one text per issue key of
  contracts/language.md with its line, column and length; several issues in one text, found in one pass after
  resynchronising at `;`; the 200 limit and `logic-error-more`; nesting over 64; 16 000 bytes; random texts and
  random bytes never panic (a property test over 10 000 inputs).
- [X] T024 [US2] Give the lexer and the parser every issue and the resynchronisation; check the types (widths, bits,
  slices) in `compile.rs`; `check_text` returns them all. T023 passes.
- [X] T025 [P] [US2] Write the refusal tests of `crates/host/tests/logic.rs`: a text with issues is refused with
  `decoder.text_invalid`, `DecoderRefusal::issues` holds them localised with their places, the setup, the outputs and
  the readers do not change; a valid text after it clears the refusal.
- [X] T026 [US2] Implement the refusal in `crates/host/src/decoders.rs`: `DecoderRefusal::issues`, `TextIssueView`,
  the localisation of the keys; log the count of issues, never the text. T025 passes.
- [X] T027 [US2] In `crates/app/src/formula_editor.rs`: the issues under the field (`line:column  message`), the mark
  "changes not applied" while the draft differs from the setup, and applying when the editor loses the focus (a mouse
  press outside it or another widget focused, R10); `iced_test` for each. If the loss of focus cannot be caught
  reliably in iced 0.14, keep Apply and Ctrl+Enter only, record the deviation in research.md R10 and in spec.md
  FR-002, and tell the owner.
- [X] T028 [US2] Add the 17 issue keys, `logic-not-applied` and `error-decoder-text-invalid` in the six languages.

**Checkpoint**: Stories 1 and 2 work.

## Phase 5: User Story 3 - Write the glue logic of a whole board (Priority: P2)

**Goal**: many outputs in one decoder, outputs used by later ones, and readers remapped by name when the outputs
change.

**Independent Test**: twelve formulas give twelve outputs equal to the reference; renaming one makes its reader lose
it with one notice; the hidden lane of another stays hidden.

- [X] T029 [P] [US3] Extend `crates/decoders/tests/logic.rs` and `logic_language.rs`: twelve outputs, outputs read by
  later ones, `logic-error-order` for a use before or in its own assignment, `logic-error-twice`,
  `logic-error-input-output`, 32 outputs accepted and 33 refused.
- [X] T030 [US3] Outputs read by later formulas in `compile.rs` and `run.rs` (evaluated in order, the dependants
  through outputs). T029 passes.
- [X] T031 [P] [US3] Write the remapping tests of `crates/host/tests/logic.rs`: a reader of an output keeps it when
  outputs are added or reordered; a `VLAN` lane and a bus line of 028 keep theirs; a renamed or removed output is
  cleared from readers (incomplete), its lane and bus line removed, and one `notice-outputs-removed` names the
  readers; a lane the user hid stays hidden; the remapping happens on `SetDecoderOption`, `ConfigureDecoder` and
  copying decoders to another tab.
- [X] T032 [US3] Implement the remapping by name in `crates/host/src/decoders.rs` (and the presentation for `VLAN`
  lanes and bus lines), with the notice and its key in the six languages. T031 passes.
- [X] T032a [P] [US3] Write the session test of `crates/host/tests/logic.rs`: save a session with formulas, inputs
  (some filled by names, some by hand), a hidden output lane and a Parallel reading an output; close and open it;
  the setup (formulas, inputs, `filled`), the lanes and the reader are the same, and the reader decodes the same
  cycles (SC-005, FR-018).

**Checkpoint**: Stories 1 to 3 work.

## Phase 6: User Story 4 - Choose the inputs and their names (Priority: P2)

**Goal**: inputs chosen by hand stay so; an input with no channel is to be chosen; inputs renamed and removed.

**Independent Test**: quickstart scenario 1 with `E` chosen by hand and kept after applying again; an input renamed
in the block and in the formulas at once.

- [X] T033 [P] [US4] Write the input tests of `crates/host/tests/logic.rs`: a channel chosen by hand keeps its choice
  when the formulas are applied again; an input with no matching channel is added with none and the instance is
  incomplete; an input no formula names keeps its channels; `RenameDecoderInput` renames the roles and the names in
  the formulas in one change, and is refused for a name in use; `RemoveDecoderInput` is refused with
  `decoder.input_in_use` while a formula names the input; `logic-error-index` for an index beyond an input that has
  channels; `FillBus` and `AssignBus` on a free input; an input added in the block with no channel and named by no
  formula is not kept in the setup (it has no role), and once a channel is chosen for it, it is kept and saved.
- [X] T034 [US4] Implement `RenameDecoderInput` and `RemoveDecoderInput` in `crates/host/src/free_inputs.rs` (the
  renaming by the token places of the parser), the width of an input from its channels in `check_text`. T033 passes.
- [X] T035 [US4] In `crates/app/src/formula_editor.rs`: an **Add input** field (a name, checked as a VHDL name),
  each input with its pickers (one per line, the fill buttons
  of 027, a bus of 028), a rename field and a bin; the "to be chosen" note; `iced_test`; the keys in six languages.

**Checkpoint**: Stories 1 to 4 work.

## Phase 7: User Story 5 - Know where an output is not known (Priority: P3)

**Goal**: three-valued outputs at gaps and before the first state of a virtual input.

**Independent Test**: the acceptance scenarios of story 5 against the reference.

- [X] T036 [P] [US5] Extend `crates/decoders/tests/logic.rs`: `'0' and U`, `'1' or U`, `xor` with `U`, comparisons with
  an unknown bit and a differing known bit, `when` with an unknown condition and equal branches; a gap of the capture;
  an input on a virtual channel before its first state; a capture that ends one sample after an input edge, and one
  whose last sample is in a gap (constitution IX: truncated input); all against the reference.
- [X] T037 [US5] Make `run.rs` handle gaps (every dependent output unknown from the gap's start, evaluated again after
  it) and not-known lines. T036 passes.

**Checkpoint**: Stories 1 to 5 work.

## Phase 8: User Story 6 - Try it on the virtual device (Priority: P3)

**Goal**: random levels on the free inputs; the outputs equal the reference.

**Independent Test**: quickstart scenario 1 on the virtual device; two captures with one seed are equal.

- [X] T038 [P] [US6] Write `crates/decoders/tests/logic_round_trip.rs`: the generator claims only physical inputs no
  other claim takes (a Parallel on the same lines keeps its cycles); a virtual input or a constant is not driven; the
  same seed gives the same signals; the decoded outputs equal the reference on the generated inputs, for 100 seeds.
- [X] T039 [US6] Write `crates/decoders/src/generators/logic.rs` (the random walks of contracts/logic-decoder.md) and
  register it after every other generator in `crates/decoders/src/registry.rs`; the `logic` case of
  `crates/decoders/tests/version_guard.rs` then takes its signals from it instead of `sample.clocked_bits`. T038
  passes.

**Checkpoint**: every story works.

## Phase 9: Polish & Cross-Cutting Concerns

- [ ] T040 [P] Write `crates/decoders/benches/decode_logic.rs` (16 formulas over 16 input lines against the I2C
  decoder at the same edge count) and its `[[bench]]` entry; record the result in research.md R6 and the baseline.
- [ ] T041 [P] Write `docs/decoders/logic.md`: the language, the inputs and their names, the outputs, the issues, the
  generator, the limits.
- [ ] T042 [P] Update `docs/host-api.md` to 5.3 (the commands, the refusal with issues, the remapping, `DECO` 5) and
  set `HOST_API_VERSION` to `"5.3"` in `crates/host/src/lib.rs`.
- [ ] T043 [P] Add a Logic expressions section to `docs/user-guide.md`: writing formulas, Apply, the issues, the
  inputs, the outputs as lanes and in pickers, the generator.
- [ ] T044 Check every new key in the six languages with the localization tests of `crates/i18n`, and that every key
  written as a plain string in the decoder exists.
- [ ] T045 Run the whole check:
  - `cargo fmt --all --check`;
  - `cargo clippy --workspace --all-targets -- -D warnings`;
  - `cargo +1.85 check --workspace --exclude la-app --all-targets --all-features`;
  - `cargo test --workspace --exclude la-app` and `cargo test -p la-app --bin logic-analyzer`;
  - Debian through the pre-push hook.
- [ ] T046 Run quickstart scenarios 1–3 by hand on Windows and on Debian, and record the results in
  `specs/030-logic-expressions/quickstart.md`, with the time of scenario 1, steps 3 to 8 (SC-002).
- [ ] T047 After the merge, mark 030 as merged in `roadmap.md`.

---

## Dependencies & Execution Order

### Phase dependencies

- **Setup (Phase 1)**: no dependencies.
- **Foundational (Phase 2)** depends on Setup and blocks every story. Within it: T003 → T004; T005 → T006 (after
  T004); T007 after T006; T009 → T010 (after T006); T011 after T004 and T007.
- **US1 (Phase 3)** depends on Phase 2. It is the MVP.
- **US2 (Phase 4)** depends on US1 (the parser and the host path of applying).
- **US3 (Phase 5)** depends on US1; its remapping is independent of US2.
- **US4 (Phase 6)** depends on US1 and US2 (the refusal of a rename).
- **US5 (Phase 7)** depends on US1.
- **US6 (Phase 8)** depends on US1.
- **Polish** comes after every story.

### Within each story

The tests are written first and fail first. Decoder code comes before host code, host before app, and the message
keys come with the code that uses them.

## Parallel Example: Phase 2

```text
T003 descriptor rules tests   T005 setup tests   T008 free inputs in the reader   T009 DECO 5 tests   T012 decoder-api.md
```

## Parallel Example: User Story 1

```text
T013 reference interpreter   T014 valid-text tests   T015 evaluation tests   T019 host tests of applying
```

## Implementation Strategy

### MVP first (US1)

1. Setup and Foundational.
2. US1: the parser of valid texts, the compiler, the pass, applying in the host, the editor.
3. Stop and validate: quickstart scenario 1 on a hand-made capture.

### Incremental delivery

1. **US2**: the issues and the refusal.
2. **US3**: many outputs and the remapping by name.
3. **US4**: inputs by hand, renamed and removed.
4. **US5**: not-known levels and gaps.
5. **US6**: the generator.
6. **Polish**.

Each step leaves the workspace green, and is committed after the user's approval.
