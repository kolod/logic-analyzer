# Contract: decoder API 2.0 (virtual channels, constants, buses)

**Status**: a major version of [docs/decoder-api.md](../../../docs/decoder-api.md), which is 1.4 today. The meaning of
two existing parts changes:
- a channel assignment is a `ChannelRef`, no longer a `u8`;
- an overlay targets a `ChannelRef`.

By the versioning rule, every built-in decoder (I2C, SPI, UART, Modbus and the test decoders) is updated in the same
merge. `DECODER_API_VERSION` becomes `2.0`. The sections below are added to `docs/decoder-api.md`, and the sections
they replace are rewritten.

## Channel references

```rust
pub enum ChannelRef {
    Physical(u8),                                   // a channel of the capture, by index
    Constant(bool),                                 // the constants 0 (false) and 1 (true)
    Virtual { instance: InstanceId, channel: u8 },  // a channel published by another instance
}
```

- `Setup::channels: BTreeMap<String, ChannelRef>`, one entry per assigned role. The lines of a bus are ordinary
  roles here (`D0`, `D1`…); there is no separate bus map.

A decoder does not need to know which kind of channel a role reads. It reads every kind through the `SignalReader`.
It needs the `ChannelRef` only to target an overlay at the channel of a role.

## Descriptor (added fields)

```rust
pub struct VirtualChannel { pub name: &'static str }

/// A group of roles {prefix}0 .. {prefix}{max-1}, assigned in order with no gap.
pub struct Bus {
    pub prefix: &'static str, // ASCII letters, unique among buses; also the bus's name in the reader
    pub label: &'static str,  // message key
    pub min: u8,              // lines a complete setup needs (0: optional)
    pub max: u8,              // 1..=32, min <= max
}

pub struct Descriptor {
    // ... the fields of 1.4 ...
    pub buses: &'static [Bus],                     // [] for a decoder without buses
    pub virtual_channels: &'static [VirtualChannel], // [] for a decoder that publishes none; at most 32
}
```

`Descriptor::validate` adds these checks:
- a virtual channel name is ASCII letters and digits, starts with a letter, is at most 16 bytes, and is unique;
- a bus prefix is ASCII letters, starts with a letter, is at most 8 bytes and is unique among the buses; no signal
  role is named `{prefix}{digits}` of a bus;
- `1 ≤ max ≤ 32` and `min ≤ max`;
- a decoder that reads items declares no buses;
- the sum of single roles and bus maxima is at most 96.

A decoder that reads items (`Input::Items`, `Input::ItemRoles`) **may** publish virtual channels. The PCF8574 does.

## Reading channels

`SignalReader` keeps every 1.4 call. Their meaning is the same for every kind of channel:

| Call | Recorded | Virtual | Constant |
|---|---|---|---|
| `level(role, p)` | as 1.4 | `Missing` in a gap, in a not-known range, or at or beyond the source's watermark | the constant level; `Missing` at or beyond the capture length |
| `edges(start, end)` | as 1.4 | its transitions, merged by position | none |
| `gaps_in(start, end)` | the gaps of the capture (unchanged: gaps are capture-wide) | same | same |

Added:
- `bus_len(prefix) -> u8`: the lines assigned to a bus, counted from `{prefix}0` (0 if none).
- `line_level(prefix, line, p) -> Level`, the same as `level("{prefix}{line}", p)`.
- `Edge::line: u8`: 0 for a single role. For a bus line, `Edge::role` is the bus prefix and `line` its number, so a
  decoder sees a bus as one input. Simultaneous edges come in descriptor order of the signals and buses, then in line
  order.

## Chunks of a decoder that reads virtual channels

- **Where a chunk ends**: a chunk never extends beyond `min(capture length, the watermark of every source instance)`.
  A decoder may therefore treat every level inside `[chunk.start, chunk.end)` as final, as in 1.4.
- **How the pass ends**: the pass ends `Complete` only when the capture is closed and every source ended whole. If a
  source was cut, failed or was stopped by a limit, the pass ends `Cut` at its watermark (`finish(End::Cut, ..)`). The
  results are incomplete, with the reason `decoder.source_incomplete`.

## Publishing virtual channels

`Sink` gains:

```rust
fn set_level(&mut self, channel: u8, position: u64, high: bool) -> Result<(), Limit>;
fn set_unknown(&mut self, channel: u8, position: u64) -> Result<(), Limit>;
```

Rules:
1. Every channel starts *not known* at position 0.
2. `position` never goes back, per channel, and lies in `[chunk.start, chunk.end]`. A write that breaks this is
   refused and counted (`Refusal::OutOfOrder` / `OutOfChunk`). It is never stored, and the decoder carries on.
3. `set_level` with the current level is not a transition and stores nothing (FR-005). After `set_unknown` the next
   `set_level` always stores, whatever the level.
4. **A transition must lie at the position of an edge of a real channel that caused it** (FR-003): the edge of an
   input channel, or an edge that an item of the source reports, such as the I2C acknowledge edge. This rule is not
   checked at run time. Every decoder that publishes channels proves it with a test.
5. The levels before the coverage the pass reports (`final_through`, 1.1) are final. The framework publishes them to
   readers after each chunk.
6. Transitions are charged to the instance's memory budget and count towards the results limit like annotations
   (8 bytes per transition plus the block overhead). Past the limit, `Limit` is returned, as for `annotate`.
7. `channel` is an index into `virtual_channels`. An index out of range is a decoder bug: the write is refused and
   counted.

An item decoder learns of the gaps of the capture from `ItemChunk::gaps: Vec<Gap>` (added): the gaps that start in
the chunk, from where the last chunk ended to `covered`, sorted, each given once. A decoder that publishes channels
makes them not known from the start of a gap (`set_unknown`), because the levels after a gap are not known until an
item shows them again.

## Overlays

`Target::Channel(ChannelRef)`. A decoder targets the `ChannelRef` of a role, from `setup.channels` (bus lines included).
- An overlay on a `Physical` channel is drawn as in 1.4.
- An overlay on a `Virtual` channel is drawn on its lane when the user shows it.
- An overlay on a `Constant` is accepted and never drawn.
- An overlay on a channel the setup does not read is refused (`Refusal::Target`).

## Setup validation (added)

| Rule | Code |
|---|---|
| a `Physical` index at or beyond the channel count | `decoder.channel_out_of_range` |
| a `Virtual` instance that does not exist, or a channel it does not declare | `decoder.virtual_channel_unknown` |
| a reference that makes the instance read itself, directly or through others | `decoder.stack_cycle` |
| a bus with fewer than `min` lines, more than `max`, or a gap (`D0`, `D2` without `D1`) | `decoder.bus_size` |
| a role the descriptor declares neither as a signal nor as a line of a bus | refused as in 1.4 (`unknown signal`) |
| the depth of the dependency tree (item sources and virtual channels together) above `MAX_STACK_DEPTH` | `decoder.stack_too_deep` |

## Compatibility

Decoders do not read channel names while decoding. Recognising roles by the names of channels is a setup step of
the host, from names the decoder declares (feature 029).

**The version of a decoder** (`Descriptor::version`) is raised on any change of its interface (signals, buses,
options and their meaning, item kinds, virtual channels) or of its results for the same input. The test
`version_guard` fails when the interface or the results change and the version does not. Saved results of an older
version are not used (contracts/deco-section-3.md, "`DANN` is a cache").

There is no adapter for 1.x decoders: all of them are built in and are updated in the same merge. The rules of 1.4
(item inputs, item roles, `final_through`, lane rows, block outlines) are unchanged.
