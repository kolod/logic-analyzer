# Contract: The Test Rig for Sixteen Inputs and the Opt-in Hardware Tests

The maintainer's rig is the Arduino Nano of the WeAct rig (`specs/013-driver-weact/contracts/rig.md`), extended to drive
sixteen inputs (spec clarification of 2026-12-08, FR-034, FR-035). Everything the WeAct rig does keeps working: the
existing commands still drive D2 to D9 with an 8-bit value, and the LCD modes are unchanged.

## Wiring

| Analyzer input | Application channel | Nano pin | AVR port bit |
|----------------|---------------------|----------|--------------|
| 1 | 0 | D2 | PD2 |
| 2 | 1 | D3 | PD3 |
| 3 | 2 | D4 | PD4 |
| 4 | 3 | D5 | PD5 |
| 5 | 4 | D6 | PD6 |
| 6 | 5 | D7 | PD7 |
| 7 | 6 | D8 | PB0 |
| 8 | 7 | D9 | PB1 |
| 9 | 8 | D10 | PB2 |
| 10 | 9 | D11 | PB3 |
| 11 | 10 | D12 | PB4 |
| 12 | 11 | D13 | PB5 (also the Nano's LED) |
| 13 | 12 | A0 | PC0 |
| 14 | 13 | A1 | PC1 |
| 15 | 14 | A2 | PC2 |
| 16 | 15 | A3 | PC3 |

A ground wire joins the Nano's GND to the analyzer's GND. The Nano's 5 V outputs are within the clone's input range
(−0.9 V to 6 V; threshold about 1.5 V). The WeAct board stays wired to D2 to D9 as before; both analyzers may be wired at
once (the inputs are high-impedance).

A 16-bit value `v` is written as `PORTD` bits 2..7 = `v` bits 0..5, `PORTB` bits 0..5 = `v` bits 6..11, `PORTC` bits 0..3
= `v` bits 12..15, in that order. The three writes are about 0.2 µs apart, so a capture can show one intermediate value
at a change.

## Serial protocol additions (115200 baud, 8N1, lines ending `\n`)

`HELLO` now answers `LA-RIG 2` (the greeting after a reset too). Added commands:

| Command | Answer | Effect |
|---------|--------|--------|
| `HOLD16 <hex4>` | `OK` | the 16-bit value (four hex digits) is held on the sixteen pins |
| `WALK16 <step_us>` | `OK` | one-hot walk over sixteen bits `0001, 0002, … 8000, 0001, …` |
| `COUNTER16 <step_us>` | `OK` | a 16-bit up counter that wraps |
| `SQUARE16 <step_us>` | `OK` | all sixteen pins toggle together |
| `STOP` | `OK` | now sets all sixteen pins low |

`step_us` is 20 to 1,000,000 as before. The 8-bit commands leave D10 to D13 and A0 to A3 low.

## What the tests check (all opt-in)

At rates whose period divides the step (for example 1 MHz with a 100 µs step), by structure:

- `WALK16`: every value has one bit set, the values follow the cycle, all sixteen channels are seen, run lengths within
  −20 % to +25 % of `step × rate`. This is the check of the bit and channel order (research open item 2).
- `COUNTER16`: consecutive values differ by +1 modulo 65,536 (after dropping runs shorter than two samples, which are
  the intermediate values of a three-port write).
- `HOLD16`: the value is constant and equal.
- `SQUARE16`: all channels toggle together.
- Channel counts: captures with 16 channels at 1 MHz, 8 channels (0..7 and 8..15 separately), and 3 channels at the
  highest rate the rig can resolve; a capture with every second channel enabled checks the unpacking with gaps.
- Two captures in a row give the same structure (the board is left ready).

100 MHz and the channel-limit edges are verified in the manual procedure with a source that can reach them, not by the
rig.

## Opt-in rules

As for the WeAct rig: the tests are `#[ignore]`d and run with `cargo test -p la-driver-logic16 --test rig -- --ignored`;
the port comes from `LA_RIG_PORT`; without it, without a board, or without `LA-RIG 2` within 5 s, every test prints
`SKIPPED: <reason>` and passes (an `LA-RIG 1` sketch gives the reason "the sketch must be updated"); never in CI; every
test ends with `STOP` and the analyzer idle, also after a failure; `LA_RIG_RECORD=<dir>` writes the real exchange as a
recording.
