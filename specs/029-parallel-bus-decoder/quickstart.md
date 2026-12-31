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

## Before the manual scenarios

- Run each scenario from a fresh start of the application, so that the channel names of the one before do not
  match roles of the next.
- **Add decoder** needs a capture on screen, and the simulated device generates the signals of the decoders that
  exist when a capture starts. So each scenario captures twice: once to have a capture to set up, and once after
  the decoders are added, which gives their signals.
- The device: **Virtual device (Simulated)**, 32 channels to record, 1 MHz, length 100 ms, any seed.
- Write down what differs from **Expected**, with a screenshot when it is about the lane or the picker.

## Manual scenario 1: an HD44780 wired directly (US1)

1. Start the application, choose **Virtual device (Simulated)** and **Capture → Start** once.
2. In the legend, rename channels 0 to 7 to `D0` … `D7`, channel 8 to `E`, 9 to `RS` and 10 to `RW` (Tab goes on
   to the next channel).
3. Start the clock for SC-002. **Decoders → Add decoder → Parallel bus**.
4. **Expected**: in its block, the data lines `d0` … `d7` take `D0` … `D7`, `e` takes `E`, `rs` takes `RS` and `rw`
   takes `RW`; each picker says *found by name*. Every other signal is not assigned.
5. Set **Preset** to **HD44780 display, wired directly**.
6. **Expected**: the same channels, still *found by name*; **E active level** High, **E sampling edge** End of the
   pulse, **R/W level of a read** High.
7. **Capture → Start**. Stop the clock when the cycles show on the lane (SC-002: under 30 seconds from step 3).
8. **Expected**:
   - hexagons on the lane, one per pulse of E, blue writes `W 0x.. RS=0` and `W 0x.. RS=1`, green reads `R 0x..`;
   - an arrow on the `E` channel at each fall of E, with the data as its text;
   - zooming out shortens the text to `W 0x5A`, then `W`; nothing in red.
9. Tick **Plant deliberate errors in the simulated signals** in the Parallel block and **Capture → Start**.
10. **Expected**: red marks on the second row, `not stable: D..` at some cycles; nothing else in red.

## Manual scenario 2: a memory bus, CS and a preset changed (US2, Q3)

1. Start the application, choose the virtual device and **Capture → Start** once.
2. Rename channels 0 to 7 to `A0` … `A7` and 8 to 15 to `D0` … `D7`. Leave channels 16, 17 and 18 with their
   default names.
3. **Decoders → Add decoder → Parallel bus**, then **Preset** → **Memory (RD, WR, CS active low)**.
4. In the pickers, choose channel 16 for **Read strobe** and channel 17 for **Write strobe** by hand.
5. **Expected**: `a0` … `a7` and `d0` … `d7` are *found by name*; the two strobes show no mark.
6. Change **Preset** to **Intel 8080 (IO/M)**.
7. **Expected**: A and D are still assigned and *found by name*; the two strobes keep channels 16 and 17, without a
   mark; **RD active level** and **WR active level** Low.
8. Choose channel 18 for **Chip select**, set **Preset** back to **Memory (RD, WR, CS active low)**, tick **Plant
   deliberate errors in the simulated signals** and **Capture → Start**.
9. **Expected**:
   - reads in green and writes in blue with the address and the data, `W 0x.. 0x.. CS=0`;
   - no cycle over a pulse while channel 18 is high (CS not selected);
   - red marks on the second row: `not stable` at some cycles and `read and write strobes together` where the two
     strobes overlap; the cycle inside an overlap shows no `W` or `R`.
10. **File → Save**, close the tab, **File → Open…** the file.
11. **Expected**: the same setup: A and D marked *found by name*, the strobes and CS not marked.

## Manual scenario 3: a display through a backpack (US3)

1. Start the application, choose the virtual device and **Capture → Start** once.
2. **Decoders → Add decoder → I2C**; choose channel 0 for **Clock (SCL)** and channel 1 for **Data (SDA)**.
3. **Decoders → Add decoder → I2C port expander**; **Reads from** the I2C decoder, **Chip** PCF8574 (0x20–0x27),
   **Address pins A2 A1 A0** 7 (the block shows 0x27).
4. **Decoders → Add decoder → Parallel bus**, then **Preset** → **HD44780 display through a PCF8574 backpack**.
5. **Expected**: `rs` takes `P0`, `rw` `P1`, `e` `P2`, and `d0` … `d3` take `P4` … `P7` of `pcf8574_1`, each
   *found by name*.
6. **Capture → Start**.
7. **Expected**:
   - the I2C lane shows writes to 0x27, and the expander's lane three writes for each cycle of the display;
   - the Parallel lane shows 4-bit cycles, `W 0x. RS=0` and `RS=1`, with no `not stable` error;
   - with **Plant deliberate errors in the simulated signals** ticked in the Parallel block and a new capture, the
     planted errors only.
8. Add a second **I2C port expander** on the same I2C decoder, and set the preset of Parallel again.
9. **Expected**: the roles stay empty, since two expanders publish `P0`; choose the pins of `pcf8574_1` by hand.
   Remove the second expander.
10. **File → Save**, close the tab, **File → Open…** the file.
11. **Expected**: the three decoders come back with the same setup and the same marks, and decode again.

## Results of the manual scenarios (T042)

| Scenario | Windows | Debian |
|---|---|---|
| 1. HD44780 wired directly (SC-002 time) | | |
| 2. memory bus, CS, preset changed | | |
| 3. display through a backpack | | |

Remarks:

- 
