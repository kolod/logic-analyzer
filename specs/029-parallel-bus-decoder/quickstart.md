# Quickstart: Parallel bus decoder

How to check that 029 works. The contracts and the data model hold the details; this guide only runs them.

## Prerequisites

- A build of the branch: `cargo build -p la-app --release`.
- No hardware: every scenario runs on the virtual device.

## Automated checks

| What | Where | Covers |
|---|---|---|
| names: normalising, active low, one match, several, runs and buses of 028 | `crates/host/tests/recognise.rs` | FR-006, FR-007, FR-008 |
| presets: options set, filled roles cleared and refilled, roles by hand kept | `crates/host/tests/presets.rs` | FR-004, FR-005 |
| `DECO` 4: round trip, version 3 written without filled roles, hostile payloads | `crates/decoders/tests/persist_v4.rs` | SC-005 |
| cycles: every preset, CS, ALE, no strobe and settle, gaps, not-known lines | `crates/decoders/tests/parallel.rs` | FR-009 … FR-013 |
| errors: unstable on physical and virtual lines, overlap, nothing else | `crates/decoders/tests/parallel.rs` | FR-014, FR-015, SC-003 |
| items: the 16-byte layout against the contract | `crates/decoders/tests/parallel_items.rs` | FR-018 |
| round trip of the generator for every preset, the backpack through I2C, errors planted | `crates/decoders/tests/parallel_round_trip.rs` | FR-019 … FR-021, SC-001 |
| speed per edge against I2C | `crates/decoders/benches/decode_parallel.rs` | SC-004 |
| descriptor rules, version guard | `crates/decoders/tests/descriptors.rs`, `version_guard.rs` | decoder API 2.1 |

```text
cargo test --workspace
cargo bench -p la-decoders --bench decode_parallel
```

## Manual scenario 1: an HD44780 wired directly (US1)

1. Start the application, choose the virtual device, rename channels 0 to 7 to `D0` … `D7` and 8, 9, 10 to `E`, `RS`,
   `RW`.
2. Open Add decoder, choose **Parallel bus**, set the preset **HD44780 direct**, turn the generator on, and capture
   100 ms. Time it from opening Add decoder to the cycles on the lane (SC-002: under 30 seconds).
3. **Expected**:
   - every role is assigned and marked as found by its name;
   - the lane shows `W 0x.. RS=0` and `RS=1` blocks, one at each fall of E.

## Manual scenario 2: a memory bus, CS and a preset changed (US2, Q3)

1. Rename channels 0 to 7 to `A0` … `A7`, 8 to 15 to `D0` … `D7`; leave 16 and 17 as they are.
2. Add Parallel with the preset **memory**. Assign the default channel 16 to `/OE` and 17 to `/WE` by hand.
3. **Expected**: A and D are found by their names; `rd` and `wr` show no mark.
4. Change the preset to **i8080**.
5. **Expected**: A and D are still assigned and marked; `rd` and `wr` keep the channels chosen by hand.
6. Assign a chip select and turn on the generator's errors; capture.
7. **Expected**: no cycle while CS is inactive; each planted error is in row 1 at its cycle.

## Manual scenario 3: a display through a backpack (US3)

1. Add an I2C decoder on channels 0 and 1, an I2C port expander at 0x27, and Parallel with the preset **HD44780 through
   a backpack**. Turn on the generator.
2. **Expected**: P0 = RS, P1 = RW, P2 = E and P4 … P7 = D, each marked.
3. Capture 100 ms.
4. **Expected**: 4-bit cycles on the lane, and no `unstable` error; with errors on, the planted ones only.
5. Save the session, close the tab and open the file.
6. **Expected**: the setup comes back with the same marks.
