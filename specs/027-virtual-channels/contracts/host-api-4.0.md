# Contract: host API 4.0 (changes from 3.1)

`HOST_API_VERSION` becomes `4.0`, because the type of a channel assignment changes (`ChannelRef`, see
[decoder-api-2.0.md](decoder-api-2.0.md)). Both shells, `la-app` and the CLI, are updated in the same merge
(Principle IV). The sections below are added to `docs/host-api.md`, with a "Compatibility" paragraph for 4.0.

## State

| Item | Type | Meaning |
|---|---|---|
| `InstanceView::setup` | `Setup` with `ChannelRef` assignments (bus lines as roles `d0`…), `ordinal` | as decoder API 2.0 |
| `InstanceView::identifier_prefix()` | `String` (a method, computed from the setup) | `{decoder}_{ordinal}`, e.g. `pcf8574_1` |
| `CatalogueEntry::buses` | `Vec<CatalogueBus>` | prefix, label, min, max |
| `CatalogueEntry::virtual_channels` | `Vec<String>` | the names of the channels the decoder publishes |
| `Presentation::virtual_lanes` | `Vec<VirtualLane>` | the shown virtual lanes, in display order (data-model.md) |
| `State::pick` | `PickState` | `None`, or the role waiting for a lane to be clicked |

## Queries

- `Shell::channel_choices(instance, role) -> Vec<ChannelChoice>` (`role` may be a bus line, `d3`): the picker's
  list, grouped and ordered. It contains "none" (for an optional role), the constants, the physical channels
  (recorded ones, plus an assigned one that is not recorded, flagged), and one group per other instance that publishes
  virtual channels. It leaves out the channels that would close a cycle, and marks the channels used by other roles of
  the instance.
- `Shell::channel_identifier(ChannelRef) -> String` and `Shell::channel_name(ChannelRef) -> String`.
- `Shell::virtual_channels(instance) -> Vec<(u8, String, bool)>`: index, name, shown. This is the decoder menu.

## Commands

| Command | Effect | Refused with |
|---|---|---|
| `SetDecoderChannel { id, role, channel: Option<ChannelRef> }` (was `u8`) | assigns or clears a role. For a bus line `{prefix}{n}`: `n` is at most the current length (equal appends), and clearing is allowed only on the last line, so a bus never has a gap | `decoder.stack_cycle`, `decoder.virtual_channel_unknown`, `decoder.channel_out_of_range`, `decoder.bus_size` |
| `FillBus { id, prefix, by: FillBy::Following \| FillBy::Names }` | fills the bus from its first line (FR-028) | `decoder.bus_size` when the first line is not set |
| `BeginChannelPick { id, role }` | enters pick mode | — |
| `PickLane(LaneSlot)` | assigns the channel of that lane to the role waiting, and leaves pick mode; a decoder lane is refused | `decoder.pick_not_a_channel` |
| `CancelChannelPick` | leaves pick mode | — |
| `ShowVirtualChannel { id, channel, shown }` | shows the lane under the instance's lane (R15), or removes it | — |
| `RenameChannel` (existing) | now refuses a repeated name (ignoring case, compared with the default labels of unnamed channels too) and a name with a dot | `channel.name_taken`, `channel.name_has_dot` |
| `RemoveDecoder` (existing) | the roles that read its virtual channels become unassigned, their setups incomplete and their results cleared; its virtual lanes go | — |
| `CopyToTab { what: Decoders \| All }` (existing) | rewrites references and ordinals (research R16) | — |

`MoveLane` moves a `LaneSlot::Virtual` like any lane. The commands of a channel's look take a channel number, so a
virtual lane has its own: `EditVirtualLane { channel: ChannelRef, edit: LaneEdit }` with `LaneEdit` = `Rename(String)`
\| `Colour(Colour)` \| `Visible(bool)` \| `Height(u16)`. `Pointer::lane`, `Snapped::channel` and
`ScrollToEdge::channel` become `ChannelRef`, so snapping and edge navigation work on a shown virtual lane.

## Frame plan

- `FramePlan::virtual_lanes: Vec<VirtualLanePlan>`: per shown lane, its viewport summary, computed with
  `DerivedSnapshot::viewport`. The cost bound is the same as for a channel. The plan also gives the overlays on it,
  its name, identifier, `source` (the title of the publishing instance, which follows a rename of the instance),
  colour and height, and its "virtual" mark.
- `LaneSlot::Virtual(usize)` in `FramePlan::order`.
- While pick mode is on, `FramePlan::picking: bool`, and the lane under the pointer is highlighted.

## Session files

- Opening never refuses a file for these reasons; it opens and warns:
  - `session.decoders_dropped`: `DECO` 1 or 2, or `DANN` 1. The capture, view, markers and layout open without
    decoders.
  - `notice-channel-names-cleared` (a warning that names them): physical channel names of `VIEW` that repeat
    (ignoring case, as for renaming), equal the default label of another unnamed channel, or contain a dot are
    cleared, and the first occurrence keeps its name.
- Saved results (`DANN`) are a cache: a block is used only when its decoder and every decoder below it have the
  version they were saved with. The others are dropped, their instances decode again, and one information notice
  `notice-results-outdated` names them (their identifier prefixes).
- A file that cannot be read at all is refused as before, and the current tab is kept as it was.
- `VLAN` is read and written as [vlan-section.md](vlan-section.md) describes.

## Errors (new codes, all localized)

`decoder.virtual_channel_unknown`, `decoder.stack_cycle`, `decoder.bus_size`, `decoder.source_incomplete`,
`decoder.source_removed`, `decoder.pick_not_a_channel`, `channel.name_taken`, `channel.name_has_dot`,
`session.decoders_dropped` (warning). The messages that must name channels or decoders are notices with their names
as text, since the message of an error code carries no names: `notice-source-removed` (warning),
`notice-channel-names-cleared` (warning), `notice-results-outdated` (information).
