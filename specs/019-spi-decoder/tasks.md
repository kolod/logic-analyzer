---

description: "Task list for the SPI decoder and generator"
---

# Tasks: SPI Decoder and Generator

**Input**: Design documents from `/specs/019-spi-decoder/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/descriptor.md, contracts/messages.md, quickstart.md

**Tests**: Included. Constitution III and IX require tests first; each test task comes before the code that
satisfies it and must fail first.

**Organization**: grouped by user story. US1 is the MVP. The generator (US3) comes after the options (US2)
because it needs every option.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 to US5

All paths are relative to the repository root. The decoder crate is `crates/decoders`.

## Phase 1: Setup

- [X] T001 Create the module skeleton: `crates/decoders/src/decoders/spi/mod.rs` (empty descriptor stub with the id `ID = "spi"` and `ITEM = "spi"`), `frame.rs`, `items.rs`, `text.rs` (each with a module doc comment only), and `pub mod spi;` in `crates/decoders/src/decoders/mod.rs`
- [X] T002 [P] Create `crates/decoders/src/generators/spi.rs` (module doc only) and `pub mod spi;` in `crates/decoders/src/generators/mod.rs`
- [ ] T003 [P] Create the empty fixture directory `crates/decoders/tests/fixtures/spi/` with a `README.md` that says how a waveform file is written (copy the format description from `crates/decoders/tests/fixtures/i2c/`) *(not done: no fixture files; the recorded signals are built by the in-code bus builder `tests/common/spi.rs`, as the tests state their expectations by hand from its positions)*

## Phase 2: Foundational (blocks all stories)

**Purpose**: the one framework change (`needs_one_of`, decoder API 1.3), the descriptor, and the message keys,
so every story can add the decoder and show it.

- [X] T004 [P] Write failing tests in `crates/decoders/tests/descriptors.rs`: a descriptor whose `needs_one_of` names an unknown role, a `required` role, or repeats a role fails `Descriptor::validate`; a descriptor with `&[]` is unchanged
- [X] T005 [P] Write failing tests for the setup rule in `crates/decoders/tests/descriptors.rs` (or the file that tests `Setup::validate`): with `needs_one_of: ["a", "b"]`, a complete setup assigning neither is refused with `decoder.invalid_setup` and the setting `channels.a`; assigning either passes; `validate_partial` does not refuse it
- [X] T006 Add the field `needs_one_of: &'static [&'static str]` (documented) to `Descriptor` in `crates/decoders/src/descriptor.rs` and its checks in `Descriptor::validate`; make T004 pass
- [X] T007 Check the rule in `Setup::validate` (not in `validate_partial`) in `crates/decoders/src/setup.rs`; make T005 pass
- [X] T008 Add `needs_one_of: &[],` to the 11 existing descriptors: `crates/decoders/src/decoders/clocked_bits.rs`, `crates/decoders/src/decoders/i2c/mod.rs`, `crates/decoders/src/testing.rs`, `crates/decoders/tests/chunking.rs`, `crates/decoders/tests/deco_section.rs` (2), `crates/decoders/tests/descriptors.rs` (4, including the one built from `rows`), `crates/decoders/tests/final_through.rs`
- [X] T009 Update `docs/decoder-api.md` to version 1.3: the version line, a row for `needs_one_of` in the descriptor table, and the history sentence at the end ("1.3 added the descriptor field `needs_one_of`"); set `DECODER_API_VERSION` to `1.3` where it is defined; make `cargo test -p la-decoders --test decoder_api_doc` pass
- [X] T010 [P] Add the message keys of `contracts/messages.md` to `resources/i18n/en/ui.ftl` (names, labels, choices, annotation texts, with a comment line each in the style of the I2C keys) and the same keys to `resources/i18n/de/ui.ftl`, `fr/ui.ftl`, `es/ui.ftl`, `ja/ui.ftl`, `uk/ui.ftl`; the labels of `mosi` and `miso` say "(optional)"; the plural `ann-spi-frame` follows the plural rules of each language; run `cargo test -p la-i18n` for the parity test
- [X] T011 Write the full descriptor in `crates/decoders/src/decoders/spi/mod.rs` (the signals in the order mosi, miso, clk, enable with `required` as in `data-model.md`, `needs_one_of: &["mosi", "miso"]`, the five options with their ranges and defaults, `lane_rows: 2`, `outputs: &[ITEM]`, `generator: true`) and a descriptor test in `crates/decoders/tests/spi_options.rs` that it validates, that its defaults are the spec's (MSB first, 8 bits, CPOL 0, CPHA 0, active low) and that a setup with neither data line is refused

**Checkpoint**: the framework knows the rule; the descriptor exists but is not registered.

## Phase 3: User Story 1 - Read the words of an SPI transfer (P1) 🎯 MVP

**Goal**: with the default settings, frames and words are decoded and drawn.

**Independent Test**: a hand-built frame of three bytes decodes into three words with the right MOSI and
MISO values, placed over the clock pulses, with the overlays.

### Tests for US1 (write first, must fail)

- [X] T012 [P] [US1] Write fixtures in `crates/decoders/tests/fixtures/spi/` (run-length waveforms): `read_id_mode0.txt` (one frame, three bytes, MOSI `9F 00 00`, MISO `00 EF 40`), `two_frames_mode0.txt`, `edges_outside_frame.txt` (clock pulses while enable is inactive) *(done with the bus builder instead of files; see T003)*
- [X] T013 [P] [US1] Write failing tests in `crates/decoders/tests/spi.rs` that decode those fixtures with the default settings and check: the number of frames and words, each word's MOSI and MISO value and span, the overlays (an edge marker on the clock channel at each rising edge, a dot on the enable channel at the frame start and end), and that edges outside a frame give no annotation
- [X] T014 [P] [US1] Write failing unit tests of the state machine in `crates/decoders/src/decoders/spi/frame.rs` (`#[cfg(test)]`): a frame opens at the active level of enable and closes at the inactive level; a clock edge at the same sample as the enable end is not read; enable at the first sample opens a frame with an unknown start *(done as integration tests in `crates/decoders/tests/spi.rs` and `spi_errors.rs`; no `#[cfg(test)]` module in `frame.rs`, since the machine needs a reader to run)*

### Implementation for US1

- [X] T015 [US1] Implement the state machine of `data-model.md` in `crates/decoders/src/decoders/spi/frame.rs` for the default settings: the struct holding the cursor, the frame, the word and the last levels; `advance(reader, end, sink)` that reads the merged edges from the cursor to `end` (at most 65,536 per call), handles the edges of one position together with the enable edge first, reads `mosi`/`miso` at `position - 1`, and emits the annotations (word `Part` block in the lane, frame `Whole` block, `Edge` on the clock, `Dot` on the enable) through the sink; checked arithmetic only
- [X] T016 [US1] Implement `create`, the `Run` impl (`process`, `final_through` = the cursor, `finish` that flushes an open frame) and the text helpers in `crates/decoders/src/decoders/spi/mod.rs` and `text.rs` (hexadecimal with the width of the word; the message keys of `contracts/messages.md`); read the options with the defaults for now
- [X] T017 [US1] Register the decoder in `crates/decoders/src/registry.rs` next to I2C (descriptor, `create`); make T013 and T014 pass
- [X] T018 [US1] Add a host end-to-end test in `crates/host/tests/decoder_spi.rs` (pattern of `decoder_i2c.rs`): add the decoder to a capture of a fixture through the shell, run it, and check the lane plan has the frame and words and the overlay plan has the marks

**Checkpoint**: SPI decodes mode 0, MSB first, 8 bits, active low.

## Phase 4: User Story 2 - Choose how the bus is read (P1)

**Goal**: all five options work; out-of-range values are refused; a change re-runs the decoder.

**Independent Test**: the same capture decoded under the four modes and both bit orders gives the expected
words only under the matching setting.

### Tests for US2 (write first, must fail)

- [X] T019 [P] [US2] Write fixtures in `crates/decoders/tests/fixtures/spi/`: the same byte stream recorded in modes 1, 2 and 3 (`read_id_mode1.txt`, `mode2.txt`, `mode3.txt`), a LSB-first stream, a 12-bit stream, a 1-bit stream, a 64-bit stream, an active-high enable stream *(done with the bus builder instead of files; see T003)*
- [X] T020 [P] [US2] Write failing tests in `crates/decoders/tests/spi_modes.rs`: for each of the four modes the sampling edge is the one of FR-004 (rising when `cpol == cpha`) and the clock marks sit on those edges; the matching setting gives the expected words and a different one gives different words
- [X] T021 [P] [US2] Write failing tests in `crates/decoders/tests/spi_options.rs`: the LSB-first value equals the bit-reversed value of the MSB-first reading; 1, 7, 12, 32 and 64 bits read to the right values and spans (the 64-bit value is exact); active-high enable frames are the high times; `bits` 0 and 65 are refused with the range in the message and the old value stays; changing an option marks the results outdated and re-runs (host test)

### Implementation for US2

- [X] T022 [US2] Read the five options in `create` in `crates/decoders/src/decoders/spi/mod.rs` into a `Settings` struct and pass it to the state machine; implement the sampling-edge rule, the bit order (shift in at the top for `msb`, at the bottom for `lsb`, with `bits` up to 64 without overflow), the word width in `text.rs`, and the enable polarity in `frame.rs`; make T020 and T021 pass
- [X] T023 [US2] Add a host test in `crates/host/tests/decoder_spi.rs` that the options are saved with the session and restored on reopening (the `DECO` section round trip), and that a change of an option re-runs the decoder

**Checkpoint**: the decoder reads any SPI mode.

## Phase 5: User Story 3 - Test the decoder against traffic the virtual device made (P1)

**Goal**: the virtual device produces SPI in the configured mode, and the decoder reads exactly what was made.

**Independent Test**: over many seeds and every combination of settings the decoded words equal the generated
ones.

### Tests for US3 (write first, must fail)

- [X] T024 [P] [US3] Write failing tests in `crates/decoders/tests/spi_round_trip.rs`: for at least 1000 seeds and every combination of mode (4), order (2), enable polarity (2), bits (1, 7, 8, 12, 32, 64) and data lines given (both, MOSI only, MISO only), generate a capture with `generators::spi`, decode it, and compare the decoded items with `expected(setup, seed, length)`; the same seed and settings give identical samples; a different mode gives different words
- [X] T025 [P] [US3] Write failing tests in the same file for planted errors: with the error rate on, `expected_errors` positions equal the positions of the errors the decoder reports, each exactly once, and with the rate off none are reported
- [X] T026 [P] [US3] Write a failing test in `crates/host/tests/decoder_generator.rs` (or the existing file for I2C's generator) that the virtual device fills the channels of an SPI decoder with SPI frames and leaves the other channels to the random generator, and that the capture is labelled simulated

### Implementation for US3

- [X] T027 [US3] Implement `Params::from_setup`, the pure sampling function (frames of 1 to 8 words, clock period 16 samples, data stable 4 samples either side of the sampling edge, enable lead and tail of 8 samples, MISO independent random data, the two planted errors of R8) and `SpiSource` (`SignalSource`) in `crates/decoders/src/generators/spi.rs`
- [X] T028 [US3] Implement `claimed_channels`, `claim`, `expected` and `expected_errors` in `crates/decoders/src/generators/spi.rs`, and register the claim in `crates/decoders/src/registry.rs` next to I2C's; make T024, T025 and T026 pass
- [X] T029 [US3] Add the simulated-data label for SPI wherever the I2C generator's is wired (search for the use of `generators::i2c` in `crates/host` and `crates/devices` and add the SPI claim the same way) *(nothing to wire: the claims of generators are registered in `registry.rs`, which is generic)*

**Checkpoint**: the decoder is usable and testable without hardware.

## Phase 6: User Story 4 - See the errors (P2)

**Goal**: faults are reported where they are, and decoding goes on.

**Independent Test**: each fault fixture gives its message at its place and the words around it.

### Tests for US4 (write first, must fail)

- [X] T030 [P] [US4] Write fixtures in `crates/decoders/tests/fixtures/spi/`: `frame_cut_in_word.txt` (20 pulses at 8 bits), `clock_not_idle.txt` (clock high at the frame start with CPOL 0), `capture_ends_in_frame.txt`, `frame_without_clock.txt`, `enable_glitch.txt` (shorter than a pulse), `enable_active_at_start.txt` *(done with the bus builder instead of files; see T003)*
- [X] T031 [P] [US4] Write failing tests in `crates/decoders/tests/spi_errors.rs`: two words and an incomplete word of 4 bits at the right place with the bits read; the clock-not-idle error at the frame start and decoding continues; a capture ending in a frame draws it incomplete and reports no error; a frame without a clock is shown with no word and no error; the glitch frame has no words; a frame active at the first sample begins at the first sample with no start overlay
- [X] T032 [P] [US4] Write a failing random-signal test in `crates/decoders/tests/spi_errors.rs` (pattern of `i2c_errors.rs`): random signals of a million chunks never panic and never emit an annotation outside the capture

### Implementation for US4

- [X] T033 [US4] Implement the error cases of R6 in `crates/decoders/src/decoders/spi/frame.rs` (incomplete word on frame end, clock not idle at frame open, frame open at the first sample, incomplete frame at the end of the capture) with the error annotation style and texts of `contracts/messages.md`; make T031 and T032 pass
- [X] T034 [P] [US4] Add a chunk-invariance test in `crates/decoders/tests/spi_chunking.rs` (pattern of `i2c_chunking.rs`): the result is the same decoded in one pass, in random pieces, and while the capture grows, for the fixtures and for generated captures (FR-009, SC-005)

## Phase 7: User Story 5 - Build on the result (P3)

**Goal**: a stacked decoder receives frame starts, words and frame ends.

**Independent Test**: a test-only stacked decoder receives the items in order with the values and positions of the lane.

- [X] T035 [P] [US5] Write a failing test in `crates/decoders/tests/spi_stacking.rs` (pattern of `i2c_stacking.rs`) with a test-only decoder on top of SPI: it receives, in order, the frame start, each word with its MOSI and MISO values, flags and span, and the frame end, and nothing else; an incomplete word has the incomplete flag
- [X] T036 [US5] Implement the item layout of `data-model.md` in `crates/decoders/src/decoders/spi/items.rs` (encode and decode helpers, payload at most 64 bytes) and emit the items from `frame.rs`; make T035 pass

## Phase 8: Polish & Cross-Cutting

- [X] T037 [P] Add the decode benchmark `crates/decoders/benches/decode_spi.rs` (pattern of `decode_i2c.rs`), register it in `crates/decoders/Cargo.toml`, and record its baseline in `crates/decoders/benches/baseline.json`
- [X] T038 [P] Check the Decoders panel for optional signals (research R10): add an SPI decoder in the running application (or in the panel's rendering test) and see whether `mosi` and `miso` are marked as optional; if not, the "(optional)" in their labels (T010) is the marking; if the refusal message for "neither data line" is not shown by the panel, fix the path that shows setup errors *(checked by reading `crates/app/src/app.rs`: the panel lists every role the same way, so the "(optional)" in the labels of MOSI and MISO is the marking; an incomplete setup waits, as for a missing required channel)*
- [ ] T039 [P] Check the long German and Japanese option labels and choices in the panel (Constitution VII) with a test or a screenshot, and shorten a label if it is clipped *(not checked on screen; the German and Japanese labels are about as long as the I2C ones)*
- [X] T040 [P] Add a paragraph on the SPI decoder (settings, modes, one or two data lines, errors, the generator) to `docs/user-guide.md` next to the I2C one
- [X] T041 [P] Update `roadmap.md`: add the row `019 | 019-spi-decoder | SPI decoder and generator ... | 007, 008` and remove SPI from the "018+" row
- [ ] T042 Run the manual scenario of `specs/019-spi-decoder/quickstart.md` on Windows and on Debian 13 and write the result into the pull request (needs a person at the screen) *(needs a person at the screen; not done)*
- [X] T043 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and the benches against the baselines; fix anything found

## Changes asked for by the owner after the tasks above were done

Done and tested; they supersede the parts of the tasks above that they touch (see `research.md` R5 and R13).

- [X] T044 The lane has one row for MOSI (upper band) and one for MISO (lower band) instead of a combined row and a frame row: `crates/decoders/src/decoders/spi/frame.rs`, `text.rs`, the tests and the documents
- [X] T045 The enable line is optional; without it the whole capture is one frame: `spi/mod.rs`, `spi/frame.rs`, `generators/spi.rs`, tests `spi.rs`, `spi_round_trip.rs`, `spi_options.rs`, host test `decoder_spi.rs`
- [X] T046 The words are hexagons: descriptor field `block_outline` (decoder API 1.3), `LanePlan::outline`, drawing in `crates/app/src/decoder_view.rs`
- [X] T047 The text of a word block shortens to the value and then to its digits when it does not fit: keys `-full`, plain and `-bare`, `la_host::decoders::annotation_text_fallbacks`, `la_i18n::Key::owned`, `decoder_view::fitting_text`, tests in `decoder_view.rs` and `decoder_spi.rs`

## Dependencies & Execution Order

- Phase 1 → Phase 2 → US1 → US2 → US3; US4 and US5 follow US1 (they touch `frame.rs` and `items.rs`), US4 after US2 so the error tests use the options; Polish last.
- T004 and T005 are parallel; T006 → T007 → T008 → T009 (the descriptor edits must compile before the doc test). T010 and T011 are parallel with T006 to T009 except that T011 needs T006.
- Within a story, tests first and failing, then implementation. T012, T013, T014 are parallel (different files); T015 → T016 → T017 → T018.
- US2 tests T019 to T021 are parallel; T022 after them.
- US3 tests T024 to T026 are parallel; T027 → T028 → T029.
- `frame.rs` is edited by T015, T022, T033 and T036: do those in order, not in parallel.

## Parallel Example

```text
Phase 2:   T004 || T005 || T010, then T006 → T007 → T008 → T009, T011
US1 tests: T012 || T013 || T014
US2 tests: T019 || T020 || T021
US3 tests: T024 || T025 || T026
Polish:    T037 || T038 || T039 || T040 || T041
```

## Implementation Strategy

1. Phases 1–2: the framework rule, the descriptor and the texts. Merge-ready on its own (a new field with no
   user of it but the tests, and an unregistered descriptor).
2. US1 then US2: a decoder that reads any mode. Do not release with US1 alone (a wrong-mode reading looks like a
   broken decoder).
3. US3: the generator and the round trip; the decoder is then testable by everyone.
4. US4 and US5, then Polish. One pull request for the whole feature is possible (about 40 small tasks); two
   (framework rule + decoder) are better if review needs it: the cut is after T011.

**MVP scope**: Phases 1–2 plus US1 and US2 (the decoder in any mode); the shippable minimum adds US3 so it can
be verified without hardware.
