# Data model: Virtual channels and the I2C port expander

Types are named as they are planned in the code. "Saved" means written to a session file. Everything that is not
saved is rebuilt when a session is opened.

## ChannelRef (la-decoders, saved)

What a signal role or a bus line reads.

| Variant | Fields | Meaning |
|---|---|---|
| `Physical` | `index: u8` | a channel of the capture, by its index (survives renaming) |
| `Constant` | `high: bool` | the constant `0` (`false`) or `1` (`true`) |
| `Virtual` | `instance: InstanceId`, `channel: u8` | channel `channel` of the `virtual_channels` of that instance's descriptor |

Validation:
- `Physical.index` is below the channel count of the capture.
- `Virtual.instance` exists, its descriptor declares `channel`, it is not the instance itself, and the reference
  closes no cycle.
- `Constant` is always valid.

## ChannelIdentifier (la-host, computed, not saved)

The text shown for a `ChannelRef` and searched by the picker's filter.

| Variant | Identifier | Name |
|---|---|---|
| physical | the name, or the default label (`Channel 3`) when none | same |
| constant | `0` / `1` | same; group "Constants" |
| virtual | `{decoder id}_{ordinal}.{channel name}`, e.g. `pcf8574_1.P0` | the channel name, `P0` |

## VirtualChannel (la-decoders, descriptor, static)

| Field | Type | Rule |
|---|---|---|
| `name` | `&'static str` | ASCII letters and digits, starts with a letter, at most 16 characters, unique in the decoder |

`Descriptor::virtual_channels: &'static [VirtualChannel]` has at most 32 entries. The I2C, SPI, UART and Modbus
decoders declare none.

## Bus (la-decoders, descriptor, static)

A bus is a **group of ordinary roles** named by a prefix and a number: the bus `D` with `max = 8` is the roles `D0`
to `D7`. It has no storage of its own: its lines are entries of `Setup::channels` like any role.

| Field | Type | Rule |
|---|---|---|
| `prefix` | `&'static str` | ASCII letters, starts with a letter, at most 8 bytes; unique among the buses; the line roles are `{prefix}{n}`, `n` in `0..max` |
| `label` | message key | |
| `min` | `u8` | lines needed for a complete setup (0 = optional) |
| `max` | `u8` | 1 to 32, `min ≤ max` |

No signal role may have a name of the form `{prefix}{digits}` of a bus of the same decoder.

## Setup (la-decoders, saved; changed fields)

| Field | Before | After |
|---|---|---|
| `channels` | `BTreeMap<String, u8>` | `BTreeMap<String, ChannelRef>`: single roles and bus lines (`D0`, `D1`…) alike |
| `ordinal` | — | `u32`, ≥ 1, unique per decoder id in the capture, never reused |

`Setup::below()` returns the item sources (as before) plus every `Virtual.instance` referenced by `channels`, without
duplicates. The length of a bus is the number of its line roles assigned from `{prefix}0` on.

Validation (`Setup::validate`) adds:
- every reference is valid;
- the lines of a bus are assigned from `{prefix}0` with no gap, at least `min` and at most `max` of them;
- no line of one bus repeats a channel;
- the reference graph has no cycle.

## DecoderOrdinals (la-host, saved in DECO v3)

`BTreeMap<String, u32>`: for each decoder id, the next ordinal to give. It only grows. It is per capture (per tab).

## DerivedChannels / DerivedSnapshot (la-storage, not saved)

The levels of the virtual channels of one instance.

| Part | Content |
|---|---|
| per channel | transition blocks (`ChannelData`), the initial level, the sorted not-known ranges `[start, end)` |
| `watermark` | `u64`: levels before it are final; at or after it, missing |
| `ended` | `Option<bool>`: `Some(true)` the pass ended whole, `Some(false)` cut or failed |
| `memory` | bytes charged to the decoder budget |

State transitions of one channel, written only through the `Sink`:
- `set_level(position, high)` with `high` ≠ the current level adds a transition at `position`, and closes an open
  not-known range at `position`;
- `set_level` with an equal level does nothing;
- `set_unknown(position)` opens a not-known range from `position`, unless one is open.

Positions never go back. A snapshot is published after each chunk with `watermark` = the coverage of the pass. A
`DerivedSnapshot` is an `Arc` of the published state: clones are cheap, and it never changes.

## ChannelSource (la-decoders, inside SignalReader, not saved)

`Recorded(u8)` | `Derived(DerivedSnapshot, u8)` | `Constant(bool)`. One per assigned role and per bus line.

## Edge (la-decoders; changed)

| Field | Before | After |
|---|---|---|
| `position`, `role`, `rising` | as before | as before |
| `line` | — | `u8`: 0 for a single role; for a bus line, `role` is the bus prefix and `line` its number |

## Target (la-decoders; changed)

`Lane` | `Channel(ChannelRef)` (was `Channel(u8)`).

An overlay on a `Constant` is stored and never drawn. An overlay on a `Virtual` is drawn on its lane when shown.

## VirtualLane (la-host presentation, saved in VLAN)

| Field | Type | Rule |
|---|---|---|
| `channel` | `ChannelRef::Virtual` | the instance and the channel shown |
| `name` | `String` | the name in the view; empty = the channel name |
| `colour` | `Colour` | palette or RGB, like `ChannelStyle` |
| `visible` | `bool` | hidden lanes stay in the list |
| `height` | `u16` | 0 automatic, or `MIN_HEIGHT..=MAX_HEIGHT` |
| `slot` | `u16` | its place among the shown lanes |

Lifecycle:
- shown from the decoder menu, at the slot right under its instance's lane (after the instance's other shown
  channels, in channel order);
- moved, renamed, recoloured, hidden or shown like a channel;
- removed when unchecked or when its instance is deleted.

## LaneSlot (la-host frame plan; changed)

`Channel(usize)` | `Decoder(usize)` | `Virtual(usize)` (new; an index into `FramePlan::virtual_lanes`).

## ChannelChoice (la-host, for the picker, not saved)

| Field | Content |
|---|---|
| `channel` | `Option<ChannelRef>` (`None` for the "none" row) |
| `group` | `None` (the "none" row) / `Constants` / `Physical` / `Instance(InstanceId)` |
| `group_label` | localized group title or the instance name |
| `identifier`, `name` | per ChannelIdentifier |
| `colour` | the lane colour, if the channel has a lane |
| `used_by` | the label of another role of the same instance that already uses it, if any |
| `recorded` | for a physical channel, whether it is recorded (an assigned one that is not is still listed) |
| `recognised` | always false in 027; set by name recognition in 029 |

Channels that would close a cycle are not in the list.

## PickState (la-host state, not saved)

`None` | `Picking { instance, role }` (`role` may be a bus line, `D3`). Set by `BeginChannelPick`, cleared by `PickLane`,
`CancelChannelPick`, or a change of tab.

## DANN block (la-decoders, saved; a cache of the results)

| Field | Before (v1) | After (v2) |
|---|---|---|
| `instance`, `setup_version`, `covered`, `incomplete` | as before | as before |
| `decoder_ver` | — | `u16`, the version of the decoder that made the results |
| annotation `target` | lane or channel `u8` | lane or `ChannelRef` |

A block is **accepted** on opening only when its `decoder_ver` equals the current version of its decoder and the
blocks of every instance below it (`Setup::below()`, transitively) were accepted. A block that is not accepted is
dropped and its instance decodes again (research R17, contracts/deco-section-3.md). Levels of virtual channels are
never stored.

## I2C port expander instance (la-decoders, `pcf8574`)

| Option | Type | Values |
|---|---|---|
| `chip` | choice | `pcf8574` (0x20 + n), `pcf8574a` (0x38 + n) |
| `address` | integer | 0 to 7 (A2..A0) |

The runtime state of the decoder:
- `armed: Option<Direction>`: in a transaction to its address, writing or reading;
- `state: Option<u8>`: the last state, `None` while not known.

Its outputs:
- virtual channels `P0`..`P7`;
- lane blocks `{state}` (write) and `{state} read`, error marks `nak`.
