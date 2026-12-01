# Implementation Plan: SPI Decoder and Generator

**Branch**: `019-spi-decoder` | **Date**: 2026-12-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/019-spi-decoder/spec.md`

## Summary

A second real protocol decoder, SPI, added to the framework of feature 007 the way I2C was (008): by
registration, with a generator for the virtual device. The decoder reads four roles (the clock, which is required, the enable line, which is optional, and
MOSI and MISO of which at least one), five options (bit order, bits per word 1 to 64, CPOL, CPHA, enable
polarity), and draws a two-row lane (the MOSI words above, the MISO words below, in the two bands of the lane of 016), a mark on
the clock at each reading edge and a dot on the enable line at the start and the end of a frame. It is an
edge-driven state machine with a handful of counters, so it needs no calibration pass and keeps no history;
a chunk is processed from where the last one stopped. The generator is a pure function of the sample
position (for several decoders that share a clock channel, one bus in which the master selects the devices in turn, R14), as the I2C one is, and the round trip generate → decode → compare is tested over a thousand seeds
and every combination of the settings.

The only changes to the framework contract are two optional descriptor fields (decoder API 1.2 → 1.3):
`block_outline` (how the blocks of a lane are drawn: the SPI words are hexagons) and `needs_one_of`: "at least one of these roles must be assigned", which the descriptor could not say and which the
setup validation now checks, so that the Decoders panel refuses a setup without a data line at once. It is
the only edit outside the new decoder, its generator, its message keys and its documents (11 existing
descriptors get the empty value).

## Technical Context

**Language/Version**: Rust, stable; MSRV 1.85 as recorded in the workspace (no new language features).

**Primary Dependencies**: one new, in `la-app` only: `iced_aw` 0.14.1 (feature `number_input`), see R15. Existing:
`la-decoders`, `la-devices` (`SignalSource`), `la-storage` (through the reader), `la-core` (errors), `la-i18n`
resources.

**Storage**: none of its own. Setup in the `DECO` section and results in `DANN` of feature 007, unchanged
(the options are stored by id, so no section version changes). Fixtures: text files of run-length waveforms
under `crates/decoders/tests/fixtures/spi/`.

**Testing**: `cargo test`: unit tests of the bit and word logic, recorded signals (hand-built frames, all
four modes, truncated and malformed input), a round trip over seeds and every combination of the settings,
chunk invariance, random signals, stacking with a test-only decoder, descriptor and setup validation
(`needs_one_of`), host end to end; the decode benchmark with a recorded baseline.

**Target Platform**: Windows 10/11 and Debian 13 (no platform-specific code).

**Project Type**: desktop-app (UI-independent core crates + UI shell). This feature is in
`crates/decoders`, the message resources and the documents; `crates/app` is untouched unless the Decoders
panel needs a marker for an optional signal (R10).

**Performance Goals**: constant cost per clock edge (benchmark baseline recorded); a capture of a hundred
million samples decodes in the background without an interface pause above 100 ms and can be cancelled in
under a second; drawing cost does not depend on the capture length (planner of 007, unchanged).

**Constraints**: a decoder call takes milliseconds (at most 65,536 edges per chunk, as the framework
bounds it); state is a few counters and two 64-bit accumulators; no panic on any input; checked arithmetic
and no indexing on external data; no new dependency; the shell is untouched.

**Scale/Scope**: millions of words per capture; about 3 annotations per word plus 3 per frame; one decoder,
one generator, one item kind, five options, four roles, about 25 message keys in six languages.

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: edges are read through the reader's iterator; counters use checked
  or saturating arithmetic; a word of up to 64 bits is built with shifts that are bounded by the option
  (1..=64), never by input; a random-signal test over a million chunks; the fault containment of 007 stays
  the last line. No file is written except the existing results section, whose format does not change.
- [x] **II. Hardware**: not affected (no driver is touched); the decoder works on any capture.
- [x] **III. Test-First**: the recorded-signal, round-trip and malformed-input tests are written first (tasks
  order them so); every bug found gets a regression test; fmt + clippy + test run in CI.
- [x] **IV. Architecture**: the logic is in `la-decoders`, free of any UI toolkit; the one contract change
  (`needs_one_of`, decoder API 1.3) is documented in `docs/decoder-api.md` and implemented in the same merge
  for every decoder and for the setup validation; decoding runs in the background and is cancellable by the
  framework; memory is bounded by the sink's limits.
- [x] **V. Simplicity**: one new dependency of `la-app` only, `iced_aw` with its `number_input` feature, for the
  spin edit of a number option (purpose, maintenance and licence in `research.md` R15); the generator and the
  tests follow the I2C ones; the descriptor gets two fields rather than a new mechanism of setup rules.
- [x] **VI. Observability**: the decoder's faults are logged by the framework with code and counts, never
  with signal data; a refused setup gives an actionable message naming the setting.
- [x] **VII. Localization**: every name, label, choice, message and annotation text has a key in en, de, fr,
  es, ja, uk; the values are numbers (locale independent); long German labels are checked in the panel.
- [x] **VIII. Rendering**: the decoder emits annotations through the existing indexed store; the overlay and
  lane planners of 007/016 are used unchanged, so the O(log N + W) bound holds; the decoder's own cost per
  edge is constant; the benchmark has a recorded baseline and a regression of the class is a merge blocker.
- [x] **IX. Decoding**: the annotation model is used as it is (lane ranges, a point and an edge marker on
  channels); faults are contained and cancellable; recorded-signal tests include malformed and truncated
  input; the overlay lookup stays indexed.
- [x] **X. Export**: nothing is added to the export; the annotations and items it already reads are
  produced in the same form, so the decoded-log export of 009 will include SPI without a change.
- [x] **XI. Virtual device**: the decoder has a generator, seeded and reproducible, with a round-trip test;
  its signals are labelled simulated as the other generators' are (FR-013).
- [x] **XII. Original design & third-party code**: written from the SPI mode definitions (CPOL and CPHA);
  no code is copied from PulseView/sigrok or elsewhere; the annotation texts are this project's own.
- [x] **Platforms**: works on Windows 10/11 and Debian 13; no OS-specific code; no driver or udev change.

No violations; Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/019-spi-decoder/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── descriptor.md       # roles, options, needs_one_of, item kind
│   └── messages.md         # annotation texts and keys
├── checklists/requirements.md
└── tasks.md                # by /speckit-tasks
```

### Source Code (repository root)

```text
crates/decoders/src/
├── descriptor.rs            # needs_one_of (decoder API 1.3), validated
├── setup.rs                 # validate: at least one of needs_one_of is assigned
├── decoders/
│   ├── mod.rs               # pub mod spi
│   └── spi/
│       ├── mod.rs           # descriptor, create, Run
│       ├── frame.rs         # the state machine: frames, words, errors
│       ├── items.rs         # the stack item and its payload
│       └── text.rs          # message keys and arguments
├── generators/
│   ├── mod.rs
│   └── spi.rs               # Params, SpiSource, claim, expected, expected_errors
├── registry.rs              # register the decoder and its generator
└── (11 existing descriptors get `needs_one_of: &[]`)
crates/decoders/tests/
├── spi.rs, spi_modes.rs, spi_errors.rs, spi_chunking.rs, spi_round_trip.rs,
│   spi_recorded.rs, spi_options.rs, spi_stacking.rs, descriptors.rs (needs_one_of)
└── fixtures/spi/
crates/decoders/benches/     # decode benchmark with its baseline
resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl   # decoder-spi-* keys
docs/decoder-api.md          # 1.3 and the field
docs/user-guide.md           # a short paragraph on the SPI decoder
roadmap.md                   # row 019
```

**Structure Decision**: a module per decoder under `decoders/` and one file per generator, as for I2C, so
the framework and the shell do not change; the state machine is in its own file so it can be tested
without the framework.

## Complexity Tracking

None.
