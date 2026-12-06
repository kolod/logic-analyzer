# Contract: host API changes for tabs (version 2.8 → 3.0)

The final text goes into `docs/host-api.md`; this is the design source.

## New commands

| Command | Allowed when | Effect | Changes |
|---|---|---|---|
| `ShowTab(u32)` | not `tabs_locked` | the tab's document becomes the shown one (loaded first if needed) | `TABS`, `CAPTURE`, `VIEW`, `PRESENTATION`, `MARKERS`, `DECODERS` |
| `NextTab`, `PreviousTab` | not `tabs_locked`, more than one tab | show the next/previous, wrapping | as above |
| `KeepCapture` | Capture tab has data, no capture running, no operation | the Capture tab's document moves into a new tab right after it; the Capture tab is empty and stays shown | `TABS`, `CAPTURE` |
| `CloseTab(u32)` | not the Capture tab, no operation on it | closes; unsaved → `Needs(Guarded::CloseTab(id))` | `TABS` |
| `CopyToTab { from: u32, to: u32, what: CopyWhat }` | `from != to`, no operation | `CopyWhat::{Decoders, ChannelSettings, All}`; loads `to` if needed, applies, marks it unsaved | `TABS` (+ shown-tab parts when `to` is shown) |

## Changed commands

| Command | Before | Now |
|---|---|---|
| `RequestClose`, `Quit` | `Needs(Guarded::Close/Quit)` when unsaved | never asks: stops a capture, writes temp files, `Activity::Closing`, then `closing_done = true`; `Needs(Guarded::CloseFailed{tabs})` if a write failed |
| `OpenSession(path)` | replaces the capture (guarded) | opens in a new tab at the end, or shows the tab with that path; never guarded |
| `StartCapture`, `NewCapture` | act on the capture | show the Capture tab first; guarded as before when it is unsaved |
| `SaveSessionAs(path)` | | `Needs(Guarded::OverwriteOpenFile(path))` when another tab has `path` |

`Guarded::Close`, `Guarded::Quit` and `Guarded::OpenSession` are removed. New: `CloseTab(u32)`, `CloseFailed { tabs }`,
`OverwriteOpenFile(PathBuf)`. `Decision::{Save, Discard, Cancel}` answer them; for `CloseFailed`, `Discard` means "close
anyway".

## New state

`tabs: Vec<TabView>`, `shown_tab: u32`, `tabs_locked: bool`, `closing_done: bool`, `Activity::Closing { done, total }`;
`Changes::TABS`; `Shell::unloading()`; `ShellConfig::tabs_dir` and `ShellConfig::persist_tabs` (on for the application,
off in `for_tests`).

As built: there is no `ClearCaptureTab`; the tab menu's **Clear** sends `NewCapture`, which shows the Capture tab first and
asks (`Guarded::NewCapture`) when it is unsaved (research R1, implementation notes).

## New notices

`host.tab_unload_failed` (warning: a tab could not be kept on disk and stays in memory), the information notice
`notice-tab-restore-failed` (a tab of the previous run could not be restored: names it; not an error code), `host.tabs_file_damaged` (the strip of the previous run could not be
read; starting with an empty Capture tab).

## Text

Labels and tooltips of `TabView` are localized by the host: `tabs.capture` ("Capture"), the file name, or the capture
description (`tabs.unsaved_capture`: "{rate}, {length}"); menu entries `tabs.close`, `tabs.clear`, `tabs.copy`,
`tabs.copy_decoders`, `tabs.copy_channels`, `tabs.copy_all`, `tabs.keep` (the `>>` tooltip).

## Compatibility

Major: a shell written for 2.x that relied on the close question would exit without one; it must wait for
`closing_done`.
