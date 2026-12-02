# Data Model: UART Decoder and Generator

## Descriptor

| Part | Value |
|------|-------|
| id | `uart`, version 1 |
| signals | `line` (required) |
| `needs_one_of` | `[]` |
| options | `baud` integer 1..=100,000,000 (9600); `data_bits` integer 5..=9 (8); `parity` choice `none`, `even`, `odd`, `mark`, `space` (`none`); `stop_bits` choice `1`, `1.5`, `2` (`1`); `order` choice `lsb`, `msb` (`lsb`); `invert` boolean (false); `mode` choice `normal`, `address_msb0`, `address_msb1` (`normal`) |
| input | `Signals` |
| outputs | item kind `uart` |
| generator | yes |
| lane_rows | 1 |
| block_outline | `Hexagon` |

Validation (setup): `line` assigned to an existing channel; the options inside their ranges.

## Frame layout

For a start edge at the sample `e` (the first sample at the start level; the start level is low, or high when
`invert`), with `R` the sample rate and `B` the baud rate. In half bits: the start bit is 2, each data bit 2, the
parity bit 2 if the parity is not `none`, the stop bits 2, 3 or 4 (`1`, `1.5`, `2`). `H` is the total in half bits.

| Item | Instant |
|------|---------|
| bit `n` is read at | `e + ((2n + 1) · R) / (2 · B)` (n counted in whole bits from the start bit; bit 0 is the start bit) |
| the last whole bit read | the stop bit (the first of them is read; a second or half stop bit is not read separately but must not be at the start level to keep the frame well formed: only the first stop bit decides a framing error) |
| the frame ends at | `e + (H · R) / (2 · B)` |

All divisions are integer divisions of 128-bit values.

## Run state (one pass)

| Field | Meaning |
|-------|---------|
| cursor | the position up to which edges have been processed (also `final_through`) |
| mode of the state | `Unsynced` (idle not seen for a bit time), `Idle { since }`, and, while a frame is being read, nothing is kept: a frame is read at once when it is complete in the snapshot |
| rate | the sample rate of the capture, from the snapshot at the first call; `None` until then |
| refused | the baud rate is too high for the sample rate, said once |

Transitions on an edge of `line` at position `p` (cursor < `p`):

1. to the start level while `Idle`/`Unsynced`: it is a start candidate only if the state is `Idle` with
   `p − since ≥ one bit time` (`R/B` samples, rounded up); then the line must be at the start level at the middle of
   the start bit, else the edge is ignored. Accepted: if the frame is not complete in the snapshot
   (`end > length`) the cursor stays and the call returns (the frame is read in a later call or, at the end of a
   complete capture, shown incomplete).
2. a frame that is read: data bits, parity, stop; the value is built in the configured bit order; the checks give a
   parity error and a framing error; if every bit read and the line at the end of the frame are at the start level the
   frame is a break instead (see below).
3. after a frame: stop bit at idle: `Idle { since: end }`; else `Unsynced`; the cursor moves to `end`.
4. to the idle level: `Idle { since: p }` (from `Unsynced`).
5. a gap in the capture: a frame in progress is shown incomplete at the gap start; the state becomes `Unsynced`
   (idle is looked for after the gap).

## The value of a frame

The data bits in the order sent: with `lsb` the first is bit 0, with `msb` the first is the top bit. With inversion
the levels are read inverted. In an address mode the most significant bit of the frame (the last data bit sent with
`lsb`, the first with `msb`) is the flag; the value is the other `data_bits − 1` bits; the flag equal to 0 (`address_msb0`)
or 1 (`address_msb1`) makes it an address frame. Parity: even/odd over all data bits (the flag included); mark and
space expect 1 and 0.

## Frame item `uart`

| Byte | Meaning |
|------|---------|
| 0 | tag: 0 frame, 1 break |
| 1 | kind: 0 byte, 1 address, 2 data (always 0 for a break) |
| 2 | flags: bit 0 parity error, bit 1 framing error, bit 2 incomplete, bit 3 start not seen (after a gap) |
| 3 | bits in the value shown (`data_bits`, or one less in an address mode) |
| 4..6 | the value, little-endian `u16` (0 for a break) |

Item `start`/`end`: the span of the frame (the break: its extent).

## Annotations of a frame

| What | Where | Shape | Colour | Text |
|------|-------|-------|--------|------|
| frame block | lane, range `[e, end)` | `Part` (hexagon) | yellow byte or data, blue address, red with an error, grey incomplete | forms of R6 |
| break block | lane, range | `Part` | red | "Break" |
| parity error | lane point at the parity bit | flag | none | "Parity error" |
| framing error | lane point at the stop bit | flag | none | "Framing error" |
| baud rate too high | lane point at 0 | flag, error | none | the message of R3 |
| start of a frame | channel point at `e` | dot | the signal's | "Start" |
| a bit read | channel point at its instant | arrow | the signal's | none |

## Generator parameters

`Params` from the setup, the seed and the sample rate: the channel, the seven option values, the slot length, the
share of address frames (one in four), the error rate and `errors`. `expected(setup, seed, rate, length)` gives the
items and `expected_errors(setup, seed, rate, length)` the planted errors with their positions.
