# Verification: 012 driver for the mcupro Logic16 clone

Status at the time of writing (2026-12-08): everything that can be checked without the board is checked and
passes. Part of the work on the real board was done by the maintainer during the implementation (T004, the nine
rig tests, a real recording). The rest of T043 and the manual procedure are **left to the owner** and listed at the
end.

All tests are in `crates/driver-logic16/tests/` unless a crate is named.

## Requirements and the tests that prove them

| Requirement | Proof |
|-------------|-------|
| FR-001 listing, FR-002 stable identity | `provider.rs` (listing, identity, numbered names for two boards); `preparation.rs` (one identity across the renumeration, listed once while being prepared) |
| FR-003 listing does not block | `provider.rs::scanning_is_quick`, `a_bus_that_cannot_be_read_does_not_fail_the_application`; `preparation.rs::a_hung_download_stops_neither_scanning_nor_the_other_board`; `failures.rs::a_hang_while_listing_the_bus_does_not_stop_the_list` |
| FR-004 only `21a9:1001` and the supported board | `provider.rs::a_device_with_another_identity_is_never_listed_or_opened`, `opening_an_identity_that_is_not_a_board_of_this_driver_is_not_found`; `preparation.rs::register_0_decides_the_variant_in_up_to_three_reads`; `replay.rs` (`unsupported-board.rec`); `hostile.rs` (strange strings, deep port chains) |
| FR-005 capabilities, FR-006 refused configurations, FR-007 actual rate | `provider.rs::a_ready_board_is_listed_once_with_its_identity_name_and_capabilities`; `acquisition.rs::a_configuration_the_core_rejects_never_reaches_the_board`, `every_listed_rate_starts_a_capture_with_its_own_setting`; `protocol.rs` (the rate table of the contract, every other rate an error, the 300 MHz channel limit) |
| FR-008 no threshold setting | the capabilities declare no threshold (`provider.rs`); `docs/drivers/logic16.md` says the threshold is fixed |
| FR-009 preparation without user action, FR-010 no second download, FR-012 not renumerated | `preparation.rs` (blank board and board running other firmware both downloaded and checked; head start and poll interval; the 5 s limit; a ready board not downloaded to again until it leaves the bus; a failure handed over once); `replay.rs` (`blank-prepared.rec`) |
| FR-011 the firmware ships | `firmware.rs` (SHA-256 and size against `firmware/SOURCE.md`); `preparation.rs::an_unusable_image_is_refused_with_nothing_sent` |
| FR-013 start returns at once, FR-014 stop in time, FR-015 finishes by itself, FR-016 one capture per board | `acquisition.rs` (commands in the order of the contract, the last round truncated to the set length, the prompt stop of an open-ended capture and a second capture after it; `a_second_start_while_capturing_is_refused_and_stopping_twice_is_harmless`, added in T044 when the traceability showed FR-016 had no test of its own in this crate); `conformance.rs` (the shared suite) |
| FR-017 stream stops, FR-018 books balance, FR-019 silence limits | `failures.rs` (stream stops in a set-length capture: one gap, balanced; nothing at all after the start is `logic16.no_data`; a pause shorter than the silence limit is not the end); the unit test `device::tests::the_silence_limit_is_at_least_2_s_and_four_periods`; `hostile.rs` (200 random streams through the engine, books balanced); `random_scripts.rs`; `replay.rs` (`stream-stops.rec`) |
| FR-020 channel order | `unpack.rs` (bit 15 first, ascending channels, rounds split at every byte); `acquisition.rs` (16 × 1 MHz and 3 × 100 MHz sample for sample, disabled channels zero); on the real board: research open item 2 and the rig's `WALK16` and `HOLD16` |
| FR-021 not simulated | `acquisition.rs::a_capture_is_not_simulated_and_records_the_device_and_the_rate` |
| FR-022 failures end the capture and keep the data, FR-023 containment | `failures.rs` (unplug before data, at the start, mid-stream and during stop; transfer error, odd-length completion, stall; 1,000 rounds of injected panics at every step; a hang during a read; a panic during preparation); `random_scripts.rs` |
| FR-024 typed errors, FR-025 distinguished causes | `src/error.rs` unit tests; `preparation.rs::a_refusal_of_the_system_comes_through_open_with_its_code` (access, no WinUSB, in use); `failures.rs::a_board_held_by_another_program_is_reported_without_a_capture`; `replay.rs` (`no-winusb.rec`, `held-board.rec`); the host error-code test (`cargo test -p la-host --test error_sweep`) |
| FR-026 udev rule | `packaging/linux/60-logic-analyzer-logic16.rules`; `docs.rs::the_udev_rule_matches_the_board_and_gives_the_logged_in_user_access`; the Debian package checks (`packaging/check-package.sh`, `debian_package.rs`) |
| FR-027 WinUSB on Windows | `packaging/windows/README.md`, `docs/drivers/logic16.md`; on the real board the driver ran through Saleae's INF binding (T004, rig tests) |
| FR-028 hardware-free tests and recordings | `recordings.rs` (format, limits, 1,000 random round trips), `replay.rs` (eight hand-written recordings and one real), `src/testing.rs`, `src/recording.rs` |
| FR-029 manual procedure | `docs/drivers/logic16-verification.md` (16 checks and a record template); `docs.rs` |
| FR-030 documentation | `docs/drivers/logic16.md`, `docs/user-guide.md`, `README.md`; `docs.rs` (every code and the facts a user needs; the user guide points to the page) |
| FR-031 localization | the ten `logic16.*` codes in six languages with advice (parity tests of `la-i18n` and `la-host`); see the localization review below |
| FR-032 nothing else changes | the whole workspace test run; the only change in another driver is the rig greeting of the WeAct tests (T031); one fix in `la-diagnostics` (see deviations) |
| FR-033 third-party material | `docs/third-party-notices.md`, `crates/driver-logic16/firmware/SOURCE.md` (checked by `firmware.rs`), `packaging/debian/copyright`; see the licence review below |
| FR-034 the rig, FR-035 opt-in | `rig/arduino-nano/` (`LA-RIG 2`, sixteen inputs); `rig.rs` (ignored by default, `SKIPPED` without `LA_RIG_PORT`); the pattern checkers' unit tests run always |
| SC-002 sample for sample | `acquisition.rs::sixteen_channels_at_1_mhz_are_stored_sample_for_sample`, `three_channels_at_100_mhz_are_stored_sample_for_sample`; `replay.rs` (`ready-16x1mhz.rec`, `three-100mhz.rec`, `rig-walk-1mhz.rec`) |
| SC-003 failures are typed and keep data | `failures.rs`, `replay.rs` |
| SC-004 books balance | `failures.rs`, `hostile.rs`, `random_scripts.rs`, `replay.rs` |
| SC-005 stop in time | `acquisition.rs::an_open_ended_capture_stops_promptly_and_a_second_one_works`; `conformance.rs` |
| SC-006 containment | `failures.rs::panics_at_every_step_are_contained_and_the_next_capture_still_works` (1,000 rounds); `random_scripts.rs` (10,000 scripts with panics, hangs and errors at every point) |
| SC-007 no hardware needed | the whole suite runs without the board; `conformance.rs` passes |
| SC-010 hot plug | `preparation.rs::rapid_plugging_leaves_the_list_equal_to_what_is_present` (100 events over three ports) |
| SC-011 every wired channel on the rig | `rig.rs` (nine tests) passed on the real board, see below |
| SC-001, SC-008, SC-009 | left to a person (see the end); the rates of SC-008 were reached for a few seconds in T004 |

## Random scripts (T038)

`random_scripts.rs` runs 10,000 scripts from a fixed seed through `scan`, `open`, `start`, `read` and `stop`, with
faults (panics, hangs, errors, unplugs) injected at random points. Since preparation runs in the background, the
script waits for it (up to 200 rescans) before it opens the board. One run opens the board about 6,440 times and
runs about 4,848 captures, in about 16 s. Nothing panics outside the contained workers, the books balance in every
capture, no board is listed twice, and every script ends with the board released.

## Benchmark (T039)

`cargo bench -p la-driver-logic16 --bench unpack` (no harness) unpacks a stream of 16 and of 3 channels, of random
words and of all ones, and compares the rate with `benches/baseline.json`. The target is twice the 37.5 MB/s of
3 × 100 MHz, 75 MB/s. It runs in the `bench` workflow (the step "Logic16 clone unpacking benchmark") and writes
`target/la-driver-logic16-bench/unpack.json`, which is uploaded as an artifact.

| Case | Baseline (maintainer's machine, release) |
|------|-----------------------------------------|
| 16 channels, random | 206.7 MB/s |
| 3 channels, random | 196.1 MB/s |
| 16 channels, all ones | 239.3 MB/s |
| 3 channels, all ones | 249.4 MB/s |

The first version of the unpacker reached only 41–43 MB/s, under the target. It now writes each round's 16
samples at once and sets only the bits that are 1, which brought it to the numbers above. The tests of the
unpacker and the mutation checks were run again after the change. The number on the CI machine is in the
workflow's artifact of the pull request.

## Mutation checks (T040)

One line was broken, the crate's tests were run, and the line was restored (the working tree was checked to hold
only the intended changes afterwards). Each mutation was caught; the table names the tests that failed, in short.

| Mutation | Result |
|----------|--------|
| one step of the cipher changed | caught by about fifty tests, among them the cipher vectors of the contract and every recording |
| one row of the rate table (160 MHz base) changed | caught (`the_rate_table_equals_the_contract`, `the_setup_sequence_equals_the_contract`, `every_listed_rate_starts_a_capture_with_its_own_setting`) |
| the 300 MHz channel limit moved by one step | caught (`the_channel_limit_is_300_mhz_in_all`, `three_channels_at_100_mhz_are_stored_sample_for_sample`, `replay.rs`) |
| bit 0 taken as the first sample instead of bit 15 | caught (`sixteen_channels_walk_across_a_round`, the sample-for-sample captures, the random chunk sequences, `replay.rs`) |
| a round split across transfers not carried over | caught (`a_round_split_across_transfers_gives_the_same_samples`, `completions_of_every_size_are_stored_sample_for_sample`) |
| the register-0 mask `0xFE` changed | caught (`register_0_tells_the_supported_board`, `register_0_decides_the_variant_in_up_to_three_reads`, `replay.rs`) |
| "prepared in this run" forgotten | caught (`a_ready_board_is_not_downloaded_to_again_until_it_leaves_the_bus` and sixteen others) |
| the silence floor of 2 s lowered | caught (`the_silence_limit_is_at_least_2_s_and_four_periods`, `a_pause_shorter_than_the_silence_limit_is_not_the_end_of_the_stream`) |
| `Lost` counted without the partial round | caught (`a_stream_that_stops_in_a_capture_of_a_set_length_is_one_gap_and_the_books_balance`, `replay.rs`) |
| the 5 s renumeration limit made longer | caught (`a_board_that_does_not_return_within_5_s_is_not_renumerated_and_not_before`) |

Earlier in the implementation, mutations of the loss count, the stop commands, a stream error, the high mask
register, the idle command and the order of MODE and divisor were also caught (by `failures.rs` and `replay.rs`).

## Localization review (T041)

`cargo test -p la-i18n` and `cargo test -p la-host --test error_sweep` pass: the ten `logic16.*` codes exist in
English, German, Spanish, French, Japanese and Ukrainian, each with advice, and each code gives one localized
notice and a log entry.

The messages most likely to read long or awkwardly in German and Japanese, for a native reader to look at first:

- `error-logic16-stream_stopped` (three sentences, with advice on channels, rate, hubs and docks);
- `error-logic16-unsupported_board` (three sentences; it explains that only the mcupro clone works).

The device name: the device list shows "mcupro Logic16 clone" in every language. In the messages the proper name
"mcupro Logic16" is never translated, but the common word "clone" is, as part of the sentence ("mcupro-Logic16-Klon",
"clon mcupro Logic16", "клон mcupro Logic16", "mcupro Logic16 クローン"). This was kept on purpose, because the
messages read as normal sentences; if the owner wants the English name verbatim in every message, it is a change of
text only.

## Principle I, XII and licence review (T042)

- `cargo clippy -p la-driver-logic16 --all-targets -- -D warnings` is clean, and so is the workspace run; the crate
  denies `unwrap`, `expect`, indexing, unchecked arithmetic and `unsafe` outside tests.
- `cargo +1.85 check -p la-driver-logic16 --all-targets` is clean.
- Every parser of device data has hostile tests: the handshake and register-0 replies, strings and port chains
  (`hostile.rs`), the stream bytes and completion sizes (`hostile.rs`, `unpack.rs`), the recording format
  (`recordings.rs`).
- The third-party table of `plan.md` agrees with `docs/third-party-notices.md`, `firmware/SOURCE.md` and
  `packaging/debian/copyright`: la16fw commit `1dd24a0…`, fx2lib `e015d5c…`, GPL-2.0-or-later (fx2lib
  LGPL-2.1-or-later), shipped as data; `nusb`, and `serialport` and `sha2` for tests only.
- `git ls-files` shows no Saleae file, no `.logicdata`, no `.pcapng` and no extracted firmware. The only firmware
  files are `crates/driver-logic16/firmware/la16fw-fx2.fw` (built from the la16fw source by `firmware/build.sh`) and the
  fx2lafw image of the WeAct driver. The register map this board uses was learned by watching the vendor software's
  USB exchange; only the facts are in the contract.

## Deviations from the plan

- **Rig step at 5 MHz**: the 3-channel capture at 5 MHz uses a 100 µs step instead of 20 µs. The Nano's loop adds
  about 13 µs to each step, so a 20 µs step is about 32 µs, outside the −20 %/+25 % tolerance of the rig contract.
- **Order of T025 and T028**: some tests of the recording format were written after the parser, not before it.
  They were checked by mutation (the high mask, the idle command, the MODE/divisor order).
- **Name of the recording wrapper**: `RecordingBackend` (as in WeAct) instead of `RecordingUsb`; the firmware
  download is not recorded.
- **Debian `postinst`**: it also triggers udev for `21a9:1001`, so that a board plugged in before the installation
  gets the rule without being replugged.
- **Unpacker**: rewritten for speed after the benchmark (see above); the behaviour is unchanged.
- **Worker names with a NUL byte**: a hostile bus name with a NUL byte made the naming of a worker thread panic.
  The fix is in `crates/diagnostics/src/worker.rs` (the NUL is replaced), with the test
  `a_name_with_a_nul_byte_still_starts_the_worker`, so it covers every driver.
- **Rig tests**: two cases were added to those of the plan, 16 × 16 MHz `HOLD16` and 3 × 100 MHz `SQUARE16`.
- **The memory check before a capture (core and interface)**: preparing SC-008, the owner found that a 60-second
  capture could not be started: the core refused it in advance because its worst case (every sample a change on
  every channel, about 4 bytes each) was 58–68 GiB against the 1 GiB limit, while the store costs memory per change
  and the signals of the procedure need a few megabytes. `la_devices::validate` now applies the worst-case check
  only to a capture into a device's own buffer; a streaming capture is bounded by the memory limit while it runs (it
  stops, keeps its data and is marked incomplete, as before). The text under **Start** that warned about it is
  replaced by a bar of the memory limit in use (red from 90 %) with "used / limit". Tests:
  `config_validation.rs` (the budget cases moved to the buffered device; a streaming case far over the budget is
  valid), `capture_scenarios.rs::the_memory_limit_ends_the_capture_with_its_reason_and_keeps_the_data`, the unit
  test of the gauge in `crates/app/src/app.rs`; `docs/user-guide.md` says so.
- **Register map**: the board answers with the newer register map, not the one libsigrok uses for the mcupro
  board (research R3); the contract follows the board.

## Known issues

- Two intermittent failures in other features are not part of this one: an access violation in tests that use
  `la-storage` on Windows, and a "did not settle" timeout in a random-walk test on Debian CI. If one appears in the
  pull request's CI it is re-run, not attributed to this driver.

## Work done on the real board (2026-12-08, Windows 11)

Board: mcupro Logic16 clone on WinUSB (bound by Saleae's INF), wired with sixteen inputs to the Arduino Nano rig on
COM7 with the `LA-RIG 2` sketch.

- **Cold start (T004, open item 1)**: the re-plugged board was blank, la16fw was loaded and the board came back
  after 1.94 s (`bcdDevice` `0000`, product "Logic 16"), the handshake answered `AA`, register 0 read `0x40`. With no
  priming the captures streamed at their rates: 16 × 16 MHz 31.99 MB/s, 16 × 1 MHz 2.00 MB/s, 3 × 100 MHz 37.49 MB/s.
  `HOLD16` values were constant over 4.7 million samples at 16 × 16 MHz, and `SQUARE16` at 3 × 100 MHz lost nothing
  over 30 million samples. Priming is not needed and is not implemented.
- **Bit and channel order (open item 2)**: `HOLD16` of each single bit gave exactly that bit on every sample, for
  all sixteen inputs (input `i + 1` is channel `i`, bit 15 is the first sample); `WALK16` gave one-hot runs in order.
- **Rig tests**: `cargo test -p la-driver-logic16 --test rig -- --ignored` passed all nine tests through `provider()`
  and the engine, so preparation ran each time. With `LA_RIG_RECORD` they wrote their exchange, and its commands equal
  the sequence of the contract; one of them is kept as `tests/recordings/rig-walk-1mhz.rec`.
- **WeAct**: the WeAct rig tests accept the new `LA-RIG 2` greeting (T031).

## Left to a person (T043)

- The manual procedure of `docs/drivers/logic16-verification.md` on Windows 11 and Debian 13, with the record
  template: stop, unplug during a capture, replug without restarting, a hub or dock (`logic16.stream_stopped`),
  another program holding the board (`logic16.in_use`), the board without WinUSB, a Debian session with the udev
  rule.
- SC-001 (start of the application to the first capture), SC-008 (60-second captures at the highest rate for 3, 6,
  9 and 16 channels on a direct port), SC-009 (a new user on clean Windows 11 and Debian 13, following only
  `docs/drivers/logic16.md`).
- The remaining **[verify]** of the USB contract: the manufacturer string Windows reports for a running board.
- The pull request's CI on both systems.
