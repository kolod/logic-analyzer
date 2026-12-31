# The Parallel bus decoder

Decoder id `parallel`, version 1. Implemented in `crates/decoders/src/decoders/parallel/`, its generator in
`crates/decoders/src/generators/parallel.rs`. The contract it is written against is
[decoder-api.md](../decoder-api.md) (2.1); the design is in `specs/029-parallel-bus-decoder` (`contracts/` and
`research.md`).

It reads a parallel bus: data and address lines, read and write strobes, chip select and the control lines of the
common microprocessor and memory buses. It makes one **cycle** at each sampling edge of a strobe, with its direction,
address space, address and data. The lines may be channels of the capture or virtual channels of another decoder:
the pins of an I2C port expander ([pcf8574.md](pcf8574.md)) when a display is driven through a backpack.

## Roles

No role is required except the first data line. Every role can be filled by hand, by a preset or by the names of the
channels (below).

| Role | What it is | Names it recognises |
|------|------------|---------------------|
| `d0` … `d31` | data, 1 to 32 lines, without a gap | `D`, `DB`, `AD` (a run `D0`, `D1` …) |
| `a0` … `a31` | address, 0 to 32 lines, without a gap | `A` |
| `rd` | read strobe | `RD`, `OE`, `MRDC`, `MEMR` |
| `wr` | write strobe | `WR`, `WE`, `MWTC`, `MEMW` |
| `iord` | I/O read strobe | `IORD`, `IORC`, `IOR` |
| `iowr` | I/O write strobe | `IOWR`, `IOWC`, `IOW` |
| `e` | enable strobe (6800, HD44780) | `E`, `EN` |
| `psen` | program store enable (8051) | `PSEN` |
| `ale` | address latch enable | `ALE` |
| `rw` | read or write, read with `e` | `RW`, `R/W` |
| `cs` | chip select | `CS`, `CE` |
| `io_m` | I/O or memory (8080) | `IOM`, `IO/M` |
| `rs` | register select, data or command | `RS`, `DC`, `D/C` |
| `ready` | wait states | `READY`, `RDY`, `XACK` |

`rd`, `wr`, `iord`, `iowr`, `e` and `psen` are the **strobes**: each pulse of one of them is a cycle. `ale` is a
strobe too, but its pulse latches an address instead of making a cycle.

A gap in a bus (`d0`, `d1`, `d3` without `d2`) is refused with `decoder.bus_size`.

### Names

When the decoder is added, and when a preset is chosen, the host fills the empty roles from the names of the channels
(the user's name of a channel, else its label; for a virtual channel, its lane name, else its own name such as `P4`).
A name is compared with case ignored, after removing the marks of an active-low line: a leading `/`, `#`, `~`, or `n`
before an upper-case letter, and a trailing `#`, `_n`, `_N` or `'`. A role is filled only when exactly one channel
matches; a bus takes the lowest run of channels with one of its prefixes. A role filled from an active-low name sets
its `{role}_level` option to `low`.

The roles filled this way are marked in the channel picker and saved in the session (`DECO` 4). Assigning a role by
hand removes the mark; a later preset only replaces the marked roles and the empty ones.

## Options

| Option | Values | Default | Meaning |
|--------|--------|---------|---------|
| `preset` | `none` and the presets below | `none` | sets the options and fills the roles of a known bus |
| `rd_level`, `wr_level`, `iord_level`, `iowr_level`, `psen_level` | `low`, `high` | `low` | the active level |
| `e_level`, `ale_level` | `low`, `high` | `high` | the active level |
| `rd_edge`, `wr_edge`, `iord_edge`, `iowr_edge`, `psen_edge`, `e_edge` | `end`, `start` | `end` | the edge that samples |
| `cs_level` | `low`, `high` | `low` | the level of `cs` that selects the chip |
| `rw_read` | `high`, `low` | `high` | the level of `rw` that means read |
| `io_m_io` | `high`, `low` | `high` | the level of `io_m` that means I/O |
| `settle` | 0 to 1 000 000 samples | 0 | without a strobe: changes closer than this make one cycle |

ALE always latches at the end of its pulse, so it has no edge option.

## Presets

Choosing a preset sets its options and fills its roles: first from the preset's own names, then from the names of
each role. Changing an option or a role afterwards does not change the preset; choosing it again applies it again.

| Preset | Options | Names of the preset |
|--------|---------|---------------------|
| `memory` | `rd_level`, `wr_level`, `cs_level` `low`; `rd_edge`, `wr_edge` `end` | — |
| `i8080` | `rd_level`, `wr_level` `low`; `io_m_io` `high` | — |
| `m6800` | `e_level` `high`, `e_edge` `end`, `rw_read` `high` | — |
| `i8051` | `rd_level`, `wr_level`, `psen_level` `low`; `ale_level` `high` | `d` ← `AD`, `a` ← `A` |
| `multibus` | `rd_level`, `wr_level`, `iord_level`, `iowr_level` `low` | `ready` ← `XACK` |
| `hd44780` | `e_level` `high`, `e_edge` `end`, `rw_read` `high` | `d` ← `DB`, `D` |
| `hd44780_backpack` | as `hd44780` | `rs` ← `P0`, `rw` ← `P1`, `e` ← `P2`, `d` ← `P4` … `P7` |

The backpack preset matches the pins of one expander instance only: with two instances that both publish `P0`, its
roles stay empty. A bus name that ends in a number (`P4`) starts the run at that number, so `d` takes `P4` to `P7`.

## Cycles

The decoder walks the edges of the strobes only, and at each sampling edge reads every line once:

- the levels taken are those while the strobe is active: at an `end` edge the sample before the edge, at a `start`
  edge the sample of the edge;
- a cycle is made for a complete pulse only: a pulse cut by the start or the end of the capture, or by a gap, makes
  none;
- with `cs` assigned, a pulse whose sampling edge finds `cs` not selected makes no cycle;
- `ready` is read and reported in the item, but wait states do not move the sampling edge.

| Strobe | Direction | Space |
|--------|-----------|-------|
| `rd` | read | memory, or by `io_m` when assigned |
| `wr` | write | memory, or by `io_m` |
| `iord`, `iowr` | read, write | I/O |
| `psen` | read | program |
| `e` | by `rw` and `rw_read`; not known without `rw` | memory, or by `io_m` |

Bit *n* of the data is line `d`*n*, bit *n* of the address line `a`*n*. A line that is not known at the edge (a
virtual channel before its first state, or a gap) makes the data or the address not known.

### ALE

With `ale` assigned, the end of an ALE pulse latches the data lines as the low part of the address. The next cycle's
address is `latched | a << data width`, of `data width + address lines` bits; the latch is then spent. A cycle with
no latch before it has its address not known (`?`). A data line that changes at the end of the ALE pulse makes the
next cycle `unstable`. An address wider than 32 bits keeps its low 32 bits and is marked truncated in
the item.

### Without a strobe

When no strobe is assigned, every change of any line starts a cycle, and changes no more than `settle` samples apart
are one cycle. The cycle spans the first to the last change and takes the levels after the last one. Its direction
and space are not known. Changes the capture ends within the settle time of, or that touch a gap, make no cycle.

## Lane

Two rows. Row 0 has one hexagon per cycle over its strobe pulse; row 1 has the errors.

| Block | Text (long → short) | Colour |
|-------|---------------------|--------|
| a write | `W 0x1234 0x5A RS=1 CS=0` → `W 0x1234 0x5A` → `W 0x5A` → `W` | 4 |
| a read | `R 0x1234 0x5A` … → `R` | 2 |
| a cycle of unknown direction | `0x1234 0x5A` … → `?` | 7 |

`IO` or `PRG` comes before the address for those spaces. The address is shown when address lines or ALE are assigned,
with a digit for every four bits; a value not known is `?`. `RS=` and `CS=` show the levels of those lines when they
are assigned. The lane shows the longest text that fits its block. The letters `R` and `W` are translated; the values
are not.

The sampling edge of each cycle also gets an arrow on the strobe's channel, with the data as its text, as Clocked bits
marks its clock.

## Errors

| Error | Where | Text |
|-------|-------|------|
| `unstable` | a sampled line changes in the same sample as the sampling edge | `not stable: D3, A0` |
| `overlap` | strobes of a read and of a write are active at the same sample | `read and write strobes together` |

An `unstable` line keeps the level it had while the strobe was active (before an `end` edge, at a `start` edge); the
cycle is made and marked as an error. An `overlap` is marked once, where it starts; the cycles sampled inside it have
direction not known and are marked as errors.

## Items

The decoder publishes items of kind `parallel` for a decoder stacked on it (`Input::Items("parallel")`). The payload
is `Payload::Bytes` of exactly 16 bytes:

| Byte | Field | Values |
|------|-------|--------|
| 0 | direction | 0 write, 1 read, 2 not known |
| 1 | space | 0 memory, 1 I/O, 2 program, 3 not known |
| 2 | strobe | 0 none (no strobe assigned), 1 `rd`, 2 `wr`, 3 `iord`, 4 `iowr`, 5 `e`, 6 `psen` |
| 3 | flags | bit 0 address known; bit 1 data known; bit 2 error (`unstable` or `overlap`); bit 3 address truncated to 32 bits |
| 4–7 | address | u32, big endian; 0 when not known |
| 8 | address width | 0 to 32 bits; 0 when there is no address |
| 9–12 | data | u32, big endian, the low `data width` bits; 0 when not known |
| 13 | data width | 1 to 32 bits |
| 14 | controls assigned | bit 0 `cs`, bit 1 `io_m`, bit 2 `rs`, bit 3 `ready`, bit 4 `rw` |
| 15 | control levels | the same bits: the level at the sampling edge (1 high), 0 for a role not assigned |

Levels are electrical levels, not "active": a reader that needs to know whether CS was active reads the option of the
instance, or relies on Parallel making no cycle for an unselected chip.

`start` is where the strobe pulse began (without a strobe: the first change); `end` is the sampling edge + 1. The
item's `error` is set with flag bit 2.

A stacked decoder may rely on this:

- items arrive in time order of `end`, never twice, one per cycle. A cycle sampled at the start of a long pulse is
  held until no pulse in progress can end before it;
- `final_through` is the earliest of the starts of the pulses in progress, of the ALE pulse, of the items held and of
  the change waiting to settle;
- `data width` is the same for every item of one pass; `address width` too, except that it is 0 for a cycle with no
  address;
- for an HD44780 decoder: with `strobe` 5 (`e`), bit 2 of byte 14 says whether RS is assigned and bit 2 of byte 15
  gives its level; 4-bit data has `data width` 4, and the reader pairs the nibbles.

`crates/decoders/tests/parallel_items.rs` checks this layout against the generator's cycles.

## The generator

`generators::parallel` makes the signal of the roles the setup assigns, with the levels and edges its options give,
so every preset on channels of the capture is generated by the same code. Time is cut into frames of 24 samples;
frame `k` holds one cycle, a pure function of the seed and `k`: a write or a read, at a pseudo-random address and data,
on a strobe the setup has.

| Offset in the frame | What happens |
|---------------------|--------------|
| 0 | the address on `a` (with ALE, the part above the data lines); on the data lines the low address with ALE, else the data; `rw`, `rs` and `io_m` at their levels |
| 2 to 6 | ALE active |
| 8 | the data on the data lines; `cs` selected up to 20 |
| 10 to 16 | the strobe active |

The options are in `Setup::generator`:

| Key | Meaning | Default |
|-----|---------|---------|
| `errors` | 1 plants errors | 0 |
| `error_rate` | about one cycle in this many is an error (at least 2) | 8 |

Planted errors: a data line that changes in the sample of the sampling edge (`unstable`), or, when the setup has
strobes of both directions, a strobe of the other direction active from 12 to 14 (`overlap`), which makes a second
cycle.

- **On channels of the capture** the generator claims the channels of its roles.
- **On the pins of an expander** (the `hd44780_backpack` preset, every line a pin of one `pcf8574` instance) it is a
  stacked generator: it claims nothing itself and gives the expander's generator the pin states to write, three I2C
  writes per cycle (the lines set, the strobe active, the strobe ended). The expander's generator writes those
  instead of its own pattern, with the I2C timing of the instance below it.
- **With a decoder above it** the cycles are that decoder's content instead (the test decoder
  `testing::PARALLEL_READER` until the HD44780 decoder exists); the errors still come from the Parallel instance's
  options.

`expected()` and `expected_in()` return the cycles a correct decode of a given length must show, and
`expected_errors()` and `expected_errors_in()` the planted errors. The round-trip tests
(`tests/parallel_round_trip.rs`, `crates/host/tests/presets.rs`) compare them with the decoded items for every
preset, with and without errors, and through I2C and the expander for the backpack.

## Performance

`benches/decode_parallel.rs` decodes one million cycles on 16 data lines, 14 address lines, `/RD` and `/WR`, and the
I2C decoder on a capture with the same number of edges. The Parallel decoder takes at most 1.5 times as long per edge
(SC-004); it measured 1.23 to 1.31. The lines are read through `SignalReader::levels()`, a cursor per input that moves
forward from the last read.

## Limits

- At most 32 data and 32 address lines; a value wider than 32 bits keeps its low 32 bits.
- Wait states (`ready`) are reported, not used: the sampling edge is always the edge of the strobe.
- Bus turnaround, hold times and set-up times are not checked; only a change in the sample of the edge is an error.
- The backpack preset needs every line on one expander instance.
