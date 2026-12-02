# Implementation Plan: Modbus RTU Decoder and Generator

**Branch**: `021-modbus-rtu-decoder` | **Date**: 2026-12-02 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/021-modbus-rtu-decoder/spec.md`

## Summary

The first decoder that reads **another decoder** instead of channels, and the first with **two inputs**. The Modbus
RTU decoder takes the items of one or two UART decoders (roles `tx` and `rx`), cuts the bytes of each into messages
at the silences the protocol defines (3.5 characters, 1.75 ms above 19200 baud, or the user's value), checks the
CRC-16, tells requests from responses, pairs them, reads the data of the common functions, and draws one hexagonal
block per message in a one-row lane. Errors (CRC, too short or long, a byte damaged on the line, a response that does
not fit, no answer) are drawn where they happen and the decoding goes on.

Three framework additions, all backward compatible (decoder API **1.4**):

1. **A descriptor can name several item inputs** (`Input::ItemRoles { kind, roles }`) and a setup keeps them
   (`Setup::inputs`, role → instance). A decoder with one `Input::Items(kind)` is untouched (SC-006). The host, the
   stack rules (depth, cycles, removal), the session section (`DECO`, version 2 only when an instance has such inputs)
   and the panel (one chooser per role) learn about them.
2. **Merged input**: the streams of the lower instances are merged by position into one ordered sequence whose chunks
   say which input each item came from and the sample rate; the watermark is the lowest of the streams'.
3. **A generator may sit above others** (`Registry::register_stacked_generator`): it sees all setups, makes one signal
   for the channels of the UART decoders under it, and the claims of those UART decoders give way. The UART generator
   exposes its frame renderer so the Modbus generator draws real UART frames of the bytes it chooses.

The generator makes conversations in slots (a request, the silence, the answer), with correct CRCs, the common
functions, exceptions and planted errors; the round trip (UART decoders under the Modbus decoder) is tested over a
thousand seeds and a grid of UART and Modbus settings.

## Technical Context

**Language/Version**: Rust, stable; MSRV as recorded in the workspace; no new language features.

**Primary Dependencies**: none new. Existing: `la-decoders` (decoders, stack, generators, registry, persist),
`la-host` (shell, stacking commands), `la-app` (decoder panel), `la-i18n` resources, `la-devices` (`SignalSource`).

**Storage**: setup in the `DECO` section (version 2 when an instance has item inputs; version 1 files and files
without such instances are byte-identical to before), results in `DANN`, unchanged.

**Testing**: `cargo test`: CRC and function-table unit tests against the published examples of the Modbus
specification; hand-built UART item streams (framing, silences, pairing, errors, truncation, single and double input);
merge tests (order, watermark, chunking, growth); the round trip generate → UART decode → Modbus decode → compare over
seeds and a grid; persistence of v1 and v2; setup validation (roles, cycles, depth, kind); host end to end with two
UART decoders and one Modbus decoder; the benchmark of the Modbus pass over a stream of items.

**Target Platform**: Windows 10/11 and Debian 13 (no platform-specific code).

**Project Type**: desktop-app (UI-independent core crates + UI shell): `crates/decoders` (most of the work),
`crates/host` (stack wiring, one command), `crates/app` (the panel), resources and documents.

**Performance Goals**: constant cost per byte; a million messages decode in the background without an interface pause
above 100 ms and can be cancelled in under a second; the planner cost of the lane does not depend on the capture
length (unchanged).

**Constraints**: a decoder call takes milliseconds (an item chunk is bounded as before); state per input is one
partial message (at most 256 bytes) plus a short queue of finished messages; no panic on any input; checked arithmetic
and no indexing on external data; no new dependency.

**Scale/Scope**: millions of messages per capture; about 3 annotations per message; one decoder, one generator, one
item kind (`modbus`), three options, two inputs, about 100 message keys in six languages (function names and exception
codes included).

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: every length, index and sum on item data is checked (a message is at most 256
  bytes, a count from a response is checked against the bytes that came); the merged reader never trusts a stream's
  order beyond what the sink guarantees; the section reader of `DECO` keeps its rule of validating before trusting;
  a file with version 2 opens in this version, and an older version rejects it as newer (clean message), never as
  garbage; a random-item-stream test (a million items); the fault containment of 007 stays the last line.
- [x] **II. Hardware**: not affected.
- [x] **III. Test-First**: the CRC/function vectors, the hand-built streams, the merge and persistence tests are
  written first (tasks order them so); every bug gets a regression test; fmt + clippy + test run in CI.
- [x] **IV. Architecture**: the logic is in `la-decoders`, free of any UI toolkit; the contract changes (item roles,
  merged input, stacked generator) are documented in `docs/decoder-api.md` and versioned (API 1.4); the host change is
  one command and the wiring of streams; the panel only draws what the catalogue says (roles and their labels).
- [x] **V. Simplicity**: no dependency; one new `Input` variant instead of a general graph; the second input is
  limited to roles of one kind; the generator reuses the UART renderer; function readings are a table, not a script.
- [x] **VI. Observability**: faults are logged by the framework with code and counts, never with signal data; a refused
  input gives an actionable message naming the role (`inputs.tx: ...`).
- [x] **VII. Localization**: every name, label, choice, function name, exception code and annotation text has a key in
  en, de, fr, es, ja, uk; arguments are numbers (locale independent); long German labels are checked in the panel.
- [x] **VIII. Rendering**: annotations go through the existing indexed store; the lane planner of 007/016/019 is used
  unchanged, so the O(log N + W) bound holds; the decoder's own cost per message is constant; benchmark baseline
  recorded.
- [x] **IX. Decoding**: the annotation model is used as it is (hexagon blocks and points on the lane; nothing on the
  channels); faults are contained and cancellable; recorded-stream tests include malformed and truncated input.
- [x] **X. Export**: the items it already reads are produced in the existing form (kind `modbus`), so the decoded-log
  export of 009 will include Modbus without a change.
- [x] **XI. Virtual device**: the decoder has a generator, seeded and reproducible, with a round-trip test; signals are
  labelled simulated as the other generators' are (FR-018).
- [x] **XII. Original design & third-party code**: written from the Modbus application protocol and serial-line
  specifications (public documents); no code from PulseView/sigrok or elsewhere; the texts are this project's own.
- [x] **Platforms**: works on Windows 10/11 and Debian 13; no OS-specific code.

No violations. Complexity Tracking lists the one framework generalisation, with why the simpler way was not enough.

## Project Structure

### Documentation (this feature)

```text
specs/021-modbus-rtu-decoder/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── descriptor.md       # inputs, options, item kind, generator and framework interfaces
│   └── messages.md         # annotation texts and keys
├── checklists/requirements.md
└── tasks.md                # by /speckit-tasks
```

### Source Code (repository root)

```text
crates/decoders/src/
├── descriptor.rs            # Input::ItemRoles { kind, roles }; validation; API 1.4
├── setup.rs                 # Setup::inputs, Setup::below(); validation of inputs
├── stack.rs                 # ItemInput: merge of up to two streams; stack_order/dependants use below()
├── input.rs                 # ItemChunk: from (per item), sample_rate_hz
├── run/{job,worker}.rs      # run_item_pass over an ItemInput; JobSpec inputs
├── persist/deco.rs          # section version 2: flag bit 1, the inputs block
├── registry.rs              # register Modbus; register_stacked_generator; claims give way
├── decoders/
│   ├── mod.rs               # pub mod modbus
│   └── modbus/
│       ├── mod.rs           # descriptor, create, Run (process_items, final_through, finish)
│       ├── crc.rs           # CRC-16/MODBUS
│       ├── functions.rs     # the function table: names, request/response readings, exceptions
│       ├── framing.rs       # per-input builders: bytes → messages at the silences
│       ├── pairing.rs       # direction, request/response pairing, no answer
│       ├── items.rs         # the stack item and its payload
│       └── text.rs          # message keys, forms of the text, styles
└── generators/
    ├── uart.rs              # the frame renderer is made public (Framer)
    └── modbus.rs            # slots of conversations, expected, expected_errors, the stacked claim
crates/decoders/tests/
├── modbus.rs, modbus_crc.rs, modbus_functions.rs, modbus_framing.rs, modbus_pairing.rs, modbus_errors.rs,
│   modbus_chunking.rs, modbus_round_trip.rs, modbus_options.rs, modbus_stacking.rs, input_merge.rs,
│   deco_inputs.rs, common/modbus.rs
crates/decoders/benches/decode_modbus.rs   # with its baseline
crates/host/src/{decoders.rs,decoder_sessions.rs,shell.rs}   # streams of all inputs, dependants, SetDecoderInput
crates/host/tests/decoder_modbus.rs
crates/app/src/app.rs        # one chooser per input role
resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl   # decoder-modbus-* and ann-modbus-* keys
docs/decoder-api.md          # item roles, merged input, stacked generator (API 1.4)
docs/user-guide.md           # a section "Decoding Modbus RTU"
roadmap.md                   # row 021
```

**Structure Decision**: a module per decoder under `decoders/` and one file per generator, as before; the protocol
knowledge (CRC, function table) is in files of its own so it is tested without the framework; the framework changes
are small edits in the files that already own the concern.

## Complexity Tracking

| Departure | Why it is needed | Simpler way rejected because |
|-----------|------------------|------------------------------|
| A second kind of `Input` and `Setup::inputs` | The user asked for two sources (TX and RX); a decoder with one `source` cannot name two | Merging TX and RX in an extra "bus" decoder adds a decoder the user must understand; one `source` plus a second decoder duplicating the first's role is the same change under another name |
| `register_stacked_generator` | A generator above others must replace the signal of the UART decoders under it | Letting both claims fill the same channel ORs two signals into garbage |
