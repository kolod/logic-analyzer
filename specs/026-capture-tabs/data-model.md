# Data model: tabs

## Document (one tab)

| Field | Notes |
|---|---|
| `id: u32` | unique within the strip, never reused while the strip lives; persisted |
| `kind` | `Capture` (exactly one, always first) or `Kept` |
| capture data | `capture`, `progress`, decoder results — present only when resident |
| view and setup | `presentation`, `markers`, `window`, `auto_fit`, decoder instances, `session_extras` |
| `session_path: Option<PathBuf>` | the user's file |
| `temp_path: Option<PathBuf>` | its temp file in `<data>/tabs/`, when written |
| `unsaved: Unsaved` | as today |
| `resident: bool` | whether the capture data are in memory |
| `description` | short capture description kept when unloaded (sample rate, length, channel count) for the label |

**Residency** (after every show and every finished unload):

```text
resident  --(not among the 2 most recently shown, clean, has file)-->  unloaded (data dropped)
resident  --(not among the 2, unsaved or no file)--> saving temp --ok--> unloaded (temp_path set)
                                                                --fail--> resident (notice once)
unloaded  --(shown or copy target)--> loading (from temp_path, else session_path) --ok--> resident
                                                                                  --fail/missing--> resident, empty, notice
```

Rules: the shown document is always resident; `temp_path` is deleted when the tab is saved to a user file, discarded,
cleared or closed; a Capture tab that is empty has no file and no temp file.

## TabStrip

| Field | Notes |
|---|---|
| `order: Vec<u32>` | ids, the Capture tab first |
| `shown: u32` | the id whose fields are in `State` |
| `recent: Vec<u32>` | most recently shown first (residency) |
| `parked: Map<u32, Document>` | every document except the shown one |
| `next_id: u32` | |

## TabView (in `State`, read by the UI)

`tabs: Vec<TabView>` and `shown_tab: u32`, each `TabView { id, kind, label, tooltip, unsaved, resident, loading }`;
`tabs_locked: bool` (true during a capture or an operation: show/next/previous ignored).

## Closing

`Activity::Closing { done, total }` while temp files are written; `closing_done: bool` once everything is written;
`Guarded::CloseFailed { tabs: Vec<u32> }` when a write failed.

## tabs.json

See [contracts/tabs-file.md](contracts/tabs-file.md).
