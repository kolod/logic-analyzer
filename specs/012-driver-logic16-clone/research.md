# Research: mcupro Logic16 Clone Driver

Decisions with their sources. Facts come from the sigrok wiki ("mcupro Logic16 clone", "Saleae Logic16"), the libsigrok
`saleae-logic16` driver (`api.c`, `protocol.c`, `protocol.h`, master of 2026-12-08), the source of `gregani/la16fw`, and
experiments on the maintainer's board on 2026-12-08 with a throw-away probe program (not part of the repository). What
could not be settled is listed at the end as **open items**, each with how it will be settled.

## R1. What the board is, and how it is told apart

**Decision**: the driver accepts the USB identity `21a9:1001` only. Behind it, a board is supported when, after the
driver's firmware runs on it, FPGA register 0 reads `0x40` or `0x41` (compared with the low bit masked: `& 0xFE ==
0x40`); anything else is refused with `logic16.unsupported_board`.

**Rationale**:

- **Observed (2026-12-08)**: the maintainer's board is the Actel variant: PCB "Saleae16 v4.6 By mcupro", FPGA Actel
  A3P125 with on-chip flash, EEPROM 24C02N. Blank, it is `21a9:1001`, `bcdDevice` `0x0000`, no strings; its EEPROM
  starts `C0 A9 21 01 10 00 00 00` (the FX2 "C0" boot record that gives it the identity).
- libsigrok tells the clone from the original by reading register 0 right after the FX2 firmware is loaded: `0x40` or
  `0x41` means "mcupro Saleae16" (the clone's FPGA is already configured from its flash); the original's FPGA is not
  configured yet at that point.
- **Observed**: with either FX2 firmware, register 0 read `0x40` or `0x41` on every one of several dozen reads (the
  low bit flaps). Every other register reads a different value on each read, also with the vendor's own firmware, and a
  value written is not read back (R4). Register 0 is therefore the only read the driver relies on, and only as a
  yes/no check.

**Alternatives considered**: supporting the original Logic16 (rejected by the clarification: it needs Saleae's FPGA
bitstream, which may not be shipped).

## R2. The firmware: `la16fw`, built from source

**Decision**: ship the FX2 firmware of `gregani/la16fw` at commit `1dd24a0de974cc55848f2ab7fe3db038bec94217`
(2015-08-14, "Update README"), with its `fx2lib` submodule at `e015d5c64dba30edaa6b9ecb8aee2ff01877a68d`, built with
SDCC 4.5 by a script in `crates/driver-logic16/firmware/` (`build.sh`, the same shape as the WeAct one). The source is
not changed in function; the build copy gets the two mechanical SDCC 4 fixes the WeAct build already applies
(`__interrupt X` to `__interrupt(X)`, and the parenthesised bit addresses of `fx2regs.h`). The raw binary (16,312 bytes,
loaded from address 0, within the 16 KB of program memory) is embedded with `include_bytes!`; `SOURCE.md` records the
commits, the SHA-256, the build, the licence and an offer of the source; `COPYING` (GPL-2.0) and `COPYING.LESSER`
(LGPL-2.1, for `fx2lib`) sit beside it. The FPGA part of `la16fw` (a design for the original's Xilinx FPGA) is not
shipped and not used.

**Rationale**:

- **Observed**: the image built from source by this procedure (SHA-256
  `6875bdcc8896fa9d47a5c1f7c0a6ff55ae275c1f3d1caebbac608c28dd6415eb`; a fresh clone built with the shipped `build.sh`
  on 2026-12-08 gives the same bytes as the probe's scratch build) loads, renumerates in about 510 ms, answers the protocol, and streams at
  the expected rates (R5) on the maintainer's board. The prebuilt binary in the `la16fw` repository behaves the same.
- Licence: `la16fw` is "GPL version 2 or (at your option) any later version" (file headers and README); `fx2lib` is
  LGPL-2.1-or-later. Both are compatible with the project's GPL-3.0; the image runs on another processor and is shipped
  as data, exactly as for the WeAct firmware.
- Building from source (not the prebuilt binary) means the shipped image matches the shipped source.

**Alternatives considered**: Saleae's FX2 firmware (it works on the board, but may not be redistributed, and the
constitution forbids Saleae's code and assets: rejected); the prebuilt `la16fw` binary (works, but its build inputs are
not recorded); writing a new FX2 firmware (needless: `la16fw` speaks the protocol).

## R3. How the register layout was learned (and what was not used)

**Decision**: the driver uses the register layout that libsigrok names `fpga_register_map_new` (R4). This is a fact
about the device, learned by observation; no code, file or asset of Saleae is used or kept.

**How it was found** (2026-12-08):

1. With libsigrok's mcupro layout (the "old" layout) nothing streamed, with `la16fw` and also with Saleae's FX2 firmware
   that the maintainer extracted locally from their own copy of Saleae Logic 1.2.10 (for this experiment only, kept
   outside the repository, never shipped).
2. The maintainer ran their own copy of Saleae Logic 1.2.10 with the board, which captured normally, while USBPcap
   recorded the USB exchange. Decrypting the EP1 commands (the cipher is public, in libsigrok and `la16fw`) showed that
   the vendor software drives this board through registers 15, 4, 11, 1 and 6: the new layout.
3. Replaying that sequence with the probe streamed at the expected rates, with Saleae's FX2 firmware and with `la16fw`
   alike (R5).

This is the same kind of interoperability observation sigrok made to describe the protocol; the result is a register
table. Principle XII is respected: the repository receives facts, not code; the extracted firmware and the capture
stay on the maintainer's machine.

## R4. The protocol

**Decision**: implement what `contracts/usb-protocol.md` describes. In short:

- **Commands** go to bulk OUT EP `0x01`, replies come from bulk IN EP `0x81`; every command and reply is "encrypted"
  with a byte-wise state cipher whose state starts at `(0x9B, 0x54)` for each message (libsigrok `encrypt`/`decrypt`,
  `la16fw` `ep1_encrypt`/`ep1_decrypt`; the two agree).
- Commands used: `0x01` start acquisition, `0x02` abort acquisition, `0x7D 0x55` abort and answer `0xAA` (a handshake),
  `0x07 0x33 0x81 addr len` read EEPROM, `0x80 n (reg, value)…` write FPGA registers, `0x81 n reg…` read FPGA registers,
  `0x7A`/`0x7B` the LED table and mode. Not used: `0x06` (write EEPROM: never), `0x7E`/`0x7F` (FPGA upload: the clone
  needs none), `0x7C`, `0x82`.
- **Register layout** ("new"): STATUS_CONTROL 15, CHANNEL_SELECT_LOW 1, CHANNEL_SELECT_HIGH 6, SAMPLE_RATE_DIVISOR 11,
  MODE 4, LED_BRIGHTNESS 5, PRIMER_DATA1 14, PRIMER_CONTROL 2, PRIMER_DATA2 3. STATUS_CONTROL bits: RUNNING `0x20`,
  UPDATE `0x08`, UNKNOWN1 `0x10`, OVERFLOW `0x01`, UNKNOWN2 `0x04`. MODE bits: CLOCK `0x04` (160 MHz base; clear =
  100 MHz), UNKNOWN1 `0x80`, UNKNOWN2 `0x01`.
- **Sequence observed from the vendor software** for one capture, and replayed successfully:
  `02`; reg15 = `04`; reg4 = mode; reg11 = divisor − 1; reg1 = mask low; reg6 = mask high; reg15 = `0C`; reg15 = `04`;
  (bulk IN transfers submitted on `0x82`); `01`; reg15 = `24`. Stop: `02`; reg15 = `00`.
- **Reads are not trusted** (R1): the driver never decides anything from a read except the register-0 check. It does
  not read STATUS_CONTROL for the overflow bit (libsigrok also skips every read check for mcupro boards).

**Rationale**: the libsigrok driver is the reference for the cipher, the commands and both layouts; the vendor exchange
settled which layout this board uses; `la16fw` settled what the firmware does with each command.

## R5. Sample rates and the channel limit

**Decision**: the rates are the **list** of libsigrok: 500 kHz, 1, 2, 4, 5, 8, 10, 12.5, 16, 20, 25, 32, 40, 50, 80,
100 MHz. A rate uses the 100 MHz base when `100 MHz % rate == 0` and the quotient is at most 256, otherwise the 160 MHz
base under the same rule; the divisor register gets the quotient minus one. Every listed rate is exact. The limit is
`enabled channels × rate ≤ 300 MHz` (libsigrok `MAX_SAMPLE_RATE_X_CH`), declared through the existing `max_rates`
field of the capabilities as `[(3, 100 MHz), (6, 50 MHz), (7, 40 MHz), (9, 32 MHz), (12, 25 MHz), (15, 20 MHz),
(16, 16 MHz)]` (the highest listed rate within the limit for each count).

**Observed** (Windows 11, direct port, `la16fw` built from source, inputs open):

| Channels | Rate | Base, divisor register | Expected | Measured |
|----------|------|------------------------|----------|----------|
| 16 | 16 MHz | 160 MHz, 9 | 32 MB/s | 31.99 MB/s |
| 16 | 1 MHz | 100 MHz, 99 | 2 MB/s | 2.00 MB/s |
| 3 | 100 MHz | 100 MHz, 0 | 37.5 MB/s | 37.49 MB/s |

The spec's first table (32 MHz up to 9, 16 MHz up to 16, nothing between) was a rounding of this rule; FR-005 now
states the rule and the full table.

## R6. The sample stream

**Decision**: bulk IN EP `0x82`, 512-byte packets. The data is a sequence of 16-bit little-endian words; the enabled
channels take turns in ascending channel order, one word each; a word holds 16 consecutive samples of its channel,
**bit 15 first**. One round of words (one per enabled channel) yields 16 samples of every enabled channel. A completed
transfer of odd length is a protocol error. The driver keeps the partial round across transfers.

**Rationale**: libsigrok `convert_sample_data` (bit 15 to sample 0 of the group) and `la16fw`'s word-wide FIFO.
Checked on the board only for the byte rate (inputs were open, every byte 0); the bit order is checked with the rig
(open item 2).

## R7. Overflow and a stream that stops

**Decision**: as for the WeAct board, the driver treats a stream that goes silent as the end of the capture:
`Lost(requested − received)` once for a set length, then `logic16.stream_stopped` (`logic16.no_data` if nothing came).
It does not read the overflow bit (R4).

**Rationale**: in `la16fw` the GPIF waveform stops reading the FPGA while the FX2 FIFO is full, so when the host falls
behind the FPGA's own buffer overflows and the stream ends; libsigrok ends a capture after 64 empty transfers for the
same reason. The overflow bit cannot be read reliably on this board.

## R8. Preparation: always load at first sight

**Decision**: the first time the driver sees a board (a position on the bus) in a run of the application, it loads the
embedded firmware, whatever the board reports, then waits for it to come back, sends the `0x7D 0x55` handshake
(expects `0xAA`), reads register 0 (R1), and marks the board ready. A board already prepared in this run is used as it
is. The download is the standard FX2 one (CPUCS `0xE600` = 1, the image in chunks of up to 4,096 bytes with request
`0xA0`, CPUCS = 0), the same as the WeAct driver's.

**Rationale**:

- **Observed**: on Windows the strings `nusb` reports for this board are those Windows cached at an earlier
  enumeration: after loading Saleae's firmware (strings "Saleae LLC" / "Logic S/16") the product still read
  `Logic 16`, the `la16fw` string. A string check cannot tell which firmware runs.
- **Observed**: the FX2 accepts a new download while a firmware runs (the `0xA0` request is handled by the chip), and
  the board returns in about 510 ms. Loading again costs well under a second and puts the board in a known state.
- `la16fw` has no version request; the handshake plus register 0 prove "a Logic16-protocol firmware on a supported
  board", and since the driver just loaded it, it is ours.

**Timing**: wait 300 ms, poll every 100 ms for the same position, allow 5 s (as for the WeAct board).

## R9. Priming and the LED

**Decision**: the driver primes the FPGA after preparation only if open item 1 shows it is needed after a cold
power-up; the sequence is libsigrok's `prime_fpga` with the new layout (16 EEPROM bytes from address 16, each written to
PRIMER_DATA2, mapped by `(((v ^ 0x80) + 0x44) ^ 0xD5) + 0x69` to PRIMER_DATA1, with PRIMER_CONTROL pulsed and the MODE
bits around it), without reading the old MODE value (reads are not trusted; 0 is used). The LED is left to the
firmware's default (off); a later change may add a "ready" heartbeat with `0x7A`/`0x7B`.

**Observed**: in this session the board streamed without priming, but the FPGA may have kept a priming done earlier by
the vendor software (the board was not power-cycled; the maintainer was away). The vendor exchange that was recorded
did not include a start-up.

**Settled (T004, 2026-12-08)**: after a cold power-up the board streams correct data at 16 × 16 MHz and 3 × 100 MHz with
no priming (open item 1). The driver does not prime; the priming sequence above stays here only as a record.

## R10. USB library and the seam

**Decision**: `nusb` 0.2 (already in the workspace for the WeAct driver), through a seam of the new crate's own:
`UsbBackend` (`list`, `open`), `UsbLink` (`control_out` for the download, `command(out, reply_len)` for EP1 bulk
OUT/IN, `open_stream(plan)`), `BulkStream` (`submit_all`, `wait`, `close`), with the same shape and names as
`la-driver-weact` so that a later feature can extract a shared FX2 crate. `RecordedUsb` replays scripts, including EP1
exchanges written in **plain** (decrypted) bytes; the cipher is applied by the driver above the seam, so a recording
reads like the protocol contract.

**Rationale**: the WeAct seam has no bulk OUT and its stream is fixed to the WeAct flow; extracting a shared crate now
would change the WeAct driver (spec FR-032 wants it untouched) for the benefit of one other driver. Duplication is
recorded in the plan's complexity table.

**Observed**: on Windows, control transfers go through the claimed interface (as in the WeAct backend); bulk EP1 and
EP `0x82` work with `nusb` 0.2.9 and WinUSB (the probe used `Endpoint<Bulk, Out>`/`<Bulk, In>`). libsigrok 0.6 on
the same machine fails its first EP1 reply with `LIBUSB_ERROR_IO`, which is a libusb matter and does not affect `nusb`.

## R11. Device access

**Decision**:

- **Debian**: `packaging/linux/60-logic-analyzer-logic16.rules` with `SUBSYSTEM=="usb", ATTRS{idVendor}=="21a9",
  ATTRS{idProduct}=="1001", TAG+="uaccess"` (and `MODE="0660", GROUP="plugdev"` for seatless sessions), installed by
  the package as the WeAct rule is.
- **Windows**: WinUSB. The maintainer's board is bound to WinUSB through an INF of Saleae's software
  (`DEVPKEY_Device_Service` = WinUSB); on a machine without it the user installs WinUSB with Zadig, as for the WeAct
  board. `logic16.driver_missing` names the driver found.

## R12. Error codes (new, domain `logic16`, kind Device)

| Code | When | Advice in the message |
|------|------|-----------------------|
| `logic16.access_denied` | the OS refuses to open the board (Linux permission) | install the udev rule, replug |
| `logic16.driver_missing` | Windows: the board is not bound to WinUSB | install WinUSB with Zadig; names the driver found |
| `logic16.in_use` | another program holds the board | close the other program (PulseView, Saleae's software) |
| `logic16.firmware_invalid` | the embedded image fails the sanity check | reinstall the application |
| `logic16.not_renumerated` | the board did not come back within 5 s after the download | unplug and plug it again |
| `logic16.preparing` | `open` while the board is being prepared | try again in a moment |
| `logic16.no_answer` | after the download the handshake did not answer `0xAA` | unplug and plug it again |
| `logic16.unsupported_board` | register 0 is not `0x40`/`0x41` (an original Logic16 or an unknown variant) | only mcupro clones are supported |
| `logic16.no_data` | no data within 2 s of the start | check the cable, try another port |
| `logic16.stream_stopped` | the stream stopped before the capture was complete | fewer channels, a lower rate, no hub |

Existing codes reused: `device.disconnected`, `device.transport`, `device.not_found`, `device.busy`,
`device.driver_panic`, `device.unresponsive`.

## R13. The rig: sixteen inputs

**Decision**: extend the Nano sketch to sixteen outputs, keeping every existing command and its 8-bit meaning on D2 to
D9 (the WeAct tests keep working): inputs 9 to 16 (channels 8 to 15) on D10 to D13 (PB2 to PB5) and A0 to A3 (PC0 to
PC3). New commands with a 16-bit value: `HOLD16 <hex4>`, `WALK16 <step_us>`, `COUNTER16 <step_us>`, `SQUARE16
<step_us>`; `HELLO` answers `LA-RIG 2`. A 16-bit value is written to three ports one after another (about 0.2 µs
apart), so a capture may show one intermediate value at a change; the comparison drops runs shorter than two samples at
rates up to 1 MHz (`contracts/rig.md`). The LCD modes, which already use D10 to D12, are unchanged.

## R14. The firmware against the faults fixed in the WeAct firmware

The WeAct board needed a patched fx2lafw (feature 013): START waited without end for the earlier acquisition, stale
samples stayed in the FIFO, and there was no STOP. `la16fw` (`fx2/gpif_stuff.c`, `fx2/logic16.c`) has none of the
three: START first aborts the waveform (`GPIFABORT`) and only then waits for the GPIF to be idle, which it is within a
few clocks; every START and every abort resets the FIFO of endpoint 2; command `0x02` aborts an acquisition. The wait
after the abort has no bound in the source, but the abort forces the idle state, so it is not patched and the image
stays the one built from the source as it is.

It has another fault. Before it writes the reply of a command (the handshake, a register read), it waits without end
for the host to have taken the reply before (`while (EP1INCS & bmEPBUSY);`). A reply that came after the host stopped
waiting therefore stays in the endpoint, and from then on every command with a reply gets the reply of the command
before it. A firmware that refuses a command stalls endpoint 1 OUT after it took the packet, so the stall reaches the
next command; the driver sends no command the firmware refuses.

**Decision**: the driver fixes it, not the firmware. Before every command with a reply it reads and drops whatever
waits on endpoint `0x81` (`UsbLink::discard_replies`: one short read after another, 5 ms each, at most eight), so a
late reply can never be taken for the answer to the next command. The double keeps the replies of a board in order and
can make one come late, so the tests show the shift without the drain and none with it.

## Open items (each settled by a named task)

1. **Priming after a cold power-up**: with the board unplugged and plugged in, load `la16fw`, capture without priming;
   if no data streams, implement R9's priming and record the observed vendor start-up (a USBPcap capture of Saleae Logic
   starting with a freshly plugged board, kept outside the repository) in the contract. Needs the maintainer at the
   board. **Partly settled (2026-12-08)**: the board, re-plugged by the maintainer while wiring the rig, was found blank
   (no strings, so the FX2 had lost its RAM); la16fw was loaded (back after about 1.9 s, `bcdDevice` `0000`), the
   handshake answered `AA`, register 0 read `0x41`, and 16-channel 1 MHz captures streamed correct data with no
   priming. **Settled (T004, 2026-12-08, 20:40–20:55)**: the maintainer re-plugged the board; the planning probe found
   it blank (nusb reported no product string), loaded la16fw (back after 1.94 s, `bcdDevice` `0000`, product "Logic 16"
   afterwards), the handshake answered `AA`, register 0 read `0x40`, and with no priming the captures of the USB contract
   streamed at exactly their rates: 16 × 16 MHz 31.99 MB/s (32.0 expected), 16 × 1 MHz 2.00 MB/s, 3 × 100 MHz 37.49 MB/s
   (37.5). With the rig: `HOLD16 A5C3` and `HOLD16 5A3C` gave that value on every one of 4,700,512 samples of a
   16 × 16 MHz capture; `SQUARE16 20` on 3 × 100 MHz gave 30,023,680 samples of 0 and 7 only, in 9,240 runs of 3,229
   to 3,872 samples (the Nano's step is about 32 µs at that setting), so nothing was lost at the highest rate. Priming
   is not needed; R9's priming is not implemented and no priming task is added.
2. **Bit order and channel mapping on live signals**: settled on the real board (2026-12-08, the planning probe with
   the `LA-RIG 2` sketch on the Nano, la16fw loaded by the probe): `HOLD16` of each single bit `1 << i` gave exactly that
   value on all 64,536 samples of a 16-channel 1 MHz capture, for every `i` in 0..15 (input `i + 1` is channel `i`, bit
   15 of a word is the first sample); a `WALK16 100` capture at 1 MHz gave 1,793 runs, all one-hot, in the order of the
   walk, 112 to 119 samples long (the Nano's step is about 113 µs, within the −20 %/+25 % of the rig contract), after
   dropping 35 one-sample runs: the intermediate value of the three-port write (`8000`→`8001`→`0001`,
   `0020`→`0000`→`0040`, `0800`→`0000`→`1000`), which the rig contract foresees.
3. **SHA-256 of the shipped image**: settled (T002, 2026-12-08):
   `6875bdcc8896fa9d47a5c1f7c0a6ff55ae275c1f3d1caebbac608c28dd6415eb`, 16,312 bytes, recorded in `firmware/SOURCE.md`;
   the build is reproducible with SDCC 4.5.0. fx2lib ships the LGPL v3 text while its headers grant "2.1 or any later
   version"; the 2.1 text is shipped as `COPYING.LESSER`.
4. **Other variants** (Cyclone 2015/2018): not available to the maintainer; a board that fails R1 is refused with
   `logic16.unsupported_board`, and a user report would add the variant.
