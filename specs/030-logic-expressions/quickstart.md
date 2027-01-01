# Quickstart: Logic expressions

How to check that 030 works. The contracts and the data model hold the details; this guide only runs them.

## Prerequisites

- A build of the branch: `cargo build -p la-app --release`.
- No hardware: every scenario runs on the virtual device.

## Automated checks

| What | Where | Covers |
|---|---|---|
| lexer and parser: every rule, every issue with its place, resynchronisation, limits | `crates/decoders/tests/logic_language.rs` | FR-004 … FR-010, SC-003 |
| evaluation against a reference interpreter, three-valued, gaps, virtual inputs | `crates/decoders/tests/logic.rs` | FR-013 … FR-015, SC-001 |
| text options, `channels_of`, free inputs in validation and the registry | `crates/decoders/tests/descriptors.rs` | decoder API 2.2 |
| `DECO` 5: round trip, 4 and 3 written without text, hostile text values | `crates/decoders/tests/persist_v5.rs` | FR-018, SC-005 |
| the generator: free lines only, same seed, round trip | `crates/decoders/tests/logic_round_trip.rs` | FR-021 |
| applying, refusing, inputs filled by names, renaming an input, the remapping and its notice, new lanes | `crates/host/tests/logic.rs` | FR-002, FR-003, FR-011, FR-012, FR-017a |
| Apply, Ctrl+Enter, leaving the field, issues shown, the draft mark | `crates/app` (`iced_test`) | FR-002, FR-010 |
| speed per input edge against I2C | `crates/decoders/benches/decode_logic.rs` | SC-004 |

```text
cargo test --workspace
cargo bench -p la-decoders --bench decode_logic
```

## Manual scenario 1: a chip select on a processor bus (US1)

1. Start the application, choose **Virtual device (Simulated)** and **Capture → Start** once.
2. Rename channels 0 to 15 to `A0` … `A15` and channel 16 to `E`.
3. Start the clock for SC-002. **Decoders → Add decoder → Logic expressions**.
4. Type `CS_LCD <= '1' when A(15 downto 12) = x"8" and E = '1' else '0';` and press Ctrl+Enter.
5. **Expected**: the inputs `A` (16 lines) and `E` appear, *found by name*; a lane `CS_LCD` appears under the decoder.
6. **Capture → Start**.
7. **Expected**: `CS_LCD` is high exactly where A15 … A12 are `1000` and E is high (check a few edges with the
   markers); each edge of `CS_LCD` lies on an edge of an input.
8. Add **Parallel bus**, choose `logic_1.CS_LCD` for **Chip select**, set **CS active level** to High. Stop the clock
   (SC-002: under two minutes from step 3).
9. **Expected**: Parallel makes cycles only where `CS_LCD` is high.

## Manual scenario 2: errors (US2)

1. In the decoder of scenario 1, change `x"8"` to `x"80"` and click outside the field.
2. **Expected**: under the field `1:…  a slice of 4 bits is compared with a constant of 8 bits`; the lane `CS_LCD` and
   Parallel's cycles do not change; the block says the changes are not applied.
3. Write `Y <= A(3) and B or C;` and press **Apply**.
4. **Expected**: one issue at `or`: `and` and `or` mixed without parentheses; nothing changes.
5. Write `Y <= (A(3) and B) or C;` and apply.
6. **Expected**: `Y` is added; the inputs `B` and `C`, with no channel of those names, are shown as to be chosen, and
   the decoder is marked incomplete until they are.
7. Write `x"80"` again, switch the language to Ukrainian and apply.
8. **Expected**: the issue of step 2 in Ukrainian, at the same place.

## Manual scenario 3: outputs renamed and removed (US3)

1. Write two formulas, `CS_A <= not A(15);` and `CS_B <= CS_A and A(14);`, and apply.
2. **Expected**: two lanes, `CS_A` and `CS_B`; `CS_B` is high where A15 is low and A14 high.
3. Choose `logic_1.CS_B` as the chip select of a Parallel decoder. Hide the lane `CS_A`.
4. Rename `CS_B` to `CS_UART` in the formula and apply.
5. **Expected**: the Parallel decoder loses its chip select, and a message names it; a lane `CS_UART` appears; `CS_A`
   stays hidden.
6. **File → Save**, close the tab, open the file.
7. **Expected**: the same formulas, inputs and lanes.
