# Contract: `tabs.json` and the temporary files

Location: `<local data dir>/tabs/` (Windows `%LOCALAPPDATA%\logic-analyzer\data\tabs`, Debian
`~/.local/share/logic-analyzer/tabs`).

```json
{
  "version": 1,
  "shown": 3,
  "next_id": 5,
  "tabs": [
    { "id": 0, "kind": "capture", "file": null, "temp": "tab-0.lasession", "unsaved": true, "label": "24 MHz, 1 M samples" },
    { "id": 3, "kind": "kept", "file": "C:\\work\\i2c.lasession", "temp": null, "unsaved": false, "label": "i2c.lasession" }
  ]
}
```

- `version`: 1; another value → the file is ignored (notice `host.tabs_file_damaged`).
- `tabs[0]` is the Capture tab; ids unique; `shown` is one of them (otherwise the Capture tab is shown).
- `temp` is a file name inside the folder (never a path elsewhere); `file` is the user's file.
- `label` is the last known short description, used until the tab is loaded: the file name for a tab with a file,
  otherwise the capture's settings (its tooltip).
- `untitled` (optional, omitted when absent) is the number of a kept tab without a file ("Untitled 2"); older files
  without it still read, and such a tab gets a new number.
- Written atomically (temp + rename) after every change to the strip and at close.
- Temporary files are ordinary `.lasession` files; any `tab-*.lasession` not named here is deleted at start.
