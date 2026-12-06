# Contract: host API 3.1 — opening files from outside

Additive to host API 3.0 (`docs/host-api.md`); `HOST_API_VERSION` becomes `"3.1"`.

## Commands

| Command | Effect | Outcome |
|---|---|---|
| `OpenFiles(Vec<PathBuf>)` | appends the absolute paths to the open queue, in order; a relative path is dropped and logged | `Done(Changes::ACTIVITY)` when something was queued, `Ignored` when the list is empty, every path was relative, or the program is closing |
| `ReportUnknownArguments(Vec<String>)` | a warning notice `notice-unknown-option` naming the arguments (sanitized, at most 10, then "…"); logged | `Done(Changes::NOTICES)`; `Ignored` for an empty list |

Neither command is rejected while a capture, a save, a load or a cut runs: the queue waits.

## Opening from the queue (in `poll`)

- When tabs can be switched (`State::tabs_locked` is false), no operation runs and no question is open, the first path
  is taken and opened as `OpenSession(path)`: the tab with that file is shown, or the file is read into a new tab at the
  end (progress, errors, warnings and recent files as usual).
- One file at a time; the next starts after the load of the previous one ended. The last file opened is the tab shown.
- A file that cannot be opened gives its usual notice; the queue goes on.
- Closing the program (`Quit`, the window's close) empties the queue.

## State

| Field | Type | Meaning |
|---|---|---|
| `queued_files` | `usize` | files waiting in the queue (not counting the one being read) |

## Notices

| Key | Severity | Text |
|---|---|---|
| `notice-unknown-option` | warning | the options that were not understood (`$text`); files are still opened |

(A notice, not an error code: error texts carry no arguments, and the names of the options are what the person needs to
see.)
