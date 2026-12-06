# Contract: one running copy per user and the hand-over

Internal to `la-app` (both ends are the same program version or a later one); written down so that both ends, the
tests and a later change agree.

## Who runs

1. Open (create if needed) `<data dir>/instance.lock`; `try_lock()` it exclusively.
2. Locked → this is the **running copy**: remove a stale socket file (Debian), listen, keep the lock until exit.
3. Busy → this is a **second start**: hand over (below).

## Socket name

| System | Name |
|---|---|
| Windows | named pipe `logic-analyzer-<h>`; `<h>` = 16 lowercase hex digits of the FNV-1a 64-bit hash of the UTF-16 data folder path |
| Debian | socket file `$XDG_RUNTIME_DIR/logic-analyzer.sock`; without that variable `<data dir>/logic-analyzer.sock` |

## Exchange

One connection carries one request and one answer, each a single line of UTF-8 JSON ending with `\n`.

Request (second start → running copy), at most 1 MiB:

```json
{"v":1,"paths":["C:\\Users\\a\\captures\\i2c.lasession","D:\\b.lasession"]}
```

| Field | Rule |
|---|---|
| `v` | must be `1` |
| `paths` | 0 … 1 000 strings, each an absolute path; `[]` = bring the window to the front only |
| `paths_bytes` | optional (Debian only): array of arrays of bytes (0…255) for paths that are not UTF-8; appended after `paths` |

Answer (running copy → second start):

| Line | Meaning | What the second start does |
|---|---|---|
| `{"status":"ok"}` | queued; the window will open the files and come to the front | exits 0 |
| `{"status":"closing"}` | the running copy is closing | waits for the lock (≤ 2 min), then runs as the running copy with its request |
| `{"status":"error","reason":"..."}` | refused (bad version, too large, a relative path, the queue is full); `reason` is for the log | message box, exits 1 |

## Limits and timeouts

| What | Limit |
|---|---|
| Request line | 1 MiB; longer → `error` |
| Paths per request | 1 000 |
| Requests waiting in the queue | 64 |
| Server read per connection | 2 s, then the connection is dropped without an answer |
| Client connect | retried every 100 ms for 5 s |
| Client wait for the answer | 5 s |

Everything received is untrusted: nothing is opened that is not an absolute path, and every file is still read by the
validating session loader of the host.
