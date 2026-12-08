---

description: "Task list for the mcupro Logic16 Clone Driver"
---

# Tasks: mcupro Logic16 Clone Driver

**Input**: Design documents from `/specs/012-driver-logic16-clone/`

**Prerequisites**: plan.md, spec.md, research.md (R1–R13 and the open items), data-model.md, contracts/
(`usb-protocol.md`, `driver-behaviour.md`, `rig.md`), quickstart.md

**Tests**: REQUIRED (constitution Principle III). In every phase the test tasks come first and MUST fail (usually they
do not compile yet) before the implementation tasks start. If a test passes at once because earlier work already covers
it, run a mutation check (break the guarded line, see the test fail, restore) before relying on it. Expected values (the
cipher vectors, the rate table, the setup sequence, the bytes of a download, identities, sample sequences) are written
**by hand** from the contracts, never computed by the code under test.

**Organization**: tasks are grouped by user story (US1–US5, numbered as in spec.md), in the order Setup, Foundational,
**US1** (capture from a ready board, P1), **US2** (first connection: preparation, P1), **US3** (failures, P2), **US4**
(recordings, the rig, the manual procedure, P2), **US5** (documentation, P3), Polish. One task needs the owner at the
board early (T004, cold-start priming), because its answer can add work to US2.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: user story from spec.md
- All paths are relative to the repository root.

## Path Conventions

The driver is the new crate `crates/driver-logic16/` (package `la-driver-logic16`): sources in `src/`, tests in
`tests/`, the firmware in `firmware/`, recordings in `tests/recordings/`. The rig is `rig/arduino-nano/`. Documents:
`docs/drivers/`. Packaging: `packaging/`, `scripts/build-deb.sh`, `scripts/check-package.sh`. Strings:
`resources/i18n/<lang>/errors.ftl`. "The USB contract" is `specs/012-driver-logic16-clone/contracts/usb-protocol.md`,
"the behaviour contract" `contracts/driver-behaviour.md`, "the rig contract" `contracts/rig.md`; decisions are
`research.md` R1–R13. **The WeAct crate `crates/driver-weact/` is the model**: when a task says "as in WeAct", read the
named WeAct file first and follow its structure, names and test style; do not import from it (the crates stay
independent, plan Complexity Tracking).

## Lint reminder (applies to every Rust task)

The workspace denies `unwrap`, `expect`, indexing (`v[i]`), unchecked arithmetic, `panic!` and `unsafe` in production
code; use `get`, `checked_*`, `saturating_*`, `u128` intermediates and `?`. Test code may relax lints with the file-level
`#![allow(...)]` the other tests use. **MSRV 1.85** (no `let` chains; `cargo +1.85 check -p la-driver-logic16
--all-targets`). Never commit while clippy fails: a helper that only a later task uses gets `#[expect(dead_code, reason =
"used by T0xx")]`, removed by that task. Every public item has a doc comment (`#![deny(missing_docs)]`). Every error is a
`la_core::Error` with a code of research R12 or an existing `device.*` code; codes are string **literals** in `error.rs`;
the messages exist in six languages from the task that first uses a code, so the parity check is green at every commit.
No sample data in any error or log. Run `cargo fmt` before the next edit. Python scripts that edit files use
`read_bytes`/`write_bytes` (keep LF). Commits are signed (never bypass); subjects `type(scope): …`
(`scripts/check-commits.sh`). Nothing of Saleae's software (files, the extracted firmware, the USBPcap captures, the
`.logicdata` file the owner saved) is ever added to the repository.

---

## Phase 1: Setup

- [X] T001 Create the crate `crates/driver-logic16/` as in WeAct (`crates/driver-weact/Cargo.toml`, `src/lib.rs`):
  package `la-driver-logic16`, description "Driver for the mcupro Logic16 clone (Cypress FX2, la16fw firmware)",
  workspace edition/MSRV/licence/publish; dependencies `la-core`, `la-devices`, `la-diagnostics`, `nusb = "0.2"`,
  `tracing`; feature `test-support = []`; dev-dependencies `la-devices` with `test-support`, itself with `test-support`,
  `serialport = { version = "4", default-features = false }`, `sha2` (same versions as WeAct); `[lints] workspace = true`;
  add it to the workspace members. `src/lib.rs` with `#![deny(missing_docs)]`, a crate doc naming the board, the
  contracts and that "Logic16" only identifies the board it clones (no Saleae trademark use beyond that), and the empty
  modules of the plan (`error`, `protocol`, `unpack`, `usb`, `nusb_backend`, `firmware`, `boards`, `prepare`, `device`,
  `recording`, `testing` behind `test-support`). `cargo build -p la-driver-logic16` and clippy with `-D warnings` pass.
- [X] T002 Build the firmware from source (research R2, open item 3): in a new empty directory outside the repository,
  `git clone https://github.com/gregani/la16fw`, check out `1dd24a0de974cc55848f2ab7fe3db038bec94217`, `git submodule
  update --init` and check that `fx2/fx2lib` is at `e015d5c64dba30edaa6b9ecb8aee2ff01877a68d`. Write
  `crates/driver-logic16/firmware/build.sh` on the model of `crates/driver-weact/firmware/build.sh`: usage `build.sh
  <checkout> <out.fw>`; in the build copy only, the two SDCC 4 fixes (`__interrupt X` → `__interrupt(X)` in `fx2/fw.c`
  and the fx2lib headers/sources; the parenthesised bit addresses in `fx2lib/include/fx2regs.h`); compile fx2lib
  (`delay eputils gpif i2c serial setupdat` C files, `int4av usbav` assembler, the `lib/interrupts/*.c`) into
  `fx2.lib` with `sdar`; assemble `fx2/dscr.a51`; compile `fw logic16 fpga gpif_stuff debug_i2c`; link with
  `--code-size 0x3c00 --xram-size 0x0200 --xram-loc 0x3c00 -Wl"-b DSCR_AREA=0x3e00" -Wl"-b INT2JT=0x3f00"`; `makebin -p`.
  Run it with SDCC 4.5 and put the result as `crates/driver-logic16/firmware/la16fw-fx2.fw` (expect 16,312 bytes,
  starting with an 8051 `LJMP` at 0). Copy `LICENSE` of la16fw as `firmware/COPYING` (GPL-2.0) and fx2lib's
  `COPYING.LESSER`. Write `firmware/SOURCE.md` on the model of the WeAct one: what the image is, the repository and the
  two commits, the date, the SDCC version, the SHA-256 of the image, the statement that nothing in the source was changed
  in function (only the SDCC 4 syntax in the build copy), the licences quoted from the file headers ("GPL version 2 or
  (at your option) any later version"; fx2lib LGPL-2.1-or-later), that the FPGA part of la16fw is not shipped, and the
  offer of the source with the exact `build.sh` command. Record the SHA-256 in `research.md` R2 and open item 3.
- [X] T003 Add the crate to the places that list crates or firmware, following every place that names `driver-weact`:
  the MSRV/CI job lists if they enumerate crates (`.github/workflows/*`), `deny.toml` if it enumerates paths, and
  `docs/third-party-notices.md` (a la16fw entry like the fx2lafw one: origin, commits, licence, where `SOURCE.md` is).
  `cargo test --workspace` stays green.

**Checkpoint**: the crate builds; the image is in the repository with its source record and licences.

---

## Phase 2: Foundational (blocks every story)

- [X] T004 **Needs the owner at the board** (research open item 1; do it as soon as T002 exists, before US2): with the
  board unplugged and plugged in (cold start) and no other program open, use a throw-away probe outside the repository
  (the owner may reuse the planning probe) to download `firmware/la16fw-fx2.fw`, then run the capture sequence of the USB
  contract **without priming** for 16 channels at 1 MHz and 3 channels at 100 MHz. If data streams at the expected rate,
  write in `research.md` R9 "priming not needed after a cold start (observed <date>)" and drop the priming row from the
  USB contract. If it does not stream, record a USBPcap capture of Saleae Logic starting with a freshly plugged board
  (kept outside the repository), decrypt the EP1 commands (the cipher of the USB contract), write the priming sequence
  that was observed into the USB contract and R9 as facts, and add a task "implement priming" to US2 after T020. If data
  still does not stream with the observed priming, stop and ask the owner before any further work (the plan's premise
  would no longer hold). Also note the descriptor's `bcdDevice` after the download (the **[verify]** of the identity
  table). Record what was run, the date and the outcome in `research.md` R9 in every case.

### Tests first

- [X] T005 [P] `crates/driver-logic16/tests/protocol.rs`: `encrypt` of `7D 55` is `61 D4`, of `01` is `D5`, of `02` is
  `D8`, of `80 01 0F 24` is `5A 32 F3 CF`, of `81 01 00` is `55 E0 C4`; `decrypt([0x40]) == [0xAA]`; `decrypt(encrypt(x))
  == x` for every length 0..=64 over 10,000 inputs from a fixed-seed LCG written in the test; the state restarts per
  message (encrypting `01` twice gives `D5` twice). The rate table of the USB contract for all 16 rates as hand-written
  `(rate, mode, divisor_register)` triples (500 kHz → `(0x00, 199)`, 8 MHz → `(0x04, 19)`, 16 MHz → `(0x04, 9)`, 40 MHz →
  `(0x04, 3)`, 100 MHz → `(0x00, 0)`, …); every other rate (0, 1, 499,999, 3 MHz, 60 MHz, 160 MHz, `u64::MAX`) is an error,
  never a panic. `setup_commands(rate, mask)` for 16 MHz and mask `0xFFFF` equals, command by command, `[02], [80 01 0F
  04], [80 01 04 04], [80 01 0B 09], [80 01 01 FF], [80 01 06 FF], [80 01 0F 0C], [80 01 0F 04]`; `start_commands()` is
  `[01], [80 01 0F 24]`; `stop_commands()` is `[02], [80 01 0F 00]`. `channel_limit_ok(enabled, rate)`: 3 × 100 MHz yes,
  4 × 100 MHz no, 7 × 40 MHz yes, 16 × 16 MHz yes, 16 × 20 MHz no, 0 channels no. `MAX_RATES` equals `[(3, 100 MHz), (6,
  50 MHz), (7, 40 MHz), (9, 32 MHz), (12, 25 MHz), (15, 20 MHz), (16, 16 MHz)]` and for each count 1..=16 equals the
  highest listed rate with `count × rate ≤ 300 MHz` (computed in the test by a plain loop over the hand-written list).
  `register0_supported`: `0x40` and `0x41` yes; `0x00`, `0x42`, `0xC0`, `0xFF` no. `buffer_plan(enabled, rate)`: a
  multiple of 512, at least 512, count 4..=32; 3 × 100 MHz → 375,296 bytes × 32; 1 × 500 kHz → 1,024 × 30 (hand-worked:
  62,500 B/s × 10 ms = 625 → 1,024; 31,250 B / 1,024 → 30).
- [X] T006 [P] `crates/driver-logic16/tests/unpack.rs`: one channel (channel 0): the word `0x8001` (bytes `01 80`) gives
  16 samples whose bit 0 is `1, 0 × 14, 1`; channels {0, 5}: two words per round, channel 5 lands in bit 5; all 16
  channels: a hand-built round of 16 words (word `i` = `1 << (15 - i)`) gives the walk `1 << 0, 1 << 1, …` across the 16
  samples; channels {3, 8, 15}: disabled bits are 0 in every sample; a round split across two transfers at every byte
  position 1..(2n−1) gives the same samples as unsplit (implemented at every word border 2, 4, …, 2n−2: a transfer of odd length is an error by data-model rule 4); three rounds in one transfer give 48 samples; an odd-length
  transfer is `device.transport` with the length in the detail; an empty transfer yields nothing; 10,000 random streams
  (fixed seed) never panic and yield `16 × (bytes / (2 × enabled))` samples.
- [X] T007 [P] Error codes (research R12): `crates/driver-logic16/src/error.rs` with the ten codes as `pub const` string
  literals (`logic16.access_denied`, `logic16.driver_missing`, `logic16.in_use`, `logic16.firmware_invalid`,
  `logic16.not_renumerated`, `logic16.preparing`, `logic16.no_answer`, `logic16.unsupported_board`, `logic16.no_data`,
  `logic16.stream_stopped`) and one constructor each (kind Device, English `detail`), as in WeAct `src/error.rs`;
  messages with the advice of R12 in `resources/i18n/{en,de,fr,es,ja,uk}/errors.ftl`; a unit test that the codes are
  unique and in the `logic16.` domain. The host error-code test and `cargo test -p la-i18n` pass.

### Implementation

- [X] T008 `crates/driver-logic16/src/protocol.rs`: the constants of the USB contract (identity `21a9:1001`, endpoints
  `0x01`/`0x81`/`0x82`, the commands, the register numbers and bit values, the handshake, CPUCS `0xE600`, request `0xA0`,
  timeouts, silence limits and renumeration times of the behaviour contract), `SAMPLE_RATES: [u64; 16]`, `MAX_RATES`,
  `encrypt`/`decrypt` (wrapping arithmetic on `u8`), `rate_setting`, `setup_commands`, `start_commands`, `stop_commands`,
  `channel_limit_ok`, `register0_supported`, `buffer_plan`. Pure, no I/O. T005 passes.
- [X] T009 `crates/driver-logic16/src/unpack.rs`: `Unpacker::new(enabled_mask)` keeping the partial round across
  transfers; `push(&[u8], out: &mut Vec<u32>) -> Result<usize>` (the sample word of `Device::read`, bit `c` = channel `c`) per the data model
  (bit 15 first, ascending channels, disabled bits 0, odd length an error); no indexing, `chunks_exact` and `get`. T006
  passes.
- [X] T010 `crates/driver-logic16/src/usb.rs`: the seam of research R10, as in WeAct `src/usb.rs` (read it first):
  `BoardKey` (`logic16:<bus>-<p1>.<p2>…`, hostile-text tests), `UsbInfo` (key, IDs, strings, address, driver name;
  `is_logic16()`), `StreamEvent`, `UsbBackend` (`list`, `open`), `UsbLink` (`control_out(request, value, index, data,
  timeout)` for the download; `command(wire: &[u8], reply_len: usize, timeout) -> Result<Vec<u8>>`, which sends the
  given bytes on EP `0x01` and returns the bytes read from EP `0x81` **unchanged**: the seam knows nothing of the
  cipher, the driver calls `protocol::encrypt` before and `protocol::decrypt` after (research R10), and the double of
  T011 decrypts what it receives so that its scripts are written in plain bytes; `open_stream(BufferPlan)`), `BulkStream` (`submit_all`, `wait`, `close`), `Timer`
  and `SystemTimer`. Unit tests in the file as in WeAct.
- [X] T011 `crates/driver-logic16/src/testing.rs` (feature `test-support`): `RecordedUsb` as in WeAct `src/testing.rs`,
  with EP1 steps: an expected command written in **plain** bytes (the double decrypts what the driver sent and compares)
  and its reply in plain bytes (the double encrypts it), a stalled command, a wrong-length reply; plus the WeAct steps
  (appear, disappear, renumerate, control answers/errors, bulk chunks, empty, short, timeout, disconnect, typed error,
  hang, panic) and the controllable clock; `written()` lists plain commands. Its own unit tests: steps consumed in order,
  an unexpected command reported with its plain bytes, hang released by its handle.
- [X] T012 `crates/driver-logic16/src/nusb_backend.rs`: as in WeAct `src/nusb_backend.rs`: list, open, claim interface 0,
  vendor `control_out` through the interface, `command` as a bulk OUT transfer on `0x01` then (when `reply_len > 0`) one
  bulk IN on `0x81` of 64 bytes whose actual length must equal `reply_len` (else `device.transport` with both lengths), a
  stall cleared with `clear_halt`; the stream on `0x82`; `map_usb_error` (Disconnected → `device.disconnected`,
  PermissionDenied → `logic16.access_denied`, Busy → `logic16.in_use`, Windows not on WinUSB → `logic16.driver_missing`
  naming the driver, else `device.transport`) tested as a table in the file.

**Checkpoint**: protocol, unpacker, seam, double and backend exist; the cold-start question is answered.

---

## Phase 3: User Story 1 - Capture from a Logic16 clone (Priority: P1)

**Goal**: a ready board is listed with its capabilities, configured within them (including the channel limit) and
captured like any device; the stored capture equals the signal.

**Independent Test**: with a scripted ready board, capture 16 channels at 1 MHz and 3 channels at 100 MHz, 100,000
samples each; the stored capture equals the input sample for sample.

### Tests for User Story 1 (write first; they must fail)

- [X] T013 [P] [US1] `crates/driver-logic16/tests/provider.rs`: a scripted board already marked ready (the test helper
  prepares it through the script) is listed once as `logic16:<bus>-<chain>` (hand-written), name "mcupro Logic16 clone",
  `simulated = false`, capabilities of the data model (16 channels, the 16 rates, `max_rates` as in T005, no triggers, no
  buffer depth) and `DeviceDescriptor::validate` passes; two boards give two identities and the names "(1)" and "(2)";
  devices with other IDs are never opened; an unreadable bus gives the known boards or `device.transport`; `scan` under
  200 ms; `open` of an unknown id is `device.not_found`.
- [X] T014 [P] [US1] `crates/driver-logic16/tests/acquisition.rs`, through `DeviceRegistry` and the real acquisition engine:
  16 channels at 1 MHz with a hand-built stream (rounds of 16 words encoding a known pattern) stored equal sample for
  sample; 3 channels (0, 1, 2) at 100 MHz likewise; channels {1, 9} only: other bits zero; the log shows, in order, the
  plain commands of the USB contract's "one capture" for that rate and mask, the transfers submitted **before** `01`,
  then `80 01 0F 24`; a set length that ends mid-round truncates and ends with `Finished`; stop closes within 100 ms and
  the log ends with `02`, `80 01 0F 00`; two captures in a row work; 4 channels at 100 MHz, 17 MHz, channel 16 and no
  channel are refused by the core with nothing sent, each with the contract's configuration error whose text (English)
  gives the change that makes it valid (for 4 × 100 MHz: fewer channels or a lower rate; FR-006); the capture is not simulated and records device id, name, rate.
- [X] T015 [P] [US1] `crates/driver-logic16/tests/conformance.rs`: `la_devices::harness::conformance::run_all` against the
  provider with a scripted ready board and a finite capture of 10,000 samples, as in WeAct `tests/conformance.rs`.

### Implementation for User Story 1

- [X] T016 [US1] `crates/driver-logic16/src/boards.rs` (ready part) and `src/lib.rs`: the table (key, state, `last_seen`),
  reconciliation from `list` (only `21a9:1001`; strings logged, never used), descriptors with numbering,
  `Logic16Provider` (`name` = `"logic16"`, `scan`, `open` of a `Ready` board), `pub fn provider()` over `nusb` and
  `with_backend` for tests. T013 passes.
- [X] T017 [US1] `crates/driver-logic16/src/device.rs`: `Logic16Device` per the behaviour contract: `start` (re-check
  `channel_limit_ok`, buffers by `buffer_plan`, `setup_commands`, `submit_all`, `start_commands`, `AppliedConfig::new`),
  `read` (wait ≤ 40 ms, `Unpacker`, count, truncate at the set length, `Finished`, `Idle`), `stop` (`stop_commands` with
  failures only logged, close the stream within 500 ms, release). T014 and T015 pass.
- [X] T018 [US1] Composition: add `la_driver_logic16::provider()` to `device_providers()` in `crates/app/src/app.rs` and
  the dependency to `crates/app/Cargo.toml`; update the app test that counts the providers (now three, names `weact`,
  `rp2350b`, `logic16`).

**Checkpoint**: a ready board is listed and captured through the application path (scripted).

---

## Phase 4: User Story 2 - First connection: the device prepares itself (Priority: P1)

**Goal**: every board first seen in a run is downloaded to, checked and made ready; what is missing is said.

**Independent Test**: scripts of a blank board, a board running another firmware, a board already prepared in this run,
no return, a wrong handshake, an unsupported board, refused access, no WinUSB, a busy board: each gives its outcome.

### Tests for User Story 2 (write first; they must fail)

- [X] T019 [P] [US2] `crates/driver-logic16/tests/preparation.rs` with `RecordedUsb`: a blank board (no strings) **and** a
  board reporting the strings "Saleae LLC"/"Logic S/16" **and** one reporting "Logic 16" are all downloaded to: the log
  shows `0xA0`/`0xE600` `01`, the image from address 0 in chunks of at most 4,096 bytes whose concatenation equals the
  file, `0xA0`/`0xE600` `00`, polls every 100 ms from 300 ms, then the plain command `7D 55` (reply `AA`), then `81 01 00`
  (reply `41`) and the board is `Ready`; a reply `40` also passes; the same board scanned again in the same run is **not**
  downloaded to again; after it disappears and reappears it is downloaded to again; no return within 5 s of the clock
  gives `logic16.not_renumerated` (not before; `scan` under 200 ms throughout); a handshake reply `00` or of the wrong
  length gives `logic16.no_answer`; register 0 replies `00`, `00`, `00` give `logic16.unsupported_board` and the board stays
  listed under the usual name "mcupro Logic16 clone" (the reason comes through `open`); replies `00`, `41` pass (up to three reads); access denied, not WinUSB (driver `libusb0` in the detail) and busy
  give their codes from `open`; an empty image and one of 16,385 bytes give `logic16.firmware_invalid` with nothing sent;
  the board stays listed with one identity while off the bus; `open` during preparation is `logic16.preparing`; a failed
  board's error is returned once by `open` and the next scan prepares again; two boards are both prepared;
  100 rapid plug/unplug events leave the list equal to what is present (SC-010); a hung download stops neither `scan` nor
  the other board; a reply left on `0x81` by an earlier command is dropped before the next command with a reply, so
  opening the board neither fails nor prepares it again, and every command with a reply follows a drain (research R14;
  the double keeps the replies of a board in order and can make one late, `src/testing.rs`). Done: the 300 ms head start
  and the 100 ms polls are pinned by return times of 1, 300, 301, 400, 401, 4,999 and 5,000 ms, and 5,001 ms fails.

### Implementation for User Story 2

- [X] T020 [US2] `crates/driver-logic16/src/firmware.rs` and `tests/firmware.rs` (test first): the embedded image, its
  run-time check (`logic16.firmware_invalid`), a test-image constructor and `download(link, &Image)` as in WeAct
  `src/firmware.rs`, with chunking tests for 0, 1, 4,096, 4,097, 16,312 and 16,384 bytes; `tests/firmware.rs` checks the
  SHA-256 against `firmware/SOURCE.md` (read from the file) and the size.
- [X] T021 [US2] `crates/driver-logic16/src/boards.rs` (full) and `src/prepare.rs`: the states of the data model (`Found`,
  `Preparing`, `Ready`, `Failed`, `Absent`) with "prepared in this run" tracked per key until the key leaves the bus; the
  preparation worker (a contained worker of `la-diagnostics` per board, as in WeAct, so a hung download cannot hold up
  another board; the clock seam): download, wait 300 ms,
  poll 100 ms up to 5 s, open, handshake, register 0 up to three reads, [priming if T004 added it]; listing rules as in
  WeAct (preparing boards stay listed while off the bus up to 5 s; failed boards while on the bus and 30 s after vanishing
  during preparation); `open` results per state; `info` logs of each step and its time and of the register-0 value.
  T019 and T013 pass. Done: written with T019 (the states are `Preparing`, `Ready` and `Failed` in the table; `Found` is a board
  seen and not yet in it, `Absent` one dropped from it); T020 added `tests/firmware.rs`.

**Checkpoint**: US1 + US2: any board becomes ready and is captured, in tests.

---

## Phase 5: User Story 3 - Failures never lose data or stop the application (Priority: P2)

**Goal**: unplug, a stream that stops (overflow), nothing arriving, transfer errors, odd lengths, panics and hangs are
contained and typed, and the data stays.

**Independent Test**: inject each failure at each step; the books balance and another capture works.

### Tests for User Story 3 (write first; they must fail)

- [X] T022 [P] [US3] `crates/driver-logic16/tests/failures.rs`, through the registry and engine, as in WeAct
  `tests/failures.rs`: unplug at start, before data, mid-stream and in stop → `device.disconnected` with stored samples
  kept and the capture incomplete; a bulk error → `device.transport`; an odd-length completion → `device.transport`; a
  stalled setup command → `device.transport` and nothing streamed; empty chunks and one timeout are not errors; the stream
  goes silent mid-capture of a set length → after the silence limit (clock seam) `Lost(requested − received)` once then
  `logic16.stream_stopped`, with stored + lost = requested checked exactly for several `received`, including a stop in the
  middle of a round (the partial round is part of the loss); open-ended capture → only the error; nothing within 2 s →
  `logic16.no_data`; replug and capture again without restart; panics and hangs at `scan`, `open`, `start`, `read`, `stop`
  and in preparation are contained, and a loop of 1,000 over varied points never crashes or freezes (SC-006);
  `logic16.in_use` at start reported without a capture; a failure while sending the stop commands is logged, not returned.
- [X] T023 [P] [US3] `crates/driver-logic16/tests/hostile.rs`: wrong data from the device never panics: replies of every
  wrong length to `7D 55` and `81 01 00`, non-UTF-8 and huge strings, a 255-hop port chain, `u16::MAX` IDs, completions of
  length 0, odd, and longer than the buffer, 10,000 random chunk sequences (fixed seed).
  Done: the 10,000 sequences go through the unpacker (odd chunks among them), and 200 random streams through the engine;
  the double gained `inject_after` and `set_reply`. It found a panic: a thread name with a NUL byte (a bus name from
  outside) made `std` panic inside `scan`; `la_diagnostics::spawn_worker` now replaces NUL in names, for every caller.

### Implementation for User Story 3

- [X] T024 [US3] `crates/driver-logic16/src/device.rs`: silence tracking with the clock (2 s to the first data, then the
  larger of 2 s and four transfer periods), `Lost`-then-error for a set length (counting the dropped partial round),
  error alone otherwise, every link error mapped, `stop` safe after a failed `read` and twice, `Drop` cancels and
  releases; fix what T023 finds. T022 and T023 pass.
  Done: the behaviour was written with T013–T016; T022 (18 tests, the loop of 1,000 in about 3 s) passed at once, and
  three mutations of `device.rs` (the loss count, the stop commands, a stream error) were each caught.

**Checkpoint**: failures are contained and typed (US1–US3).

---

## Phase 6: User Story 4 - Hardware-free tests, the rig and the manual procedure (Priority: P2)

**Goal**: recordings replay and can be made from a real board; the rig drives sixteen inputs; the opt-in tests and the
manual procedure exist.

**Independent Test**: the suite passes with no device; with `LA_RIG_PORT` and the `LA-RIG 2` sketch the rig tests pass;
without them they are skipped with a reason; the WeAct rig tests still pass.

### Tests for User Story 4 (write first; they must fail)

- [X] T025 [P] [US4] `crates/driver-logic16/tests/recordings.rs`: the text format (header with version and origin; steps
  as in WeAct plus `cmd <plain hex> -> <plain hex|none>` lines) round-trips; typed errors, never panics, for unknown
  steps, bad or odd hex, a missing header, an unknown version, a 1 MB line, 100,000 steps (limit), non-UTF-8; a
  property test (constitution III): 1,000 random valid recordings from a fixed-seed LCG (random steps, random plain
  command and reply bytes, random chunks) write then parse to the same steps.
  Done: the line limit is 1,000,000 bytes (the largest transfer, 375,296 bytes, fits) and the step limit 100,000.
- [X] T026 [P] [US4] `crates/driver-logic16/tests/replay.rs`: each file of `tests/recordings/` replays to the outcome in its
  header: a blank board prepared and a 16 × 1 MHz capture of 100,000 samples equal to the described signal; 3 × 100 MHz;
  a stream that stops (balanced books, `logic16.stream_stopped`); an unplug mid-stream; an unsupported board (register 0
  `00`); a board without WinUSB; a held board.
  Done: every `cmd` line of a file is also a command the driver must send, in the order of the file, so the hand-written
  files check the command sequence of the contract; three mutations of `protocol.rs` (the high mask, the idle command,
  the order of MODE and divisor) were each caught.
- [X] T027 [P] [US4] `crates/driver-logic16/tests/rig/patterns.rs` (unit tests always run): pure checkers over a capture of
  16-bit words, a rate and a step: `check_walk16`, `check_counter16`, `check_hold16`, `check_square16`, with the tolerance of
  the rig contract and the rule that drops runs shorter than two samples; synthetic captures: correct ones pass; a missing
  channel, a swapped pair of channels, a skipped counter value, a stuck bit, 2× run lengths, an empty capture fail with a
  message naming the defect; an intermediate value of one sample at a change passes.

### Implementation for User Story 4

- [X] T028 [US4] `crates/driver-logic16/src/recording.rs` (and `testing.rs`): parser/writer of T025, script construction
  from a recording, and `RecordingUsb`, a wrapper that writes the real exchange (commands decrypted) when
  `LA_RIG_RECORD=<dir>` is set. T025 passes.
  Done: the wrapper is `RecordingBackend` (as in WeAct; the firmware download is not recorded). With `LA_RIG_RECORD` the
  nine rig tests wrote their exchange on the real board (2026-12-08); its commands equal the sequence of the contract.
- [X] T029 [US4] `crates/driver-logic16/tests/recordings/*.rec` for the scenarios of T026, **hand-written from the USB
  contract**, each header saying so and naming the signal and outcome in words. T026 passes.
  Done: eight hand-written files (the data lines packed by a script from the described signal, written from the
  contract, not from the driver) and one recorded on the rig, `rig-walk-1mhz.rec`, as in WeAct.
- [X] T030 [P] [US4] The sketch `rig/arduino-nano/la_rig/la_rig.ino` and `rig/arduino-nano/README.md` per the rig contract:
  D10–D13 and A0–A3 as outputs; the 16-bit write order PORTD, PORTB, PORTC; `HOLD16`, `WALK16`, `COUNTER16`, `SQUARE16`;
  `STOP` clears sixteen pins; 8-bit commands leave the upper eight low; the LCD modes unchanged; greeting and `HELLO` answer
  `LA-RIG 2`. README: the sixteen-input wiring table (with D13 = the Nano's LED), the common ground, the new commands, that
  both analyzers can be wired at once.
- [X] T031 [US4] `crates/driver-weact/tests/rig/mod.rs` and `tests/rig/patterns.rs`: accept the greeting `LA-RIG 1` **or**
  `LA-RIG 2` (and the error text names both); add the case to the unit test of `parse_answer`. This is the only change in
  the WeAct crate; `cargo test -p la-driver-weact` stays green.
- [X] T032 [US4] `crates/driver-logic16/tests/rig/mod.rs` (as in WeAct: `LA_RIG_PORT`, 115200, greeting `LA-RIG 2` within 5 s,
  an `LA-RIG 1` greeting skips with "the sketch must be updated", a `STOP` guard, the skip rule) and
  `crates/driver-logic16/tests/rig.rs`, all `#[ignore = "needs the rig: set LA_RIG_PORT and run with --ignored"]`:
  `HOLD16` on each channel; `WALK16` at 1 MHz, step 100 µs, 16 channels (the bit- and channel-order check of open item 2);
  `COUNTER16` at 1 MHz over 300 ms; `SQUARE16` at 500 kHz; channels 0–7 only and 8–15 only; every second channel; 3
  channels at 5 MHz with a 20 µs step; two captures in a row alike; every capture through `provider()` and the engine
  (so preparation runs); every test ends with `STOP` and the analyzer idle; `LA_RIG_RECORD` writes the exchange.
  Done (2026-12-08): all nine pass on the real board through `provider()` and the engine, also 16 × 16 MHz `HOLD16` and
  3 × 100 MHz `SQUARE16`, which were added. Deviation: the 5 MHz capture uses a 100 µs step, not 20 µs: the Nano's loop
  adds about 13 µs to a step, so a 20 µs step is about 32 µs and outside the −20 %/+25 % tolerance. `LA_RIG_RECORD` writes the
  exchange since T028.
- [X] T033 [US4] `docs/drivers/logic16-verification.md` on the model of `docs/drivers/weact-verification.md`: setup
  (the sixteen-input rig, or a known source), numbered steps with the expected result: list; preparation within a few
  seconds after a cold plug; 16 × 1 MHz, 16 × 16 MHz, 9 × 32 MHz, 3 × 100 MHz (with a source that reaches it); the walk on
  all sixteen channels; a configuration above the limit refused with the advice; on a direct USB 2.0 port, a
  **60-second** capture at the highest rate for 3, 6, 9 and 16 channels (3 × 100, 6 × 50, 9 × 32, 16 × 16 MHz), each
  ending either with every sample or early with `logic16.stream_stopped`, flagged incomplete with the rest as one gap at
  the end, never a third outcome (SC-008); stop; unplug during a capture; replug;
  a hub or docking station at 3 × 100 MHz (ends early with `logic16.stream_stopped`, incomplete); another program holding
  the board (`logic16.in_use`); Windows without WinUSB (`logic16.driver_missing`); Debian without the rule
  (`logic16.access_denied`); clean Windows 11 / Debian 13 following only `docs/drivers/logic16.md` (time); and the record
  template.

**Checkpoint**: the suite runs without hardware; the rig and the manual procedure exist.

---

## Phase 7: User Story 5 - Documentation: access, and what the device can and cannot do (Priority: P3)

**Goal**: one page gets a user to a working board on both systems and states its limits.

**Independent Test**: a person follows the page on clean Windows 11 and Debian 13 and gets a capture.

### Tests for User Story 5 (write first; they must fail)

- [X] T034 [P] [US5] `crates/driver-logic16/tests/docs.rs`, as in WeAct `tests/docs.rs`: `docs/drivers/logic16.md` mentions
  every `logic16.*` code of `error.rs` and every `device.*` code the driver returns, WinUSB, Zadig, `udev`, `5 s`,
  `LED`, `300 MHz`,
  `100 MHz`, `16 MHz`, `1.5 V`, `6 V`, `no trigger`, `GPL`, `la16fw`; `packaging/linux/60-logic-analyzer-logic16.rules`
  contains `21a9`, `1001`, `uaccess`; `packaging/windows/README.md` mentions the clone and WinUSB; the verification
  document has the record template; `firmware/SOURCE.md` has a 64-hex-digit SHA-256 and both commit hashes.

### Implementation for User Story 5

- [X] T035 [US5] `docs/drivers/logic16.md` (English): what the board is (a clone of the Logic16; the name only identifies
  it), the variants (the Actel one is checked; others are refused with `logic16.unsupported_board` if they answer
  differently), limits (16 channels, the rate list, channels × rate ≤ 300 MHz with the table, inputs −0.9 V to 6 V, fixed
  threshold about 1.5 V, no trigger, no memory so a slow USB path ends the capture, hubs and docking stations), access on
  Windows 10/11 (already WinUSB if Saleae's software was installed, otherwise Zadig step by step) and on Debian 13 (the
  rule, reload, replug), the first connection (the application loads its firmware each time it first sees the board,
  usually about a second; it waits **at most 5 s** for the board to come back, then reports `logic16.not_renumerated`,
  FR-012), the light of the board (with the application's firmware the LED stays off; that is normal and not a fault;
  FR-030), the errors and what to do, the firmware (la16fw, GPL-2.0-or-later, built from source, shipped, nothing
  downloaded or read from other software), a link to the verification procedure. T034 passes for it.
- [X] T036 [US5] Device access packaging: `packaging/linux/60-logic-analyzer-logic16.rules` (as the WeAct rule, for
  `21a9`/`1001`, with a comment that the ID is shared with the original Logic16); install it in `scripts/build-deb.sh`,
  check it in `scripts/check-package.sh` (mode and `udevadm verify`), list it and `crates/driver-logic16/firmware/SOURCE.md`
  in `crates/app/tests/debian_package.rs`, add the lintian override line and a `packaging/debian/copyright` paragraph for
  the firmware (GPL-2.0+, fx2lib LGPL-2.1+), and a Logic16 section in `packaging/windows/README.md`. T034 passes;
  `cargo test -p la-app` passes.
  Done: also `packaging/debian/postinst` triggers the rule for `21a9:1001`; the lintian override has its comment.
- [X] T037 [P] [US5] `docs/user-guide.md` (a short "mcupro Logic16 clone" subsection under the devices: it appears in the
  list, first connection, the channel limit, a pointer to `docs/drivers/logic16.md`) and `README.md` (supported devices,
  if listed). `roadmap.md` is updated only when the pull request is merged.

**Checkpoint**: all five stories done.

---

## Phase 8: Polish & Cross-Cutting Concerns

- [X] T038 [P] `crates/driver-logic16/tests/random_scripts.rs`: 10,000 random scripts (fixed seed) through `scan`, `open`,
  `start`, `read`, `stop`: nothing panics outside contained workers, books balance, no board listed twice, every run ends
  released (as in WeAct).
  Done: one run opens the board about 6,440 times and runs about 4,848 captures (about 16 s); the script waits for the
  background preparation (up to 200 rescans) before it opens.
- [X] T039 [P] `crates/driver-logic16/benches/unpack.rs` (`harness = false`, as `crates/devices/benches/`) with a
  `baseline.json`: unpacking 16 channels and 3 channels; the measured rate is at least twice 37.5 MB/s on the CI machine;
  record the numbers in `verification.md`.
  Done: four cases (16 and 3 channels, random and all ones); baseline 196–249 MB/s on the maintainer's machine; the first
  unpacker gave only 41–43 MB/s and was rewritten (`emit_round`); a step in `bench.yml` runs it and uploads the JSON.
- [X] T040 Mutation checks for tests that passed at once (one cipher step, one rate-table row, the 300 MHz limit edge, the
  bit-15-first order, the split round, the register-0 mask, "prepared in this run", the silence limit, the `Lost`
  arithmetic with a partial round, the 5 s renumeration limit): break, see a test fail, restore; record in
  `specs/012-driver-logic16-clone/verification.md`.
  Done: all ten mutations caught; the tests that caught each are in `verification.md`.
- [X] T041 Localization review: ten codes in six languages with advice (`cargo test -p la-i18n`, the host error-code test);
  list in `verification.md` the messages most likely to be long or odd in Japanese and German; the device name is not
  translated.
  Done: both test runs pass; `stream_stopped` and `unsupported_board` are the ones to read first; the proper name
  "mcupro Logic16" is never translated, the word "clone" is (recorded in `verification.md`).
- [X] T042 Principle I, XII and licence review: no `unwrap`/`expect`/indexing/unchecked arithmetic/`unsafe` (clippy
  `-D warnings`), `cargo +1.85 check -p la-driver-logic16 --all-targets`; every parser of device data has hostile tests
  (T006, T023, T025); the third-party table of `plan.md` matches `docs/third-party-notices.md`, `firmware/SOURCE.md` and
  `packaging/debian/copyright`; `git ls-files` shows no Saleae file, no `.logicdata`, no `.pcapng`, no extracted firmware.
  Done: all clean; the only firmware files are the la16fw build and the WeAct fx2lafw image.
- [ ] T043 Verification on the real board (**needs the owner**): quickstart sections 2–4 (the board is on WinUSB through
  Saleae's INF; wire the sixteen inputs and load the `LA-RIG 2` sketch); settle open item 2 (bit and channel order) and
  the remaining **[verify]** items; correct the contracts if the board disagrees; add real recordings (`LA_RIG_RECORD`)
  next to the hand-written ones after review; run the WeAct rig tests with the new sketch; run the manual procedure of
  T033 on both systems as far as the owner's machines allow, with the record template.
- [X] T044 `specs/012-driver-logic16-clone/verification.md`: traceability of every FR and SC to its tests; SC-001, SC-008,
  SC-009, SC-011 measured or left to a person with the record of T043; mutation checks (T040); benchmark (T039);
  deviations from the plan; what is left to a person.
  Done: written; the traceability found no test of FR-016 in this crate, so
  `a_second_start_while_capturing_is_refused_and_stopping_twice_is_harmless` was added to `acquisition.rs`.
- [ ] T045 Run quickstart sections 1 and 5 (and 2–4 where T043 was done), `cargo fmt --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test --workspace`, and the pull request's CI on both systems; merge only when
  green, without `--admin`, and only when the owner asks.
  Local part done (2026-12-08): fmt, clippy and the whole workspace test run pass on Windows; section 5 and the pull
  request's CI are still to do.

---

## Dependencies & Execution Order

### Phase dependencies

- Setup (T001–T003) → Foundational (T004–T012) → US1 → US2 → US3 → US4 → US5 → Polish.
- T002 gates T004 and T020. **T004 needs the owner** and should run right after T002: if it finds that priming is
  needed, a priming task is added to US2 after T020 before T021 is finished.
- US2 builds on US1's table (T016) and device (T017); US3 hardens T017/T021; the rig tests (T032) need T017, T021, T027 and
  the sketch (T030); T031 must land with T030 so the WeAct rig tests accept the new greeting; US5 needs the codes (T007)
  and the settled behaviour (end of US3). T043 needs everything before it and the owner.

### Within each story

Tests first and failing, then the implementation. Shared files are edited one task after another: `src/boards.rs` (T016,
T021), `src/device.rs` (T017, T024), `src/testing.rs` (T011, T028), `resources/i18n/*/errors.ftl` (T007 only),
`rig/arduino-nano/*` (T030 only).

### Parallel opportunities

- T005, T006, T007 together; T013–T015 together; T022 and T023 together; T025, T026, T027 together; T030 alongside T028;
  T034 and T037 together; T038 and T039 with T041.

### Parallel example: Foundational tests

```text
T005  tests/protocol.rs   (cipher vectors, rate table, setup sequence, channel limit, register 0)
T006  tests/unpack.rs     (rounds, bit 15 first, split rounds, odd length)
T007  src/error.rs + errors.ftl (ten codes, six languages)
```

## Implementation Strategy

1. **MVP = Setup + Foundational + US1 + US2**: any board is prepared with the shipped la16fw and captured through the
   whole application, proven with scripted exchanges; T004 answers the cold-start question early, T043 proves it on the
   board.
2. **US3** makes it safe, **US4** adds recordings, the sixteen-input rig and the manual procedure, **US5** the access
   documentation and packaging.
3. What can still surprise is on the board and named: cold-start priming (T004) and the bit/channel order on live signals
   (T032/T043). Do T004 first, and the rig run as soon as US1 and US2 pass.
