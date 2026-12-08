# Data Model: mcupro Logic16 Clone Driver

Nothing here is stored on disk. It is the state the driver keeps in memory, the rules that govern it, and the
vocabulary of the contracts. Names are those of the Rust types to come. Where a concept is the same as in the WeAct
driver (`specs/013-driver-weact/data-model.md`) it is said so and only the differences are written out.

## BoardKey

As in the WeAct driver: the bus identifier as text and the chain of port numbers. `DeviceId` is
`logic16:<bus>-<p1>.<p2>…`. Stable while the board stays in the same port, including across re-enumeration; distinct
for two boards; never built from the board's strings (on Windows they are stale, research R8).

## UsbInfo

What a scan reads without opening a board: `BoardKey`, vendor and product IDs, the strings when the system has them,
the device address, the bound driver's name where `nusb` gives it. A board is *ours* when the IDs are `21a9:1001`;
nothing else on the bus is opened. The strings are logged, never used to decide.

## Board (an entry of the table)

| Field | Meaning |
|-------|---------|
| `key` | the `BoardKey` |
| `state` | see below |
| `since` | when the state was entered |
| `last_seen` | when a scan last saw it |
| `failure` | the typed error to hand to `open`, if preparation failed |

### States and transitions

```text
            scan sees 21a9:1001 at a key not prepared in this run
Absent ──────────────────────────────────────────────────────────▶ Found ──(worker)──▶ Preparing
  ▲                                                                                       │
  │ gone, nothing to report (or 30 s after a failure                 download ok, returned,
  │ when it also left the bus)                                       handshake 0xAA, reg0 0x40/0x41
  │                                                                                       ▼
  └──────────◀────────────────────── Failed ◀──────(any step fails)────────────────── Ready
                                       │                                                 │
                                       └── open() reads and clears the failure → Found ──┘ (gone → Absent)
```

- Unlike the WeAct driver there is no *Blank* versus *running* decision: every board found at a key that was not
  prepared in this run goes to `Found` and is prepared (research R8). `Ready` lasts while the board stays on the bus;
  unplugging makes the key `Absent`, so plugging it in again prepares it again.
- `Preparing`: download, at most 5 s for the return, handshake, register 0, priming if open item 1 requires it. The
  board stays listed throughout.
- `open` succeeds only in `Ready`; `Found`/`Preparing` give `logic16.preparing`; `Failed` gives the stored error and goes
  back to `Found`.
- `unsupported_board` is a `Failed` state like the others: the board stays listed under the usual name while it is on
  the bus, and the reason reaches the user through `open` (the provider cannot push a notice).

## Descriptor of a listed board

`id` = `logic16:…`; `name` = "mcupro Logic16 clone" (a proper name, with the position when two boards are present);
`simulated` = false; `capabilities`:

| Field | Value |
|-------|-------|
| `channels` | 16 |
| `sample_rates` | `List`: 500 k, 1 M, 2 M, 4 M, 5 M, 8 M, 10 M, 12.5 M, 16 M, 20 M, 25 M, 32 M, 40 M, 50 M, 80 M, 100 M Hz |
| `max_rates` | `[(3, 100 M), (6, 50 M), (7, 40 M), (9, 32 M), (12, 25 M), (15, 20 M), (16, 16 M)]` |
| `triggers` | none |
| `buffer_depth` | none (streaming) |
| everything else | the defaults (no pattern trigger, no chain, no actions) |

The name avoids Saleae's trademark (constitution XII); the documentation says the board is a clone of the Logic16 and
that "Logic16" is used only to identify it.

## Rate setting

A pure function from a listed rate to `(mode, divisor_register)`: base 100 MHz (`mode` = `0x00`) when `100 MHz % rate ==
0` and `100 MHz / rate ≤ 256`, else base 160 MHz (`mode` = `0x04`) under the same rule; `divisor_register = quotient −
1`. Total over the list, an error (never a panic) for anything else. Table in `contracts/usb-protocol.md`.

## Command and the cipher

A command is plain bytes (at most 64); `encrypt` and `decrypt` are pure functions with the state `(0x9B, 0x54)` at the
start of each message. Property: `decrypt(encrypt(x)) == x` for every `x` of length 0 to 64. The driver writes
registers one per command (as the vendor software does), never more than 31 pairs in one.

## Unpacking the stream

| State | Meaning |
|-------|---------|
| `enabled` | the enabled channels in ascending order (1 to 16 of them) |
| `round` | the words of the current round received so far (fewer than `enabled.len()`) |
| `odd_byte` | none: an odd-length transfer is an error |

Rules (each is a test):

1. A round of `n` words (one per enabled channel, ascending) gives 16 samples; sample `k` of the round has bit `c` set
   when bit `15 − k` of the word of channel `c` is set.
2. Disabled channels are 0 in every sample word.
3. A round split across transfers is completed by the next transfer; nothing is lost or duplicated at the border.
4. An odd-length completion is `device.transport` with the length in the detail.
5. Samples beyond the set length are dropped and `Finished` follows (the board always sends whole rounds).

## Stream accounting

As in the WeAct driver: `requested`, `received`, `lost_reported`, `last_data`; the books balance (`received +
lost_reported == requested` for a set length); a stream that stops gives one `Lost(rest)` then the error; silence is
counted by time (2 s before the first data; afterwards the larger of 2 s and four transfer periods).

## Buffers

Size `10 ms × bytes per second` rounded up to a multiple of 512, at least 512, where bytes per second is `enabled ×
rate / 8` (two bytes per 16 samples of each enabled channel); count `500 ms` worth, at least 4, at most 32 (the same rule as libsigrok and the
WeAct driver). At the highest load (3 × 100 MHz = 37.5 MB/s) that is 32 buffers of 375,296 bytes, about 12 MB, allocated
once per acquisition.

## Preparation worker

One contained worker per board being prepared (as in the WeAct driver), so that a download that hangs stops neither
`scan` nor the preparation of another board; the worker never holds the table lock while it talks to the board. Per
board: open → hold reset → write the image → release → wait 300 ms → poll by `BoardKey` every 100 ms up to 5 s → open →
claim interface 0 → `7D 55` expect `AA` → read register 0 (up to three reads, any `& 0xFE == 0x40` passes) → [priming] →
`Ready` with the address the board came back at. Any failure: `Failed` with its code; the link is closed. A `Ready` board
seen at another address (unplugged and plugged in between two scans), or one that does not answer the handshake when it
is opened, is prepared again.

Before every command with a reply the driver drops whatever replies wait on endpoint `0x81` (research R14), so a reply
that came late is never taken for the answer to the next command.

## The firmware image

Embedded raw bytes, 16,312 for the image built from the recorded commits; at most 16,384 bytes. Run-time sanity: not
empty and within that size; the checksum is asserted by a test against `firmware/SOURCE.md`.

## Errors

The ten codes of research R12, with messages in six languages that say what to do and never contain sample data;
technical detail (the key, the USB error kind, the driver found, the bytes of a wrong answer) goes to the log and the
English `detail`.
