---

description: "Task list for the UART decoder and generator"
---

# Tasks: UART Decoder and Generator

**Input**: Design documents from `/specs/020-uart-decoder/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/descriptor.md, contracts/messages.md, quickstart.md

**Tests**: Included. Constitution III and IX require tests first; each test task comes before the code that
satisfies it and must fail first.

**Organization**: grouped by user story. US1 is the MVP. The generator (US3) comes after the settings (US2) because it
needs every option.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US6

All paths are relative to the repository root. The decoder crate is `crates/decoders`.

## Phase 1: Setup

- [X] T001 Create the module skeleton: `crates/decoders/src/decoders/uart/mod.rs` (id `ID = "uart"`, item kind `ITEM = "uart"`), `timing.rs`, `frame.rs`, `items.rs`, `text.rs` (each with a module doc comment only), and `pub mod uart;` in `crates/decoders/src/decoders/mod.rs`
- [X] T002 [P] Create `crates/decoders/src/generators/uart.rs` (module doc only) and `pub mod uart;` in `crates/decoders/src/generators/mod.rs`
- [X] T003 [P] Create the test files as empty modules with their doc comments: `crates/decoders/tests/uart.rs`, `uart_settings.rs`, `uart_errors.rs`, `uart_timing.rs`, `uart_chunking.rs`, `uart_round_trip.rs`, `uart_options.rs`, `uart_stacking.rs`, and `crates/host/tests/decoder_uart.rs`; add `pub mod uart;` to `crates/decoders/tests/common/mod.rs`

## Phase 2: Foundational (blocks all stories)

**Purpose**: the sample rate reaches the generators, the descriptor, the message keys and the independent signal builder
of the tests, so every story can add the decoder and show it.

- [X] T004 Write a failing test in `crates/decoders/tests/round_trip.rs` (or the test of the composite source) that a claim's `make` receives the sample rate that `CompositeFactory::create` is given
- [X] T005 Change `MakeSource` in `crates/decoders/src/generators/composite.rs` to `Arc<dyn Fn(u64, u64) -> Option<Box<dyn SignalSource>> + Send + Sync>` (seed, sample rate in hertz), pass `sample_rate_hz` from `CompositeFactory::create` (the argument that is now ignored), and update the three claims in `generators/clocked_bits.rs`, `generators/i2c.rs` and `generators/spi.rs` to accept and ignore the rate; make T004 pass and the whole workspace compile
- [X] T006 Write the full descriptor in `crates/decoders/src/decoders/uart/mod.rs` (the signal `line` required; the seven options of the data model with their ranges and defaults; `lane_rows: 1`, `block_outline: BlockOutline::Hexagon`, `needs_one_of: &[]`, `outputs: &[ITEM]`, `generator: true`) and its `settings(setup)` reader into a `Settings` struct (baud, data bits, parity, stop half-bits, order, invert, mode), with a `create` that builds the machine (stub until US1)
- [X] T007 [P] Write the descriptor tests in `crates/decoders/tests/uart_options.rs`: the descriptor validates; the defaults are 9600, 8, none, 1, LSB first, not inverted, normal; a setup needs `line` and refuses a missing or non-existent channel; `baud` 0 and above 100,000,000, `data_bits` 4 and 10, a choice that is not offered are refused with the setting named in the message; the registry lists the decoder
- [X] T008 [P] Add the message keys of `contracts/messages.md` to `resources/i18n/en/ui.ftl` (with a comment line each, as for the I2C and SPI keys; the `-full`, plain and `-bare` forms of the byte, address and data texts) and the same keys, translated, to `de/ui.ftl`, `fr/ui.ftl`, `es/ui.ftl`, `ja/ui.ftl`, `uk/ui.ftl`; run `cargo test -p la-i18n` (the parity test passes once the code uses the keys)
- [X] T009 Register the decoder and its group generator in `crates/decoders/src/registry.rs` (`register_decoder` with `uart::DESCRIPTOR` and `uart::create`, `group_generators` with `generators::uart::claims`), with `claims` a stub returning no claim until US3; make T007 pass
- [X] T010 Write the independent signal builder `crates/decoders/tests/common/uart.rs`: a `Line` builder with a sample rate and a baud rate that makes the frames of a list of bytes with **its own** exact rational timing (level of sample `i` from the bit `⌊(i − s)·B/R⌋`), for any data bits, parity, stop bits (in half bits), bit order, inversion and an optional slow or fast factor; idle stretches; a break; a stop bit forced wrong; a parity bit forced wrong; it reports for each frame its start sample, the sample of each bit read (`s + ((2n+1)R)/(2B)`), its end, and the value; plus the helpers to decode a capture with a setup (`decode`, `decode_with`) and to build the expected annotations (`frame_block`, `dot`, `bit_arrow`), written independently of the decoder

**Checkpoint**: the framework knows the sample rate in claims; the descriptor exists and is registered; the builder exists.

## Phase 3: User Story 1 - Read the bytes of a serial line (P1) 🎯 MVP

**Goal**: with the default settings (and 9600 as the rate), frames are decoded and drawn.

**Independent Test**: a hand-built capture of `H`, `i`, `\r`, `\n` decodes into four blocks with the right values, spans and marks.

### Tests for US1 (write first, must fail)

- [X] T011 [P] [US1] Write failing tests in `crates/decoders/tests/uart.rs` that decode builder captures with the default settings: four frames give four `Part` blocks with the values, the text forms (`0x48 'H'` for a printable character, `0x0A` for a control one), from the start edge to the end of the stop bit; a dot at each start edge and an arrow at each bit instant (11 for each frame: start, 8 data, 1 stop... counted from the builder); frames back to back and frames with pauses both read; a wrong baud rate (4800 for 9600) does not give the same bytes
- [X] T012 [P] [US1] Write failing unit tests in `crates/decoders/tests/uart_timing.rs` of the bit instants and the frame end: `e + ((2n+1)·R)/(2B)`, for rates that divide and that do not (115200 at 1 MHz, 3 000 000 at 24 MHz, 9600 at 100 MHz); no drift over 10,000 frames; the 128-bit arithmetic does not overflow at the largest sample rate and baud; frames of 1, 1.5 and 2 stop bits end at the right sample

### Implementation for US1

- [X] T013 [US1] Implement the exact instants in `crates/decoders/src/decoders/uart/timing.rs` (`bit_instant`, `frame_end`, `middle_of_start`, the idle time of one bit; all 128-bit with checked steps; the least `R ≥ 3·B` check as a function); make T012 pass
- [X] T014 [US1] Implement the state machine of the data model in `crates/decoders/src/decoders/uart/frame.rs` for the default settings: read the edges of `line` from the cursor, the states `Unsynced` and `Idle`, the accepted start (idle for a bit time, the line still at the start level at the middle of the start bit), the frame read at once when it is complete in the snapshot, the value in the order sent, and the end state; emit the `Part` block, the dot and the arrows through the sink; checked arithmetic only
- [X] T015 [US1] Implement `create`, the `Run` impl (`process`, `final_through` = the cursor, `finish` that finishes an incomplete frame) and the text helpers in `crates/decoders/src/decoders/uart/mod.rs` and `text.rs` (the keys of `contracts/messages.md` as literals, the forms of the text, the hexadecimal width of the data bits, the printable test 0x20 to 0x7E, the styles and colours); make T011 pass
- [X] T016 [US1] Add a host end-to-end test in `crates/host/tests/decoder_uart.rs` (pattern of `decoder_spi.rs`): a session file of a builder capture, the decoder added and its channel assigned through the shell, the lane plan has the frames as hexagon blocks (`LanePlan::outline`), one row, and the overlay plan has the dots and arrows

**Checkpoint**: UART decodes the default setup.

## Phase 4: User Story 2 - Choose how the line was set up (P1)

**Goal**: all seven settings work; out-of-range values are refused; a change re-runs the decoder.

**Independent Test**: the same signal decoded under each setting gives the expected bytes only under the matching one.

### Tests for US2 (write first, must fail)

- [X] T017 [P] [US2] Write failing tests in `crates/decoders/tests/uart_settings.rs`: for 5, 6, 7, 8 and 9 data bits, each of the five parities, each of the three stop-bit counts, both bit orders and both polarities, a builder capture decodes into the expected bytes with no error and the expected spans and marks; with one setting changed the result differs; the MSB-first value is the bit-reversed value of the LSB-first reading of the same capture; an inverted line reads as the normal one when the setting is on and gives nothing sensible when it is off; 1.5 stop bits end the frame at one and a half bit times and the next start follows at once
- [X] T018 [P] [US2] Write failing host tests in `crates/host/tests/decoder_uart.rs`: an out-of-range option is refused with the refusal shown and the old value kept; a change of an option runs the decoder again with the old results flagged outdated meanwhile; the options are saved with the session and restored on reopening

### Implementation for US2

- [X] T019 [US2] Implement the settings in `crates/decoders/src/decoders/uart/frame.rs` and `timing.rs`: the bit order (first data bit at the bottom or at the top), the data bits 5 to 9, the parity bit read and checked (even, odd, mark, space), the stop bits in half bits (frame end and the stop bit that decides), the inversion (levels read inverted, idle low); make T017 pass
- [X] T020 [US2] Make T018 pass (the options through `create`'s `settings`); fix what the host tests show

**Checkpoint**: the decoder reads any common setup.

## Phase 5: User Story 3 - Test the decoder against traffic the virtual device made (P1)

**Goal**: the virtual device produces serial traffic in the configured setup, and the decoder reads exactly what was made.

**Independent Test**: over many seeds and every combination of settings and several baud rates the decoded frames equal the generated ones.

### Tests for US3 (write first, must fail)

- [X] T021 [P] [US3] Write failing tests in `crates/decoders/tests/uart_round_trip.rs`: for at least 1000 seeds over the whole grid (900 combinations of data bits, parity, stop bits, order, inversion, mode) and a baud rate from a set that divides the sample rate and one that does not (9600, 115200, 250000 at 1 MHz; 3 000 000 at 24 MHz; 1 000 000 at 8 MHz), generate a capture with `generators::uart`, decode it, and compare the decoded items with `expected(setup, seed, rate, length)`; the same seed and setup give identical samples; another setup gives other frames
- [X] T022 [P] [US3] Write failing tests in the same file for planted errors: with `errors` on, `expected_errors` positions equal the positions of the errors the decoder reports, each exactly once, and with it off none are reported; a planted break is one break and no frames
- [X] T023 [P] [US3] Write failing tests in the same file for several decoders: two setups on different channels get two claims and two independent signals; two setups on one channel get one claim (the first setup's settings) and both decoders read it; `claim` of a setup without a channel gives none
- [X] T024 [P] [US3] Write a failing host test in `crates/host/tests/decoder_uart.rs` (pattern of the SPI generator test): the virtual device fills the channel of a UART decoder with serial frames and leaves the other channels to the random generator; the decoded bytes equal `expected`; the same seed gives the same result; the capture is labelled simulated

### Implementation for US3

- [X] T025 [US3] Implement `Params::from_setup`, the pure sampling function (slots of fixed length, a burst of one to three contiguous frames at an offset drawn from the seed, the level of sample `i` from the bit `⌊(i − s)·B / R⌋`, idle level, inversion, address frames one in four in an address mode, the planted errors of R8 including the break slot) and `UartSource` (`SignalSource`) in `crates/decoders/src/generators/uart.rs`
- [X] T026 [US3] Implement `claims(setups)` (one claim for each channel that has a UART setup, the first setup giving the settings; the claim's `make` takes the seed and the sample rate), `claim`, `expected` and `expected_errors` in `crates/decoders/src/generators/uart.rs`; replace the stub in `registry.rs`; make T021 to T024 pass

**Checkpoint**: the decoder is usable and testable without hardware.

## Phase 6: User Story 4 - See the errors and the breaks (P2)

**Goal**: faults are reported where they are, and decoding goes on.

**Independent Test**: each fault case gives its message at its place and the frames around it.

### Tests for US4 (write first, must fail)

- [X] T027 [P] [US4] Write failing tests in `crates/decoders/tests/uart_errors.rs` with the builder: a stop bit at the start level gives a red block with a framing-error point at the stop bit and the next frames read; a wrong parity gives a red block, a parity-error point at the parity bit and the value shown; a frame with both shows both; the line held at the start level for twenty bit times gives one break block and no frames, and the frame after it is read; a dip of the idle line shorter than half a bit gives nothing; a capture ending inside a frame gives a grey incomplete block and no error; a line low at the start of the capture reads nothing until it has been idle for a bit time; a gap inside a frame ends it incomplete and the decoder resynchronises after it; a baud rate too high for the sample rate gives the one message and no frames
- [X] T028 [P] [US4] Write a failing random-signal test in `crates/decoders/tests/uart_errors.rs` (pattern of `spi_errors.rs`): random signals and random settings over a million chunks never panic and never emit an annotation outside the capture (`refused == 0`)
- [X] T029 [P] [US4] Write failing tests of the tolerance in `crates/decoders/tests/uart_timing.rs`: frames sent with a bit time up to 2% longer and shorter (builder factor) are read correctly for 8 data bits with parity and 2 stop bits (SC-004), and at ±6% some frames fail (the test records the limit so a change of the middle-of-bit rule is noticed)

### Implementation for US4

- [X] T030 [US4] Implement the errors in `crates/decoders/src/decoders/uart/frame.rs`: the framing and parity errors with their flag points and the red block, the break (all bits and the end at the start level, the block to the next edge to idle or to the end of the capture), the unsynced state after a framing error or a break, the incomplete frame at the end of the capture and at a gap, the glitch rule, the baud-rate-too-high message at the first call; make T027 to T029 pass
- [X] T031 [P] [US4] Add a chunk-invariance test in `crates/decoders/tests/uart_chunking.rs` (pattern of `spi_chunking.rs`): the result is the same decoded in one pass, in random pieces, and while the capture grows, for builder and generated captures, including frames that straddle a chunk end (FR-004, SC-006)

## Phase 7: User Story 5 - Links that mark address frames (P2)

**Goal**: the address modes show address and data frames apart.

**Independent Test**: a capture with address and data frames in each mode gives the kind, the colour and the value of each.

- [X] T032 [P] [US5] Write failing tests in `crates/decoders/tests/uart_settings.rs` (or `uart.rs`): 9 data bits, mode address-indicated-by-MSB=1: a frame whose ninth bit is 1 and low eight bits `0x05` is `Address 0x05` in blue, one with ninth bit 0 and `0x41` is `Data 0x41` in yellow; mode MSB=0 exchanges the roles; the normal mode shows the whole nine-bit value; 8 data bits in an address mode shows the low seven bits; with the MSB-first order the flag is the first bit sent
- [X] T033 [US5] Implement the mode in `crates/decoders/src/decoders/uart/frame.rs` and `text.rs`: the flag bit, the value without it, the kind, the colours and the `-full`, plain and `-bare` forms of `Address` and `Data`; the parity covers the flag too; make T032 pass

## Phase 8: User Story 6 - Build on the result (P3)

**Goal**: a stacked decoder receives frames and breaks.

**Independent Test**: a test-only stacked decoder receives the items in order with the values and positions of the lane.

- [X] T034 [P] [US6] Write a failing test in `crates/decoders/tests/uart_stacking.rs` (pattern of `spi_stacking.rs`): the items are, in order, frames (value, kind, flags, bits, span) and breaks (span); a framing or parity error and an incomplete frame set their flags; the ends never go back; an item of another kind or a damaged payload is not read
- [X] T035 [US6] Implement the item layout of `data-model.md` in `crates/decoders/src/decoders/uart/items.rs` (encode and decode helpers, six bytes) and emit the items from `frame.rs`; make T034 pass

## Phase 9: Polish & Cross-Cutting

- [X] T036 [P] Add the decode benchmark `crates/decoders/benches/decode_uart.rs` (pattern of `decode_spi.rs`), register it in `crates/decoders/Cargo.toml`, and record its baseline in `crates/decoders/benches/baseline.json`
- [X] T037 [P] Check the Decoders panel with the UART decoder (labels of the options and choices in German and Japanese, the width of the number inputs for `baud` and `data_bits`) with a test or a screenshot, and shorten a label if it is clipped; fix the panel only if the text is not enough
- [X] T038 [P] Add a section "Decoding UART" to `docs/user-guide.md` next to the I2C and SPI ones (the settings, the address modes, the errors and the break, the generator, the text forms) and a sentence to `docs/decoder-api.md` that a generator's claim receives the sample rate of the capture
- [X] T039 [P] Update `roadmap.md`: add the row `020 | 020-uart-decoder | ...` and remove UART from the "018+" row
- [ ] T040 Run the manual scenario of `specs/020-uart-decoder/quickstart.md` on Windows and on Debian 13 and write the result into the pull request (needs a person at the screen)
- [X] T041 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and the benches against the baselines; fix anything found

## Dependencies & Execution Order

- Phase 1 → Phase 2 → US1 → US2 → US3; US4 after US2 (the tests use the settings); US5 and US6 after US1 (they touch `frame.rs`, `text.rs` and `items.rs`); Polish last.
- T004 → T005; T006 before T007 and T009; T008 and T010 are parallel with T004 to T007.
- Within a story, tests first and failing, then implementation. T011 and T012 are parallel (different files); T013 → T014 → T015 → T016.
- `frame.rs` is edited by T014, T019, T030, T033 and T035: do those in order, not in parallel. `text.rs` by T015 and T033.

## Parallel Example

```text
Phase 2:   T004 || T007 || T008 || T010, then T005, T006, T009
US1 tests: T011 || T012
US2 tests: T017 || T018
US3 tests: T021 || T022 || T023 || T024
US4 tests: T027 || T028 || T029
Polish:    T036 || T037 || T038 || T039
```

## Implementation Strategy

1. Phases 1–2: the sample rate in claims, the descriptor, the texts and the signal builder. Merge-ready on its own (a
   registered decoder that reads nothing yet is not released: keep it on the branch).
2. US1 then US2: a decoder that reads any common setup. Do not release with US1 alone.
3. US3: the generator and the round trip; the decoder is then testable by everyone.
4. US4 to US6, then Polish. One pull request for the whole feature is possible (about 40 tasks); the cut after T010
   (the framework change and the builder) is possible if review needs two.

**MVP scope**: Phases 1–2 plus US1 and US2 (the decoder for any common setup); the shippable minimum adds US3 so it can
be verified without hardware, and US4 so a wrong setting is told.
