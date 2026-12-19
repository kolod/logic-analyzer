# Research: Channel buses

The decisions below were taken against `main` at a4271cf (027 merged). They rest on what is there now:

- `la-host`:
  - `Presentation`: channel styles in display order, `virtual_lanes` with their slots, decoder heights and slots;
  - the frame plan: `ChannelPlan`, `VirtualLanePlan`, `LaneSlot` and `lane_order`;
  - the `EdgeSource` queries and `snap`;
  - the channel picker (`channels.rs`);
  - the `VIEW`, `LAYT` and `VLAN` sections.
- `la-storage`: the per-column `PixelSummary` of a viewport query, folded into the lane segments the bus value is
  combined from.
- `la-app`:
  - the signal view canvas with its legend strip;
  - the tab menu, a menu drawn over the window on a right click;
  - the channel picker of 027.

## R1. Where a bus lives

**Decision**: buses are part of the presentation of a capture: `Presentation::buses: Vec<Bus>`. A bus has:

- an id that is stable within the capture (a counter, never reused);
- a name (empty: the default, FR-008);
- the number of its bit 0 (`low`, the lowest number of the rule) and its lines as `(bit, ChannelRef)`, with
  `bit = number - low`. A bit with no line is a missing line;
- the way of showing (`BusMode::Lines` or `BusMode::Value`), `folded`, its colour (`None`: the colour of
  its bit 0) and its height.

The lines refer to channels by `ChannelRef`, as setups and virtual lanes do. A rename of a physical channel does not
break a bus (the identity is the index), and the rule of names is checked again at that rename (R5).

**Rationale**: the bus is a way of showing channels, like their order and colours, and it travels with them:
- copied to a tab with the channel settings;
- reset with `ResetPresentation`;
- saved next to `VIEW` and `VLAN`.

No decoder ever reads it (FR-024).

**Alternatives considered**:
- *A bus as a new `ChannelRef` kind that decoders could read*: rejected. It would change the decoder API (2.0) for a
  view feature, and a setup would then depend on a bus that the user may ungroup (FR-024 says setups refer to
  channels).
- *Members stored by name*: rejected. Names change, and a default label changes with the language.

## R2. The rule of names

**Decision**: a pure function in `la-host`, `bus_rule(&[(ChannelRef, identifier)]) -> Result<BusLines, BusRefusal>`.
For each identifier it splits the trailing ASCII decimal digits from the prefix:
- the name for a physical channel, its default label when it has none;
- `{decoder}_{n}.{channel}` for a virtual one.

It then checks:
- **prefix**: every prefix is the same as the first, compared with the name key of 027 (case folded);
- **number**: there is a number, parsed with overflow checks (a number that does not fit in `u32` is "no number");
- **repeat**: no number twice (`D1` and `D01` are both 1);
- **span**: `high - low + 1 <= 32`;
- **count**: at least two channels;
- **other bus**: no channel is in another bus.

The first channel that fails, in the order of the input, gives the reason. The refusals are a closed enum with a
message key each (`bus-refused-repeat`, `-prefix`, `-no-number`, `-in-bus`, `-too-wide`, `-too-few`).

"Make a bus" on one lane runs the same function on the longest unbroken run. It walks from the clicked channel's
number down and up while a shown channel has the same prefix and the next number, stops at 32, and leaves out a
channel already in a bus.

**Rationale**: one function serves making, renaming (R5) and checking a file (R11), so the three cannot drift apart.
Using the identifier keeps physical and virtual channels apart, and the channels of two instances too, with no extra
rule (FR-002).

## R3. Where a bus is drawn among the lanes

**Decision**: the place of a bus is derived from its lines; it is not a slot of its own. `FramePlan::order()` first
orders the lanes as today. A second step then groups the buses:

1. for each bus, the lane of its lowest-numbered present line gives the place;
2. its line lanes are taken out of the order;
3. a `LaneSlot::Bus(n)` (the header, or the value lane) is put at that place;
4. as lines and unfolded, its line lanes come right after it, in bit order.

A bus is not hidden (FR-018): to hide its lines, the user ungroups it.

- **Making a bus** moves its lines together after its bit 0 through the existing order operations: the channel order
  for physical lines, the slots for virtual ones. Ungrouping therefore leaves them where they were (FR-006, FR-007).
- **Moving a bus** (`MoveLane` from a `Bus` position) moves its bit-0 line to the target and the others right after
  it.
- **Moving a line of a bus on its own** is refused (FR-018).

**Rationale**: what is saved is unchanged: the channel order in `VIEW` and the slots in `VLAN`. A bus needs no
second ordering scheme. The grouping step is O(lanes), and it is robust: if anything ever puts a lane between two
lines, the bus still draws them together.

**Alternatives considered**:
- *A slot per bus*: rejected. A third kind of slot would have to stay in step with the channel order and the virtual
  slots on every move.

## R4. The value of a bus over the window (Principle VIII)

**Decision**: `bus_segments(lines: &[(bit, &[Segment])], width_bits, pixels) -> Vec<BusSegment>`. For each present
line it takes the segments its lane already has in the frame plan (`ChannelPlan::segments` or
`VirtualLanePlan::segments`): every present line has a lane in the plan, even when the bus is folded or shown as a
value, so the bus makes no query of its own. (Changed during implementation: the first plan made one more viewport
query per line; the lane segments are the result of that same query, already folded into levels, edges with their
`x`, dense columns, gaps and the part beyond the end.) Column by column:

- **Unknown**: the column has missing data or a level that is not known in any line.
- **Dense**: a line reports `Activity::Many`, or two lines report `Activity::One` at different positions.
- **Change**: one or more lines report `Activity::One` at the same position (lines that change in the same sample
  make one change). The change carries its exact `x`.
- **Value**: otherwise.

A value is computed from the lines' `start_level` (a missing line gives 0, FR-014). Columns with no change and the
same value merge into one segment. `Beyond` covers the columns past the end. The segments are
`Value { from, to, value: u32 }`, `Change { column, x }`, `Dense { column, count }`, `Unknown { from, to }` and
`Beyond { from, to }`.

**Cost**: no query beyond those of the n line lanes, plus O(n·W) to combine them, so it is bounded by lines and
width (FR-016, SC-003). It does not depend on the samples. As lines, the bus costs exactly its lines. As a value, it
costs the same queries without drawing the lines.

**Correctness**: an exhaustive test against a brute-force model compares every column, for random levels, gaps and
not-known ranges, with lines changing together and apart (SC-001). The viewport benchmark gains a 16-line bus case
next to 16 separate lanes (SC-003).

**Alternatives considered**:
- *Merging the transitions of the n lines into one index*: rejected. It is a second index that has to stay in step
  with derived channels that grow, and it is not faster at zoomed-out levels, where the summaries already bound the
  work.

## R5. Names of buses and renames

**Decision**:
- **Default name**: the prefix, with a trailing space, `_` or `-` removed. When that clashes (name key) with a channel
  or another bus, the name is `{prefix}[{high}:{low}]`, and then ` 2`, ` 3` … until it is free.
- **User names**: `RenameBus` takes a user name, which follows `RenameChannel`'s rules (sanitized, no dot, unique among
  channels and buses by name key; empty gives the default). Since the manual run (2026-12-19) a bus name is compared
  with its case.
- **Renaming a channel**:
  - `RenameChannel` also refuses a channel name equal to a bus name (`bus.name_taken`);
  - for a line of a bus, it runs the rule (R2) on the bus with the new name and refuses with `bus.line_rename` when it
    fails. The message says to ungroup the bus first (clarification Q2);
  - a change of case only passed at first; since the manual run (2026-12-19) the case counts, so it is refused.
- **Default labels**: they follow the language. A bus whose name is the default shows the new prefix after a change of
  language, because the name is derived when it is drawn.

## R6. Markers and the jump to the next change

**Decision**:
- **Snapping**: on a bus, it asks `snap::zone` on each present line and takes the nearest edge over all of them.
  `crowded` is set when two different positions fall within the radius. That is n indexed lookups per pointer move,
  O(n log T), with n ≤ 32 (FR-019).
- **Jump to the next change**: `ScrollToEdge` takes `EdgeTarget::Channel(ChannelRef) | EdgeTarget::Bus(id)`. For a
  bus it is the earliest `real_edge_after` over its lines (or the latest `real_edge_before`) (FR-020).
- **Edge arrows**: the arrows of a bus lane are shown when any line has a real edge before or after the window.

## R7. The selection of lanes

**Decision**: the selection is host state, `State::lane_selection`: a set of `ChannelRef` and an anchor. It is
changed by `SelectLane { lane, how: Replace | Toggle | Range }` and `ClearLaneSelection`.

- **Range** uses the positions of `FramePlan::order()`, and takes the channel lanes between the anchor and the lane.
  Decoder lanes and bus headers are skipped.
- **Clearing**: the selection is cleared by a capture, a reset, the removal of any lane it holds, and Escape (when no
  placement or pick is running).
- **Saving**: it is not saved (FR-005).

The canvas reads Ctrl and Shift from `keyboard::Event::ModifiersChanged`, as the view already does for the wheel. It
sends the command on a press on a name, and keeps the plain click and drag of the name as they are: a drag still moves
the lane, and a click without a drag still renames.

**Rationale**: the rule, the "make from selection" path and the range need host data (the order, the identifiers).
Keeping the selection there makes them testable without the UI, as pick mode is.

**Change to how a click on a name works**: today a click on a name starts a rename. With selection, a plain click
selects the lane, and a second click on a selected name renames it. This is the file-manager convention, and
Shift+click and Ctrl+click never rename. The user guide and the app tests change with it.

## R8. The context menu

**Decision**: a right press on the legend of a channel lane, a shown virtual lane or a bus header sends
`Message::LaneMenu(slot)`. The menu is drawn over the window like the tab menu (`tab_bar::Menu`): no new crate, and the
`context_menu` feature of `iced_aw` is not used. The host computes its entries, so the rules stay in the core:
`Shell::lane_menu(LaneSlot) -> Vec<LaneMenuEntry>`. An entry has a kind, an enabled flag, and the reason when it is
disabled.

- **A channel or virtual lane**: **Make a bus** (from the selection when it holds the lane, else the run), disabled with
  the rule's reason when the rule fails.
- **A bus**:
  - **Show as a value** or **Show as lines**;
  - **Fold** or **Unfold** (as lines);
  - **Rename**, which starts the in-place edit of its header;
  - **Ungroup**.

A click outside the menu or Escape closes it.

## R9. Host commands (host API 5.0)

New:

- `MakeBus { from: BusFrom }`, where `BusFrom` is `Run(ChannelRef)` or `Selection`. It is refused with the reason of R2.
  On success the selection is cleared, and the new bus has the mode `Lines`.
- `UngroupBus(u32)`.
- `RenameBus { bus, name }`.
- `SetBusMode { bus, mode }` and `FoldBus { bus, folded }`.
- `EditBus { bus, edit: LaneEdit }`: colour and height; `Visible` is ignored, because a bus is not hidden. `Rename` goes through `RenameBus`.
- `SelectLane { lane, how }` and `ClearLaneSelection`.
- `AssignBus { id, prefix, bus }`: fills the bus role `prefix` of instance `id` from the bus, bit 0 to line 0, with a
  missing line as `ChannelRef::Constant(false)`. The lines after the bus are cleared. A bus wider than the role's `max`
  fills up to `max`, with an information notice (`bus-lines-left-out`). It goes through the same `edit_decoder` path
  as `FillBus`, so the setup checks of 027 apply.

Changed:

- `MoveLane` accepts a bus position (R3) and refuses a line of a bus.
- `ScrollToEdge` takes an `EdgeTarget` (R6).
- `PickLane(LaneSlot::Bus(n))`:
  - for the first line of a bus role, it fills the role as `AssignBus` does;
  - for any other role, it is refused with `bus.pick_value_lane` when the bus is shown as a value (FR-023);
  - a line lane of a bus shown as lines is picked like any lane.
- `ShowVirtualChannel { shown: false }` is refused with `bus.line_in_bus` for a channel in a bus (clarification Q3).
- `RemoveDecoder` takes the instance's lines out of their buses. A bus left with fewer than two lines is ungrouped,
  and one notice names it (FR-027).

New queries:

- `Shell::lane_menu(LaneSlot)`;
- `Shell::bus_choices(id, prefix)` for the picker group (R10).

New fields:

- `FramePlan::buses: Vec<BusPlan>`, with the name, the short form `D[7:0]`, the missing lines, the mode, `folded`, the
  colour, the height, the edge flags and, as a value, the segments;
- `State::lane_selection`.

`LaneSlot` gains `Bus(usize)`. Adding a variant to a public enum, a changed `ScrollToEdge`, and new refusals of
existing commands are breaks, so the version is **5.0**. The one shell in the repository is updated in the same merge.

## R10. The picker group

**Decision**: `Shell::bus_choices(id, prefix)` lists the buses for the picker of the first line of a bus role, and
only that one (clarification Q4). The list is empty for a single-channel role. A bus is left out when any of its
present lines is not in `channel_choices(id, first line)`, for instance a line that would close a cycle.

The application draws them as a group **Buses** after the physical channels and before the instance groups. Each row
has the bus's swatch, its name and `{n} lines`. A choice sends `AssignBus`.

**Rationale**: `ChannelChoice` stays one row for one `ChannelRef`. Buses are a separate small list, and the widget
joins the two.

## R11. The `BUSS` section

**Decision**: a new optional, non-critical host section `BUSS`, version 1, framed like `VLAN`
([contracts/buss-section.md](contracts/buss-section.md)). It is written only when there is at least one bus, and read
after `DECO` and `VLAN`.

On open:
- **Virtual lines**: a line is dropped when its instance or channel is not there.
- **Physical lines**: a line beyond the channel count is dropped. A line whose channel is not recorded stays, as
  missing.
- **The rule** runs again on the names the file restored. A bus that fails it, or has fewer than two lines left, is
  dropped. One notice names the buses dropped or changed (`notice-buses-changed`).

A newer version is kept as bytes and written back, as `VLAN` does. A malformed payload drops the section with
`session.section_ignored`, and the capture opens.

**Missing lines at run time**: a physical line is missing while its channel's flag is off. The flag means "shown and
recorded", so the next capture does not record it. It comes back with the flag. The plan marks a missing line as such
in `BusPlan::missing`.

## R12. Copying to a tab and the temporary tab files

**Decision**:
- **Copying**: the buses copy with the channel settings (`CopyToTab` with channel settings). Virtual lines are mapped
  through the instance map that `VLAN` lanes use. A bus that loses a line in the copy follows the rule of R11.
- **Tab files**: the temporary files of tabs (026) are session files, so they carry `BUSS` with no extra code
  (FR-028).

## R13. Keyboard

**Decision**: the legend stays operated with the mouse, as it has been since 006. Moving a lane, its height and the
edge arrows are already in `MOUSE_ONLY_BY_DESIGN` of `shortcut_coverage`. The new commands that only the legend sends
join that list, with the reason:
- `MakeBus`, `UngroupBus`, `RenameBus`, `SetBusMode`, `FoldBus` and `EditBus`;
- `SelectLane` and `ClearLaneSelection`.

Once open, the lane menu is driven like the tab menu: the arrow keys, Enter and Escape. `AssignBus` comes from the
picker, which is a focusable control, and joins `FOCUSABLE_CONTROLS`.

**Spec change**: FR-031 asked for Shift+F10 and Ctrl/Shift+Space on a focused legend row. Legend rows have no
keyboard focus, and adding it is the gap of 006 that `shortcut_coverage` records. FR-031 is narrowed to the menu and
the picker (agreed 2026-12-19), and the gap stays explicit in the test. Keyboard focus for the legend as a whole is left for a feature of
its own.

## R14. Localization

About 25 new keys in the six languages:
- the menu entries;
- the six refusals of the rule, with the channel and the reason;
- the refusals of renames and of unchecking a line;
- the notices of buses dropped, changed, or with lines left out (plurals for the counts);
- the group title **Buses** and `{n} lines` (plural);
- the missing lines on the header.

The values `0x3F` and the short form `D[7:0]` are not translated, and they are not formatted by locale.

## R15. What is checked first in the tasks

These are the roadmap's two "to check first" points.

- **Markers on a bus**: settled by R6. A change of a bus is always an edge of one of its lines, so snapping and
  measuring give times that the lines have.
- **Binary or decimal later**: the mode is one byte in `BUSS`, with values 0 (lines) and 1 (hex value). Binary and
  decimal would be new values of that byte. A reader of version 1 drops a bus with an unknown mode and opens the rest
  of the file. So a later mode needs a new section version, or a mode byte that version 1 already declares as
  "unknown: show as hex". The contract chooses the second: an unknown mode reads as hex, and the file keeps the
  user's choice when it is written back.
