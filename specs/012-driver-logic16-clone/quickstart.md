# Quickstart: Validating the Logic16 Clone Driver

From the check that needs nothing to the one that needs the rig. Details are in the contracts:
[usb-protocol](contracts/usb-protocol.md), [driver-behaviour](contracts/driver-behaviour.md), [rig](contracts/rig.md).

## 1. No hardware (CI does this on Windows and Debian)

```text
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo +1.85 check -p la-driver-logic16 --all-targets        # MSRV
```

Expected, with no board attached:

- `protocol`: the cipher matches the test vectors and round-trips every input of 0 to 64 bytes; the rate table equals
  the contract for all 16 rates and any other rate is an error; the setup sequence for a given rate and mask equals the
  contract byte for byte; hostile replies (wrong length, random bytes) never panic.
- `unpack`: rounds of 1 to 16 channels give the right samples (bit 15 first, ascending channels); a round split across
  transfers at every byte position gives the same samples; disabled channels are 0; an odd-length completion is an
  error; random streams never panic (property test).
- `provider`: one board, one identity; two boards, two; a board that renumerates keeps its identity and is listed once;
  100 rapid plug and unplug events leave the list equal to what is present.
- `preparation`: a blank board and a board already running some firmware are both downloaded to and become ready; a
  board prepared in this run is not downloaded to again; no return gives `logic16.not_renumerated`; a wrong handshake
  gives `logic16.no_answer`; register 0 of `0x00` gives `logic16.unsupported_board`; `0x40` and `0x41` pass; an empty or
  oversized image gives `logic16.firmware_invalid` and sends nothing; access denied, no WinUSB, in use give their codes.
- `acquisition`: a replayed capture equals the fed signal sample for sample (16 channels at 1 MHz; 3 channels at
  100 MHz); the last round is truncated to the set length; `Finished` follows; stop closes within 100 ms and sends `02`
  and STATUS_CONTROL = `00`; two captures in a row work; a configuration above the channel limit is refused before
  anything is sent.
- `failures`: unplug at every step, short read, timeout, stall, stream stops (books balance, then
  `logic16.stream_stopped`), nothing at all (`logic16.no_data`), panic, hang.
- `conformance`: `la_devices::harness::conformance::run_all` passes.
- `firmware`: the embedded image has the SHA-256 of `firmware/SOURCE.md` and fits 16,384 bytes.
- The ten error codes are in all six languages (parity test) with advice.

## 2. Access (once per machine)

- **Windows**: if Saleae's software was installed, the board is already on WinUSB. Otherwise in Zadig (Options → List
  All Devices) select `21a9:1001` and install **WinUSB**. Check: `DEVPKEY_Device_Service` is `WinUSB`.
- **Debian**: install the package (it adds `60-logic-analyzer-logic16.rules`) or copy the rule from
  `packaging/linux/` to `/etc/udev/rules.d/`, then `sudo udevadm control --reload` and replug.

## 3. First real run (a board, no rig)

1. Unplug the board and plug it in again (a cold start), then start the application.
2. The board appears within about two seconds as "mcupro Logic16 clone", without a dialog; the log shows the download,
   the return time, the handshake and register 0.
3. Capture 16 channels at 1 MHz for 1 s, then 3 channels at 100 MHz for 1 s.

Expected: both captures finish complete, with every sample 0 when the inputs are open; the session is not simulated.
**Open item 1**: if the cold-start capture gives `logic16.no_data`, priming is needed (research R9): record it and
implement it before going further. Unplug and plug in again; repeat without restarting the application.

## 4. The rig (opt-in, the maintainer's machine)

Wire the sixteen inputs as in [rig](contracts/rig.md) and load the `LA-RIG 2` sketch (`rig/arduino-nano/README.md`).

```text
$env:LA_RIG_PORT = 'COM7'
cargo test -p la-driver-logic16 --test rig -- --ignored --nocapture
```

Expected: `WALK16` reaches every channel in order (**open item 2**: this confirms the bit and channel order),
`COUNTER16` steps by one, `HOLD16` is constant, every test ends with the Nano stopped. The WeAct rig tests still pass
with the new sketch. Without `LA_RIG_PORT` every test prints `SKIPPED` and passes.

## 5. The manual procedure (before a release, each operating system)

`docs/drivers/logic16-verification.md`: list, configure, capture at several rates and channel counts including
3 × 100 MHz and 16 × 16 MHz with a source that reaches them, all sixteen channels with a known signal, a configuration
above the limit (refused), stop, unplug during a capture, replug, a hub or docking station (the capture ends early with
`logic16.stream_stopped`, flagged incomplete), another program holding the board (`logic16.in_use`), a clean Windows 11
and a clean Debian 13 following only `docs/drivers/logic16.md` (under 10 minutes). The record is attached to the pull
request.
