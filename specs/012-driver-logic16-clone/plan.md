# Implementation Plan: mcupro Logic16 Clone Driver

**Branch**: `012-driver-logic16-clone` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/012-driver-logic16-clone/spec.md`

## Summary

A new crate `la-driver-logic16` implements the device contract of feature 004 for the mcupro Logic16 clone: 16
channels, up to 100 MHz with up to 3 channels (enabled channels × rate ≤ 300 MHz), streaming, a Cypress FX2 with no
firmware of its own and an FPGA whose design is stored on the board. The driver lists boards by their position on the
bus, prepares each board it finds on a background worker by downloading the open-source `la16fw` FX2 firmware (built
from source, shipped with the application), checks the board with a handshake and register 0, and streams samples from
bulk endpoint `0x82`, unpacking the interleaved 16-bit words into sample words. It follows the shape of the WeAct
driver (013): its own USB seam over `nusb`, replayed recordings for tests, a preparation worker, typed errors in six
languages, a udev rule, WinUSB on Windows, and opt-in tests on the Arduino Nano rig extended to sixteen outputs.

Findings of planning that shaped the design (details in [research.md](research.md)):

- The maintainer's board (Actel variant) uses the FPGA register layout that libsigrok calls "new"; libsigrok's mcupro
  path uses the other one, which is why nothing streamed at first. With the right layout `la16fw` built from source
  streams at exactly the expected rates (32 MB/s at 16 × 16 MHz, 37.5 MB/s at 3 × 100 MHz). Saleae's firmware is not
  needed; the spec was amended (FR-005 rule and table, FR-010 preparation, FR-025, the assumptions).
- Register reads on this board are unreliable except register 0; the driver relies on no read beyond a yes/no check.
- On Windows the reported USB strings are stale, so the driver downloads its firmware to every board it first sees in a
  run instead of guessing which firmware is running.
- Two items need the maintainer at the board: priming after a cold power-up, and the bit order on live signals.

## Technical Context

**Language/Version**: Rust, stable; MSRV 1.85 (the workspace's).

**Primary Dependencies**: existing only: `nusb` 0.2 (already used by `la-driver-weact`), `la-core`, `la-devices`,
`la-diagnostics`, `tracing`; dev-only `serialport` 4 and `sha2`, as in the WeAct crate. No new crate in the workspace's
dependency graph.

**Storage**: none new. The firmware image (16,312 bytes) is a repository file embedded with `include_bytes!`.

**Testing**: `cargo test` with no hardware (scripted `RecordedUsb` exchanges, the shared conformance suite, property
tests of the cipher and the unpacker, hostile input, injected failures); opt-in rig tests (`#[ignore]`, `LA_RIG_PORT`).

**Target Platform**: Windows 10/11 (WinUSB) and Debian 13 (usbfs, udev rule); x86-64.

**Project Type**: desktop-app (Rust workspace). This feature adds one driver crate, one line of composition, a udev rule,
two documents, and an extension of the rig sketch.

**Performance Goals**: sustain 37.5 MB/s (3 × 100 MHz) and 32 MB/s (16 × 16 MHz) on a direct USB 2.0 port without the
computer causing the stop; unpacking at least 2× faster than the highest stream rate on the CI machine (a benchmark
records it); stop within the contract's 100 ms in replayed tests.

**Constraints**: no panic on device data; no `unsafe`; bounded memory (at most about 12 MB of transfer buffers);
`scan` under 1 s, `start`/`stop` under 2 s, `read` under 50 ms; no change to the device contract, the WeAct driver or any
other driver; nothing of Saleae's software in the repository.

**Scale/Scope**: one device model, 16 channels, 16 rates, a channel limit, one firmware image, 10 new error codes in six
languages, two documents, a rig sketch extension.

## Constitution Check

*GATE: passed before Phase 0 research and re-checked after Phase 1 design.*

- [x] **I. Stability & Data Integrity**: every parser of device data (replies, the stream) returns typed errors and has
  malformed, truncated, boundary and property tests; no `unwrap`/indexing/unchecked arithmetic; a stopped stream, an
  unplug or a driver fault ends the capture with what was captured, marked incomplete, and the books balance (one gap
  of the never-captured positions); faults are contained by the registry's supervisor.
- [x] **II. Hardware**: the application uses only the device abstraction; capabilities (16 channels, the rate list,
  `max_rates`, no trigger, streaming) are declared and enforced by the core with the existing `max_rates` field;
  hardware-free tests and a manual procedure are deliverables; the WeAct and RP2350B drivers and the contract are not
  changed.
- [x] **III. Test-First**: the seam, the cipher, the rate table and the unpacker get their tests before the driver code;
  conformance and failure injection run on both systems in CI.
- [x] **IV. Architecture**: logic in a UI-independent crate; USB behind a seam implemented once over `nusb`; preparation
  and streaming on cancellable workers; bounded memory; the host API does not change (`add_provider` already exists).
- [x] **V. Simplicity**: no new dependency; the seam duplicates the WeAct one in shape (justified in Complexity
  Tracking).
- [x] **VI. Observability**: board appearance, preparation steps and times, register 0, capture parameters and counts,
  every failure with its code and the plain bytes of a wrong answer; never sample data.
- [x] **VII. Localization**: ten error codes in en/de/fr/es/ja/uk with the parity test; the device name is a proper name;
  documentation in English.
- [x] **VIII. Rendering**: not affected; samples enter the storage core as for every device.
- [x] **IX. Decoding**: not affected; decoders run on these captures like any other.
- [x] **X. Export**: not affected.
- [x] **XI. Virtual device**: not affected; captures are not simulated and record the device.
- [x] **XII. Original design & third-party code**: the driver is written from the protocol facts; no libsigrok or
  PulseView code is copied; no Saleae code, firmware, asset or name is used (the device is named "mcupro Logic16 clone";
  "Logic16" identifies the board it clones). The register layout was learned by observing the vendor software's USB
  exchange on the maintainer's machine; only facts enter the repository (research R3). Reused items below.
- [x] **Platforms**: Windows 10/11 and Debian 13; OS specifics in the `nusb` module and in packaging/documentation (WinUSB,
  udev rule); device-access instructions are deliverables.

### Third-party items (Principle XII)

| Item | Origin and version | Why reused | Licence | Handling |
|------|--------------------|------------|---------|----------|
| FX2 firmware image built from `la16fw` | <https://github.com/gregani/la16fw> commit `1dd24a0de974cc55848f2ab7fe3db038bec94217`, `fx2lib` submodule `e015d5c64dba30edaa6b9ecb8aee2ff01877a68d` | the board has no firmware; `la16fw` speaks the Logic16 protocol and works on the maintainer's board | GPL-2.0-or-later (fx2lib LGPL-2.1-or-later); compatible with GPL-3.0 | built by `firmware/build.sh` with SDCC 4.5 (mechanical SDCC 4 fixes in the build copy only); image, SHA-256, commits, licence texts and an offer of the source in `crates/driver-logic16/firmware/`; a test checks the checksum; loaded into another processor, not linked |
| Protocol facts: cipher, commands, register layouts, rate rule, stream format | libsigrok `src/hardware/saleae-logic16/` (master of 2026-12-08), `la16fw` source | the only public description | GPL-3.0-or-later / GPL-2.0-or-later (facts, not code) | reimplemented in safe Rust from `contracts/usb-protocol.md`; tested |
| Which register layout this board uses | observation of the USB exchange of the maintainer's own copy of Saleae Logic 1.2.10 (2026-12-08) | libsigrok's mcupro layout does not work on this board | facts about the device | recorded as a table; nothing of the software kept or shipped |
| `nusb` 0.2, `serialport` 4 (dev), `sha2` (dev) | crates.io, already in the workspace | USB; rig tests; checksum test | Apache-2.0 OR MIT; MPL-2.0; MIT OR Apache-2.0 | as in the WeAct crate |

## Project Structure

### Documentation (this feature)

```text
specs/012-driver-logic16-clone/
├── plan.md              # This file
├── research.md          # Phase 0: decisions, observations, open items
├── data-model.md        # Phase 1: board states, descriptor, rate setting, unpacking, accounting
├── quickstart.md        # Phase 1: how to validate, from no hardware to the rig
├── contracts/
│   ├── usb-protocol.md      # commands, cipher, registers, rates, the stream
│   ├── driver-behaviour.md  # the device contract applied: timing, states, errors, accounting
│   └── rig.md               # sixteen-input wiring, sketch additions, opt-in tests
├── checklists/requirements.md
├── spec.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
└── driver-logic16/                    # new: package la-driver-logic16
    ├── Cargo.toml
    ├── firmware/
    │   ├── la16fw-fx2.fw              # the image built from source (raw binary, 16,312 bytes)
    │   ├── SOURCE.md                  # commits, SHA-256, build, licence, offer of source
    │   ├── build.sh                   # SDCC 4 build without make (fx2lib's Makefile needs sdcclib)
    │   ├── COPYING                    # GPL-2.0
    │   └── COPYING.LESSER             # LGPL-2.1 (fx2lib)
    ├── src/
    │   ├── lib.rs                     # `provider()`; `Logic16Provider` (DeviceProvider)
    │   ├── error.rs                   # the ten codes
    │   ├── protocol.rs                # cipher, commands, register constants, rate table, setup sequence (pure)
    │   ├── unpack.rs                  # interleaved 16-bit words to sample words (pure, stateful across transfers)
    │   ├── usb.rs                     # the seam: UsbBackend, UsbLink (control_out, command, open_stream), BulkStream
    │   ├── nusb_backend.rs            # the only code that uses nusb
    │   ├── firmware.rs                # the embedded image, its checks, the download
    │   ├── boards.rs                  # table of boards
    │   ├── prepare.rs                 # the preparation worker (download, return, handshake, register 0)
    │   ├── device.rs                  # `Logic16Device`: start / read / stop, accounting
    │   ├── recording.rs               # text recordings (plain EP1 bytes) and RecordingUsb for the rig
    │   └── testing.rs                 # feature `test-support`: RecordedUsb
    ├── benches/unpack.rs              # unpacking throughput (`harness = false` + baseline.json, as the other crates' benches)
    └── tests/
        ├── protocol.rs  unpack.rs  provider.rs  preparation.rs  acquisition.rs  failures.rs
        ├── conformance.rs  firmware.rs  hostile.rs  docs.rs
        ├── recordings/                # replayable exchanges; the first are written from the contract, then from the rig
        └── rig.rs                     # opt-in (#[ignore], LA_RIG_PORT)
rig/arduino-nano/la_rig/la_rig.ino     # sixteen outputs, HOLD16/WALK16/COUNTER16/SQUARE16, LA-RIG 2
rig/arduino-nano/README.md             # wiring for sixteen inputs, new commands
crates/driver-weact/tests/rig.rs       # accept LA-RIG 1 or 2 (the only change near the WeAct driver)
docs/drivers/logic16.md                # access, limits, errors, firmware origin and licence
docs/drivers/logic16-verification.md   # manual procedure and record template
packaging/linux/60-logic-analyzer-logic16.rules   # uaccess for 21a9:1001
packaging/debian/…                     # install the rule; copyright entry for the firmware
packaging/windows/README.md            # WinUSB note for the Logic16 clone
crates/app/src/main.rs                 # registers the provider (one line)
resources/i18n/*/errors.ftl            # ten codes x six languages
```

**Structure Decision**: a new crate, like the WeAct driver, so that `la-devices`, its contract and the other drivers stay
unchanged (FR-032) and the USB code stays in driver crates. The WeAct test of the rig greeting is the only edit outside
the new crate besides composition, packaging, documentation and translations; it is needed because the sketch's
version rises.

## Complexity Tracking

| Item | Why needed | Simpler alternative rejected because |
|------|------------|--------------------------------------|
| A second USB seam shaped like the WeAct one | this board needs bulk OUT/IN commands, the WeAct seam has only control transfers and one stream | extracting a shared FX2 crate now changes the WeAct driver for one other user; a later feature can extract it once both seams are proven |
| A preparation worker and listing during re-enumeration | as for the WeAct board: downloads take about half a second plus the return, `scan` has 1 s | doing it in `scan`/`start` breaks the contract's timing |
| Downloading to every board first seen in a run | the reported strings are stale on Windows, so "which firmware runs" cannot be known; a download is cheap and leaves a known state | trusting the strings would capture with an unknown firmware on Windows |
| Extending the shared rig sketch | the spec wants all sixteen channels on the rig | a second sketch or a second Nano doubles the rig for no gain |
