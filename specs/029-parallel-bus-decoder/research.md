# Research: Parallel bus decoder

Decisions for [plan.md](plan.md). Each gives the decision, why, and what else was weighed.

## R1. One decoder, its roles as signals and buses of decoder API 2.0

**Decision**: one decoder `parallel` with `Input::Signals`, two buses and eleven single roles:

| Kind | Roles |
|---|---|
| buses | `d` (data, min 1, max 32), `a` (address, min 0, max 32) |
| strobes | `rd`, `wr`, `iord`, `iowr`, `e`, `psen`, `ale` |
| control | `rw`, `cs`, `io_m`, `rs`, `ready` |

32 + 32 + 12 = 76 channels at most, under `MAX_CHANNELS_READ` (96). `rw` is a control line in the setup and read only
with `e`. `d` has `min: 1`, so a setup is complete with one data line (FR-003); `needs_one_of` stays empty, because
no strobe is required (FR-012).

**Why**: buses and single roles already exist (027, 028); the picker, the bus fill and the session take them as they
are. One decoder for every bus is what the roadmap asks.

**Alternatives**: one decoder per bus family (i8080, 6800 …) repeats the same cycle logic; a decoder with a role per
strobe *kind* and an option naming the kind (`strobe1` = RD …) hides from the picker what each line is.

## R2. Options: a level and an edge per strobe, set by presets

**Decision**: options of the descriptor, all `Choice` unless said:

| Id | Values | Default | Meaning |
|---|---|---|---|
| `preset` | `none`, `memory`, `i8080`, `m6800`, `i8051`, `multibus`, `hd44780`, `hd44780_backpack` | `none` | R3 |
| `{s}_level` for `s` in `rd wr iord iowr psen` | `low`, `high` | `low` | the active level |
| `e_level`, `ale_level` | `low`, `high` | `high` | |
| `{s}_edge` for `s` in `rd wr iord iowr psen e` | `end`, `start` | `end` | the edge that samples (FR-002) |
| `cs_level` | `low`, `high` | `low` | |
| `rw_read` | `high`, `low` | `high` | the level of R/W that means read |
| `io_m_io` | `high`, `low` | `high` | the level of IO/M that means I/O (i8080) |
| `settle` | integer 0..=1 000 000 | 0 | samples; R6 |

ALE always latches at the end of its pulse (the address is stable when ALE falls on every bus that has one), so it
has no edge option.

**Why**: the option panel is generic; each option is one plain choice the user can read and change. A preset is just
a set of values for them (R3).

**Alternatives**: one option per strobe with four values (`low-end`, `low-start` …) halves the count but reads badly;
hiding the options of unassigned roles needs a new rule in the option panel, out of scope (the panel shows them all,
as for the other decoders).

## R3. Presets in the descriptor (decoder API 2.1), applied by the host

**Decision**: the descriptor gains `presets: &'static [Preset]`:

```text
Preset { id, label, options: &[(option id, value id)], names: &[(role, &[name])] }
```

and the option that selects one is named by `Descriptor::preset_option: Option<&'static str>` (`"preset"`). When the
user sets that option, the host:

1. sets every option of `options` to its value;
2. clears the roles marked filled automatically (R5);
3. fills the empty roles: first from the preset's `names` for the role, then from the role's own names (R4).

Setting any other option, or a role, never touches the preset value; the preset is what was last chosen, not a state
the other options must match.

**Why**: the host owns the setup and the channel registry (Principle IV); the decoder only declares. One mechanism
serves Parallel now and HD44780 (031) later.

**Alternatives**: the decoder applying its preset at run time (it cannot assign channels, and the panel would show
options that do not apply); presets in `la-host` code (the decoder would not own its own knowledge).

## R4. Names a role recognises (decoder API 2.1)

**Decision**: `Signal::names: &'static [&'static str]` and `Bus::names: &'static [&'static str]` (prefixes). Matching,
in the host (`la-host::recognise`):

- the name of a channel is its shown name: the user's name of a physical channel, else its default label; for a
  virtual channel, its lane name if renamed, else its own name (`P4`);
- a name is **normalised**: a leading `/`, `#`, `~` or `n` followed by an upper-case letter, or a trailing `#`, `_n`,
  `_N` or `'`, is removed and marks the line **active low**; the rest is compared with case ignored, and `R/W` equals
  `RW`;
- a single role takes the one channel whose normalised name is one of its names; none, or two or more, leave it
  empty (FR-007);
- a bus role takes the run of channels of 028's rule whose prefix is one of the bus's names, lowest number first;
  with a bus of 028 that has such a prefix, its lines; two such runs leave it empty;
- the constant channels and the channels assigned to another role of the same instance are not candidates;
- a bus name that ends in a number (`P4`, used by the preset `hd44780_backpack`) starts the run at that number, so
  that `d ← P4` takes `P4` … `P7` and not `P0` … `P7`;
- with a preset, a list of names that finds two or more ends the search: the role stays empty and its own names are
  not looked for.

When a role is filled from an active-low name and the descriptor has an option `{role}_level` with the value `low`,
that option is set to `low` (FR-008). This naming convention is part of 2.1.

**Why**: matching names is registry work, which the host does for the picker already (027). The decoder never reads
names while decoding.

**Alternatives**: regular expressions in the descriptor (more than needed, and a parser to secure); matching the
identifier (`pcf8574_1.P4`) instead of the name (the backpack preset needs the pins, not the instance number).

**The preset's own names** cover wiring that names cannot tell: `hd44780_backpack` maps `rs ← P0`, `rw ← P1`,
`e ← P2`, `d ← P4 … P7`, matched on virtual channels of one instance only; with two instances that publish `P0`, the
roles stay empty.

## R5. How each role was assigned, kept in the setup and in `DECO` 4

**Decision**: `Setup::filled: BTreeSet<String>`, the roles filled by a preset or a name. Assigning or clearing a role
by hand (`SetDecoderChannel`, `AssignBus`, pick mode, the fill buttons of 027) removes it from the set. The picker's
`recognised` flag (kept since 027) is `filled.contains(role)`.

In the session: `DECO` version 4 = version 3 plus flag bit 2 "a filled block follows", after the channels:

```text
filled_count  varint   1..=channel_count
repeat:       role     string, ascending, each a role of the channels block
```

The writer writes version 3 when no record has a filled role, so a file without one opens in older builds.

**Why**: SC-005 asks that the way each role was assigned survives a reopen; without it, the next preset would treat
every role as the user's.

**Alternatives**: a reserved option holding the list (options are typed values with a descriptor; a hidden one breaks
the panel and `version_guard`); a new section (more framing for a few bytes per instance).

## R6. Cycles from strobe edges, levels by indexed lookup

**Decision**: the pass walks the edges of the strobe roles only (`SignalReader::edges` over a reader restricted to
`rd wr iord iowr e psen ale`), and at each sampling edge reads the level of every line with `level`/`line_level`
(indexed, O(log N)). The levels taken are those while the strobe is active (FR-009a): at an end edge at
`position - 1`, at a start edge at `position`. A line whose level differs between `position - 1` and `position` changed
in the same sample: its value is the one before for an end edge, after for a start edge, and the cycle gets the error
`unstable` (FR-014).

Without any strobe assigned, the pass walks the merged edges of all lines and makes a cycle when the edges stop for
more than `settle` samples (0: at each distinct position).

**Cost**: a cycle costs O(L · log N) for L lines, independent of how many times the data lines toggle between strobes.
For SC-004 the bench compares a 16 + 16 line bus with one write per strobe against the I2C decoder at the same edge
count.

**Measured** (2026-12-31, `decode_parallel`, i9-14900KF, release): one million cycles on 16 data lines, 14 address
lines (the generators fill channels 0 … 31 only, so 16 + 16 + `/RD` + `/WR` do not fit), `/RD` and `/WR`: 17.0 M
edges.

| Step | Parallel | I2C, same edges | Ratio |
|---|---|---|---|
| first version, `level` per read | 22.0 s | 3.7 s | 6.0 |
| `Levels`: a cursor per role (decoder API 2.1) | 7.7 s | 2.9 s | 2.7 |
| lines found by index, not by name | 4.9 s | 2.8 s | 1.8 |
| one read per line for the value and `unstable` (`line_around`), controls known at `create`, `sanitize` without copies, a short arrow text | 3.4 s | 2.6 s | 1.31 |

The run that wrote the baseline gave 4.25 s against 3.46 s, 1.23: the absolute times move with the load of the
machine, the ratio less.

A read with `level` searches the blocks of the channel (about 140 ns); `Levels` skips forward from the last read
(about 14 ns). About 0.9 s of each run is the framework cutting the chunks, the same for both decoders; the rest of
Parallel's time is 30 reads, a block, an arrow and an item per cycle of 17 edges. SC-004 was revised to 1.5 times:
the last steps gave 5 to 10 % each, and closing the rest needs changes to how the framework stores annotations.

**Why**: the merge of `Edges` is O(roles) per edge; walking every data edge would cost L times more for nothing.

## R7. Direction, space, chip select, ALE

**Decision**:

| Strobe | Direction | Space |
|---|---|---|
| `rd` | read | memory, or by `io_m` when assigned |
| `wr` | write | memory, or by `io_m` |
| `iord` / `iowr` | read / write | I/O |
| `psen` | read | program |
| `e` | by `rw` and `rw_read`; not known without `rw` | memory, or by `io_m` |

- With `cs` assigned, a pulse whose sampling edge finds `cs` inactive makes no cycle (FR-010).
- With `ale` assigned, the end of an ALE pulse latches the data lines as the low address; the next cycle's address is
  `latched | (a << data width)`, width `data width + a width`; the latch is then spent. A cycle with no latch has the
  address not known (FR-011).
- Two strobes of different directions active at one sample: an `overlap` error at the start of the overlap, once per
  overlap; the cycles made inside it have direction not known (story 5).

## R8. The `parallel` item

**Decision**: `Payload::Bytes` of 16 bytes, written down in [contracts/parallel-items.md](contracts/parallel-items.md):
direction, space, strobe, flags (address known, data known, error), address (u32 BE) and its width, data (u32 BE)
and its width, a mask of the control roles assigned and a mask of their levels. One item per cycle, spanning the
strobe pulse.

**Why**: the same form as the I2C items: fixed, versioned by the decoder version, readable by any decoder above.

## R9. The lane

**Decision**: `lane_rows: 2`, `block_outline: Hexagon`. Row 0: one block per cycle, colour by direction (read,
write, not known), text in levels from long to short, the shortest that fits:

1. `W 0x1234 0x5A RS=1` (direction, address, data, the levels of `rs` and `cs` when assigned; `IO`/`PRG` before the
   address for those spaces);
2. `W 0x1234 0x5A`;
3. `W 0x5A`;
4. `W`.

Row 1: the errors (`unstable`, `overlap`) as error ranges. Values are not translated; the letters `R`, `W` and the
words of the errors are messages.

## R10. The generator: cycles per preset, through an expander for the backpack

**Decision**: `generators::parallel`, deterministic from the seed like the others: frames of fixed length, each one
cycle (a write or a read at a pseudo-random address and data, the strobe of the preset, its level and edge). Errors
on: about one cycle in `error_rate` changes a data line on the sampling edge, or overlaps the read and write strobes.

- **Physical lines**: the generator claims the channels of its roles (`Claim`).
- **The backpack preset** (lines on `P0` … `P7` of a `pcf8574` instance): the generator does not claim channels; it
  gives the expander's generator a **pin source**, the sequence of pin states its cycles need (data with E high,
  then E low with the same data, two writes per nibble). `generators::pcf8574` gains this optional source: when a
  `parallel` instance reads its pins, its frames write those states instead of its pattern.
- **Stacked content**: a decoder above Parallel provides the cycles it wants (031: the HD44780 instructions); until
  031 the test reader `testing::parallel_reader` does, so the round trip of story 6 is tested end to end.

**Why**: Principle XI asks for a generator that encodes down through the stack; the backpack is the case that needs
the expander to carry another decoder's content, which the 027 generator does not do yet.

**Alternatives**: no generator for the backpack preset (story 3 would only be tested with hand-made I2C captures, and
the constitution's round trip would not hold for it).

## R11. Instance limits stay

**Decision**: `MAX_INSTANCES` 8 and `MAX_STACK_DEPTH` 4 are kept. I2C (1) → expander (2) → Parallel (3) → HD44780
(4) is exactly 4; Logic expressions (030) on physical lines adds one instance and depth 1 beside it.

## R12. Host API 5.2, decoder API 2.1

**Decision**:
- decoder API **2.1** (minor): `Signal::names`, `Bus::names`, `Descriptor::presets`, `Descriptor::preset_option`, the
  `{role}_level` convention. Every built-in decoder declares empty lists; their versions do not change, because their
  interface does not.
- host API **5.2** (minor): `AddDecoder` fills roles by name; `SetDecoderOption` on the preset option applies the preset;
  `Setup::filled`; `ChannelChoice::recognised` is set. No command is removed or changed in shape.

## R13. Same-sample changes and the virtual lines

**Decision**: the check of R6 is made the same way on every line, physical or virtual (clarification of 2026-12-20):
a virtual line changes where its decoder set it, on a real edge. Through a backpack, firmware that writes the data
in the same byte as the fall of E gets `unstable` on that cycle, which is a real fault.

## R14. Third-party code

**Decision**: no code is taken from sigrok's `parallel` decoder or elsewhere. Bus timing and the names of the lines
come from the public datasheets and from common practice (Principle XII).

## R15. 24 options, and `DECO` 4 for more than 16

**Decision**: `MAX_OPTIONS` rises from 16 to 24 (decoder API 2.1), since the decoder has 18 options (R2). `DECO` 4
holds up to 24 options in a record; version 3 keeps 16. The writer writes version 4 when a record has a filled block
or more than 16 options, else version 3; the reader refuses version 4 when no record needs it, so what is read writes
back the same. Generator settings stay at 16.

**Rationale**: the options of R2 are the decoder's interface; folding them into fewer options would hide the per-strobe
choices that presets set. An older build that reads only version 3 gets `Newer` for such a file, as for a filled block.

**Alternatives considered**: a choice option per strobe holding level and edge together (fewer options, but a choice
list per strobe and a harder preset table); keeping 16 and dropping strobes (loses a bus the spec names).
