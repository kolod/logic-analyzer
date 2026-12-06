# Data model: opening files from outside

## Start request (`la-app`, `cli.rs`)

| Field | Type | Rule |
|---|---|---|
| `paths` | `Vec<PathBuf>` | every argument not starting with `-`, and every argument after `--`; made absolute against the current folder of the process; order kept; duplicates kept (the host shows the existing tab for a repeat) |
| `unknown` | `Vec<String>` | every other argument starting with `-` (lossy UTF-8 for the message) |

Empty `paths` and empty `unknown` = a start as before this feature (FR-005).

## Instance (`la-app`, `instance.rs`)

| Item | Value |
|---|---|
| Lock file | `<data dir>/instance.lock`, `<data dir>` = `ProjectDirs::from("", "", "logic-analyzer").data_local_dir()` (the folder of `tabs/`); exclusive `File::try_lock`, held for the life of the running copy |
| Socket name | Windows: pipe `logic-analyzer-<hash>`, `<hash>` = 16 hex digits of a stable 64-bit FNV-1a hash of the data folder path; Debian: `$XDG_RUNTIME_DIR/logic-analyzer.sock`, else `<data dir>/logic-analyzer.sock` |
| Role | `Running { lock, listener thread, queue }` or `Second` (hands over, then ends) |
| Queue | `Arc<Mutex<VecDeque<Request>>>`, at most 64 requests waiting (more are answered `error`) |
| Closing flag | `Arc<AtomicBool>`, set when the host starts closing; requests are then answered `closing` |

### States of a start

```text
start ──try_lock ok──▶ Running ──listen──▶ (serve requests) ──exit──▶ lock released
  │
  └──try_lock busy──▶ Second ──connect (≤5 s)──▶ send ──answer──┬─ ok ─────────▶ exit 0, no window
                                                                 ├─ closing ────▶ wait for lock (≤2 min) ─▶ Running
                                                                 └─ none/error ─▶ message box, exit 1
```

## Request (on the wire, see [contracts/instance-protocol.md](contracts/instance-protocol.md))

| Field | Type | Rule |
|---|---|---|
| `v` | integer | 1; another value is answered `error` |
| `paths` | array of strings | 0 … 1 000 absolute paths; empty = only bring the window to the front |

Non-UTF-8 paths cannot be written as JSON strings: on Windows paths are UTF-16 and are sent as text (unpaired surrogates
are refused with `error`); on Debian a non-UTF-8 path is sent as an array of byte values in `paths_bytes` (see the
contract).

## Open queue (`la-host`, `Shell`)

| Field | Type | Rule |
|---|---|---|
| `open_queue` | `VecDeque<PathBuf>` | appended by `OpenFiles` (absolute paths only; a relative one is logged and dropped) |
| `State::queued_files` | `usize` | the length of the queue, for the status line |

`poll`: when `tabs_free` and no operation runs and the queue is not empty, the first path is taken and opened as
`OpenSession` does (an existing tab is shown; otherwise a load into a new tab begins). At most one file is started per
poll; the next waits until that load ended (successfully or not). A load that fails gives its usual notice; the queue
goes on. Closing the program empties the queue (nothing is opened while closing).

## File-type registration

| System | What | Where |
|---|---|---|
| Windows | ProgID `LogicAnalyzer.Session` ("Logic Analyzer session", icon `{app}\session.ico`, open command `"{app}\logic-analyzer.exe" "%1"`); `.lasession` → that ProgID; `.lasession\OpenWithProgids` | `HKCU\Software\Classes`, written and removed by the installer |
| Windows, installer check | ProgID `LogicAnalyzerCheck.Session`, only `OpenWithProgids` | the same |
| Debian | MIME type `application/x-logic-analyzer-session`, glob `*.lasession`, icon `application-x-logic-analyzer-session`; desktop entry `MimeType=` and `Exec=logic-analyzer %F` | `/usr/share/mime/packages/logic-analyzer.xml`, `/usr/share/icons/hicolor/*/mimetypes/`, `/usr/share/applications/logic-analyzer.desktop` |
