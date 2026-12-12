# mcupro Logic16 clone: manual hardware verification

This is the procedure the maintainer follows with a real board before the driver is accepted, and that anyone can
repeat. Every step has an **expected result**. Fill in the record template at the end and attach it to the pull
request.

The board setup and the access rules (WinUSB on Windows, the udev rule on Linux) are in [logic16.md](logic16.md). The
pattern generator used below is the Arduino Nano rig described in `rig/arduino-nano/README.md`; any other known signal
source works for the steps marked *(any source)*.

## Setup

1. Wire the rig for sixteen inputs as the table in `rig/arduino-nano/README.md` shows: analyzer inputs 1 to 8 to D2 to
   D9, inputs 9 to 12 to D10 to D13, inputs 13 to 16 to A0 to A3 (application channels 0 to 15), and the grounds
   together.
2. Load `rig/arduino-nano/la_rig/la_rig.ino` into the Nano. Open a serial terminal at 115200 baud and type `HELLO`.
   **Expected:** `LA-RIG 2` (a sketch that answers `LA-RIG 1` must be updated: it drives only eight pins).
3. Start the application with the analyzer plugged in **without** any other program using it.

## Checks

| # | Step | Expected result |
|---|------|-----------------|
| 1 | Unplug the board, plug it in, and open the device list. | One entry, **mcupro Logic16 clone**, at once. It becomes usable within a few seconds (the firmware is loaded; until then a start says the board is being prepared), and it is never listed twice. The board's LED stays off; that is normal. |
| 2 | Select it and open the capture settings. | 16 channels; sample rates from 500 kHz to 100 MHz; no trigger; no capture-length limit from the board. |
| 3 | In the terminal send `WALK16 100`. Capture 40,000 samples at 1 MHz, all sixteen channels. | One channel high at a time, in the order 1, 2, … 16, each for about 100 to 115 samples; all sixteen channels are seen. |
| 4 | Send `COUNTER16 100`. Capture 300,000 samples at 1 MHz. | The sixteen channels read as a 16-bit counter that counts up; no value is skipped (a single sample of an in-between value at a change is the rig, not the analyzer). |
| 5 | Send `HOLD16 A5C3`, then `HOLD16 5A3C`. Capture 1,000,000 samples at **16 MHz** with all sixteen channels each time. | The value read is A5C3 (channels 0, 1, 6, 7, 8, 10, 13, 15 high), then 5A3C, on every sample. |
| 6 | Capture **16 × 1 MHz**, **16 × 16 MHz**, **9 × 32 MHz** and **3 × 100 MHz** (the number of enabled channels × the rate) with a signal that changes slowly enough for the rate. The rig reaches about 10 kHz; use another source for a fast signal *(any source)*. | Every capture completes with the length asked for and is marked complete. |
| 7 | Try to start **4 × 100 MHz** (four channels at 100 MHz). | Refused before the capture starts, saying that channels × rate is at most 300 MHz and that 50 MHz is the highest rate for four channels. |
| 8 | On a **direct USB 2.0 port** of the computer, capture **60-second** captures at the highest rate for 3, 6, 9 and 16 channels: 3 × 100 MHz, 6 × 50 MHz, 9 × 32 MHz, 16 × 16 MHz. | Each one either completes with every sample, or ends early with the message that the stream stopped (`logic16.stream_stopped`), is flagged incomplete and the rest is shown as one lost gap at the end. Never a third outcome (a capture that looks complete with samples missing, a hang, a crash). |
| 9 | Start an open-ended capture, then press Stop. | The capture ends within about a tenth of a second, keeps what was captured and is marked as stopped by the user. |
| 10 | Start a long capture and **unplug the board** during it. | An error that says the board was disconnected; the samples captured before the unplug are kept; the capture is marked incomplete. |
| 11 | Plug the board in again. | It is listed again at once and usable within a few seconds (it is prepared again). A new capture works **without restarting** the application. |
| 12 | Connect the board through a **hub or docking station** and capture 3 × 100 MHz for 10 seconds. | Either the capture completes, or it ends early with the message that the stream stopped, flagged incomplete with the missing part shown as lost. It never looks clean when samples are missing. |
| 13 | Open the board in **PulseView** (or another program) and try to capture in the application. | An error that another program is using the board (`logic16.in_use`); no capture is created. Close the other program: it works. |
| 14 | *(Windows)* With the board bound to another driver (for example libusb-win32 installed with Zadig), try to capture. | An error that the board needs the WinUSB driver, naming the driver in use (`logic16.driver_missing`). After installing WinUSB (see logic16.md) it works. |
| 15 | *(Debian)* Without the udev rule, try to capture. | An error that access was denied (`logic16.access_denied`) with advice about the rule. After installing the rule and replugging, it works. |
| 16 | On a **clean Windows 11** and a **clean Debian 13**, follow only `docs/drivers/logic16.md`. | A new user reaches a first capture; note the time it took. |

## The automated version of steps 1, 3 to 5

With the Nano on its serial port, from the repository:

```text
set LA_RIG_PORT=COM7
cargo test -p la-driver-logic16 --test rig -- --ignored --nocapture --test-threads=1
```

On Debian use `LA_RIG_PORT=/dev/ttyUSB0`. Without the variable, without the board, or with a sketch that greets
`LA-RIG 1`, every test prints `SKIPPED` and passes. `LA_RIG_RECORD=<directory>` also writes the USB exchange of each
test as a recording (the format of `crates/driver-logic16/tests/recordings/`), which can be added to the replay tests
after review.

## Record template

Copy this into the pull request and fill it in.

```text
Date:
Operating system and version:
Application version (commit):
Board (silkscreen / seller):
USB port (direct / hub / dock):
Rig used (Nano on COM?/tty?):

Step 1  result, time until usable:
Step 2  result:
Step 3  result:
Step 4  result:
Step 5  result:
Step 6  16 x 1 MHz / 16 x 16 MHz / 9 x 32 MHz / 3 x 100 MHz:
Step 7  result:
Step 8  3 x 100 MHz / 6 x 50 MHz / 9 x 32 MHz / 16 x 16 MHz (complete, or stopped after how long):
Step 9  result:
Step 10 result:
Step 11 result:
Step 12 result:
Step 13 result:
Step 14 result:
Step 15 result:
Step 16 Windows 11 time / Debian 13 time:
Automated rig run (pass / fail / skipped):

Facts to confirm for the notes of the driver (change them in the contract if they differ):
- time from plug-in to the board being usable:
- driver name reported for the blank board and for the running board:
- strings shown by the system for the blank board and for the running board:

Notes:
```
