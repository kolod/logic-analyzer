# Host API

Version: 5.3

This is the authoritative description of the API between a user interface and the core. The crate
is `la-host`; its constant `la_host::HOST_API_VERSION` and the version line above must agree (a test
checks it, together with the command table below).

The host API is the only way a user interface talks to the core (constitution Principle IV). It is
independent of any UI toolkit, synchronous and made of plain data. The first consumer is `la-app`
(iced); a different shell would use the same API. The design that led here is
`specs/006-ui-shell-signal-view/contracts/host-api.md`; this document replaces it as the source of
truth.

## Rules

1. **Commands in, state and plans out.** A shell sends `Command`s and reads `State` and
   `FramePlan`s. It never calls the storage, device or session crates directly.
2. **No blocking.** `apply` and `poll` return at once regardless of capture size; anything slow
   (saving, loading, a capture) runs in the background and its progress appears in `State`.
3. **No panics cross the boundary.** A panic inside a command or a poll is contained, logged and
   reported as the `host.internal` notice; the previous state stays intact.
4. **Errors are values.** A failure is a `Notice` carrying a stable error code; a command that is
   merely not allowed now returns `Outcome::Ignored(..)` and changes nothing.
5. **Text is localized by the host.** The shell asks for text (`text`, `notice_text`,
   `status_line`, `marker_texts`) and never formats numbers, units or messages itself.
6. **Versioned.** A change to commands, state fields or semantics changes the version (minor for
   additions, major for breaks) and lands with this document, the implementation and every
   consuming shell in one merge.

## Entry points

```text
Shell::new(config: ShellConfig) -> Shell
    // loads the settings, builds the registry with the virtual device and the localizer

Shell::apply(&mut self, command: Command) -> Outcome
Shell::poll(&mut self, now: Instant) -> Changes
Shell::state(&self) -> &State
Shell::frame_plan(&self, size: ViewSize) -> FramePlan
Shell::text(&self, key: &Key, args: &Args) -> String
Shell::notice_text(&self, notice: &Notice) -> String
Shell::status_line(&self) -> StatusLine
Shell::marker_texts(&self) -> Vec<MarkerText>               // the times of every marker, and the duration and frequency of a pair
Shell::resolve_pointer(&self, Pointer) -> Resolved           // the sample under the pointer (and, with snapping, the transition) for a marker being placed
Shell::shortcut_table(&self) -> Vec<ShortcutEntry>          // data: menu path, accelerator, action
Shell::wants_ticks(&self) -> Tick                           // Fast (50 ms) while something runs, else Slow (500 ms)
Shell::recent_files(&self) -> Vec<RecentFile>               // up to 15, newest first; RecentFile { path, exists }
Shell::operation_running(&self) -> bool                     // a save or load
Shell::unloading(&self) -> bool                             // a tab is being written to its temporary file
Shell::save_settings(&mut self)                             // before exit: writes what is only in memory
Shell::log_location(&self) -> Option<&Path>
Shell::add_provider(&self, provider: Arc<dyn DeviceProvider>)  // registers a driver; the application does this at start-up
```

`ViewSize { pixels, scale }` is the width of the signal area in physical pixels (the host keeps it
within 1 to 16,384) and the display scale factor.

`Outcome` is one of

- `Done(Changes)`: the command ran;
- `NeedsDecision(Guarded)`: unsaved data would be lost; the command waits for `Decide`;
- `Ignored(reason)`: not valid now, nothing changed. The reason is `host.invalid_command`, or
  `needs_path` when `SaveSession` or `Decide(Save)` was asked for a capture that has no file yet
  (the shell then asks for a name and sends `SaveSessionAs`);
- `Failed(NoticeId)`: it failed and the notice says why.

`Changes` is a set of flags: `DEVICES`, `CONFIG`, `CAPTURE`, `PROGRESS`, `WINDOW`, `PRESENTATION`,
`MARKERS`, `NOTICES`, `SETTINGS`, `ACTIVITY`, `DECISION`, `LANGUAGE`, `THEME`, `TABS`, `QUIT`. A shell
redraws only the parts whose flag is set. `QUIT` means the shell may close the window.

## Commands

| Group | Command | Effect |
|-------|---------|--------|
| Devices | `RefreshDevices` | re-lists devices through the registry |
| | `DefineChain { name, boards, shifts }` | defines (or replaces, by name) a chain of 2 to 5 boards: devices that can be chained and are listed now, none of them in another chain, with a shift in samples for each; saved in the settings (`Settings::chains`) and given to the registry, which makes a device of the chain while all its boards are present (it leaves the list when one is missing and returns with it; the definition stays); an unusable definition is ignored |
| | `RemoveChain(name)` | removes the chain of this name (its boards stay); a name that is not there is ignored |
| | `DeviceAction(DeviceAction)` | asks the selected device to restart (`Restart`) or to restart into its bootloader (`RestartIntoBootloader`), so that its firmware can be updated without a programmer; only while idle, for an action the device declares in `Capabilities::actions` and with none in progress (`State::device_action`); the answer comes with a later `poll`, a failure is a notice, and the device leaves the list and comes back |
| | `SelectDevice(DeviceId)` | selects it; resets the configuration draft to the device defaults and validates |
| | `EditConfig(ConfigEdit)` | `Channels` (a `ChannelSet`, up to 160 channels), `SampleRate`, `Length`, `Trigger`, `Pattern` (the levels of a pattern trigger), `PreTrigger` (samples kept before the trigger, part of the length), `Bursts`, `Seed`, `Profile`, `Realtime`, `AcceptBudgetRisk`; validates after each edit; problems appear in `config_problems` (`Setting::Bursts` for the bursts, `Setting::Trigger` for the pattern, `Setting::Length` for the samples before and after the trigger); selecting another device keeps the trigger with its pattern, the samples before the trigger and the bursts only where the new device accepts them; `Channels` moves the flags of the channels the same way |
| Capture | `StartCapture` | guarded when an unsaved capture is on screen; ignored while one runs or the configuration has problems |
| | `StopCapture` | stops the running capture; the data is kept |
| | `NewCapture` | guarded; clears the capture and returns to Idle |
| View | `SetViewSize(ViewSize)` | tells the host the width so window limits use it |
| | `Zoom { factor, anchor }` | `anchor` is a pixel column (the pointer) or `Centre` |
| | `ZoomStep(ZoomDirection)` | `In` or `Out`, factor 2 around the centre |
| | `Pan { pixels }` / `PanStep(PanStep)` | moves the window, clamped; a manual move turns following off |
| | `PanFrom { start, pixels }` | drags the view: the window starts `pixels` of the current zoom after `start` (the first visible sample at the press), rounded to the nearest sample; the shell gives the whole distance since the press each time, so the time under the pointer does not drift; turns following off |
| | `FitAll` | shows the whole capture (and follows its growth) |
| | `GoToStart` | the window moves to the start |
| | `GoToEnd` | the window moves to the end |
| | `ZoomToRange { start, end }` | shows that range |
| | `SetFollowLatest(bool)` | live follow while capturing |
| Channels | `RenameChannel { channel, name }` | the name is sanitized and limited to 64 characters. Since 4.0 a name is refused with `channel.name_has_dot` if it holds a dot, and with `channel.name_taken` if another channel has it, ignoring case, as its name or as the default label it shows unnamed; clearing a name is refused in the same way when another channel holds the default label it gives back. `0` and `1` are accepted. The channel edits below work with or without a capture, and what they set stays for the next capture |
| | `SetChannelColour { channel, colour }` | a palette entry or a chosen colour |
| | `SetChannelVisible { channel, visible }` | the one flag of a channel: shows it (a lane is drawn when the capture on screen has data for it) and makes the next capture record it, so it also changes `EditConfig(Channels)`; ignored while a capture runs |
| | `MoveChannel { from, to }` | changes the order |
| | `SetChannelHeight { channel, height }` | the height of the signal of a channel in logical pixels: 0 is automatic, anything else is clamped into 24 to 240; allowed at any time; saved with the session in the optional `LAYT` section |
| | `SetDecoderLaneHeight { instance, height }` | the same for the lane of a decoder instance (2.1); an instance that does not exist is refused; saved in `LAYT` version 2 |
| | `MoveLane { from, to }` | moves a lane among the shown lanes, channels and decoder lanes together, as `FramePlan::order` lists them (2.1); `to` counts positions after the lane was taken out; a channel changes its place in the order of the channels (a hidden channel stays where it is), a decoder lane its place among the lanes; not saved. Since 5.0 a bus header (`LaneSlot::Bus`) moves the whole bus, and a line of a bus cannot be moved alone (`bus.line_moved`) |
| | `ResetPresentation` | defaults for names, colours, order, heights and visibility; since 5.0 it also removes every bus and clears the lane selection |
| Buses (5.0) | `MakeBus { from }` | makes a bus (`specs/028-channel-buses`): `BusFrom::Run(channel)` takes the longest unbroken run of numbers of the channel's prefix that holds it, `BusFrom::Selection` the selected lanes (gaps in the numbers are missing lines). The bus is shown as lines, unfolded, in the colour of its bit 0; its lines move together after its bit 0, and the selection is cleared. Refused with `bus.repeat`, `bus.other_prefix`, `bus.no_number`, `bus.in_bus`, `bus.too_wide` or `bus.too_few`, each naming the channel it failed on |
| | `UngroupBus(bus)` | removes the bus; its lines stay where they are, as separate lanes; an unknown id is ignored |
| | `RenameBus { bus, name }` | sanitized, at most 64 characters; empty gives the default name back (derived each time it is shown); refused with `bus.name_has_dot` or `bus.name_taken` (a channel or another bus has the name; since 5.1 the case counts) |
| | `SetBusMode { bus, mode }` | `BusMode::Lines` (a header and its lines) or `BusMode::Hex` (one lane with the value in hexadecimal) |
| | `FoldBus { bus, folded }` | folds or unfolds the lines of a bus shown as lines |
| | `EditBus { bus, edit }` | `LaneEdit::Colour` or `LaneEdit::Height` of the bus lane; `Rename` is `RenameBus`, and `Visible` is ignored: a bus is not hidden |
| | `SelectLane { lane, how }` | changes `State::lane_selection`: `SelectLaneHow::Replace` (the lane alone; it becomes the anchor), `Toggle` (adds or removes it; it becomes the anchor) or `Range` (the channel lanes from the anchor to it in `FramePlan::order()`, decoder lanes and bus headers skipped; the anchor stays); ignored for a lane that is not a channel lane or a shown virtual lane |
| | `ClearLaneSelection` | empties the selection |
| Side panel | `SetSidePanel(SidePanel)` | the view of the panel at the right edge: `Capture` (the default), `Decoders`, `Markers` or `Hidden`; kept in the settings |
| | `ScrollToEdge { target, direction }` | `target` is `EdgeTarget::Channel(ChannelRef)` or, since 5.0, `EdgeTarget::Bus(id)` (the nearest change of any shown line of the bus); the window moves, zoom unchanged, so that the first real edge of the channel beyond the window on that side (`Next`: at or after its end; `Previous`: before its start) is a quarter of the window from the side it came from; follow-latest turns off; ignored when there is no such edge |
| | `SetPanelWidth(u32)` | the width of the panel in logical pixels, kept within 220 to 480 (the default is 280); kept in the settings (`panel_width`) |
| | `SetLegendWidth(u32)` | the width of the legend at the left of the signals in logical pixels (5.1), kept within `settings::LEGEND_WIDTH_RANGE`, 80 to 480 (the default is 112); kept in the settings (`legend_width`) |
| Unsaved data | `SetUnsavedChoice(Option<Decision>)` | remembers the answer to the question about an unsaved capture (`Some(Save)` or `Some(Discard)`: the question is no longer asked and the answer is applied as if it had been given; `None`: ask every time; `Some(Cancel)` is ignored, since a remembered Cancel would silently stop quitting and opening); kept in the settings (`unsaved_choice`: `save` or `discard`; any other word asks). A remembered Save of a capture that has no file yet still asks for a name (`needs_path`); the question about removing a decoder is always asked |
| Recent files | `RemoveRecentFile(path)` / `ClearRecentFiles` | edit the list of the 15 most recent files |
| Markers | `BeginPlacement(Kind)` | starts placing a single or a pair marker with the mouse; nothing is added until `FixPlacement`; the same kind again cancels, the other kind switches; ignored without a capture, at 64 markers, or while saving, loading or cropping |
| | `CancelPlacement` | ends the placement; nothing is added |
| | `FixPlacement { pointer }` | a click: fixes a single marker, or the first and then the second half of a pair (the left one becomes the start); the pointer is resolved like `Shell::resolve_pointer` |
| | `MoveMarkerEnd { id, end, pointer }` | a drag of one end (`Point`, `Start`, `End`); ends that cross exchange roles |
| | `EndMarkerDrag` | the button was released; puts back a view an automatic zoom replaced |
| | `PlacementZoomTo { start, length }` | one frame of the automatic zoom of a crowded snapping zone; the window it replaces is remembered |
| | `SetMarkerColour { id, colour }` | an index below 8 |
| | `SetMarkerComment { id, comment }` | sanitized, at most 80 characters |
| | `SelectMarker(Option<u32>)` | selects a marker, or none |
| | `SetTimeOrigin(u32)` / `ResetTimeOrigin` | time counts from a single marker / from the start of the capture again |
| | `CutLeft(u32)` / `CutRight(u32)` | deletes the data to the left / right of a single marker, after the user confirms; a background operation |
| | `TrimToPair(u32)` | keeps only the data between the ends of a pair, after the user confirms; a background operation |
| | `ScrollToMarker(u32)` | the window of the same length is centred on the marker (a pair: on its start), as near as the capture allows |
| | `FitToPair(u32)` | zoom and position so that the pair fills the view with room for its marks |
| | `SplitPair(u32)` / `MakePair { first, second }` | a pair becomes two single markers / two single markers become a pair |
| | `RemoveMarker(u32)` | removes it; its number is not given again |
| | `RemoveAllMarkers` | |
| | `SetSnap(bool)` | snapping of markers to transitions |
| View | `SetShowSampleMarks(bool)` | dots on the signals at the places of the measurements (shown only when zoomed in enough, see `sample_marks`); remembered |
| Sessions | `SaveSession` | to the current file; `Ignored(needs_path)` when there is none |
| | `SaveSessionAs(PathBuf)` | background save of the shown tab; atomic; the old file survives any failure; onto a file open in another tab it returns `NeedsDecision(Guarded::OverwriteOpenFile(path))`: `Discard` saves (the other tab loses its file and becomes unsaved), `Cancel` keeps all |
| | `OpenSession(PathBuf)` | when a tab already has that file, shows it; otherwise opens it in a new tab at the right end (background load, never guarded, the other tabs untouched); the tab is added when the file has been read, so a failure adds no tab and leaves the shown tab unchanged; ignored while `tabs_locked` |
| | `OpenFiles(Vec<PathBuf>)` | files handed in from outside (the command line, the file association): the absolute paths are appended to the open queue in order and opened one at a time as `OpenSession`, each in a tab of its own, whenever tabs can be switched (see **Opening files from outside**); a relative path is dropped; `Done(ACTIVITY)`, or `Ignored` when nothing was queued or the program is closing; never rejected while something runs |
| | `ReportUnknownArguments(Vec<String>)` | the warning notice `notice-unknown-option` naming the arguments of the command line that were not understood (sanitized, at most 10, then "…"); `Ignored` for an empty list |
| | `CancelOperation` | cancels a running save or load |
| | `Decide(Decision)` | `Save`, `Discard` or `Cancel` for a command that waits; `Save` runs the command only after the save succeeded |
| Settings | `SetLanguage(Language)` | effective at once everywhere; remembered |
| | `SetTheme(Theme)` | `System`, `Light`, `Dark` or `HighContrast` |
| | `SetUiScale(u16)` | percent, clamped to 75 to 200 |
| | `SetMemoryLimit(u64)` | bytes; validated against the storage limits; applies to the next capture only |
| | `SetWindowGeometry(WindowGeometry)` | kept in memory; written by `save_settings` |
| Notices | `DismissNotice(NoticeId)` | |
| | `DismissAllNotices` | |
| Decoders | `AddDecoder { decoder }` | needs a capture on screen; creates an instance of the registered decoder with default options; since 5.2 the roles whose names match one channel alone are filled (see *Roles filled by names and presets*); refused with `decoder.too_many_instances` at eight instances |
| | `ConfigureDecoder { id, setup }` | replaces channels, options, name, lane visibility and generator options in one step; validated as a whole (`decoder.invalid_setup` names the setting in `decoders.refusal`); a valid change that alters results starts a new pass. Since 5.2 a role of `setup.filled` stays filled only when it was filled and keeps its channel |
| | `SetDecoderChannel { id, role, channel }` | one channel assignment (a `ChannelRef`: physical, constant or virtual), or none; same validation and effect. For a bus line `{prefix}{n}`, `n` is at most the number of lines assigned (equal appends) and only the last line can be cleared, so a bus has no gap; anything else is refused with `decoder.bus_size` |
| | `FillBus { id, prefix, by }` | fills the bus role `prefix` (since 5.3 also a free input, `a.`) from its first line (4.0): with `FillBy::Following`, the channels that follow it in the list of `Shell::channel_choices` (no constant); with `FillBy::Names`, the channels whose identifiers carry its prefix and the next numbers (`D0`, `D1`, ...; `DB4`, `DB5`, ...), case ignored. The lines after the first are replaced, and filling stops at the bus's `max` or at the first channel missing. Refused with `decoder.bus_size` when the first line is not set |
| | `AssignBus { id, prefix, bus }` | fills the bus role `prefix` (since 5.3 also a free input, `a.`) from the bus `bus` of the capture (5.0), bit 0 to line 0: a missing line of the bus gives `Constant(false)`, and the lines after the bus's width are cleared; a bus wider than the role's `max` fills it up to its last line, with the notice `bus-lines-left-out`. Refused as `SetDecoderChannel`; ignored for a role that is not a bus |
| | `SetDecoderOption { id, option, value }` | one option value; same validation and effect. Since 5.2, on the descriptor's `preset_option` with one of its choices, it applies the preset: its options are set, the filled roles are cleared, and the empty roles are filled again. Since 5.3 a `Value::Text` is checked as applied (`TextCheck::Applied`): a text with issues is refused with `decoder.text_invalid`, the setup unchanged and the issues in `decoders.refusal.issues`; the free inputs it names that have no channel are filled by names (see *Texts and free inputs*) |
| | `RenameDecoderInput { id, from, to }` | since 5.3, for a decoder with free inputs: renames the roles `{from}.{n}` to `{to}.{n}` and the input in its texts, in one change; refused like a text with issues, or with `decoder.input_in_use` for a name another input or an output has |
| | `RemoveDecoderInput { id, name }` | since 5.3: clears the roles of a free input; refused with `decoder.input_in_use` while a text names it |
| | `RenameDecoder { id, name }` | sanitized, at most 64 characters |
| | `ShowDecoderLane { id, visible }` | shows or hides the lane and its overlays |
| | `ShowVirtualChannel { id, channel, shown }` | shows virtual channel `channel` (an index into the decoder's `virtual_channels`) as a lane right under the instance's lane, after the instance's shown channels with a lower index, every other lane keeping its place (4.0); shows a hidden one again where it was; `shown: false` removes the lane (assignments that read the channel stay); ignored for a channel the decoder does not declare. Since 5.0 `shown: false` is refused with `bus.line_in_bus` for a channel that is a line of a bus |
| | `EditVirtualLane { channel, edit }` | renames (`LaneEdit::Rename`, sanitized; empty gives the channel's own name back), recolours, hides or shows, or sets the height of the lane of a virtual channel (4.0); ignored when the channel has no lane; the lanes are saved in the `VLAN` section. Since 5.0 `Visible(false)` is refused with `bus.line_in_bus` for a channel that is a line of a bus |
| | `BeginChannelPick { id, role }` | enters pick mode (4.0): `State::pick` becomes `PickState::Picking { instance, role }` and `FramePlan::picking` is true; ignored for an unknown instance or role (`role` may be a bus line, `d3`) |
| | `PickLane(LaneSlot)` | in pick mode, assigns the channel of that lane (as `FramePlan::order` gives it: a channel or a virtual lane) to the waiting role as `SetDecoderChannel` would, and leaves pick mode; a decoder's lane is refused with `decoder.pick_not_a_channel`, and a channel the role cannot take with its own refusal, and pick mode then stays; ignored outside pick mode. Since 5.0 a bus header (`LaneSlot::Bus`) fills the role from the bus, as `AssignBus`, when the role is the first line of a bus role; for any other role it is refused with `bus.pick_value_lane` when the bus is shown as a value, and ignored otherwise |
| | `CancelChannelPick` | leaves pick mode; a change of tab or of capture leaves it too; ignored outside pick mode |
| | `RemoveDecoder(id)` | removes the instance, its pass and its results; when instances read its items (stacked on it) the answer is `NeedsDecision(Guarded::RemoveDecoder(id))`: `Decide(Discard)` removes it and everything that reads its items, `Decide(Cancel)` keeps all, `Decide(Save)` is ignored; the capture is not touched. Roles that read a virtual channel of a removed instance are unassigned instead (4.0): those setups become incomplete with `fault` `decoder.source_removed`, their results are cleared, and one warning `notice-source-removed` names the removed instances. A pass cut short by a source of its channels ends with `fault` `decoder.source_incomplete`. Since 5.0 the virtual lines of a removed instance leave their buses; a bus left with fewer than two lines is ungrouped, and one notice names the buses ungrouped |
| | `SetDecoderInput { id, role, source }` | sets (`Some(instance)`) or clears (`None`) the input `role` of a decoder with several item inputs (`CatalogueEntry::inputs` lists the roles; `Shell::decoder_inputs(id, role)` lists what it could read); refused like `StackDecoder` (in `decoders.refusal`, with `inputs.<role>` in the detail); a valid change starts a new pass |
| | `StackDecoder { id, source }` | makes `source` (the capture or another instance) the input of `id`; refused with `decoder.stack_incompatible`, `decoder.stack_cycle` or `decoder.stack_too_deep` (in `decoders.refusal`); a valid change starts a new pass, and the instances stacked on `id` start again after it |
| | `RunDecoder(id)` | starts a new pass of an instance that is not running (finished, cancelled, failed) |
| | `CancelDecoder(id)` | stops the running pass within a second; what it found is kept and marked incomplete; a decoder that does not stop in time is abandoned (`decoder.not_responding`) |
| | `SetSaveDecoderResults(bool)` | whether the results of the decoders are saved with the session (the setup is always saved); remembered |
| | `SetDecoderMemoryLimit(bytes)` | 16 MiB to 4 GiB, remembered; applies to passes that start afterwards, never to a running one |
| Annotations | `SelectAnnotation { instance, annotation }` | selects it and fills `decoders.selection` with its details |
| | `GoToAnnotation(AnnotationTarget)` | `Selected`, `Next` or `Previous` by start in the store of the selected annotation; moves the window so that it is shown whole and centred; costs O(log n) |
| | `ClearAnnotationSelection` | |
| Tabs | `KeepCapture` | the `>>` button: the capture of the Capture tab (with its names, markers, view, decoders, file and unsaved mark) moves into a new tab right after the Capture tab; the Capture tab becomes empty, keeps the channel names and the decoder setups for the next capture, and stays shown; only when the Capture tab is shown, holds a capture and nothing runs |
| | `ShowTab(id)` | shows that tab: its capture, view, markers and decoders replace those on screen (the decoders of the hidden tab stop; those of the shown one run again); ignored while `tabs_locked` or a question is open |
| | `NextTab`, `PreviousTab` | shows the next or previous tab, wrapping at the ends; as `ShowTab` |
| | `CopyToTab { from, to, what }` | `what` is `CopyWhat::ChannelSettings` (names, colours, heights and order, matched by analyzer input; the visibility only of channels both captures recorded), `Decoders` (the source's setups replace the target's decoders and run on its capture; since 4.0 the copies take the target's next ids and ordinals, so `pcf8574_1` may become `pcf8574_2` there, references to virtual channels and sources are rewritten to the copies, references to instances not copied become unassigned, and the shown virtual lanes of the copied instances are copied; since 5.0 `ChannelSettings` copies the buses too, their virtual lines mapped like the virtual lanes) or `All`; the target is shown (read first when its capture is not in memory: the copy is applied when it is read) and becomes unsaved; markers, view and samples do not change; ignored when `from == to`, for an unknown tab, while `tabs_locked`, or when the source was restored at start and never shown |
| | `CloseTab(id)` | closes the tab (never the Capture tab); an unsaved tab is shown first and the command returns `NeedsDecision(Guarded::CloseTab(id))`; when the shown tab closes, its left neighbour is shown; its temporary file is deleted |
| App | `RequestClose` | the window close button; never asks: see "Closing" below |
| | `Quit` | as `RequestClose`; the shell closes only when `Done` or `poll` carries `QUIT` |

While a save or load runs, the commands that change what is being saved or replace what is being
loaded (starting or clearing a capture, edits of names, colours, order, visibility and markers,
adding, changing and removing decoders,
opening and saving again, `Decide(Save)` and `Decide(Discard)`) are ignored; `CancelOperation`,
`Decide(Cancel)` and everything about the view still work.

Every command a menu entry, toolbar button or shortcut triggers is one of these; a test
(`shortcut_coverage`) checks that each is reachable from the keyboard.

## Unsaved data and the guard

`StartCapture` over an unsaved capture in the Capture tab, `NewCapture` and `CloseTab` of an unsaved
tab return `NeedsDecision` when the capture is unsaved or still running. A running capture is stopped
first and its data kept. The answer comes with `Decide`:

- `Cancel` drops the command and keeps everything.
- `Discard` runs the command; the data of that tab is replaced or thrown away.
- `Save` saves to the current file and runs the command only when that save succeeded. Without a
  file it returns `Ignored(needs_path)`; the shell asks for a name and sends `SaveSessionAs`, and
  that save carries the waiting command along. If the save fails the command stays pending and the
  capture stays. If the waiting command then fails, the capture on screen stays as it was.

No sequence of commands discards unsaved data without `Decide(Discard)`; a test walks 20,000
random commands to check it. Closing the program does not discard either: the unsaved tabs are
written to temporary files and restored at the next start.

The questions are `Guarded::NewCapture`, `StartCapture`, `CloseTab(id)`, `RemoveDecoder(id)`, `Crop`,
`OverwriteOpenFile(path)` and `CloseFailed { tabs }`. A remembered answer (`Settings::close_choice`)
never answers `RemoveDecoder`, `Crop`, `OverwriteOpenFile` or `CloseFailed`.

## Tabs

`State::tabs` is the row of tabs as the shell draws it, left to right: `TabView { id, kind, label,
tooltip, unsaved, resident, loading }`. The first is always the Capture tab (`TabKind::Capture`);
the others are `TabKind::Kept`. `State::shown_tab` is the id of the tab on screen: every other field
of `State` that belongs to a capture (`capture`, `presentation`, `markers`, `window`, `session_path`,
`unsaved`, `decoders` instances, ...) is that tab's. Labels and tooltips are localized by the host:
**Capture** for the first tab (its tooltip is its file or its settings), the file name, or
`tabs-untitled` ("Untitled 2") for a kept tab without a file: each such tab gets the smallest number
no other tab has and keeps it (also across a restart); its tooltip is the sample rate and the length. A new capture always goes into the Capture tab,
which is shown first. `State::tabs_locked` is true while a capture, a save, a load, a cut or the
closing runs: the tab commands are ignored then.

At most two tabs keep their capture in memory: the two shown most recently. Another tab leaves
memory after a show: a clean tab with a file just drops its capture; an unsaved one is first written
to `<tabs_dir>/tab-<id>.lasession` in the background (`Shell::unloading`). A tab out of memory keeps
the frame it showed last, ready to draw. Showing it switches to it at once and reads its capture
back (a load, with the usual progress): until the capture is in, `State::capture` is `None`, its
`TabView::resident` is false and `Shell::frame_plan` returns that frame when the width is the same.
`CancelOperation` during the read shows the tab shown before again. A write that fails keeps the
tab in memory and reports `host.tab_unload_failed` once per run.

`ShellConfig::tabs_dir` is the folder of the temporary files and of `tabs.json`, the list of tabs
(`specs/026-capture-tabs/contracts/tabs-file.md`); `ShellConfig::persist_tabs` turns writing and
restoring them on (on for the application, off in `for_tests`). At start the tabs of the previous run
come back in their order, with their unsaved marks; the tab that was shown is read in the background.
A damaged `tabs.json` starts with an empty Capture tab and the warning `host.tabs_file_damaged`; a tab
whose data are missing comes back empty with the notice `notice-tab-restore-failed` naming it.
Temporary files no tab names are deleted at start.

### Opening files from outside

`OpenFiles` fills a queue; `State::queued_files` is the number of files waiting (not counting the one
being read). In `poll`, when tabs can be switched (no capture, save, load, cut or closing, no open
question), the first path is taken and opened as `OpenSession`: the tab with that file is shown, or the
file is read into a new tab at the end. One file at a time; the next starts when the load of the previous
one ended, so the last file opened is the tab shown. A file that cannot be opened gives its usual notice
and the queue goes on. Opening this way asks nothing and changes no other tab. `RequestClose` and `Quit`
empty the queue; `OpenFiles` is ignored from then on.

### Closing

`RequestClose` and `Quit` ask nothing. They drop an open question, stop a running capture (its data
stay in the Capture tab), cancel a load or a cut, let a save of the user's file finish, then write
every unsaved tab that is in memory to its temporary file (`Activity::Closing { done, total }`), write
`tabs.json`, set `State::closing_done` and report `QUIT`. When a write fails the answer is
`Guarded::CloseFailed { tabs }`: `Decide(Discard)` closes anyway, `Decide(Cancel)` goes back to work,
`Decide(Save)` shows the first of those tabs and saves it (`Ignored(needs_path)` when it has no file).

## Polling

`poll` drains, in this order: device hot-plug events; the progress and end of a save or load; the
progress, events and end of the running capture. It updates `State`, adds `Notice`s for failures
and returns `Changes`. The shell calls it on a timer governed by `wants_ticks()`. With nothing
running the answer is `Slow` and `poll` reports no changes when nothing happened, so the idle
application does not redraw.

Save and load completion update the unsaved state, the recent-files list and the file name for the
window title in the same `poll`. Settings are written at once, atomically, by the command that
changes them; a failure becomes a `host.settings_write` notice and the choice stays in effect.

## Frame plan

`frame_plan(size)` is a function of `State` and `size`. Its cost is
O(log N + W·(1 + log(1 + N_w/W))) per visible channel (constitution Principle VIII) and it
allocates O(W); it never reads samples. Its output is contiguous, sorted and merged segments; dense
columns are never dropped and gaps are never drawn as levels. A one-sample glitch is visible at
every zoom level (a test sweeps the zoom). A failure returns a plan whose `state` is
`CannotDraw(host.render_failed)` instead of panicking. The plan includes the markers inside the
window.

Since 1.2 every shown channel's plan has `height` (the height the user set, 0 for automatic),
`edge_before` and `edge_after`: whether a real edge of that channel lies before the window or after it. `edge_at_start`: whether the level at the first sample of the window differs from the level of the sample before it (2.6; used by the sample marks; filled in only by `build_plan_for_marks` with its flag set, which the shell sets while the sample marks are on).
They come from the storage's `previous_transition` and `next_transition` (O(log N) each, a few more
for each gap that is skipped), computed once per plan for the shown channels only. An edge is *real*
when the samples on both sides of it exist: the change next to a gap is not an edge.

Since 1.1 it also carries `lanes` (one lane plan per visible decoder instance: rows of spans and marks
and a row of dense cells, at most `4·W` cells; 2.1: each with the `height` the user gave it, its `slot` among the lanes and the `rows` its decoder asks for, and `FramePlan::order()` lists the shown lanes from top to bottom) and `overlays` (per shown channel and instance, the marks,
edges and dense cells that instance draws on the channel, at most `2·W`), built with one window query per
store (`la_decoders::lanes`). Every annotation intersecting the window is represented exactly once; an
error is never hidden in a dense cell without its error count. The plan never reads samples and never
fails.

Since 4.0 it carries `picking` (pick mode is on: draw a crosshair and highlight the lane under the
pointer) and `virtual_lanes`: one `VirtualLanePlan` per shown virtual lane (from
`Presentation::virtual_lanes`, each with its name, colour, height, visibility and `slot`) with the name
to show, the identifier (`pcf8574_1.P0`), `source` (the title of the instance that publishes it: the
user's name for it or its decoder's name, which follows a rename while the identifier does not), colour, height, slot, `edge_before`, `edge_after`, the
segments built with `DerivedSnapshot::viewport` at the same cost as a channel, and the overlays drawn on
it. What the instance has not published yet, a not-known range and a gap of the capture are `Gap`
segments. `FramePlan::order()` lists them as `LaneSlot::Virtual(n)`, and `MoveLane` moves them like any
lane. `Shell::virtual_channels(instance)` lists an instance's virtual channels (`decoders::VirtualChannel`:
index, name, whether it is shown, and the colour of its lane, or the colour its lane gets when it is
shown) for the decoder's menu; the picker's rows of virtual channels carry the same colour. Removing an instance removes its virtual lanes.

Since 5.0 it carries `buses`: one `BusPlan` per bus of `Presentation::buses`, with the name to show
(the user's, or the default name), the short form of its lines (`D[7:0]`), the identifiers of its
missing lines (no channel has their number, or the channel is not recorded or not shown), its lines
that have a lane (`BusLinePlan { bit, channel }`), mode, folded, colour (the user's, or that of its
lowest present line), height, width, and `edge_before` / `edge_after` (any line has a real edge there).
Shown as a value it carries `segments`: contiguous, sorted `BusSegment`s covering every column
(`Value { from, to, value }`, `Change { column, x }` where lines that change in one sample make one
change, `Dense { column, count }`, `Unknown { from, to }` where a present line is not known, and
`Beyond { from, to }`), combined from the segments of its line lanes, with a missing line at 0; a value
is never drawn where a present line is not known. `FramePlan::order()` groups the buses after the lanes
are ordered: each bus is listed once, as `LaneSlot::Bus(n)`, at the place of its lowest-numbered
present line; shown as lines and unfolded, its line lanes follow it in bit order, and otherwise no line
lane of it is listed. `FramePlan::lane_channel(slot)` gives the channel a lane shows.

### `ScrollToEdge`, exactly

Let the window be `[start, start + length)` over a capture of `capture_length` samples; an edge at
position `p` is the change between `p - 1` and `p`.

- `Next`: the edge is the first real transition of the channel at a position `>= start + length`; the
  new start is `edge - length / 4`.
- `Previous`: the edge is the last real transition at a position `< start`; the new start is
  `edge - (3 * length) / 4` (integer division).
- The start is clamped to `[0, capture_length - length]` (0 when the window is longer than the
  capture); the length never changes; following the newest data is turned off.
- No capture, an unknown or hidden channel, or no edge on that side: `Ignored(host.invalid_command)`
  and nothing changes.
- Since 4.0 `channel` is a `ChannelRef`: a virtual channel with a shown lane works the same way over
  what its instance has published; an edge next to a not-known range or beyond the watermark is not
  real.
- Since 5.0 the target is `EdgeTarget::Channel(channel)` or `EdgeTarget::Bus(id)`. For a bus, the edge
  is the nearest one over its shown lines (the earliest for `Next`, the latest for `Previous`); a bus
  with no shown line is ignored.

## Buses

Since 5.0 (`specs/028-channel-buses`) a capture has buses: `Presentation::buses`, each a `buses::Bus`
with an `id` (from `Presentation::next_bus_id`, never reused in the capture), the user's `name` (empty:
the default), `low` (the number of bit 0), `width` (1 to 32 bits), its `lines` (`BusLine { bit, channel }`,
physical or virtual, at least two), `mode` (`BusMode::Lines`, `Hex`, or `Other(u8)` of a later version,
drawn as `Hex` and written back as read), `folded`, `colour` (`None`: that of bit 0) and `height`. A
channel is in at most one bus. A bus is part of the presentation: no decoder reads it, and a setup filled
from a bus refers to its channels.

The rule of names (`buses::bus_rule`): each identifier is split into a prefix and a trailing decimal
number; the channels must share the prefix (case included since 5.1), have distinct numbers, and span
at most 32 numbers; a gap in the numbers is a missing line, which counts as 0 in the value. Renaming a
line of a bus so that it breaks the rule is refused with `bus.line_rename` (since 5.1 a change of case
of the prefix breaks it too), and `RenameChannel` refuses a name a bus has with `bus.name_taken`; since
5.1 the case of a bus name counts there and in `RenameBus`. Channel names among themselves are still
compared ignoring case. The default name is the prefix without
a trailing space, `_` or `-`; when a channel or another bus has it, `{prefix}[{high}:{low}]`, then that
followed by ` 2`, ` 3` …

`State::lane_selection` (`LaneSelection { lanes, anchor }`) holds the channel lanes and shown virtual
lanes selected to make a bus of. It is not saved, and a capture, `ResetPresentation`, `MakeBus`, the
removal of a lane it holds and `ClearLaneSelection` clear it.

`Shell::lane_menu(LaneSlot) -> Vec<LaneMenuEntry>` gives the context menu of a lane: each entry an
action (`LaneAction::MakeBus(BusFrom)`, `ShowAsValue`, `ShowAsLines`, `Fold`, `Unfold`, `RenameBus`,
`Ungroup`), whether it is enabled, and the reason when it is not. `Shell::bus_choices(id, prefix) ->
Vec<BusChoice>` lists the buses of the capture for the picker of the first line of a bus role
(`BusChoice { bus, name, lines, width, colour }`, `lines` counting the present ones); it is empty for any
other role.

## Seconds and samples

`la_host::config::samples_for_seconds(rate_hz, text)` turns what the user typed as the length of a
capture into a number of samples, and `seconds_for_samples(rate_hz, samples)` writes the length back.
Both are exact integer arithmetic: the text is a decimal number with at most nine digits after the
point (no sign, no exponent, no separator but the point), the result is rounded half up, and a text
with less than half a sample, more than `u64::MAX` samples or a zero rate is refused with a
`SecondsError`. The configuration of a capture still counts samples; seconds are how it is entered.

## Storage queries

`Snapshot::next_transition(channel, from)` is the first transition with a position greater than
`from`, and `Snapshot::previous_transition(channel, before)` the last one with a position smaller than
`before`; both return `Option<Edge>` in O(log N) and `storage.channel_out_of_range` for a channel that
does not exist.

## Decoders

`State.decoders` holds the catalogue of registered decoders in the current language (name, description,
signals, options with their types and defaults, and since 4.0 the buses it reads: `CatalogueEntry::buses`, each a
`CatalogueBus { prefix, label, min, max }`, and the names of the channels it publishes:
`CatalogueEntry::virtual_channels`), the instances (setup, state `Waiting`, `Running`,
`Finished`, `Cancelled` or `Failed`, whether the setup is complete, progress, the flags `incomplete`,
`outdated` and `loaded`, the stable code of the last fault, and the counts of annotations and refused
records), the reason the last command was refused (`refusal`: code and the setting, and since 5.3 the `issues` of a refused
text, each a `TextIssueView { line, column, length, text }` with the message localised), the selected
annotation with its details, and the limits in force. `Versions.decoders` and the change flag
`DECODERS` tell a shell what to redraw; results growing during a pass bump them. A pass runs on a
supervised worker and never blocks `apply` or `poll`; closing the capture, opening a file or starting a
capture removes every instance. The lanes come in stack order (an instance after the one it reads from). The instances stacked on one that runs again start again after it and show their old results, flagged `outdated`, until the new ones arrive; a fault below makes the results above incomplete without failing them. `Host::decoder_sources(id)` lists what an instance could read from.

`Shell::channel_choices(instance, role)` lists the channels a role (a signal or a bus line such as `d3`)
can be assigned to, as `ChannelChoice` rows (module `channels`), grouped and in order: "none" for a role
that is not required, the constants `0` and `1`, the recorded channels (and an assigned one that is
not recorded, with `recorded` false), then one group per other instance that publishes virtual
channels, in creation order. The channels of the instance itself and of every instance that reads
from it, directly or through others, are left out, because they would close a cycle. A row gives the
channel, its group and group title (the instance's title, which follows a rename, and its identifier prefix), its identifier (`pcf8574_1.P0`) and name (`P0`), the colour of
its lane, and `used_by`, the label of another role of the instance that already reads it.
`Shell::channel_identifier(ChannelRef)` and `Shell::channel_name(ChannelRef)` give the same texts for
any channel.

### Roles filled by names and presets

Since 5.2 (decoder API 2.1, `specs/029-parallel-bus-decoder`, research R3 to R5) a decoder may declare the channel
names its roles recognise (`Signal::names`, `Bus::names`) and presets (`Descriptor::presets`, selected by the option
`Descriptor::preset_option`). The host matches the names; the decoder never reads them.

- **The names compared** are those a channel shows: the user's name of a recorded channel, else its default label; for
  a virtual channel, its lane name when renamed, else its own name (`P4`). The constants and the channels of the
  instance's other roles are not candidates, nor the channels of the instances that read from it.
  `Shell::names_for(instance)` returns what a role of an instance may be filled from (`recognise::Names`).
- **A name is normalised** before it is compared, case ignored: a leading `/`, `#`, `~`, or `n` before an upper-case
  letter, or a trailing `#`, `_n`, `_N` or `'`, is removed and marks the line active low; `R/W` equals `RW`. A role
  filled from an active-low name sets its option `{role}_level` to `low` when it has that choice.
- **A single role** takes the one channel whose normalised name is one of its names; none, or two or more, leave it
  empty. **A bus role** takes the lowest run of channels with one of its prefixes (028's rule of names), or the lines
  of a bus of the capture with that prefix; a prefix that ends in a number (`P4`) starts the run there.
- **`AddDecoder`** fills the roles by their own names. **Choosing a preset** sets its options, clears the roles that
  were filled, and fills the empty roles from the preset's names first, then from the roles' own names; with the
  preset's names, a match of two or more leaves the role empty.
- **`Setup::filled`** holds the roles filled this way; `Setup::is_filled(role)` is true only for a role that also
  has a channel. Assigning or clearing a role by hand (`SetDecoderChannel`, `FillBus`, `AssignBus`, `PickLane`)
  takes it out, so a later preset leaves it as the user set it.
- **`ChannelChoice::recognised`** is true on the row of the channel a filled role has; the picker marks it.

### Texts and free inputs

Since 5.3 (decoder API 2.2, `specs/030-logic-expressions`) a decoder may have text options, publish channels named
by its setup (`Descriptor::published`) and read free inputs, roles `{name}.{line}` (the Logic expressions decoder,
[decoders/logic.md](decoders/logic.md)).

- **Applying a text** (`SetDecoderOption` with `Value::Text`) checks it with `TextCheck::Applied`, every issue
  included: an index beyond the lines an input has is one. Refused, the setup stays as it was and
  `decoders.refusal.issues` holds every issue with its place. Changing a channel or reading a session checks the
  texts with `TextCheck::Kept`: the lines a text needs that have no channel are to be chosen, and the instance is not
  complete until they have one.
- **The free inputs a text names** that have no channel are filled by names with the rules of presets: an input used
  as one bit takes the one channel of its name (`E`), one used with an index or a slice the one run `{name}0`,
  `{name}1`, … or the one bus of that name. A channel chosen by hand stays when the text is applied again, and an
  input no text names keeps its channels until it is removed.
- **`Shell::free_inputs(id)`** lists them for the block: those the texts name in order of first use, then those
  with channels that no text names, by name, each a `FreeInputView { name, lines }`.
  **`Shell::new_input_name(id, name)`** gives the role name of a new input, or `InputNameRefused::Invalid` or
  `Taken`. `Shell::channel_choices` and `Shell::bus_choices` accept the lines of a free input.
- **`RenameDecoderInput`** renames the roles and rewrites the texts with `Dynamic::rename_input` in one change,
  checked as applied; **`RemoveDecoderInput`** clears the roles of an input no text names.
- **The published channels follow their names**: when a change alters `Descriptor::published`, every reader of
  the instance's channels, every `VLAN` lane and every bus line is moved to the new index of the same name (case
  ignored). A reference to a name that is gone is cleared, those readers become incomplete, and one notice
  `notice-outputs-removed` names them. A lane is added for each name that was not published before.

The lane text of a block may since 5.2 be a message whose key ends in `-max`, with three shorter forms: the key with
`-full` in place of `-max`, the key without the ending, and that key with `-bare` (`annotation_text_fallbacks`).

At most half of the cores (at least one) decode at once; the other instances are `Waiting` and take their
turn. A pass yields after every chunk and follows a capture that is still growing, finishing only when
the capture is closed. A change of the setup that alters results starts a new pass and keeps the old
results, flagged `outdated`, until the new pass publishes its first results, which replace them at
once. The decoder side of the contract is `docs/decoder-api.md`.

## The `DECO` and `DANN` sections of a session file

Saving writes `DECO` (the setup of every instance, in stack order) when there are instances, and `DANN`
(the annotations and items) only when `SetSaveDecoderResults` is on and results exist; the writer emits
format minor 2. The payloads are defined by `specs/007-decoder-framework-annotations/contracts/deco-section.md`
(canonical varints, every value validated, the same state giving the same bytes). Since 5.2 the writer writes
`DECO` 4 (`specs/029-parallel-bus-decoder/contracts/api-changes.md`) when a record has a filled role or more than 16
options, else `DECO` 3; version 4 adds the filled roles after the channels block, and both are read. Since 5.3 it
writes `DECO` 5 (`specs/030-logic-expressions/contracts/api-changes.md`) when a record has a text value (up to
16 000 bytes); versions 3, 4 and 5 are read, and a saved text the decoder refuses keeps the record raw. Opening restores the
instances and starts their passes again, or, when the file has valid results, shows them at once flagged
`loaded` without starting a pass until the user runs one or changes the setup. A damaged section never
fails the open: the capture opens, a warning with `decoder.section_invalid` is shown and the section is
dropped (a damaged `DANN` keeps the setup, and the decoders run again). A record of a decoder this
version does not know, or an option it does not know, is kept as it was read and written back byte for
byte (`decoder.unknown_decoder`, `decoder.options_skipped`); a section of a newer version is kept
untouched with an information notice. `Unsaved` becomes `Dirty` when a setup changes, not when a pass
finishes.

Since 4.0 (`specs/027-virtual-channels`, R12, R17): only `DECO` 3 (and since 5.2 `DECO` 4) and `DANN` 2 are read. A `DECO` of
version 1 or 2 (with its `DANN`) is dropped, never the file: the capture, `VIEW`, markers and `LAYT` open
without decoders with the warning `session.decoders_dropped`, and the old sections are not written back.
This holds for the temporary files of the tabs too, so no capture is lost. Records may come in any order:
an instance is created when everything it reads from can be. Saved results are a cache: a block is used
only when its `decoder_ver` is the current version of its decoder and the blocks of everything below it
were used; the others decode again and one information notice `notice-results-outdated` names them
(their identifier prefixes). An instance whose virtual channels are read always decodes again (the file
does not hold the channels). Physical channel names a file holds that are no longer allowed (a dot, a
name repeated ignoring case, or the default label of another unnamed channel) are cleared on opening;
the first occurrence keeps its name, and one warning `notice-channel-names-cleared` names them.

## Text and localization

`text` and `notice_text` go through `la-i18n` with the current language and the English fallback.
Numbers, frequencies, durations, sizes and dates are formatted by the host for the language in use.
User-supplied text (channel and marker names, the description) is sanitized (control, invisible
and bidirectional characters removed, trimmed, limited) and otherwise returned unchanged; it is
never translated.

## The `VIEW` section of a session file

The presentation, the markers of both kinds, the origin of time and the window are stored in the
optional `VIEW` section of a session file (format 1.1), payload version 2:
`specs/015-markers-rework/contracts/view-section-2.md` (the channel and window parts are those of
`specs/006-ui-shell-signal-view/contracts/view-section.md`). It is written only when the look
differs from the defaults. An invalid section, and one of version 1 (which is not read), opens the
capture with defaults and a `host.view_invalid` warning and is dropped on the next save; a newer one
is kept untouched.

## Markers

A marker is a single marker (`T1`, a point) or a pair (`P1`, an interval); numbers are per kind and
never reused; at most 64. A marker is put in place with the mouse: `BeginPlacement` starts a
placement in `State.placement` and adds nothing, `FixPlacement` (a click) fixes it (a pair takes two
clicks; the left half is the start). `Shell::resolve_pointer(Pointer { x, lane, bus })` says what a
pointer means (the sample under it; with snapping on and a `lane` (a `ChannelRef` since 4.0: a channel
of the capture or a shown virtual channel), the nearest measured edge of that channel within twelve
pixels, highlighted as `Resolved.snapped`; with a `bus` (since 5.0), the nearest such edge of any of
its lines, and `Snapped::channel` names the line; `Resolved.crowded` when a second edge is in reach); it asks the storage's indexed queries a fixed number of times. When the pointer rests over
a crowded zone the shell offers `Shell::crowded_zoom_target`; the interface animates with
`PlacementZoomTo` frames, the host remembers the view it replaced (`State.snap_zoom`) and puts it back
when the marker is fixed or the placement ends (`EndMarkerDrag` for a drag), unless the user zoomed or
moved the view by hand. `CutLeft`, `CutRight` and `TrimToPair` ask a confirmation
(`Guarded::Crop`, never answered by a remembered choice; `Discard` deletes) and then build a cropped
copy of the capture in the background (`Activity::Cropping`, `OperationKind::Crop`,
`CancelOperation`); the capture, the markers, the window and the decoders are replaced in one change
when it is done, and a failed or cancelled cut leaves everything as it was.

## The `LAYT` section of a session file

The heights of the channels the user set are stored in the optional `LAYT` section
(`specs/014-gui-improvements/contracts/layt-section.md`): a version, a count and (channel, height)
pairs. Version 2 (`specs/016-i2c-lane-blocks/contracts/layt-section-2.md`) adds a count and
(decoder instance, height) pairs for the lanes of decoders; it is written only when a decoder lane
has a height of its own, and otherwise the section is version 1 as before. It is written only when at
least one height differs from automatic, so a file of an earlier version stays byte-compatible. A reader that does not know the section keeps it as an extra and
writes it back unchanged; an invalid payload opens the capture with automatic heights and a
`host.layout_invalid` warning, a newer one is kept untouched with a notice.

## The `VLAN` section of a session file

The lanes of virtual channels (4.0) are stored in the optional `VLAN` section
(`specs/027-virtual-channels/contracts/vlan-section.md`): a version, a count and, per lane in the
order of `Presentation::virtual_lanes`, the instance, the channel, the flags (visible, custom colour),
the colour, the name, the height and the slot. It is written only when at least one virtual channel
is shown, and it is read after `DECO`. An invalid payload opens the file without the lanes and with a
`host.virtual_lanes_invalid` warning and is not written back; entries whose instance `DECO` did not
restore, or whose channel the decoder does not declare, are dropped with one
`notice-virtual-lanes-dropped` warning that gives their number; a newer version is kept untouched
with a `notice-virtual-lanes-newer` notice.

## Recent files

The list holds at most 15 paths, newest first, in the settings. `recent_files()` reports each with
whether the file exists, so a shell can show a missing one disabled; the host never drops an entry
because the file is gone. `RemoveRecentFile(path)` removes one entry (the file stays; an entry that is
not listed is ignored) and `ClearRecentFiles` empties the list; both save the settings.

## Logging

The host logs, through `tracing`: each command at `info` (its name, never signal data or user
text), capture and operation lifecycle, and every failure with its code and technical detail at
`warn` or `error`. Panics are logged with the command name. Neither the log nor a notice contains
signal data, channel names or marker names.

## Compatibility

Version 5.3 (the Logic expressions decoder, spec 030; decoder API 2.2) adds text options and their issues
(`DecoderRefusal::issues`, `TextIssueView`, `decoder.text_invalid`), free inputs (`Shell::free_inputs`,
`Shell::new_input_name`, the commands `RenameDecoderInput` and `RemoveDecoderInput`, `decoder.input_in_use`, and
`FillBus`, `AssignBus` and the pickers on a free input), published channels that follow their names, and `DECO` 5.
A shell needs no change; the block of `la-app` has the formula editor and the inputs.

Version 5.2 (the Parallel decoder, spec 029; decoder API 2.1) fills the roles of a decoder from the names of the
channels: `AddDecoder` fills them, `SetDecoderOption` on a decoder's preset option applies the preset, and
`ConfigureDecoder`, `SetDecoderChannel`, `FillBus`, `AssignBus` and `PickLane` keep `Setup::filled` up to date. It
adds `Setup::filled`, `Shell::names_for`, the module `recognise`, the `-max` message forms of lane texts, and
`DECO` 4; `ChannelChoice::recognised` is now set. A shell needs no change; the picker of `la-app` marks the
recognised channel.

Version 5.1 adds `SetLegendWidth` and `Settings::legend_width`, and makes the names of buses
case-sensitive: the rule of names compares prefixes with their case (`d0` and `D1` are of other
prefixes, and renaming a line `D3` to `d3` is refused with `bus.line_rename`), and a bus name clashes only
with a channel or bus name of the same case. A shell needs no change.

Version 5.0 (channel buses, spec 028) breaks 4.x: `LaneSlot` gains `Bus(usize)`, so a shell that
matches on it must handle it; `ScrollToEdge` takes `target: EdgeTarget` instead of `channel`;
`Pointer` gains `bus: Option<u32>`, so a shell that builds one must give it; and
`MoveLane`, `PickLane`, `RenameChannel`, `ShowVirtualChannel` and `EditVirtualLane` gain refusals. It
adds the buses (`Presentation::buses`, `next_bus_id`, `FramePlan::buses`, `BusPlan`, `BusSegment`), the
commands `MakeBus`, `UngroupBus`, `RenameBus`, `SetBusMode`, `FoldBus`, `EditBus`, `SelectLane`,
`ClearLaneSelection` and `AssignBus`, `State::lane_selection`, `Shell::lane_menu` and
`Shell::bus_choices`. `RemoveDecoder` takes the virtual lines of the instance out of their buses,
`ResetPresentation` removes the buses, and `CopyToTab` copies them with the channel settings. The new
codes are `bus.repeat`, `bus.other_prefix`, `bus.no_number`, `bus.in_bus`, `bus.too_wide`,
`bus.too_few`, `bus.name_has_dot`, `bus.name_taken`, `bus.line_rename`, `bus.line_moved`,
`bus.line_in_bus` and `bus.pick_value_lane`.

Version 4.0 (virtual channels, spec 027) breaks 3.x: a setup assigns `ChannelRef`s instead of
channel numbers (decoder API 2.0), `SetDecoderChannel` takes an `Option<ChannelRef>`, and
`Pointer::lane`, `Snapped::channel` and `ScrollToEdge::channel` are `ChannelRef`s. Instances have an
`ordinal` and `InstanceView::identifier_prefix()`; copies to another tab are renumbered and their
references rewritten. It adds the virtual lanes (`Presentation::virtual_lanes`, `ShowVirtualChannel`,
`EditVirtualLane`, `LaneSlot::Virtual`, `FramePlan::virtual_lanes`, the `VLAN` section), the channel
picker (`Shell::channel_choices`, `channel_identifier`, `channel_name`, `virtual_channels`), pick mode
(`State::pick`, `BeginChannelPick`, `PickLane`, `CancelChannelPick`, `FramePlan::picking`), buses
(`CatalogueEntry::buses`, `FillBus`), `CatalogueEntry::virtual_channels`, and the name rules of
`RenameChannel`. Sessions are saved with `DECO` 3 and `DANN` 2. The decoder sections of older files,
and of the temporary files of the tabs, are not read: those files open with their captures, views,
markers and layouts, without decoders, and the warning `session.decoders_dropped`; a file that cannot be
read at all is still refused and the current tab is kept. Saved results are a cache checked against
the versions of the decoders (`notice-results-outdated`), and channel names no longer allowed are
cleared on opening (`notice-channel-names-cleared`). The new codes are `decoder.virtual_channel_unknown`,
`decoder.bus_size`, `decoder.source_incomplete`, `decoder.source_removed`,
`decoder.pick_not_a_channel`, `channel.name_taken`, `channel.name_has_dot`, `session.decoders_dropped`
and `host.virtual_lanes_invalid`.
Version 3.1 adds the opening of files from outside: `OpenFiles`, `ReportUnknownArguments`,
`State::queued_files` and the notice `notice-unknown-option`. Version 3.0 adds the tabs (`State::tabs`, `shown_tab`, `tabs_locked`, `closing_done`, the commands
`KeepCapture`, `ShowTab`, `NextTab`, `PreviousTab`, `CopyToTab`, `CloseTab`, `Changes::TABS`,
`Activity::Closing`, `Shell::unloading`, `ShellConfig::tabs_dir` and `persist_tabs`, the error codes
`host.tab_unload_failed` and `host.tabs_file_damaged`) and breaks 2.x: `RequestClose` and `Quit`
no longer ask (`Guarded::Close` and `Guarded::Quit` are gone, `Guarded::CloseFailed` is new),
`OpenSession` opens a new tab and is never guarded (`Guarded::OpenSession` is gone), and
`Guarded::CloseTab` and `Guarded::OverwriteOpenFile` are new. Version 1.0 is the first; 1.1 adds the decoder commands, state and plan parts; 1.2 adds the channel
height, the side panel, the scroll to an edge and the recent files commands, the `LAYT` section and
the edge flags of the plan; 2.1 adds the height and the moving of decoder lanes (`SetDecoderLaneHeight`,
`MoveLane`, the fields of `LanePlan`, `LAYT` version 2); 2.2 widens captures to up to 160 channels: the
enabled channels (`ConfigEdit::Channels`, `ConfigDraft::enabled_channels`) are a `la_devices::ChannelSet`
instead of a 32-bit mask, `Presentation::visible_mask` returns one, and the `VIEW` and `LAYT` sections
accept up to 160 channels (a file of 32 channels or fewer is written exactly as before). 2.3 adds the settings of a richer capture device: the trigger kinds `Pattern` and `FastPattern`, the edits
`ConfigEdit::Pattern`, `PreTrigger` and `Bursts`, the fields `pattern`, `pre_trigger_samples` and `bursts` of
`ConfigDraft` and `Setting::Bursts`. 2.8 adds `PanFrom` (dragging the view from the place of the press). 2.7 adds `SetDecoderInput`, `CatalogueEntry::inputs` and `Shell::decoder_inputs` (decoders with several item inputs). 2.6 adds `SetShowSampleMarks`, `Settings::show_sample_marks` and `la_host::sample_marks`. 2.5 adds the chains of boards: `DefineChain`, `RemoveChain`, `Settings::chains` and `Capabilities::chainable`. 2.4 adds the command `DeviceAction`, the state field `device_action`, `Capabilities::actions` of the devices and
the entries of the Capture menu for them. The only shell in
the repository was changed in the same merge. Additions of commands or `State` fields that existing shells can ignore
are minor versions. Removing or changing the meaning of a command, a state field or an invariant is
a major version and requires every shell in the repository to be updated in the same merge.
