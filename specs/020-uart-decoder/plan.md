# Implementation Plan: UART Decoder and Generator

**Branch**: `020-uart-decoder` | **Date**: 2026-12-02 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/020-uart-decoder/spec.md`

## Summary

A third real protocol decoder, UART, added to the framework of feature 007 the way I2C (008) and SPI (019) were:
by registration, with a generator for the virtual device. It reads **one** channel (the line) and seven options
(baud rate, data bits 5 to 9, parity, stop bits, bit order, inversion, mode). It is an edge-driven state machine:
a start edge begins a frame, the bits are read at their middle instants worked out **exactly** from the baud rate
and the sample rate of the capture (integer arithmetic, no drift), and the frame is drawn as a hexagonal block in
a one-row lane (the look of the SPI lane, with the same shorter forms of the text), with a dot on the line at the
start of the frame and an arrow at each instant a bit was read. Framing errors, parity errors, breaks and the
resynchronisation after a gap are handled where they occur. The generator is a pure function of the sample
position, the seed and the capture's sample rate, with bursts of one to three back-to-back frames, planted errors
and breaks on request; the round trip generate → decode → compare is tested over a thousand seeds and the whole
grid of settings.

Two small additions to the framework, both optional for the existing decoders: the claim of a generator learns
the **sample rate** of the capture (the bit times of a UART depend on it; I2C and SPI ignore it), and the
registry groups the UART setups by channel so that decoders that share a channel read one generated signal.
Decoder API stays 1.3 (no descriptor field is added); the host API is unchanged.

## Technical Context

**Language/Version**: Rust, stable; MSRV 1.85 as recorded in the workspace (no new language features).

**Primary Dependencies**: none new. Existing: `la-decoders`, `la-devices` (`SignalSource`), `la-storage` (through
the reader, which gives the sample rate), `la-core` (errors), `la-i18n` resources.

**Storage**: none of its own. Setup in the `DECO` section and results in `DANN` of feature 007, unchanged (options
are stored by id; the shapes and styles used already exist).

**Testing**: `cargo test`: unit tests of the timing arithmetic, recorded signals made by an independent bus
builder (all settings, malformed and truncated input), a round trip over seeds and every combination of the
settings and several baud rates, tolerance of a slow or fast sender, chunk invariance (one pass, pieces, growing),
random signals, stacking with a test-only decoder, descriptor and setup validation, host end to end; the decode
benchmark with a recorded baseline.

**Target Platform**: Windows 10/11 and Debian 13 (no platform-specific code).

**Project Type**: desktop-app (UI-independent core crates + UI shell). This feature is in `crates/decoders`, the
message resources and the documents; `crates/app` and `crates/host` are untouched.

**Performance Goals**: constant cost per frame (benchmark baseline recorded); a capture of a hundred million
samples decodes in the background without an interface pause above 100 ms and can be cancelled in under a
second; drawing cost does not depend on the capture length (planner of 007, unchanged).

**Constraints**: a decoder call takes milliseconds (at most 65,536 edges per chunk); state is a few counters; no
panic on any input; checked arithmetic (128-bit for the bit times) and no indexing on external data; no new
dependency; the shell is untouched.

**Scale/Scope**: millions of frames per capture; about 12 annotations per frame (a block, the dot, an arrow per
bit); one decoder, one generator, one item kind, seven options, one signal, about 30 message keys in six languages.

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: bit instants are computed in 128-bit integers with checked steps from the
  start edge, the baud rate and the sample rate (all validated: baud at least 1, sample rate from the snapshot);
  a baud rate too high for the sample rate reads nothing and says so; a random-signal test over a million chunks;
  the fault containment of 007 stays the last line. No file is written except the existing results section.
- [x] **II. Hardware**: not affected; the decoder works on any capture.
- [x] **III. Test-First**: the recorded-signal, round-trip and malformed-input tests are written first (tasks order
  them so); every bug found gets a regression test; fmt + clippy + test run in CI.
- [x] **IV. Architecture**: the logic is in `la-decoders`, free of any UI toolkit; the only contract changes (the
  claim of a generator receives the sample rate; grouped claims by channel) are internal to `la-decoders` and
  documented in `docs/decoder-api.md`; decoding runs in the background and is cancellable by the framework;
  memory is bounded by the sink's limits.
- [x] **V. Simplicity**: no dependency; the generator and the tests follow the I2C and SPI ones; no descriptor
  field is added.
- [x] **VI. Observability**: faults are logged by the framework with code and counts, never with signal data; a
  refused setup gives an actionable message naming the setting; the baud-rate-too-high case is told to the user in
  the lane.
- [x] **VII. Localization**: every name, label, choice, message and annotation text has a key in en, de, fr, es, ja,
  uk; values are numbers and characters (locale independent); long German labels are checked in the panel.
- [x] **VIII. Rendering**: annotations go through the existing indexed store; the lane and overlay planners of
  007/016/019 are used unchanged, so the O(log N + W) bound holds; the decoder's own cost per frame is constant;
  the benchmark has a recorded baseline and a regression of the class is a merge blocker.
- [x] **IX. Decoding**: the annotation model is used as it is (lane blocks, a point and an arrow on the channel);
  faults are contained and cancellable; recorded-signal tests include malformed and truncated input; the overlay
  lookup stays indexed.
- [x] **X. Export**: nothing is added to the export; the annotations and items it already reads are produced in the
  same form, so the decoded-log export of 009 will include UART without a change.
- [x] **XI. Virtual device**: the decoder has a generator, seeded and reproducible, with a round-trip test; its
  signals are labelled simulated as the other generators' are (FR-017).
- [x] **XII. Original design & third-party code**: written from the definition of the asynchronous serial frame;
  no code is copied from PulseView/sigrok or elsewhere; the annotation texts are this project's own.
- [x] **Platforms**: works on Windows 10/11 and Debian 13; no OS-specific code; no driver or udev change.

No violations; Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/020-uart-decoder/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── descriptor.md       # the signal, the options, the item kind, the generator interface
│   └── messages.md         # annotation texts and keys
├── checklists/requirements.md
└── tasks.md                # by /speckit-tasks
```

### Source Code (repository root)

```text
crates/decoders/src/
├── decoders/
│   ├── mod.rs               # pub mod uart
│   └── uart/
│       ├── mod.rs           # descriptor, create, Run
│       ├── timing.rs        # exact bit instants (integer arithmetic)
│       ├── frame.rs         # the state machine: frames, breaks, errors, resync
│       ├── items.rs         # the stack item and its payload
│       └── text.rs          # message keys, forms of the text, styles
├── generators/
│   ├── mod.rs
│   ├── composite.rs         # MakeSource receives the sample rate
│   ├── clocked_bits.rs, i2c.rs, spi.rs   # their claims accept (and ignore) the rate
│   └── uart.rs              # Params, UartSource, claims (by channel), expected, expected_errors
├── registry.rs              # register the decoder and its group generator
crates/decoders/tests/
├── uart.rs, uart_settings.rs, uart_errors.rs, uart_timing.rs, uart_chunking.rs,
│   uart_round_trip.rs, uart_options.rs, uart_stacking.rs, common/uart.rs
crates/decoders/benches/decode_uart.rs   # with its baseline
crates/host/tests/decoder_uart.rs
resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl   # decoder-uart-* and ann-uart-* keys
docs/decoder-api.md          # the claim and the sample rate, one paragraph
docs/user-guide.md           # a section "Decoding UART"
roadmap.md                   # row 020
```

**Structure Decision**: a module per decoder under `decoders/` and one file per generator, as for I2C and SPI; the
exact timing is in its own file so it can be tested without the framework.

## Complexity Tracking

None.
