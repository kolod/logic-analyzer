# Contract: the command line of `logic-analyzer`

```text
logic-analyzer [FILE ...] [-- FILE ...]
```

| Argument | Meaning |
|---|---|
| none | starts as before: the tabs of the previous run are restored |
| `FILE` (does not start with `-`) | a session file to open, each in a tab of its own, in the order given; the last one is shown |
| `--` | ends the options; every later argument is a `FILE`, even one starting with `-` |
| anything else starting with `-` | an unknown option: not opened; a warning notice (`notice-unknown-option`) names it, and the log too |

- A relative `FILE` is taken from the folder the command was started in.
- A file that is already open in a tab is not opened twice: its tab is shown.
- A file that does not exist, cannot be read or is not a valid session gives the message **File → Open** gives for it;
  the other files still open, and the program starts in every case.
- If the program is already running for this user, the files go to its window (see
  [instance-protocol.md](instance-protocol.md)); the second start opens no window and ends with exit code 0, or 1 when it
  could not hand the files over (after showing a message).
- The installer (Windows) and the desktop entry (Debian, `%F`) start the program this way.
