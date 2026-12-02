---

description: "Task list for the Modbus RTU decoder and generator"
---

# Tasks: Modbus RTU Decoder and Generator

**Input**: Design documents from `/specs/021-modbus-rtu-decoder/`

**Prerequisites**: plan.md, spec.md, research.md (R1–R17), data-model.md, contracts/descriptor.md, contracts/messages.md,
quickstart.md

**Tests**: Included. Constitution III and IX require tests first; each test task comes before the code that satisfies
it and must fail first.

**Organization**: grouped by user story. Phase 2 is the framework work every story needs (two item inputs, the merge,
persistence, the stacked generator hook, CRC, items, the descriptor). US1 is the MVP. The generator (US3) comes after
the options (US2) because it needs them; planted errors come with the errors (US4).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US6

All paths are relative to the repository root. The decoder crate is `crates/decoders`. On Windows the running
application blocks linking: use `--exclude la-app` and `cargo test -p la-app --bin logic-analyzer`.

## Phase 1: Setup

- [X] T001 Create the module skeleton: `crates/decoders/src/decoders/modbus/mod.rs` (id `ID = "modbus"`, item kind `ITEM = "modbus"`), `crc.rs`, `functions.rs`, `framing.rs`, `pairing.rs`, `items.rs`, `text.rs` (each with a module doc comment only), and `pub mod modbus;` in `crates/decoders/src/decoders/mod.rs`
- [X] T002 [P] Create `crates/decoders/src/generators/modbus.rs` (module doc only) and `pub mod modbus;` in `crates/decoders/src/generators/mod.rs`
- [X] T003 [P] Create the test files as empty modules with their doc comments: `crates/decoders/tests/modbus.rs`, `modbus_crc.rs`, `modbus_functions.rs`, `modbus_framing.rs`, `modbus_pairing.rs`, `modbus_errors.rs`, `modbus_chunking.rs`, `modbus_round_trip.rs`, `modbus_options.rs`, `modbus_stacking.rs`, `input_merge.rs`, `setup_inputs.rs`, `deco_inputs.rs`, and the helper module `crates/decoders/tests/common/modbus.rs` (with `pub mod modbus;` in `common/mod.rs`)

## Phase 2: Foundational (blocks all stories)

**Purpose**: the framework can express, validate, merge, run and save a decoder with two item inputs; CRC, items and
the descriptor exist. Existing decoders behave exactly as before (SC-006).

### Descriptor and setup

- [X] T004 Write failing tests in `crates/decoders/tests/descriptors.rs`: a descriptor with `Input::ItemRoles { kind, roles }` validates; refused: a `kind` that is not an identifier, no roles, more than four, a repeated or malformed role; the decoder API version constant is `1.4`
- [X] T005 Add `Input::ItemRoles { kind: &'static str, roles: &'static [&'static str] }` to `crates/decoders/src/descriptor.rs` with its validation (R1), raise `DECODER_API_VERSION` to 1.4 in `crates/decoders/src/lib.rs`, and update the `Version:` line of `docs/decoder-api.md` (the test `decoder_api_doc.rs` compares them); fix every `match` on `Input` the compiler reports
- [X] T006 Write failing tests in `crates/decoders/tests/setup_inputs.rs` (R2): an `ItemRoles` setup with `inputs` validates; refused with the right code and a detail naming `inputs.<role>`: an unknown role, a missing instance, an instance whose decoder does not produce the kind, itself, a cycle, a chain over four deep (counted along the longest branch, also through a second input), `source` other than `Capture`; a complete setup without any input is refused, a partial one is not; the same instance in both roles is accepted; single-source decoders still refuse `inputs`
- [X] T007 Add `Setup::inputs: BTreeMap<String, InstanceId>` and `Setup::below()` to `crates/decoders/src/setup.rs`, validate as T006 says (extend `validate_source`, `height_above` and the chain walk to every input); give `Setup::new` an empty map; make every struct literal and clone site compile
- [X] T008 Make `crates/decoders/src/stack.rs` (`stack_order`, `dependants`) use `Setup::below()`; add tests to `crates/decoders/tests/stacking.rs` that the old chains give the old order and dependants, and that a setup with two inputs is ordered after both and is a dependant of both

### Merged input and passes

- [X] T009 [P] Write failing tests in `crates/decoders/tests/input_merge.rs` (R3): a single stream through `ItemInput` gives exactly what `ItemStream::read` gives (items, `covered`, `ended`) for many chunk sizes; two streams merge by `(end, start, role)`; the watermark is the lower of the two and a stream that has ended is unbounded; nothing is released past the lowest watermark; `ended` is `Some(complete)` only when both ended and `complete` only if both were; `from` names the role of each item; growth in pieces gives the same sequence as one read
- [X] T010 Implement `ItemInput` and `InputRead` in `crates/decoders/src/stack.rs`; add `from: Vec<u8>` and `sample_rate_hz: u64` to `ItemChunk` in `crates/decoders/src/input.rs`; update every `ItemChunk` constructor (tests, `crates/decoders/src/testing.rs`)
- [X] T011 Change `run_item_pass` in `crates/decoders/src/run/job.rs` to read an `ItemInput` and fill `from` and `sample_rate_hz` (from its snapshot), and `JobSpec::input` to `inputs: Vec<(u8, ItemStream)>` in `crates/decoders/src/run/worker.rs`; keep the single-input behaviour byte for byte; fix `crates/decoders/src/testing.rs` and the callers in `crates/host/src/decoders.rs` so the workspace compiles and all existing stacking tests pass unchanged

### Persistence

- [X] T012 [P] Write failing tests in `crates/decoders/tests/deco_inputs.rs` (R4): a payload with no item inputs is written as version 1 and is byte-identical to what the previous code wrote (compare with a fixture produced by the old encoder); an instance with inputs round trips in a version 2 payload with flag bit 1 and its roles in ascending order; a version 3 payload is `Rejection::Newer`; invalid: an input that is not an earlier record, a repeated role, an unknown role, a count of 0 or above 4, a chain over four, flag bit 1 in a version 1 payload, bytes remaining; an unknown decoder's raw record is written back unchanged inside a version 2 payload
- [X] T013 Implement version 2 in `crates/decoders/src/persist/deco.rs` (flag bit 1, the inputs block after the flags byte, reading accepts 1 and 2, writing picks the version, `Parsed.setup.inputs` filled, the chain-depth check over every input); update `contracts/deco-section.md` of feature 007 only if the repository keeps a copy of it outside `specs/007-*` (otherwise note the change in `docs/decoder-api.md`, T060)

### Stacked generators

- [X] T014 Write failing tests in `crates/decoders/tests/composite.rs`: `Registry::register_stacked_generator(id, make)`; for a setup of that decoder `make` is called with the setup and all setups; the registry's `claims` returns the stacked claim and drops the claims of other generators that cover any channel it covers; with no stacked decoder the claims are as before
- [X] T015 Implement `register_stacked_generator` and the give-way rule in `crates/decoders/src/registry.rs`
- [X] T016 Make the frame renderer of the UART generator public in `crates/decoders/src/generators/uart.rs`: `Framer { settings, rate }` with `frame_samples(&self, edge_offset, value) -> u64` and `level(&self, value, offset) -> bool` (R15), and rewrite the slot generator on it; the existing `uart_round_trip.rs` and all other UART tests must pass unchanged; add a unit test of `Framer` against the independent builder of `tests/common/uart.rs`

### Protocol basics

- [X] T017 [P] Write failing tests in `crates/decoders/tests/modbus_crc.rs`: the CRC-16/MODBUS of the published frames (`11 03 00 6B 00 03` → `76 87`; `11 03 06 AE 41 56 52 43 40` → `49 AD`; `01 04 02 FF FF` → `B8 80`), of the empty slice (0xFFFF), the check value of the string `123456789` (0x4B37), and that appending the CRC low byte first makes the CRC of the whole 0
- [X] T018 Implement `crates/decoders/src/decoders/modbus/crc.rs` (R16, table at compile time)
- [X] T019 Implement `crates/decoders/src/decoders/modbus/items.rs` per the data model: the tag, direction and flag constants, `Event { tag, direction, flags, slave, function, data }`, `Event::item(start, end)` (the `error` flag set for the red flags) and `Event::from_item(&Item)` returning `None` for another kind, a damaged payload or a payload too short or long
- [X] T020 [P] Write the descriptor tests in `crates/decoders/tests/modbus_options.rs`: the descriptor validates and is registered; `input` is `ItemRoles { kind: "uart", roles: ["tx", "rx"] }`; no signals; outputs `["modbus"]`; one lane row, hexagon outline, generator true; options `silence_us` (0..=1,000,000, 0), `check` (true), `registers` (`hex`, `dec`; `hex`); out-of-range and wrong-kind values are refused naming `options.<id>`
- [X] T021 Write the descriptor in `crates/decoders/src/decoders/modbus/mod.rs` (R1, R8) with `create` returning a decoder that does nothing yet, and register the decoder (not yet its generator) in `crates/decoders/src/registry.rs`; update the tests that count the built-in decoders (`crates/host/tests/decoder_commands.rs`, `crates/app/src/app.rs`: 4 → 5)
- [X] T022 [P] Add the keys `decoder-modbus-name`, `-description`, `-input-tx`, `-input-rx`, `-needs-input`, `-option-silence-us`, `-option-check`, `-option-registers`, `-choice-registers-hex`, `-choice-registers-dec` to `resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl` (after the `decoder-uart-*` block, with a comment line each); the i18n parity and resource tests must pass

**Checkpoint**: a setup with two item inputs validates, is ordered, merges, runs and is saved; CRC, items and the descriptor exist; nothing that existed changed.

## Phase 3: User Story 1 - Read a request and its answer (P1) 🎯 MVP

**Goal**: with two UART decoders chosen as TX and RX, messages are cut, checked, classified, paired and drawn.

**Independent Test**: the published request and answer on two inputs decode into two messages with the right fields, spans and texts.

### Tests for US1 (write first, must fail)

- [X] T023 [P] [US1] Write the independent builder `crates/decoders/tests/common/modbus.rs`: a `Wire` that makes UART items (kind `uart`, the layout of `decoders::uart::items`) for a list of bytes at a character time and a gap, with its own arithmetic and no use of the UART decoder, a helper that runs the Modbus decoder over one or two item inputs (through `ItemInput` and `run_item_pass`) with given options and sample rate, and the constructors of the expected annotations and items
- [X] T024 [P] [US1] Write failing tests in `crates/decoders/tests/modbus.rs`: the request `11 03 00 6B 00 03 76 87` on `tx` and the answer `11 03 06 AE 41 56 52 43 40 49 AD` on `rx` give two blocks, each from the start of its first byte to the end of its last, a request and a response with slave 17, function 3, no flags, texts `17: Read Holding Registers, 3 from 107` and `17: 3 registers: 0xAE41 0x5652 0x4340` (and the shorter forms), related colours; with only `tx` given and both messages on it, the same two messages and directions; with the same stream for both roles, no message twice
- [X] T025 [P] [US1] Write failing tests in `crates/decoders/tests/modbus_framing.rs`: bytes closer than the silence are one message and bytes further apart are two; the automatic silence is `3.5 · char` below 19200 baud and 1750 µs above (frame spans of 11 bits at 9600, 19200, 38400 and 115200 baud, sample rates that divide and do not); a message that ends because the watermark passed `last_end + silence + char` is released without a later item; the same result for every chunk size and for growth in pieces; at most 256 bytes are kept and the rest starts a new message
- [X] T026 [P] [US1] Write failing tests in `crates/decoders/tests/modbus_pairing.rs`: two-input direction by role; single-input classification (response when the slave and the function, or the function with the top bit, fit the open request; otherwise a request); a request closes the open one; a broadcast is never open; order of the output does not depend on which input delivered first (swap the delivery order of the two streams, same results)

### Implementation for US1

- [X] T027 [US1] Implement `crates/decoders/src/decoders/modbus/framing.rs`: the per-input builder of R7 (frames in, finished messages out, the silence rule with `silence_us` honoured, the 256-byte cap, break and incomplete handling of R9), all arithmetic checked and in integers (`(7 · char) / 2`)
- [X] T028 [US1] Implement `crates/decoders/src/decoders/modbus/pairing.rs`: the open request, the direction rules for one and two inputs, the `pending` queue and its release order of R11, request/response matching, `MISMATCH`
- [X] T029 [US1] Implement `crates/decoders/src/decoders/modbus/functions.rs` as far as US1 needs: the names of all functions of the data model and the reading of function 3 (request: address, quantity; response: count and registers), `None` for the rest; and `crates/decoders/src/decoders/modbus/text.rs`: the three forms of the text, the colours (request blue, response green, exception orange, incomplete grey, red for errors), the argument formatting (`value`, `second`, `third`)
- [X] T030 [US1] Implement `Run` for the decoder in `crates/decoders/src/decoders/modbus/mod.rs`: `process_items` (take the frames, feed the builders, release, classify, annotate and emit the item), `final_through` (R11), `finish`; one lane row of `Whole` hexagon blocks; make T024 to T026 pass
- [X] T031 [P] [US1] Add the message keys of function names and the forms for the messages US1 shows (`ann-modbus-req-3*`, `ann-modbus-rsp-3*`, `ann-modbus-fn-other*`) to `resources/i18n/en/ui.ftl`, and the same keys translated to `de`, `fr`, `es`, `ja`, `uk`; make the resource test format them with the fixed argument names (extend its fixture if it needs a fourth name)

### Host and panel for US1

- [X] T032 [US1] Write the failing host test `crates/host/tests/decoder_modbus.rs`: a session file with two UART lines (hand-made, 19200 baud, even parity) is opened; two UART decoders and a Modbus decoder are added; `SetDecoderInput` for `tx` and `rx` makes it run; the lane shows the two messages as one-row hexagon blocks; an input that is not a UART decoder is refused naming `inputs.tx`; with no input the decoder is not ready and does not run; clearing `rx` gives the same messages from one line
- [X] T033 [US1] Implement in `crates/host`: `Command::SetDecoderInput { id, role, source }` (`crates/host/src/shell.rs`, validated like `StackDecoder`); the catalogue entry lists the roles of an `ItemRoles` decoder; `start_pass` waits for the streams of all inputs, passes them as `inputs` (the same instance for two roles once), and restarts when any of them restarts; `restart_decoders`, the removal guard and `decoder_sessions.rs` (usable record) use `Setup::below()` and the descriptor instead of `Source::Instance`; make T032 pass
- [X] T034 [US1] Show the inputs in the panel `crates/app/src/app.rs`: for a decoder with roles, one chooser per role (the label key `decoder-modbus-input-<role>`, a "none" entry and the instances that validate, as `decoder_sources` does for the source), the line `decoder-modbus-needs-input` when none is chosen; a message `DecoderInputPicked(id, role, choice)`; an app test that picking an input sends `SetDecoderInput`

**Checkpoint**: US1 works end to end on hand-made captures and in the application; MVP.

## Phase 4: User Story 2 - Choose what to read (P1)

**Goal**: the settings and the swapped sides behave as described.

**Independent Test**: the same capture decoded with the sides swapped, a silence setting and the check off gives the expected differences.

- [X] T035 [P] [US2] Write failing tests in `crates/decoders/tests/modbus_options.rs`: swapping the inputs reads requests as responses and marks them `MISMATCH`; `silence_us` replaces the automatic silence (a value that splits a message and one that joins two); `check` off leaves a wrong check value without the error flag or the mark and shows the check as found; the options reach the decoder from the setup; the register display option is read (its effect is tested in US5)
- [X] T036 [US2] Implement the options in `crates/decoders/src/decoders/modbus/mod.rs` and `framing.rs` (silence conversion from microseconds with the sample rate rounded up, `check`, `registers` stored for the text) and make T035 pass
- [X] T037 [US2] Extend `crates/host/tests/decoder_modbus.rs`: a change of an option, of an input, or of a UART decoder below runs the Modbus decoder again with the old results flagged outdated until the new ones arrive; removing a UART decoder asks first and takes the Modbus decoder with it; saving the session and opening it restores the inputs and the options (and an old version 1 file still opens); a UART decoder that is changed to another kind of source or removed leaves the Modbus decoder incomplete, not failed

## Phase 5: User Story 3 - Test the decoder against generated traffic (P1)

**Goal**: with the virtual device, UART decoders under a Modbus decoder carry valid conversations that decode back exactly.

**Independent Test**: a capture made by the generator decodes into the items `expected()` returns.

- [X] T038 [P] [US3] Write failing tests in `crates/decoders/tests/modbus_round_trip.rs`: for at least a thousand seeds over a grid (1200, 9600, 19200, 115200 baud, a rate that divides and one that does not; none/even/odd parity; 1 and 2 stop bits; two inputs and one; the functions 1 to 6, 15, 16, 22, 23, 43; exceptions), build the setups (two UART decoders and a Modbus decoder), make the signal with the stacked claim, decode it with the UART decoders and the Modbus decoder through the real stack helpers, and compare the Modbus items and annotations with `expected()`; the bytes the UART decoders read equal the bytes generated; the signal is the same for any way of asking for it and follows the seed; only the claimed channels carry it; the UART claims give way
- [X] T039 [US3] Implement `crates/decoders/src/generators/modbus.rs` (R14, R15): `Params::from_setups`, the slot function (a pure function of seed and slot index choosing slave, function, address, quantity, values, exception, pause), the request and the answer built with the CRC, rendered with `Framer` on the TX line and the RX line (or one line), `source`, `claim(setup, setups)`, `expected`, `slot_length`; register it with `register_stacked_generator` in `crates/decoders/src/registry.rs`; make T038 pass
- [X] T040 [US3] Add to `crates/host/tests/decoder_modbus.rs`: a virtual capture with two UART decoders and a Modbus decoder decodes to the traffic that was generated (the same seed twice gives the same result, another seed another); the channels of the UART decoders carry the Modbus traffic and not their own random bursts; with one input the one channel carries both directions; the signal is labelled simulated as for the other generators

## Phase 6: User Story 4 - See the errors (P2)

**Goal**: faults are reported where they occur and the decoding goes on.

**Independent Test**: hand-built streams with each fault give the expected marks and the messages around them.

- [X] T041 [P] [US4] Write failing tests in `crates/decoders/tests/modbus_errors.rs`: a wrong check value (red block, the mark at the check bytes with the found and expected values, the messages after it read); a message of three bytes (too short, with its bytes); more than 256 bytes (too long, the rest a new message); a byte with a parity or framing error (line error naming it); a UART break or an incomplete frame ends the message and the next one starts after it; a capture or a gap that ends a message (incomplete, grey, no error); an exception response (orange, the code in words, no error flag); a response that does not fit; a request with no answer (the mark at `request_end + silence`, the unanswered item, decided at the next message, at the one-second wait or at the end); a broadcast request without a mark; a response from slave 0 (error); slave above 247 (reserved, no error); a frame that is not 8 bits wide (`NOT_BYTES`, reported once); random item streams (a million items, random spans, gaps, flags, breaks) never panic and never produce items that go backwards
- [X] T042 [US4] Implement the error handling in `framing.rs`, `pairing.rs`, `functions.rs` (exception names) and `text.rs`: the flags of the data model, the marks, the wait of one second of capture time through the sample rate, the exception texts; make T041 pass
- [X] T043 [P] [US4] Add the error and exception keys of `contracts/messages.md` (`ann-modbus-error-*`, `-short*`, `-long`, `-exception*`, `-exception-code-*`, `-incomplete`, `-broadcast`) to `en` and the other five languages
- [X] T044 [US4] Add the planted errors to `crates/decoders/src/generators/modbus.rs` (options `errors` and `error_rate` read from `Setup::generator`: a flipped check bit in the request or the answer, an answer cut short with a cut whose check does not match by accident, no answer, an exception answer) with `expected_errors`, and extend `crates/decoders/tests/modbus_round_trip.rs`: each planted error is reported once at its place and nothing else is, and a capture without planted errors has none; the generator option appears in the panel as for the other decoders (check `crates/app` shows it for any decoder with `generator: true`)

## Phase 7: User Story 5 - Read the data (P2)

**Goal**: the common functions are read, in request and answer, as the protocol defines them.

**Independent Test**: each function's published example reads to the values of the specification.

- [X] T045 [P] [US5] Write failing tests in `crates/decoders/tests/modbus_functions.rs`: for the functions 1, 2, 3, 4, 5, 6, 15, 16, 22, 23 and 43, the request and the response of the examples of the Modbus application protocol guide (read coils 19 to 37, read discrete inputs 197 to 218, read holding registers, read input registers, write single coil, write single register, write multiple coils, write multiple registers, mask write, read/write registers, read device identification) give the keys and the numeric arguments the data model fixes; coil and input bits are shown from the first address of the request when the request is known and as bytes otherwise; the register display `dec` gives decimal values and `hex` `0x` values; a layout the function breaks (a count that does not match the bytes) sets `BAD_LAYOUT` without panicking; an unknown function is `Function 0xNN` with its bytes and no error; every list of values is cut at eight with an ellipsis
- [X] T046 [US5] Implement the readings of all functions in `crates/decoders/src/decoders/modbus/functions.rs` (R12) and the use of the `registers` option in `text.rs`; make T045 pass
- [X] T047 [P] [US5] Add the keys `ann-modbus-req-<f>*` and `ann-modbus-rsp-<f>*` for the functions 1, 2, 4, 5, 6, 15, 16, 22, 23, 43 to `en` and the other five languages (function 3 exists from US1); the resource and parity tests pass

## Phase 8: User Story 6 - Build on the result (P3)

**Goal**: the items are what a stacked decoder needs.

**Independent Test**: a test-only decoder stacked on the Modbus decoder receives the items in order with their values and spans.

- [X] T048 [P] [US6] Write failing tests in `crates/decoders/tests/modbus_stacking.rs`: a test-only decoder (as `testing.rs` makes them) stacked on a Modbus decoder over two UART decoders receives, in order, the messages and the unanswered requests with direction, slave, function, data, flags and spans, and nothing else; the ends never go back (the watermark of a stack depends on it); `Event::from_item` refuses another kind, a short payload and a payload over 258 bytes; a chain UART → Modbus → test decoder is three deep and a fourth level is refused at depth five
- [X] T049 [US6] Make T048 pass (the item layout is T019; fix what the test finds in `process_items` and `final_through`)

## Phase 9: Polish & cross-cutting

- [X] T050 [P] Write `crates/decoders/tests/modbus_chunking.rs`: the result is identical for every chunk size, for growth in pieces that cut inside messages, and for either order of delivery of the two inputs (SC-005), over generated captures and hand-made ones
- [X] T051 [P] Add the decode benchmark `crates/decoders/benches/decode_modbus.rs` (a generated stream of UART items for a dense conversation, as `decode_uart.rs` is made, fed through `ItemInput` and `run_item_pass`), register it in `crates/decoders/Cargo.toml`, and record its baseline in `crates/decoders/benches/baseline.json` with `-- --write-baseline`
- [X] T052 [P] Check the Decoders panel with the Modbus decoder (the two input choosers and the option labels in German and Japanese, the width of the number input for `silence_us`) with a test or a screenshot and shorten a label if it is clipped
- [X] T053 [P] Add a section "Decoding Modbus RTU" to `docs/user-guide.md` after the UART one (the inputs and the single-line case, the lane, the colours, the texts and the forms, the settings, the errors, the generator and its options, what the decoder does not do) and update `docs/decoder-api.md`: version 1.4, item roles, the merged input and `ItemChunk`, `register_stacked_generator` and the give-way rule, the `DECO` version 2
- [X] T054 [P] Update `roadmap.md`: add the row `021 | 021-modbus-rtu-decoder | ...` and renumber the "021+" row to "022+"
- [ ] T055 Run the manual scenario of `specs/021-modbus-rtu-decoder/quickstart.md` on Windows and on Debian 13 and write the result into the pull request (needs a person at the screen)
- [X] T056 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --exclude la-app --no-fail-fast`, `cargo test -p la-app --bin logic-analyzer` and the benches against the baselines; fix anything found; check that the session fixtures written by the previous release still open

## Dependencies & Execution Order

- Phase 1 first. Phase 2 blocks everything: T004 → T005; T006 → T007 → T008; T009 → T010 → T011 (needs T007 for `below()` in the host); T012 → T013 (needs T007); T014 → T015; T016 alone; T017 → T018; T019 after T001; T020 → T021 (needs T005); T022 any time.
- US1 (T023 to T034) needs Phase 2; its tests T023 to T026 can be written in parallel; T027 → T028 → T030 (T029 before T030); the host part T032 → T033 → T034 needs T030.
- US2 needs US1; US3 needs US2 (options) and T015, T016, T018; US4 needs US1 (and extends the generator after US3 for T044); US5 needs US1; US6 needs US1 and US4 (the unanswered item).
- `frame`-like shared files: `framing.rs` is edited by T027, T036, T042; `pairing.rs` by T028, T042; `functions.rs` by T029, T042, T046; `text.rs` by T029, T042, T046; `mod.rs` of the decoder by T021, T030, T036: do those in order, not in parallel. `generators/modbus.rs` by T039 and T044. `ui.ftl` of each language by T022, T031, T043, T047: one task at a time.

```text
Setup:     T001 -> T002 || T003
Framework: T004..T008 | T009..T011 | T012..T013 | T014..T015 | T016 | T017..T019 | T020..T022
US1:       T023 || T024 || T025 || T026 -> T027 -> T028 -> T029 -> T030 -> T031 -> T032 -> T033 -> T034
US2:       T035 -> T036 -> T037
US3:       T038 -> T039 -> T040
US4:       T041 -> T042 -> T043 -> T044
US5:       T045 -> T046 -> T047
US6:       T048 -> T049
Polish:    T050 || T051 || T052 || T053 || T054 -> T055 -> T056
```

## Implementation Strategy

1. **MVP**: Phases 1 and 2, then US1: two UART decoders, a Modbus decoder, requests and answers read and drawn, in the application. Stop and check it by hand.
2. Add US2 (options), US3 (the generator, which makes everything else testable without hardware), then US4 and US5 in either order, then US6.
3. Every phase leaves the workspace green: the framework tasks keep all existing tests passing before any Modbus code uses them (SC-006), and the session fixtures of earlier versions are opened in T056.
