# Research: Virtual channels and the I2C port expander

Every decision below was taken against the code as it stands on `main` (1a00d3c): `la-storage` (channels kept as
indexed transitions), `la-decoders` (descriptor, setup, `SignalReader`, `Pass`, `ItemStream`, `DECO`/`DANN`),
`la-host` (`DecoderRuntime`, presentation, frame plan) and `la-app` (decoder panel, signal view).

## R1. Where the levels of a virtual channel live

**Decision**: a new module of `la-storage`, `derived`, with a writer `DerivedChannels` and a reader `DerivedSnapshot`.
They keep each virtual channel in the same structures as a recorded one:
- the transition blocks of `ChannelData`, with its rank index;
- `RankCursor` for the lookups.

A decoder instance that publishes channels owns one writer. The writer appends transitions in position order and
marks ranges as *not known*. After each chunk it publishes an immutable snapshot, an `Arc` that is cheap to clone, as
`Capture::publish` does. The reader offers the same queries as `Snapshot` for one channel: `level_at`,
`transitions`, `next_transition`, `previous_transition` and `viewport`. The code of `viewport` is moved into a function
over `(&ChannelData, length, missing ranges)` that both readers call. The bound of Principle VIII therefore holds by
construction and is measured by the same benchmark.

**Rationale**: the signal view and decoders already rely on these structures and their costs. A second
implementation (a plain `Vec<u64>` of positions) would need its own summary for zoomed-out views to keep
O(log N + W) and would drift from the first.

**Alternatives considered**:
- *Re-derive levels from the item stream on every query*: rejected, because a viewport query would cost O(items in
  the window).
- *Write virtual channels into the capture itself as extra channels*: rejected. The capture is user data that a
  decoder must never change (Principle I and IX), its channel count is fixed when it is recorded, and a pass that
  restarts would have to erase what it wrote.

## R2. "Not known" and gaps

**Decision**: the levels of a derived channel are *missing* in three cases:
- inside a gap of the capture, since gaps belong to the whole capture and apply to every channel;
- inside a *not-known range* that the decoder declares (before its first state, after a gap until the next state);
- at or beyond the channel's *watermark*, the position up to which the decoder has finished.

`level_at` returns `LevelState::Missing` there, `viewport` sets `missing_data` for such columns, and `SignalReader`
reports `Level::Missing`, exactly as on a recorded channel.

**Rationale**: FR-004 and edge case "capture that starts mid-exchange". Since gaps are capture-wide, a virtual channel
inherits them with no copying. Only the decoder-specific uncertainty needs a list of its own: a sorted, non-overlapping
list of ranges, bounded by the number of states published.

**Alternatives considered**: guess a level (high, the PCF8574 power-on state). Rejected, because the spec forbids
guessing.

## R3. What a decoder declares and writes

**Decision (decoder API 2.0, see contracts/decoder-api-2.0.md)**:
- **Declaring channels**: `Descriptor::virtual_channels: &'static [VirtualChannel]`, each with `name: &'static str`
  (an identifier made of letters and digits, unique within the decoder, at most 32 per decoder). The PCF8574 declares
  `P0` to `P7`.
- **Writing levels**: `Sink::set_level(channel: u8, position: u64, high: bool)` and
  `Sink::set_unknown(channel: u8, position: u64)`.
  - Positions must not go back and must lie inside the current chunk (or at the end of the chunk for `finish`).
  - The sink drops a level equal to the current one (FR-005), counts a refused write as it counts a refused
    annotation, and charges the memory of the transitions to the instance budget.
- **Publishing**: the published watermark of the channels is the coverage of the pass (`final_through`, decoder API
  1.1), so a reader never sees a level that could still change.
- **Where transitions may lie (FR-003)**: this is a rule of the contract, not something checked at run time. A
  generic check that a position is an edge of some channel would cost a lookup per transition and could not tell
  *which* edge caused it. The PCF8574 tests check it against the I2C signal.

**Rationale**: the same shape as items and annotations, already validated, limited and budgeted by the sink.

## R4. How a channel is referred to

**Decision**: `ChannelRef`, saved and passed everywhere a channel was a `u8`:

```text
ChannelRef = Physical(u8)                                 // index in the capture: survives renaming (FR-007)
           | Constant(bool)                               // the constants 0 and 1, a group of their own
           | Virtual { instance: InstanceId, channel: u8 } // index into the descriptor's virtual_channels
```

The identifier shown to the user is computed and never saved:
- **physical**: the name, or the default label when there is none;
- **constant**: `0` or `1`, in the group "Constants";
- **virtual**: `{decoder id}_{ordinal}.{channel name}`.

**Rationale**: an identity that survives renaming a channel or an instance (FR-007), and that cannot confuse a physical
channel named `0` with a constant (clarification of 2026-12-15).

**Consequence**: `Setup::channels` becomes `BTreeMap<String, ChannelRef>`, and `Target::Channel(u8)` becomes
`Target::Channel(ChannelRef)`. This changes the meaning of calls that every decoder uses, so the decoder API becomes
**2.0** and every built-in decoder is updated in the same merge (the versioning rule of `docs/decoder-api.md`). The
host API becomes **4.0**: `InstanceView::setup` and the commands that assign channels change.

## R5. The instance ordinal `{n}`

**Decision**: `Setup::ordinal: u32`. When an instance is added, the host gives it the next ordinal of its decoder id.
The next ordinal per decoder id is kept in the decoder state of the capture and saved in `DECO` v3, so a number that a
deleted instance freed is never given again (FR-006). Copying decoders to another tab gives the copies new ordinals in
the target tab and rewrites the references.

**Alternatives considered**: use the `InstanceId`. Rejected, because ids are global and large (`pcf8574_17`), while
the user expects `pcf8574_1` for the first expander of the capture.

## R6. Bus roles (inputs with no fixed count)

**Decision**: a bus is a **group of ordinary roles** named by a prefix and a number. `Descriptor::buses: &'static
[Bus]`, with `Bus { prefix, label, min, max }` and `max` ≤ 32, declares that the roles `{prefix}0` to
`{prefix}{max-1}` exist.
- **Setup**: the lines are entries of `Setup::channels` like any role (`D0`, `D1`…). There is no separate bus map.
  The lines are assigned from `{prefix}0` with no gap; the length of the bus is the number assigned.
- **Session**: `DECO` writes the lines as ordinary role entries, so it needs no bus block and no count of buses.
- **`Edge` gains `line: u8`**: 0 for a single role. For a bus line, `Edge::role` is the prefix and `line` its number,
  so a decoder reads a bus as one input.
- **`SignalReader`** gains `bus_len(prefix)`, `line_level(prefix, line, position)`, and edges of bus lines in the
  merged edge iterator (simultaneous edges in descriptor order, then line order).
- **The rule of names** is the one of the buses of channels in the signal view (roadmap 028): one prefix and
  consecutive numbers. A signal role named `{prefix}{digits}` of a bus is refused by `Descriptor::validate`.
- **`MAX_SIGNALS` stays at 16** for single roles. The total of channels read by one instance is capped at 96 (16
  single roles + two buses of 32 + headroom), so that one chunk's merge stays bounded.

**Alternatives considered**: a separate `Setup::buses: BTreeMap<String, Vec<ChannelRef>>` with a bus block in
`DECO` (rejected: a second structure in the setup, the format and the host commands for what is only a list of
roles, and a count of buses in the format with no reason behind it); one role per line declared one by one in
`signals` (rejected: 32 declarations per bus, and no way for the setup to show "the next line" or fill the bus).

No built-in decoder of this feature declares a bus. The test decoder in `la_decoders::testing` declares one, so the
setup, the persistence and the UI are exercised before 029 and 030.

## R7. Reading virtual channels: the reader and the chunk loop

**Decision**:
- **The reader**: `SignalReader` holds, per assigned role or line, a `ChannelSource`, one of:
  - `Recorded(u8)`, read from the capture `Snapshot`;
  - `Derived(DerivedSnapshot, u8)`;
  - `Constant(bool)`: one level, no transitions, never missing, except beyond the capture end.

  `Edges` merges `TransitionIter`s from both kinds; the iterator type is shared (R1).
- **The chunk loop**: `Pass::advance` reads up to `available = min(capture length, every source watermark)`, not up
  to the capture length.
- **The worker**: it waits for sources as it waits for a growing capture (the existing poll and deadline logic).
- **How the pass ends**:
  - it ends `Complete` only when the capture is closed and every source has ended whole;
  - if a source ended cut or failed, the pass ends `Cut` at that source's watermark, marked incomplete, with the
    reason `decoder.source_incomplete` shown in its lane (FR-013, US6-3).

**Rationale**: the same watermark discipline as item stacking (`ItemStream::covered`), so a reader never sees a level
that may still change, and a fault below never fails the decoder above.

## R8. Dependencies and cycles

**Decision**: `Setup::below()` returns the instances whose virtual channels the setup reads, in addition to the item
sources it returns today. `stack_order`, `dependants`, the restart of dependants in `start_pass_keeping`, and the
`MAX_STACK_DEPTH` and cycle checks all work on that set, so the dependency tree is rebuilt from the channel references
(FR-011).
- **Refusing a cycle**: `Setup::validate` refuses a reference that closes a cycle. The picker does not offer one: the
  host lists the allowed channels per instance.
- **Deleting a source** of virtual channels *unassigns* the roles that used it (FR-014). This differs from item
  sources, whose dependants are removed as today. The setup becomes incomplete, its results are cleared, and the host
  reports `decoder.source_removed` with the name of the deleted instance.
- **One pass for many readers**: one writer per source instance is shared by all readers (FR-015). It is kept in
  `DecoderRuntime::channels`, next to `streams`.

## R9. The PCF8574 / PCF8574A decoder

**Decision**:
- **Reads**: `Input::Items("i2c")` (the I2C item contract of 008). Id `pcf8574`, version 1.
- **Options**:
  - `chip`: `pcf8574` or `pcf8574a`;
  - `address`: an integer from 0 to 7, the A2..A0 pins. The full address is 0x20 + n or 0x38 + n, shown in the label
    of the option.
- **Virtual channels**: `P0` to `P7`.
- **The state machine over the events of one transaction**:
  - an address item for its address arms it;
  - each acknowledged data byte of a write is a new state;
  - each data byte of a read is a state read back;
  - a NAK, a stop or a start of another address disarms it;
  - a write byte not acknowledged gives an error mark and no change.
- **Where a state takes effect**:
  - *for a write*, at the SCL rising edge of the byte's acknowledge bit, which is the item's `end − 1` by the I2C item
    contract and so a real transition of SCL.
  - *for a read*, at the SCL rising edge of the acknowledge clock pulse before the byte, which is the `end − 1` of the
    item before it in the transaction (the address item or the previous data byte): the port is sampled there, and
    the byte only carries those levels out on SDA afterwards.
- **Checked against the datasheets (T031, 2026-12-15)**:
  - *Philips PCF8574, product specification of 2002 Nov 22* (supersedes 2002 Jul 29), section 10 "DC
    characteristics", port timing with C_L ≤ 100 pF: `t_pv` output data valid, max 4 µs; `t_su` input data set-up,
    min 0 µs; `t_h` input data hold, min 4 µs (Figs 11 and 12). The text under Fig.12: on a stop "data present at the
    last acknowledge phase is valid (output mode)". Fig.11 "WRITE mode (output)" puts `t_pv` after the acknowledge of each
    data byte. Fig.12 "READ mode (input)" puts the hold time `t_ph` after the acknowledge of the address and the
    set-up time `t_ps` before the acknowledge that follows the first data byte. So the port is sampled at the
    acknowledge clock pulse before each byte read.
  - *TI PCF8574 (SCPS068, revision K)*, parameter measurement figure of the write mode: the `t_pv` arrow starts at
    the measurement mark on the rising edge of SCL, at 0.3 × V_CC, of the clock pulse labelled "A" (slave
    acknowledge), and ends where P*n* leaves "Unstable Data". This was read from the geometry of the figure in the
    PDF; the text of TI's timing table could not be extracted.
  - The current NXP datasheet (`PCF8574_PCF8574A.pdf`, where the parameter is named `t_v(Q)`) could not be fetched
    (HTTP 404) and was not checked.
  - **Result**: the reference of a write is the *rising* edge of the acknowledge clock pulse, and the outputs change
    within 4 µs of it, while SCL is high (`t_HIGH` ≥ 4.0 µs at 100 kHz). The edge chosen is therefore at most 4 µs
    before the real change. The contract keeps reading items only, with no `scl` role. The read rule was moved from
    the byte's first bit to the acknowledge before it.
- **Not known**: from 0 to the first state, and from each gap of the capture to the next state after it (R2).
- **The lane**: one block per state, `0xA5` with `1010 0101` below when there is room, a read block in a different
  shade, and an error mark for a NAK.

**Rationale**: the I2C items already give the edge positions. Reading the I2C signal again would duplicate 008.

## R10. The generator

**Decision**: a stacked generator (`Registry::register_stacked_generator`, as for Modbus).
- **Factoring the I2C generator**: its frame drawing is extracted into a reusable `I2cFramer` that draws a given
  transaction (address, direction, bytes, which bytes are acknowledged) into a frame, the way UART exposes `Framer` to
  Modbus. The I2C generator keeps its output byte for byte (its round-trip tests are unchanged).
- **The PCF8574 generator**: from the seed and the frame number `k`, frame `k` holds either
  - a write of one byte, a new state chosen so that between one and eight pins change; or
  - every eighth frame, a read.
- **Planted errors** (when enabled): a frame to another address, or a write not acknowledged.
- **`expected()`**: returns the states and their positions for the round-trip test (SC-007).

## R11. Overlays on virtual channels

**Decision**: an annotation targeted at a `ChannelRef` is stored per `ChannelRef` (the overlay map of `Sink` and
`Results` is keyed by it). An overlay on a virtual channel is drawn on its lane when that lane is shown. An overlay on a
constant is accepted and never drawn, since a constant has no lane; it is not counted as refused. `DANN` gains a version
in which the overlay key is a `ChannelRef` (contracts/dann-section-3.md).

## R12. Session files

**Decision**:
- **`DECO` version 3** (contracts/deco-section-3.md) is the only version read. It holds `ChannelRef`s (bus lines as
  roles), ordinals and the next ordinal per decoder id.
- **Old decoder sections are dropped, never the file** (clarifications of 2026-12-15, FR-010). A `DECO` of version 1
  or 2, or a `DANN` of version 1, is read as `Rejection::TooOld`. The host then opens the capture, `VIEW`, markers and
  `LAYT` without decoders, does not write the old sections back when saving, and reports the warning
  `session.decoders_dropped`. The unsaved captures in the temporary tab files (026) of the previous version are
  therefore restored at the first start after the update, as Principle I requires.
- **Channel names in a file**: names that repeat (ignoring case, and compared with the default labels) or contain a dot
  are cleared on opening. The first occurrence in channel order keeps its name, the channels whose names were cleared
  show their default labels, and the warning `session.channel_names_cleared` names them. `0` and `1` are valid names
  and are kept.
- **Refused files**: only a file that cannot be read at all, with the existing errors of the format library and the
  loader. Nothing of it is shown, the tab that would have held it is not touched, and the program goes on.
- **`DANN` version 2**: see R11.
- **Shown virtual lanes**: a new host section, `VLAN` (contracts/vlan-section.md). It holds the instance, the channel
  index, the colour, the name in the view, the height and the place among the lanes. Its payload is validated against
  `DECO` (an entry for an unknown instance or channel is dropped with a warning, as `LAYT` does).

**Consequence noted in the quickstart and the release notes**: decoders set up in files of the previous version,
including the temporary tab files, are not carried over and must be added again. No capture is lost.

## R13. Channel names

**Decision**: the host enforces unique physical names when a channel is renamed. Names are compared after
sanitising, ignoring case, so `CLK` and `clk` cannot both exist, since the recognition in 029 ignores case. Each name
is also compared with the default labels of the unnamed channels. A name with a `.` is refused (`channel.name_has_dot`),
and a repeated one is refused too (`channel.name_taken`). `0` and `1` are accepted. The names of decoder instances are
not involved, because identifiers use the decoder id and the ordinal (R5).

## R14. The channel picker and the "pick a lane" mode

**Decision**:
- **The widget**: a new `channel_picker` module of `la-app`, built from `iced_aw::DropDown` (feature `drop_down` of
  the `iced_aw` 0.14.1 already in the workspace; no new crate). It contains a `text_input` for the filter and a
  `scrollable` of grouped rows.
- **The closed state**: a button with the colour swatch, the name and the dimmed identifier.
- **The data**: the host gives, per instance and role, the list of allowed channels with their group, label,
  identifier, colour and "used by role X" (`Shell::channel_choices(instance, role)`). The UI only draws it. Cycles are
  excluded there, so the rule lives in the core (Principle IV).
- **Pick mode**: `Command::BeginChannelPick { instance, role }` (`role` may be a bus line) puts the shell in a pick
  state. The next click on a lane of the signal view sends `Command::PickLane(LaneSlot)`; Escape or a click outside
  the lanes sends `Command::CancelChannelPick`. While pick mode is on, the signal view shows a crosshair cursor and
  highlights the lane under the pointer.
- **Filling a bus**: `Command::FillBus { instance, prefix, by: Following | Names }`. Setting or clearing one line is
  `SetDecoderChannel` on its role (`D3`), with the rule that a bus never has a gap. The rules are those of FR-028, in
  the host.

**Alternatives considered**:
- `iced::widget::combo_box`: it filters, but cannot draw groups, swatches or dimmed rows.
- A home-made overlay: more code for the same result.

## R15. Showing a virtual channel

**Decision**:
- **The presentation**: `Presentation::virtual_lanes: Vec<VirtualLane>`, in display order, each with
  `ChannelRef::Virtual`, name in the view, colour, visibility and height.
- **The frame plan**: it gains `LaneSlot::Virtual(usize)`. A newly shown lane gets the place right under the lane of
  its instance, after the other shown channels of that instance, in channel order (clarification of 2026-12-15).
  After that it moves like any lane (`move_lane` already handles places).
- **The command**: `Command::ShowVirtualChannel { instance, channel, shown: bool }`.
- **The menu**: a menu button in the header of the decoder's block in the decoders panel opens the list of its
  virtual channels with check marks. The decoder has no menu at all when it publishes none.
- **Drawing**: the virtual lane is drawn by the existing signal canvas. It is fed by `DerivedSnapshot::viewport`, and
  a small "virtual" mark sits beside the name.

## R16. Copying decoders to another tab (026)

**Decision**:
- the copies get new instance ids and ordinals in the target tab;
- `ChannelRef::Virtual` references to copied instances are rewritten to the copies;
- references to instances that are not copied become unassigned;
- shown virtual lanes of copied instances are copied.

`Physical` references keep their index. As today, they are only valid when the target has that channel, and the
setup says so when it does not.

## R17. Decoder versions, and saved results as a cache

**Decision**:
- **The rule of the version**: `Descriptor::version` is raised on **any** change of the decoder's interface (signals,
  buses, options and their meaning, item kinds read or written, virtual channels) or of its results for the same
  input (annotations, items, levels of virtual channels, messages). It no longer waits for an "incompatible"
  change: a result that differs is a different result.
- **Enforced by a test**: `crates/decoders/tests/version_guard.rs` keeps a table `(decoder id, version, fingerprint)`.
  The fingerprint is a hash of the descriptor's interface and of the results of the decoder over fixed inputs (its
  generator for a few seeds, or the fixtures of its own tests). When the fingerprint differs and the version does
  not, the test fails with "raise the version of `{id}` and update the table"; when the version differs from the
  table, it fails with "update the table". So a change of logic cannot be merged without a new version.
- **`DANN` is a cache**: results are saved only when the user asks (`SetSaveDecoderResults`, as today), and are only
  ever a shortcut for decoding again.
  - `DANN` 2 stores the decoder's version in each block (`decoder_ver`), so a block is checked on its own.
  - On opening, a block is **accepted** when its `decoder_ver` equals the current version of that decoder **and** the
    blocks of every instance below it (item sources and virtual channel sources, transitively) were accepted.
    Otherwise it is dropped and the instance decodes again. This covers a changed source: when the I2C decoder
    changes, the saved results of the expander and of the SPI above it are dropped too, though their own versions
    did not change.
  - One information message `session.results_outdated` names the decoders whose results were dropped.
  - Unchanged: the setups in `DECO` load as before (an older `decoder_ver` loads with the current logic, a newer one
    is kept raw and written back; unknown options are skipped with a message, roles no longer declared stay
    unassigned).
- **The built-in decoders in 027**: their results do not change, so their versions stay; the table starts with
  their current versions. The PCF8574 starts at version 1.

**Rationale**: Principle I. Results that were saved by an older logic and shown as current would be wrong data with
no warning. Dropping them costs only the time to decode again, since the capture is kept.

**Alternatives considered**:
- trusting `DANN` whatever the version (the code of 007 to 026): rejected, it shows stale results as current;
- dropping `DANN` from the format: rejected, opening a long capture with its results at once is useful, and the
  cache costs nothing when it is checked;
- a hash of the decoder's code in place of a version: rejected, it changes with every refactoring that does not
  change the results, and differs between builds.
