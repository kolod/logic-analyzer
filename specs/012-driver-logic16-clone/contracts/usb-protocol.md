# Contract: What Is Said to and Read from the Board

The wire protocol of an mcupro Logic16 clone running the `la16fw` FX2 firmware, with the FPGA register layout of the
maintainer's Actel board. It is what the driver implements and what the replay seam and the recordings carry. Sources:
research R1, R4 to R9. Items marked **[verify]** are confirmed on the real board by a named task.

## Identity

| State | VID:PID | Strings | `bcdDevice` |
|-------|---------|---------|-------------|
| blank (no firmware) | `21a9:1001` (from the EEPROM) | none | `0x0000` (observed) |
| running `la16fw` | `21a9:1001` | manufacturer "Gregor Anich (c) 2014-2015", product "Logic 16" | as the firmware's descriptor says **[verify]** |

The strings are **not** used to decide anything: on Windows `nusb` reports the strings Windows cached at an earlier
enumeration (research R8). One configuration, interface 0 (alternate 0, vendor class), endpoints: bulk OUT `0x01`,
bulk IN `0x81` (commands, 64-byte packets), bulk IN `0x82` (samples, 512-byte packets).

## Firmware download (control, vendor type, device recipient)

As for the WeAct board: request `0xA0` OUT with `wValue = 0xE600` and the byte `0x01` (hold the 8051 in reset); the
image in chunks of at most 4,096 bytes with `wValue` = RAM address; `0xA0` `0xE600` `0x00` (release). Timeouts 500 ms
per chunk. The board leaves the bus and returns at the same position (observed: about 510 ms). The download is accepted
while a firmware runs.

## Commands (bulk OUT `0x01`) and replies (bulk IN `0x81`)

Every command is at most 64 bytes, sent in one transfer and **encrypted**; a reply, when there is one, is read in one
transfer of exactly the expected length and **decrypted**. Both functions restart from the state `(s1, s2) = (0x9B,
0x54)` for each message:

```text
encrypt(v):  t = (((v ^ s2 ^ 0x2B) - 0x05) ^ 0x35) - 0x39;  t = (((t ^ s1 ^ 0x5A) - 0xB0) ^ 0x38) - 0x45;  s1 = v; s2 = t
decrypt(v):  t = (((v + 0x45) ^ 0x38) + 0xB0) ^ 0x5A ^ s1;  t = (((t + 0x39) ^ 0x35) + 0x05) ^ 0x2B ^ s2;  s1 = t; s2 = v
```

(all arithmetic modulo 256). Test vectors: `7D 55` → `61 D4`; `01` → `D5`; `02` → `D8`; `80 01 0F 24` → `5A 32 F3
CF`; `81 01 00` → `55 E0 C4`; the reply byte `AA` arrives as `40`.

| Command (plain) | Reply | Meaning |
|-----------------|-------|---------|
| `01` | none | start the acquisition (the firmware resets its FIFO and starts the GPIF read) |
| `02` | none | abort the acquisition (stop the GPIF, reset the FIFO) |
| `7D 55` | 1 byte: `AA` | abort, and answer `55 ^ FF` (the handshake after preparation) |
| `07 33 81 <addr> <len>` | `len` bytes | read the EEPROM (used only for priming, if needed) |
| `80 <n> <reg> <val> …` | none | write `n` FPGA registers (the driver sends `n = 1`) |
| `81 <n> <reg> …` | `n` bytes | read `n` FPGA registers (the driver reads only register 0) |
| `7A <off> <len> <bytes…>` / `7B <run> <rl> <rh> <div> <rep>` | none | LED table and mode (not used now) |

A command the firmware does not accept stalls EP `0x01` after the firmware took the packet, so the stall reaches the
**next** command; the driver reports `device.transport` and clears the halt. The driver sends no command the firmware
refuses.

The firmware writes a reply only once the host has taken the one before (it waits for EP1 IN without a bound), so a
reply the host did not read in time stays in `0x81` and would be read as the answer to the next command. Before every
command with a reply the driver reads and drops whatever waits on `0x81`: short reads of 5 ms each, at most eight, until
one runs out (research R14). The driver never sends `06` (EEPROM write), `7E`/`7F` (FPGA upload), `7C` or `82`.

## FPGA registers

| Register | Name | Values used |
|----------|------|-------------|
| 15 | STATUS_CONTROL | `00` idle; `04` armed (UNKNOWN2); `0C` armed + UPDATE (latch the settings); `24` armed + RUNNING |
| 4 | MODE | `00` base clock 100 MHz; `04` base clock 160 MHz (CLOCK) |
| 11 | SAMPLE_RATE_DIVISOR | base / rate − 1 |
| 1 | CHANNEL_SELECT_LOW | enabled mask, channels 0 to 7 |
| 6 | CHANNEL_SELECT_HIGH | enabled mask, channels 8 to 15 |
| 0 | (read only) | `0x40` or `0x41` on a supported board (the low bit varies) |
| 14, 3, 2 | PRIMER_DATA1, PRIMER_DATA2, PRIMER_CONTROL | priming only, if open item 1 needs it **[verify]** |
| 5 | LED_BRIGHTNESS | not used |

Reads of every register except 0 return varying values on this board, with either firmware; the driver never relies on
them.

### Rate settings

| Rate | MODE | Divisor register | | Rate | MODE | Divisor register |
|------|------|------------------|-|------|------|------------------|
| 500 kHz | `00` | 199 | | 16 MHz | `04` | 9 |
| 1 MHz | `00` | 99 | | 20 MHz | `00` | 4 |
| 2 MHz | `00` | 49 | | 25 MHz | `00` | 3 |
| 4 MHz | `00` | 24 | | 32 MHz | `04` | 4 |
| 5 MHz | `00` | 19 | | 40 MHz | `04` | 3 |
| 8 MHz | `04` | 19 | | 50 MHz | `00` | 1 |
| 10 MHz | `00` | 9 | | 80 MHz | `04` | 1 |
| 12.5 MHz | `00` | 7 | | 100 MHz | `00` | 0 |

Rule: base 100 MHz when `100 MHz % rate == 0` and `100 MHz / rate ≤ 256`; else base 160 MHz under the same rule. Limit:
enabled channels × rate ≤ 300 MHz (enforced by the core through `max_rates`, re-checked by the driver).

## One capture

```text
02                      abort anything left running
80 01 0F 04             STATUS_CONTROL = armed
80 01 04 <mode>         MODE
80 01 0B <div>          SAMPLE_RATE_DIVISOR
80 01 01 <mask lo>      channels 0..7
80 01 06 <mask hi>      channels 8..15
80 01 0F 0C             latch (UPDATE)
80 01 0F 04             armed
(submit every bulk IN transfer on 0x82)
01                      start
80 01 0F 24             RUNNING
… read the stream …
02                      abort
80 01 0F 00             idle
```

This is the sequence the board's vendor software sends (research R3), and the one replayed successfully with `la16fw`.

## The stream (bulk IN `0x82`)

16-bit little-endian words. The enabled channels take turns in ascending order, one word each; a word is 16 consecutive
samples of its channel, bit 15 first. A round (one word per enabled channel) is 16 samples of every enabled channel.
Bytes per second = enabled × rate / 8. No header, no end marker, no lost-sample counter. When the host falls behind,
the stream stops (research R7). **[verify]** the bit order and the channel order on live signals (open item 2).

## Preparation check

After the board returns: claim interface 0; `7D 55` must answer `AA` within 500 ms (else `logic16.no_answer`); read
register 0 up to three times; one value with `& 0xFE == 0x40` passes (else `logic16.unsupported_board`).

## What the driver never sends

Nothing other than the above, and only to a device with `21a9:1001`.
