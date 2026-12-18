# Quickstart: validating virtual channels and the I2C port expander

## Prerequisites

- The workspace builds: `cargo build --workspace`.
- No hardware is needed. Every scenario below runs on the virtual device or on hand-built captures in tests.
- Sessions saved by earlier versions, and the temporary files of tabs from earlier versions, open with their captures
  but without their decoders (research R12). The decoders must be added again.

## Automated checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo bench -p la-storage --bench viewport   # derived channel vs recorded channel (SC-004)
```

What the test suites cover:

| Area | Where | Proves |
|---|---|---|
| derived channels: append, not known, watermark, viewport | `crates/storage/tests/derived.rs` | R1, R2, FR-004, FR-005, FR-019 |
| `ChannelRef`, buses, cycles, depth | `crates/decoders/tests/setup_refs.rs` | FR-006, FR-011, FR-012, FR-026 |
| `SignalReader` over the three kinds of channel, bus lines | `crates/decoders/tests/reader_sources.rs` | FR-002, FR-016, FR-029 |
| chunk limits by source watermark, cut sources | `crates/decoders/tests/derived_pass.rs` | FR-013, US6-3, US6-4 |
| `DECO` 3, `DANN` 2, old versions read as too old, hostile payloads | `crates/decoders/tests/persist_v3.rs` | FR-010, SC-005 |
| PCF8574 decoder on hand-built I2C items | `crates/decoders/tests/pcf8574.rs` | FR-030 to FR-033, the edge cases |
| PCF8574 round trip over 1 000 seeds | `crates/decoders/tests/pcf8574_roundtrip.rs` | FR-034, SC-007 |
| SPI through an expander = SPI on physical channels | `crates/decoders/tests/spi_through_expander.rs` | SC-001, US1-3 |
| host: picker list, pick mode, fill bus, rename rules, remove source, copy to tab | `crates/host/tests/virtual_channels.rs` | FR-014, FR-021 to FR-028, FR-038 |
| host: `VLAN`, old sessions opened without decoders, repeated names cleared, outdated results dropped | `crates/host/tests/virtual_sessions.rs` | FR-010, FR-020, FR-040 |
| a decoder's results or interface changed without a new version | `crates/decoders/tests/version_guard.rs` | FR-039 |
| app: picker, menu, pick mode, virtual lane drawn | `crates/app` tests (`iced_test`) | FR-017, FR-018, FR-021 to FR-025 |

## Manual scenario 1: an expander on the virtual device (US1, US2, US7)

1. Start the application, choose the virtual device, set 1 MHz.
2. Add an **I2C** decoder on channels 0 (SCL) and 1 (SDA).
3. Add an **I2C port expander**. Its source is the I2C decoder; set chip PCF8574 and address 0 (0x20).
4. Capture 100 ms.
5. **Expected**:
   - the expander's lane shows blocks `0x…` with their bits;
   - every eighth block is a read, drawn in the second colour.
6. Open the expander's menu (the button in its header in the decoders panel) and press P0, P1 and P2.
7. **Expected**:
   - three lanes appear right under the expander's lane, named P0, P1 and P2, with the virtual mark;
   - they are drawn as not known before the first block;
   - each transition is at the acknowledge of a block whose bit changed.
8. Zoom out to the whole capture, then into one block.
9. **Expected**: smooth drawing, with dense regions shown as activity, like a physical channel.
10. Move P2 above the I2C lane, rename it in the view, put two markers on its edges and read the time between them.
11. Save the session, close the tab, open the file.
12. **Expected**: the same lanes, in the same places, with the same names and colours, and the same decoding.

## Manual scenario 2: a decoder on virtual channels (US1, US3, US4, US6)

1. In scenario 1's session, add an **SPI** decoder.
2. Open the picker of its clock role.
3. **Expected**, in this order (the clock is required, so there is no "none" row):
   - the group "Constants" with `0` and `1`;
   - the physical channels;
   - a group named after the expander, with `pcf8574_1.P0` … `pcf8574_1.P7`.
4. Type `p1`.
5. **Expected**: only P1 rows stay: the physical channel if one is named so, and `pcf8574_1.P1`.
6. Press Enter: the clock is P1.
7. Press the pick button of MOSI, then click the lane P0.
8. **Expected**: MOSI is `pcf8574_1.P0`.
9. Set the chip select to the constant `0`.
10. **Expected**:
    - the SPI decoder runs;
    - its lane follows the expander's progress and never goes beyond it.
11. Open the expander's picker for its own source.
12. **Expected**: it cannot pick the SPI decoder, since that would be a cycle.
13. Delete the expander.
14. **Expected**:
    - the P lanes disappear;
    - the SPI decoder says its clock and MOSI are unassigned because `pcf8574_1` was removed;
    - its lane is cleared.
15. Add a new expander.
16. **Expected**: it is `pcf8574_2`, since numbers are not reused.

## Manual scenario 3: names and old files (FR-008, FR-010)

1. Rename channel 2 to `clk`, then channel 3 to `CLK`.
2. **Expected**: the second rename is refused with a message that says the name is taken.
3. Rename channel 3 to `a.b`.
4. **Expected**: refused; the message says dots are not allowed.
5. Rename channel 3 to `0`.
6. **Expected**: accepted; the picker shows it among the physical channels, apart from the constant `0`.
7. Open a session file saved by the previous release with decoders in it.
8. **Expected**:
   - the capture, its channel names, markers and view open;
   - there are no decoders, and a message says that the decoders were saved by an earlier version and were not
     carried over;
   - the other tabs are untouched.
9. With the previous release, leave an unsaved capture with decoders in a tab and close the program; then start this
   version.
10. **Expected**: the tab is restored with its capture, without its decoders, with the same message.

## Scenario 4: buses (US5), automated only

No user-facing decoder has a bus in 027, so this scenario is an `iced_test` test of `la-app`. It registers the test
bus decoder of `la_decoders::testing` (feature `test-support`) and runs these steps; it is checked by hand again in
029 with Parallel.

1. Add the test bus decoder on a 16-channel virtual capture whose channels are named `D0`…`D15`.
2. **Expected**: one picker, for D0.
3. Choose `D0`.
4. **Expected**: a picker for D1 appears.
5. Choose "fill by names".
6. **Expected**: D1 to D7 are `D1`…`D7`, and filling stops at the test decoder's maximum of 8.
7. Remove the last line.
8. **Expected**: D0 to D6 remain.
9. Save and reopen the session.
10. **Expected**: the same seven lines, in order.

## Results of the manual scenarios (T083)

Scenarios 1 to 3 were run by hand on Windows and on Debian (2026-12-18): every expected result held. The
remarks raised were fixed in the same pull request:

- the buttons of the virtual channels in the expander's menu were check boxes; they are now buttons like those
  of the channels to record, in the colour of each channel;
- the open channel picker was as wide as the window; it is now as wide as the closed picker;
- a virtual channel had a colour in the picker only once its lane was shown; it now has the colour its lane
  gets, or keeps, in the menu and in the picker;
- step 3 of scenario 2 listed a "none" row and said there was none.
