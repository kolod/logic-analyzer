# Data model: Parallel bus decoder

The types this feature adds or changes, and their rules. Decisions are in [research.md](research.md).

## `la-decoders`: descriptor (decoder API 2.1)

| Type | Change | Rules |
|---|---|---|
| `Signal` | + `names: &'static [&'static str]` | ASCII, 1..=8 bytes each, no `/` except in `R/W`; may be empty |
| `Bus` | + `names: &'static [&'static str]` | prefixes, ASCII letters, 1..=8 bytes; may be empty |
| `Preset` | new: `id`, `label`, `options: &[(&str, &str)]`, `names: &[(&str, &[&str])]` | `id` unique, `[a-z0-9_]`; each option id is a `Choice` option of the descriptor and each value one of its choices; each role a signal or a bus of the descriptor |
| `Descriptor` | + `presets: &'static [Preset]`, + `preset_option: Option<&'static str>` | `preset_option` names a `Choice` option whose values are the preset ids plus `none`; `None` when `presets` is empty |

The registry's validation of descriptors checks these rules at start-up; a built-in decoder that breaks them fails a
test, never the program.

## `la-decoders`: setup

| Field | Type | Rules |
|---|---|---|
| `Setup::filled` | `BTreeSet<String>` | each role is a key of `channels`; cleared for a role assigned by hand or left empty |

## `la-decoders`: the `parallel` decoder

**Setup**: the roles of R1, the options of R2. Valid when `d0` is assigned; each bus has its lines from 0 with no gap
(as for every decoder of 2.0).

**Pass state**:

| Field | Meaning |
|---|---|
| `active: [Option<u64>; 7]` | for each strobe role, where its current pulse began |
| `latch: Option<(u32, u8)>` | the low address taken at the end of ALE, and its width |
| `overlap_from: Option<u64>` | the start of an overlap of strobes of different directions, reported once |
| `pending: Option<u64>` | without strobes: the position of the last change not yet made into a cycle |

**Bus cycle** (one per sampling edge, R6, R7):

| Field | Values |
|---|---|
| `start`, `end` | the strobe pulse (`end` = sampling edge + 1); without a strobe, the change position and + 1 |
| `direction` | `Read`, `Write`, `Unknown` |
| `space` | `Memory`, `Io`, `Program`, `Unknown` |
| `strobe` | `Rd`, `Wr`, `Iord`, `Iowr`, `E`, `Psen`, `None` |
| `address` | `Option<u32>` and its width 0..=32: the `a` width, or with a latch the latched width plus the `a` width, kept to 32 (below) |
| `data` | `Option<u32>` (not known when a line is not known) and its width 1..=32 |
| `control` | for `cs`, `io_m`, `rs`, `ready`, `rw`: assigned or not, and the level |
| `errors` | `unstable` (a sampled line changed at the edge), `overlap` |

**Address width over 32**: with ALE, a multiplexed data width plus an address width above 32 bits keeps the low 32
bits and sets the item flag `address_truncated`; no bus in the presets comes near it.

## `la-host`

| Item | Change |
|---|---|
| `recognise` (new module) | `normalise(name) -> (String, active_low)`, `fill_by_names(setup, descriptor, registry, preset) -> Fill` (the roles to assign, options to set) |
| `AddDecoder` | after creating the setup, runs `fill_by_names` with no preset |
| `SetDecoderOption` on the preset option | applies the preset (R3): its options, clear `filled` roles, `fill_by_names` with it |
| `SetDecoderChannel`, `AssignBus`, pick, fill | remove the role from `filled` |
| `ChannelChoice::recognised` | `true` for the assigned channel of a role in `filled` |

## Session: `DECO` 4

As version 3, plus flag bit 2 and the filled block ([contracts/deco-section-4.md](contracts/deco-section-4.md)). The
writer writes 3 when no record has a filled role. Version 3 is still read; a record of version 3 has `filled` empty.

## State transitions of a role

```text
empty ──(AddDecoder / preset finds a name)──► filled
filled ──(the user assigns or clears it)────► by hand (or empty)
filled ──(another preset)───────────────────► empty ──► filled again if the new preset finds one
by hand ──(any preset)──────────────────────► by hand (untouched)
```
