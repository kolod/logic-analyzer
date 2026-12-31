# Contract: the Parallel decoder and its generator

## Descriptor

| Field | Value |
|---|---|
| `id` | `parallel` |
| `version` | 1 |
| `name` / `description` | `decoder-parallel-name` ("Parallel bus") / `decoder-parallel-description` |
| `input` | `Input::Signals` |
| `buses` | `d` (data, 1..=32, names `D`, `DB`, `AD`), `a` (address, 0..=32, names `A`) |
| `signals` | below |
| `outputs` | `parallel` ([parallel-items.md](parallel-items.md)) |
| `generator` | true |
| `lane_rows` | 2 |
| `block_outline` | `Hexagon` |
| `preset_option` | `preset` |
| `virtual_channels` | none |

Signals (none required; names compared after normalising, see research R4):

| Role | Names |
|---|---|
| `rd` | `RD`, `OE`, `MRDC`, `MEMR` |
| `wr` | `WR`, `WE`, `MWTC`, `MEMW` |
| `iord` | `IORD`, `IORC`, `IOR` |
| `iowr` | `IOWR`, `IOWC`, `IOW` |
| `e` | `E`, `EN` |
| `psen` | `PSEN` |
| `ale` | `ALE` |
| `rw` | `RW` (also `R/W`) |
| `cs` | `CS`, `CE` |
| `io_m` | `IOM` (also `IO/M`) |
| `rs` | `RS`, `DC` (also `D/C`) |
| `ready` | `READY`, `RDY`, `XACK` |

Options: as research R2. Presets:

| Id | Options set | Names of the preset |
|---|---|---|
| `memory` | `rd_level=low`, `wr_level=low`, `cs_level=low`, edges `end` | — |
| `i8080` | `rd_level=low`, `wr_level=low`, `io_m_io=high` | — |
| `m6800` | `e_level=high`, `e_edge=end`, `rw_read=high` | — |
| `i8051` | `rd_level=low`, `wr_level=low`, `psen_level=low`, `ale_level=high` | `d ← AD`, `a ← A` |
| `multibus` | all strobes `low`, `ready` from `XACK` | — |
| `hd44780` | `e_level=high`, `e_edge=end`, `rw_read=high` | `d ← DB`, `D` |
| `hd44780_backpack` | as `hd44780` | `rs ← P0`, `rw ← P1`, `e ← P2`, `d ← P4 … P7` (virtual channels of one instance) |

## Behaviour

- **Cycle**: at each sampling edge of a complete pulse of `rd`, `wr`, `iord`, `iowr`, `e` or `psen`, unless `cs` is
  assigned and inactive at that edge. The levels taken: research R6.
- **ALE**: the end of its pulse latches `d` as the low address for the next cycle only.
- **No strobe assigned**: a cycle at each change of any line, merged within `settle` samples.
- **Gaps**: no cycle whose pulse touches a gap of its strobe; a line in a gap at the edge is not known.

## Annotations

| Row | Shape | Text (messages) | When |
|---|---|---|---|
| 0 | range, hexagon | `ann-parallel-cycle` with `direction`, `space`, `address`, `data`, `controls` | each cycle |
| 1 | error range | `ann-parallel-unstable` naming the lines | a sampled line changed at the edge |
| 1 | error range | `ann-parallel-overlap` | strobes of different directions active together |

The edge that sampled each cycle gets an edge arrow on its strobe channel, as Clocked bits marks its clock.

## Generator

Options: `errors` (boolean, off), `error_rate` (integer, at least 2, 8: the keys and default of Clocked bits).

- Frames of fixed length per sample rate; frame `k` is one cycle, a pure function of the seed and `k`, with the
  preset's strobe, level and edge, a pseudo-random address (when `a` is assigned) and data.
- With a reader above (031, or `testing::parallel_reader`), the cycles are the reader's content instead.
- Errors: a data line changed on the sampling edge, or the read and write strobes overlapping.
- Physical lines: claims the channels of its roles.
- `hd44780_backpack` (lines on one `pcf8574` instance): gives that instance's generator the pin states to write
  (data with E high, then E low), and claims nothing itself.

Round trip (FR-021): for every preset, the cycles decoded equal the cycles generated, errors included.
