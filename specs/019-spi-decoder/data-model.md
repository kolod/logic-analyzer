# Data Model: SPI Decoder and Generator

## Descriptor

| Part | Value |
|------|-------|
| id | `spi`, version 1 |
| signals (in the order shown) | `mosi` (not required), `miso` (not required), `clk` (required), `enable` (not required); none may share a channel |
| `needs_one_of` (new, decoder API 1.3) | `["mosi", "miso"]` |
| options | `order` choice `msb` / `lsb` (default `msb`); `bits` integer 1..=64 (default 8); `cpol` choice `0` / `1` (default `0`); `cpha` choice `0` / `1` (default `0`); `enable_active` choice `low` / `high` (default `low`) |
| input | `Signals` |
| outputs | item kind `spi` |
| generator | yes |
| lane_rows | 2 |
| block_outline (new, decoder API 1.3) | `Hexagon` |

Validation (setup): every role is assigned to an existing channel, no channel twice, `clk` assigned, at
least one of `mosi` and `miso` assigned (`enable` may be left out); the options are inside their ranges. A partial setup
(still being made) is not refused for what is missing.

## Run state (one pass)

| Field | Meaning |
|-------|---------|
| cursor | the position up to which edges have been processed (also `final_through`) |
| frame | none, or `{ start, known_start, words, errors }` |
| word | none, or `{ start, bits_read, mosi, miso }`, the accumulators built in the configured bit order |
| clk_level, enable_level | the last known levels, to tell a sampling edge and to see the clock at frame start |

State transitions on an edge at position `p`:

1. enable becomes active: open a frame at `p`; if the level of `clk` before `p` is not `cpol`, add the error
   "clock not at idle level" at `p`; start a word at the next sampling edge.
2. enable becomes inactive: if a word is open with `0 < bits_read < bits`, add the incomplete-word error from
   the word's start to `p`; close the frame at `p` (the last active sample is `p − 1`).
3. a clock edge inside a frame that is the sampling edge (rising when `cpol == cpha`, falling otherwise):
   read `mosi` and `miso` at `p − 1`, shift the bit in (first bit at the top for `msb`, at the bottom for
   `lsb`), add the edge marker on `clk`; when `bits_read == bits` close the word (its block ends at the end
   of the clock pulse of its last bit) and start the next.
4. any other edge: ignored. Edges outside a frame: ignored without any annotation.
5. end of a complete capture inside a frame: the open word (if any) is shown incomplete (grey), the item of
   the frame end is flagged incomplete, nothing is reported as an error.

## Word block

- start: the clock edge before the first bit (the frame start if there is none), but not earlier than one
  pulse width before the first reading edge; end: the clock edge after the last bit (the frame end if there is
  none), but not later than one pulse width after the last reading edge. The pulse width is that of the pulse of
  the first bit: from the clock edge before it to the reading edge when the data is read at the second edge of a
  pulse, from the reading edge to the edge after it when it is read at the first. In an unbroken stream this is
  the same as the clock edges; across a pause of the clock the block stays with its pulses.
- one block in the row of each data line that is given, over the same time: the upper band for MOSI
  (`Part`, orange), the lower band for MISO (`Whole`, yellow); text the value on that line, as hexadecimal
  with the width of the word (`bits` / 4 digits, rounded up). A word cut short is red (an error) or grey.

## Frame

There is no block for a frame in the lane: its start and its end are the dots on the enable line, and the
items `frame start` and `frame end` carry it to a stacked decoder.

## Item `spi`

| Byte | Meaning |
|------|---------|
| 0 | tag: 0 frame start, 1 word, 2 frame end |
| 1 | bits in the word (the number read for an incomplete word); 0 for the other tags |
| 2 | flags: bit 0 MOSI given, bit 1 MISO given, bit 2 incomplete word |
| 3..11 | MOSI value, little-endian `u64` (0 if not given) |
| 11..19 | MISO value, little-endian `u64` (0 if not given) |

Item `start`/`end`: the span of the word, or the frame's first sample for a start and its last for an end.

## Generator parameters

`Params` from the setup and the seed: the channels of the roles given, the five option values, the clock
period (16 samples), the lead and tail of the enable (8 samples), the gap between frames (random, from the
seed), words per frame (1 to 8), the error rate. `expected(setup, seed, length)` gives the items,
`expected_errors(setup, seed, length)` the planted errors with their positions.
