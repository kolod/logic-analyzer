# Contract: host API 5.0 (channel buses)

This contract changes `docs/host-api.md` from 4.0 to 5.0. The change is major because `LaneSlot` gains a variant,
`ScrollToEdge` takes another argument, `Pointer` gains a field, and existing commands gain refusals. The one shell in
the repository, `la-app`, is updated in the same merge.

## New commands

| Command | Effect | Refusals |
|---|---|---|
| `MakeBus { from }` | `BusFrom::Run(channel)`: the longest unbroken run of the channel's prefix that holds it; `BusFrom::Selection`: the selected lanes. Makes a bus shown as lines, unfolded, colour of bit 0. Moves its lines together after its bit 0. Clears the selection. | `bus.repeat`, `bus.other_prefix`, `bus.no_number`, `bus.in_bus`, `bus.too_wide`, `bus.too_few`, each naming the channel |
| `UngroupBus(bus)` | removes the bus. Its lines stay where they are, as separate lanes. | none (an unknown id is ignored) |
| `RenameBus { bus, name }` | sanitized; empty gives the default | `bus.name_has_dot`, `bus.name_taken` |
| `SetBusMode { bus, mode }` | `Lines` or `Hex` | none |
| `FoldBus { bus, folded }` | folds or unfolds its lines (as lines) | none |
| `EditBus { bus, edit }` | `LaneEdit::Colour` or `Height` (`Rename` is `RenameBus`; `Visible` is ignored, a bus is not hidden) | none |
| `SelectLane { lane, how }` | `Replace`, `Toggle` or `Range` (data-model.md) | ignored for a lane that is not a channel or shown virtual lane |
| `ClearLaneSelection` | empties the selection | none |
| `AssignBus { id, prefix, bus }` | fills the bus role from line 0. A missing line gives `Constant(false)`, and the lines after the bus are cleared. A wider bus fills up to `max`, with the notice `bus-lines-left-out`. | as `SetDecoderChannel` (027 bus rules); ignored for a role that is not a bus |

## Changed commands

| Command | Change |
|---|---|
| `MoveLane` | a `Bus` position moves the whole bus; a line of a bus cannot be moved alone (`bus.line_moved`) |
| `ScrollToEdge { target, direction }` | `target: EdgeTarget = Channel(ChannelRef) \| Bus(u32)`; for a bus, the nearest change of any line |
| `PickLane(LaneSlot::Bus(n))` | for the first line of a bus role it fills the role from the bus; for any other role it is refused with `bus.pick_value_lane` when the bus is shown as a value |
| `RenameChannel` | refused with `bus.name_taken` when a bus has the name. For a line of a bus, refused with `bus.line_rename` when the new name breaks the rule; since 5.1 a change of case breaks it too |
| `ShowVirtualChannel { shown: false }` | refused with `bus.line_in_bus` for a channel in a bus |
| `BeginPlacement`, `FixPlacement`, marker drags | `Pointer` gains `bus: Option<u32>`, the bus whose lane the pointer is over. It snaps to the nearest change of any line of that bus, and `Snapped::channel` names the line |
| `RemoveDecoder` | its virtual lines leave their buses. A bus with fewer than two lines left is ungrouped, and one notice names it |
| `ResetPresentation` | also removes every bus |
| `CopyToTab` (channel settings) | copies the buses, with virtual lines mapped like `VLAN` lanes |

## New queries and state

- `Shell::lane_menu(LaneSlot) -> Vec<LaneMenuEntry>`
- `Shell::bus_choices(id, prefix) -> Vec<BusChoice>`: empty except for the first line of a bus role
- `State::lane_selection: LaneSelection`
- `Presentation::buses`, `Presentation::next_bus_id`
- `FramePlan::buses: Vec<BusPlan>`, `LaneSlot::Bus(usize)`

## Invariants

- A channel is in at most one bus. A bus has 2 to 32 lines, and spans at most 32 bits.
- `FramePlan::order()` lists each bus once, at the place of its lowest-numbered present line. As lines and
  unfolded, its line lanes follow it in bit order. Otherwise no line lane of it is listed.
- No bus command changes a setup or starts decoding (FR-024). `AssignBus` and `PickLane` change a setup only through
  the same path as `SetDecoderChannel`.
- The segments of a `BusPlan` shown as a value cover every column, and its values equal the levels of its lines with
  missing lines at 0. A value is never drawn where a present line is not known.

## `shortcut_coverage`

- `AssignBus` joins `FOCUSABLE_CONTROLS`: the picker.
- `MakeBus`, `UngroupBus`, `RenameBus`, `SetBusMode`, `FoldBus`, `EditBus`, `SelectLane` and `ClearLaneSelection` join
  `MOUSE_ONLY_BY_DESIGN`, because the legend is operated with the mouse (research R13). The lane menu, once open, takes
  the arrow keys, Enter and Escape.
