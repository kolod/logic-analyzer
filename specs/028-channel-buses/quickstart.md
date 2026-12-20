# Quickstart: validating channel buses

## Prerequisites

- The workspace builds: `cargo build --workspace`.
- No hardware is needed. Every scenario runs on the virtual device or on hand-built captures in tests.
- Sessions saved before this feature open unchanged, with no buses.

## Automated checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo bench -p la-host --bench frame_plan     # + a 16-line bus as a value vs its 16 lines (SC-003)
```

What the test suites cover:

| Area | Where | Proves |
|---|---|---|
| the rule of names: every refusal, missing lines, the run of one lane, default labels, virtual identifiers | `crates/host/tests/bus_rule.rs` | FR-001 to FR-004, FR-008, SC-005 |
| bus segments against a brute-force model: random levels, gaps, not known, lines changing together, missing lines | `crates/host/tests/bus_segments.rs` | FR-012 to FR-016, SC-001 |
| order: a bus at its bit 0's place, lines after it, folded, moved, ungrouped in place | `crates/host/tests/bus_order.rs` | FR-006, FR-007, FR-011, FR-018 |
| commands: make, ungroup, rename, renames of lines, unchecking a virtual line, removing a decoder, selection | `crates/host/tests/buses.rs` | FR-005, FR-009, FR-027, Q2, Q3 |
| picker and pick mode: the Buses group only on line 0, `AssignBus` with a missing line and a wider bus | `crates/host/tests/buses.rs` | FR-021 to FR-024, SC-006 |
| markers and the jump to the next change on a bus | `crates/host/tests/buses.rs` | FR-019, FR-020 |
| `BUSS`: round trip, hostile payloads, random input, opening with removed instances and unrecorded channels, a newer version | `crates/host/tests/buss_section.rs` | FR-025, FR-026, FR-029, SC-004 |
| copy to a tab, a restored tab | `crates/host/tests/buses.rs` | FR-028 |
| app: the lane menu, the selection, the header, the value lane drawn, the picker group | `crates/app` tests (`iced_test`) | FR-004, FR-005, FR-010, FR-012 |

## Manual scenario 1: a port as a value (US1, US2, US6)

1. Start the application, choose the virtual device, rename channels 0 to 7 to `D0` … `D7`, and capture 100 ms. To
   rename them, click `Channel 0` twice, type `D0`, and press Tab seven times: each Tab accepts the name and offers
   the next number on the next channel.
2. Right-click the name `D3` and choose **Make a bus**. Time steps 2 to 4: from the right click to the value lane it
   takes under 15 seconds without reading documentation (SC-002).
3. **Expected**:
   - the eight lanes are together under a header `D`, with `D[7:0]` beside it;
   - `D0` is at the top.
4. Open the bus's menu and choose **Show as a value**.
5. **Expected**:
   - one lane shows `0x..` values with the crossed shape at each change;
   - zoomed out, the dense parts are drawn as activity;
   - zoomed in, values appear.
6. Place a marker near a change of the bus lane.
7. **Expected**: it snaps to the change, which is an edge of one of the lines.
8. Choose **Show as lines**, then **Ungroup**.
9. **Expected**: eight separate lanes, in the same place and order.

## Manual scenario 2: a selection with a gap (US2, Q3)

1. In the same capture, rename channels 8 to 15 to `A0` … `A7`.
2. Click `A0`, then Shift-click `A7`, then Ctrl-click `A5` to take it out.
3. Choose **Make a bus** on the selection.
4. **Expected**:
   - the bus `A`, with `A[7:0]` beside it, has its header say that A5 is missing;
   - shown as a value, bit 5 is always 0.
5. Rename `A3` to `CLK`.
6. **Expected**: refused; the message says to ungroup the bus first.
7. Rename `A3` to `a3`.
8. **Expected**: refused the same way, because the prefix keeps its case.
9. Rename `A3` to `A03`.
10. **Expected**: accepted; it is still bit 3.

## Manual scenario 3: virtual lines and the session (US4, US5)

1. In the same capture, add an I2C decoder on channels 0 and 1 and an I2C port expander at 0x20, and press P4 to P7
   among the buttons of its virtual channels in its block of the side panel.
2. Select P4 to P7 and make a bus.
3. **Expected**: a bus named `pcf8574_1.P`, with P4 as bit 0.
4. Among the expander's buttons, press P5.
5. **Expected**: refused; the message says to ungroup the bus first, and the lane stays.
6. Save the session, close the tab, and open the file.
7. **Expected**: both buses (`A` of scenario 2 and `pcf8574_1.P`) come back with their names, places and ways of
   showing.
8. Remove the expander.
9. **Expected**: its bus is gone, with one message.

## Manual scenario 4: a bus for a decoder (US3)

This scenario is automated only. A bus role exists only in the test bus decoder until 029, so an `iced_test` test of
`la-app` registers it.

1. Make the bus `D` from `D0` … `D7`, and add the test bus decoder (up to 8 lines).
2. Open the picker of its line 0.
3. **Expected**: a group **Buses** with `D (8 lines)`.
4. Choose it.
5. **Expected**: lines 0 to 7 are `D0` … `D7`.
6. Open the picker of line 3.
7. **Expected**: no group **Buses**.
