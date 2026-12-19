# Data model: Channel buses

The types are in `la-host`, except where another crate is named. Every count and index read from a file or from a
command is checked: no panic, no indexing on external data.

## Bus (`presentation::Bus`)

| Field | Type | Rule |
|---|---|---|
| `id` | `u32` | unique in the capture, from `Presentation::next_bus_id`, never reused |
| `name` | `String` | sanitized, at most 64 characters, no dot; empty: the default name (R5) |
| `low` | `u32` | the number of bit 0, the lowest number of the rule |
| `lines` | `Vec<BusLine>` | 2 to 32, in bit order, no bit twice; `bit < width` |
| `width` | `u8` | 1 to 32: `high - low + 1`; the bits with no line are missing |
| `mode` | `BusMode` | `Lines`, `Hex`, or `Other(u8)` (a mode of a later version: drawn as `Hex`, written back as it was) |
| `folded` | `bool` | only meaningful as `Lines` |
| `visible` | `bool` | a hidden bus shows nothing, not even its lines |
| `colour` | `Option<Colour>` | `None`: the colour of its bit 0 |
| `height` | `u16` | 0 automatic, or `MIN_HEIGHT..=MAX_HEIGHT` |

`BusLine { bit: u8, channel: ChannelRef }`, where `channel` is `Physical` or `Virtual`, never `Constant`. A channel is
in at most one bus of the capture.

**Missing lines**. The bit of a line is missing when either:
- no line has that bit (a gap left when the bus was made from a selection, clarification Q3);
- the line is physical and the channel's flag is off, so it is not recorded and has no lane.

A missing bit counts as 0 in the value and has no lane.

**Leaving a bus**. A line leaves its bus when either:
- its instance is removed, or no longer declares the channel;
- it is dropped while a file is opened (R11).

A bus with fewer than two lines left is ungrouped.

## Presentation (changed)

```text
Presentation {
    channels, decoder_heights, decoder_slots, virtual_lanes,   // as in 027
    buses: Vec<Bus>,          // NEW, in the order they were made
    next_bus_id: u32,         // NEW
}
```

`ResetPresentation` clears `buses`. `resize` (another channel count) drops the physical lines past the count and
applies the rule of fewer than two lines.

## The rule (`buses::bus_rule`)

```text
input:  [(ChannelRef, identifier)]   (identifier: name or default label; `{decoder}_{n}.{channel}`)
output: Ok(BusLines { prefix, low, width, lines: [(bit, ChannelRef)] })
        Err(BusRefusal { channel: ChannelRef, reason })
reason: Repeat | OtherPrefix | NoNumber | InBus | TooWide | TooFew
```

- **Split**: the trailing ASCII digits are the number (`u32`, checked parse; overflow is `NoNumber`), and the rest is
  the prefix.
- **Prefix**: compared by name key (case folded).
- **TooFew**: the input has fewer than two channels, or the run of a single lane is one channel.
- **TooWide**: `high - low + 1 > 32`.

The run of one lane is the channels next in number to the clicked one, among the lanes shown with the same prefix,
that are not in a bus, up to a span of 32.

## BusMode

`Lines` (0), `Hex` (1), and `Other(u8)` for 2..=255.

## Lane selection (`state::LaneSelection`)

```text
LaneSelection { lanes: BTreeSet<ChannelRef>, anchor: Option<ChannelRef> }
```

- **Members**: channel lanes and shown virtual lanes only.
- **Not saved**: it is not part of a session or a tab file.
- **Cleared by**: a capture, `ResetPresentation`, `MakeBus`, the removal of a lane it holds, and `ClearLaneSelection`.

`SelectLaneHow`:
- `Replace`: the lane alone, and the anchor;
- `Toggle`: adds or removes the lane, and sets the anchor;
- `Range`: the channel lanes between the anchor and the lane in `FramePlan::order()`. Decoder lanes and bus headers
  are skipped, and the anchor is kept.

## Frame plan (changed)

```text
LaneSlot::Bus(usize)                       // NEW: FramePlan::buses[n]

BusPlan {
    id: u32,
    name: String,              // shown name (the default when empty)
    short: String,             // "D[7:0]"
    missing: Vec<String>,      // identifiers of the missing lines, for the header
    mode: BusMode,
    folded: bool,
    colour: Colour,            // resolved (bit 0's when None)
    height: u16,
    edge_before: bool,         // any line has a real edge before / after the window
    edge_after: bool,
    segments: Vec<BusSegment>, // empty when shown as lines
    width: u8,                 // for the digits: ceil(width / 4)
}

BusSegment =
    Value   { from, to, value: u32 }
  | Change  { column, x: f64 }          // one change; lines changing in one sample make one
  | Dense   { column, count: u32 }
  | Unknown { from, to }                // a present line not known, a gap of the capture, not decoded yet
  | Beyond  { from, to }
```

The segments are contiguous and sorted, and they cover every column, as for a channel. `FramePlan::order()` groups
the buses after the lanes are ordered (research R3).

`EdgeTarget` (for `ScrollToEdge`) is `Channel(ChannelRef)` or `Bus(u32)`.

## Lane menu (`Shell::lane_menu`)

```text
LaneMenuEntry { action: LaneAction, enabled: bool, reason: Option<NoticeContent> }
LaneAction = MakeBus(BusFrom) | ShowAsValue | ShowAsLines | Fold | Unfold | RenameBus | Ungroup
BusFrom   = Run(ChannelRef) | Selection
```

## Picker (`Shell::bus_choices`)

```text
BusChoice { bus: u32, name: String, lines: u8 /* present lines */, width: u8, colour: Colour }
```

This list is only filled for the first line of a bus role.

## State transitions of a bus

```text
(none) --MakeBus--> Lines(unfolded)
Lines <--SetBusMode--> Hex
Lines(unfolded) <--FoldBus--> Lines(folded)
any --EditBus(Visible false)--> hidden --EditBus(Visible true)--> as it was
any --UngroupBus / fewer than two lines--> (none), the lines are separate lanes again in place
```
