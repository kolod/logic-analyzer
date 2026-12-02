# Data Model: Modbus RTU Decoder and Generator

## Setup (framework)

| Field | Type | Meaning |
|-------|------|---------|
| `inputs` | map role → instance id | the lower instances an `ItemRoles` decoder reads (new; empty for every other decoder) |
| `source` | `Source` | unchanged; `Capture` and ignored for an `ItemRoles` decoder |
| `below()` | method | the instances this one reads: the `source` instance, or the distinct `inputs` values |

Rules: every role is one the descriptor names; every instance exists, produces the kind, closes no cycle, keeps the
chain at 4 or fewer; a complete setup has at least one input. Roles are saved in ascending order (section version 2).

## Item input (framework)

| Type | Field | Meaning |
|------|-------|---------|
| `ItemInput` | up to 4 streams, a cursor and a pending queue each | merges the lower instances' items |
| `InputRead` | `items`, `from`, `covered`, `ended` | `from[i]` = index of the role of `items[i]`; `covered` = the lowest watermark (ended streams are unbounded); `ended` = `Some(complete)` once all ended |
| `ItemChunk` | `items`, `from`, `covered`, `sample_rate_hz` | what `process_items` gets; `from` is all 0 for a single input |

Order of items in a chunk: by `(end, start, role index)`; the watermark rule of `ItemStream` holds for the merge.

## Modbus setup

| Option | Kind | Values | Default |
|--------|------|--------|---------|
| `silence_us` | integer | 0 to 1,000,000 (0 = automatic) | 0 |
| `check` | boolean | verify the check value | on |
| `registers` | choice | `hex`, `dec` | `hex` |

Inputs (roles): `tx` (the line of the master), `rx` (the line of the slave); at least one; both may name the same
instance.

## Frame taken from a UART item

`byte` (value, 8 bits), `start`, `end`, `damaged` (`parity` / `framing` / `incomplete` / `not 8 bits`), or `break`
(span). Nothing else of the UART item is used.

## Builder (per input, state)

`bytes` (up to 256), `start` (of the first byte), `last_end`, `char` (span of the first frame), `damage` flags,
`overflow`. Closed by: a gap of at least `silence`, a break or incomplete frame, the watermark rule of R7, the end of
the pass.

## Message (finished)

| Field | Meaning |
|-------|---------|
| `input` | the role index it came on |
| `start`, `end` | first byte start, last byte end |
| `bytes` | the bytes, at most 256 |
| derived: `slave`, `function`, `data`, `found`, `expected` | `bytes[0]`, `bytes[1]`, the middle, the CRC read (low byte first) and the CRC computed |
| flags | see below |

Too short: fewer than 4 bytes (slave, function and check value); then `slave`/`function` are shown when present.
Too long: more than 256 bytes (the first 256 are kept).

## Flags (u16, in the item)

| Bit | Name | Set when |
|-----|------|----------|
| 0x0001 | `CRC_BAD` | the check is on and `found != expected` |
| 0x0002 | `TOO_SHORT` | fewer than 4 bytes |
| 0x0004 | `TOO_LONG` | more than 256 bytes |
| 0x0008 | `LINE_ERROR` | a byte had a parity or framing error, or a break ended the message |
| 0x0010 | `INCOMPLETE` | the capture, a gap or an incomplete UART frame ended it |
| 0x0020 | `EXCEPTION` | a response whose function has the top bit set |
| 0x0040 | `BROADCAST` | a request to slave 0 |
| 0x0080 | `MISMATCH` | a response that does not fit the open request, or with none open (two inputs) |
| 0x0100 | `RESERVED` | slave above 247 |
| 0x0200 | `UNKNOWN_FUNCTION` | a function the table does not read |
| 0x0400 | `NOT_BYTES` | a frame was not 8 bits wide |
| 0x0800 | `BAD_LAYOUT` | the data does not fit the layout the function fixes |

Errors drawn in red: `CRC_BAD`, `TOO_SHORT`, `TOO_LONG`, `LINE_ERROR`, `MISMATCH`, `NOT_BYTES`, `BAD_LAYOUT`.
`INCOMPLETE` is grey (not an error). `EXCEPTION` is orange (not a line error, `error` flag false).

## Item (`modbus`)

Payload `Bytes`: `[tag, direction, flags lo, flags hi, slave, function, data...]`.

| Byte | Meaning |
|------|---------|
| 0 | tag: 1 message, 2 unanswered request |
| 1 | direction: 0 request, 1 response |
| 2..3 | flags, little endian |
| 4 | slave address (0 when the message has none) |
| 5 | function (0 when none) |
| 6.. | the data bytes, at most 252 (for tag 2, none) |

Span: a message from the start of its first byte to the end of its last; an unanswered request at
`request_end + silence`, zero length.

## Request/response state (pairing)

`open: Option<Request { slave, function, end, silence }>`. Transitions: a request closes any open one as unanswered,
opens its own unless broadcast; a fitting response closes it as answered; a non-fitting response is marked and leaves
it open; a timeout, the end of the pass or the next message that is not its response closes it as unanswered.

## Annotations

| What | Target | Kind and shape | Colour | `error` |
|------|--------|----------------|--------|---------|
| message | lane | Range, `Whole` hexagon | request: blue; response: green; exception: orange; `INCOMPLETE`: grey; any red flag: red | for the red flags |
| wrong check | lane | Point, Flag at the first check byte | none | yes |
| no answer | lane | Point, Flag at `request_end + silence` | none | yes |

No annotation is drawn on a channel.

## Generator (internal)

`generators::modbus`: `Params::from_setups(modbus_setup, all_setups, seed, rate)`, `source`, `claim(setup, setups)`
(the stacked claim), `expected(...)` (the items a correct decode of the first `length` samples yields, for the slots
that end inside them), `expected_errors(...)`, `slot_length(...)`. Slot content is a pure function of `(seed, slot
index)`; a planted error is one of: `BadCrc { at }`, `Cut { start, end }`, `NoAnswer { at }`.
