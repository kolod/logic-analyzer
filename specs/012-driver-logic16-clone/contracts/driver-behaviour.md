# Contract: The Device Contract Applied to the Logic16 Clone Driver

How `la-driver-logic16` meets `specs/004-device-abstraction-virtual-device/contracts/device-contract.md` for this board.
The traits and the core's guarantees are unchanged. Where the rule is the WeAct driver's
(`specs/013-driver-weact/contracts/driver-behaviour.md`), it is the same here unless the table says otherwise.

## Provider

| Call | Behaviour | Time |
|------|-----------|------|
| `name()` | `"logic16"` | – |
| `scan()` | lists the bus, updates the table, hands boards in `Found` to the preparation worker, returns the descriptors of every board in the table except `Absent`; never downloads, never waits for a transfer; an unreadable bus gives the known boards and a log line, or `device.transport` when nothing is known | under 200 ms |
| `open(id)` | `device.not_found` for an unknown identity; `Found`/`Preparing`: `logic16.preparing`; `Failed`: the stored error (then back to `Found`); `Ready`: opens the device and claims interface 0 (`logic16.access_denied`, `logic16.driver_missing`, `logic16.in_use`, `device.disconnected`), returns a `Logic16Device` | under 500 ms |
| `watch(sink)` | not used; the registry reconciles scans every 500 ms | – |

## Device

| Call | Behaviour |
|------|-----------|
| `descriptor()` | the descriptor of the data model |
| `flow()` | `Flow::Realtime` |
| `start(config)` | within 2 s: check the rate is listed and `enabled × rate ≤ 300 MHz` (else the contract's configuration error); create the buffers; send the setup commands of the protocol contract; submit every transfer; send `01` and RUNNING. Returns `AppliedConfig::new(rate)` (every listed rate is exact). Errors: `device.disconnected`, `device.transport`, `logic16.in_use` |
| `read(max, out)` | within 50 ms (waits at most 40 ms): unpacks completed transfers into sample words (data model), returns `Samples`; `Idle` when nothing came; `Finished` after the last sample of a set length; on silence beyond the limit `Lost(rest)` once (set length), then the error |
| `stop()` | sends `02` and STATUS_CONTROL = `00` (a failure is logged, not returned), cancels the transfers, waits at most 500 ms for them, releases the interface; called once, also after a failed `read`; `Drop` does the same and cannot panic |

## Silence limits

| What | Limit | Result |
|------|-------|--------|
| no data after the start | 2 s | `logic16.no_data` |
| data came, then silence | the larger of 2 s and four transfer periods | `logic16.stream_stopped` |

## Accounting

Samples as `Samples`, the never-captured positions of a set length as one `Lost`, in order. No gap is invented in the
middle; `Finished` only when the length was reached. A partial round at the end of a stopped stream is dropped (its
positions are part of the `Lost`).

## Failure matrix

| What happens | Driver result | Core outcome |
|--------------|---------------|--------------|
| unplugged during a capture | `Err(device.disconnected)` from `read` | closed, interrupted, device gone |
| a transfer fails | `Err(device.transport)` | closed, interrupted |
| odd-length completion | `Err(device.transport)` with the length | closed, interrupted |
| the stream stops (host too slow: the board's buffer overflowed) | `Lost(rest)` then `Err(logic16.stream_stopped)` | gap recorded, closed, interrupted |
| nothing arrives | `Err(logic16.no_data)` | closed, interrupted |
| interface claimed elsewhere | `Err(logic16.in_use)` from `open`/`start` | no capture |
| no permission / no WinUSB | `logic16.access_denied` / `logic16.driver_missing` from `open` | no capture |
| board does not return after the download | stored: `logic16.not_renumerated` | no capture |
| handshake does not answer `AA` | stored: `logic16.no_answer` | no capture |
| register 0 not `0x40`/`0x41` | stored: `logic16.unsupported_board` | no capture |
| image fails the sanity check | stored: `logic16.firmware_invalid`; nothing sent | no capture |
| panic or hang in the driver | contained (`device.driver_panic`, `device.unresponsive`) | closed, interrupted |
| user stops | `stop()` | closed, complete if nothing lost |
| set length reached | `Finished` | closed, complete |

## Logging

`info`: a board appearing and leaving (its key), preparation steps with times, the register-0 value, a capture start
(rate, mask, base clock, divisor), a capture end with counts. `warn`/`error`: every failure with its code, the USB error
kind and, for a wrong answer, the plain bytes. Never sample data.

## Safety

No `unsafe`, no `unwrap`/`expect`/indexing/unchecked arithmetic (workspace lints). Every length from the device is
checked: a reply of the wrong length is `device.transport`; a completion longer than its buffer is an error. Memory:
buffers allocated once per acquisition (at most 32 × 375,296 bytes, about 12 MB at 3 × 100 MHz) and reused.
