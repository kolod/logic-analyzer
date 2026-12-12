# mcupro Logic16 clone

A 16-channel USB logic analyzer sold by mcupro and others as a clone of the Saleae Logic16. "Logic16" is used here only
to identify the board it copies; this application has no relation to the maker of the original and uses none of its
software. The board has a Cypress FX2 USB controller and an Actel FPGA. The application supports it directly: plug it
in, give your user access once (below), and it appears in the **Device** list as **mcupro Logic16 clone**.

## Which boards

The supported board is the mcupro clone with the Actel FPGA, whose FPGA keeps its configuration in its own flash. It
reports the USB ID `21A9 1001`, the same as the original Logic16. After the application has loaded its firmware it
checks the board's answer: a board that answers differently (an original Logic16, or a clone built another way) stays
in the list, but starting a capture on it reports `logic16.unsupported_board`.

## What the device can do, and what it cannot

| | |
|---|---|
| Channels | 16, sampled together |
| Sample rates | 500 kHz, 1 MHz, 2 MHz, 4 MHz, 5 MHz, 8 MHz, 10 MHz, 12.5 MHz, 16 MHz, 20 MHz, 25 MHz, 32 MHz, 40 MHz, 50 MHz, 80 MHz and 100 MHz, exactly |
| Channels × rate | at most **300 MHz** in all (see the table below) |
| Input levels | −0.9 V to 6 V. The threshold is fixed at about **1.5 V** (the board is made for 3.3 V logic) and cannot be changed. Do not connect anything outside −0.9 V to 6 V |
| Trigger | **no trigger**. A capture starts when you press Start |
| Memory | none. The board streams every sample straight to the computer |

The board sends the enabled channels only, so fewer channels allow a higher rate:

| Enabled channels | Highest rate |
|------------------|--------------|
| 1 to 3 | 100 MHz |
| 4 to 6 | 50 MHz |
| 7 | 40 MHz |
| 8 or 9 | 32 MHz |
| 10 to 12 | 25 MHz |
| 13 to 15 | 20 MHz |
| 16 | 16 MHz |

A configuration above the limit is refused before anything reaches the board (`device.unsupported_sample_rate`), with
the highest rate for that number of channels; enable fewer channels or choose a lower rate. A capture with no channel
enabled is refused with `device.invalid_channel`.

Because there is no memory, a slow or shared USB path **stops the capture early**: at the limit the board sends
37.5 MB/s, close to what a USB 2.0 port carries. When the computer does not take the data fast enough the board stops
streaming. The application then keeps everything captured so far, marks the capture as incomplete, shows the missing
part as lost and reports `logic16.stream_stopped`; it never presents it as a clean measurement. A USB hub or a docking
station can easily make this happen at high rates: plug the analyzer directly into the computer, or enable fewer
channels or choose a lower rate.

## Access on Windows 10 and 11

The application opens the board through the **WinUSB** driver.

- If the board was used with the vendor's software on this computer, it is usually bound to WinUSB already: start the
  application and the board is listed.
- Otherwise, install WinUSB with Zadig, once:

1. Download **Zadig** from <https://zadig.akeo.ie/> and run it.
2. Plug in the analyzer. In Zadig choose **Options → List All Devices**.
3. Select the analyzer. It may be shown as `Logic 16`, `Logic S/16` or `Unknown Device`; check that the USB ID shown is
   `21A9 1001`.
4. Choose **WinUSB** as the target driver and click **Install Driver** (or **Replace Driver** when another driver,
   for example `libusb-win32` or `libusbK`, is shown).
5. Unplug the analyzer and plug it in again. Start the application: the board is listed.

A board bound to another driver cannot be opened; the application says so with `logic16.driver_missing` and names the
driver it found.

## Access on Debian 13

If you installed the Debian package, the udev rule is already installed and loaded: there is nothing to do. If the
board was plugged in during the installation, unplug it and plug it in once more. For a build from source, give your
user access with the rule, once; no administrator rights are needed afterwards:

```text
sudo cp packaging/linux/60-logic-analyzer-logic16.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug the analyzer and plug it in again. The rule lets the user logged in on the machine open the board (`uaccess`)
and members of the group `plugdev`. The rule matches the USB ID `21a9:1001`, which the original Logic16 shares. Without
it the application reports `logic16.access_denied`.

## The first connection

The board's USB controller has no firmware of its own. Every time the application first sees the board, it loads its
firmware into it (the firmware ships with the application; see below), also when another program loaded a firmware
before, and the board restarts with it. This is automatic and usually takes about two seconds. During that time the
board is listed but cannot be used yet (`logic16.preparing`: wait a moment and start again). The application waits **at
most 5 s** (5 seconds) for the board to come back; if it does not, it reports `logic16.not_renumerated`. Nothing is
written to the board permanently: unplugging it forgets the firmware, and plugging it in again prepares it again.

## The light of the board

With the application's firmware the board's LED stays **off**, also while it captures. That is normal and not a fault:
the firmware does not drive the light. Use the application's own messages to see what is happening.

## Messages and what to do

| Code | What it means | What to do |
|------|---------------|------------|
| `logic16.access_denied` | the system does not let the application open the board | Debian: install the udev rule above, replug. Windows: run the application as a normal user with WinUSB installed |
| `logic16.driver_missing` | the board is not bound to WinUSB (the message names the driver found) | Install WinUSB with Zadig as above |
| `logic16.in_use` | another program (PulseView, the vendor's software) has the board | Close the other program and try again |
| `logic16.preparing` | the board is still being prepared | Wait a moment and start again |
| `logic16.not_renumerated` | the board did not come back within 5 s after the firmware was loaded | Unplug it, wait a few seconds, plug it in again; try another port or cable |
| `logic16.no_answer` | after the firmware was loaded the board did not answer as it should | Unplug it and plug it in again |
| `logic16.unsupported_board` | the board answers, but not as the supported mcupro clone (for example an original Logic16) | This board is not supported |
| `logic16.no_data` | no data arrived within 2 seconds of the start | Check the cable, try another USB port, start again |
| `logic16.stream_stopped` | the stream stopped early; the capture is incomplete | Enable fewer channels, choose a lower rate, avoid hubs and docking stations; everything captured so far is kept |
| `logic16.firmware_invalid` | the firmware that came with the application is damaged | Reinstall the application |
| `device.unsupported_sample_rate` | the rate is not offered, or channels × rate is above 300 MHz | Choose a rate from the list or enable fewer channels; the message names the highest rate |
| `device.invalid_channel` | no channel is enabled, or one the board does not have | Enable at least one of the sixteen channels |
| `device.disconnected` | the board was unplugged | Plug it in again; the data captured before is kept and the capture is marked incomplete |
| `device.transport` | a transfer on the USB bus failed | Check the cable and try another port |
| `device.not_found` | the selected device is not there any more | Choose the device again from the list |

## The firmware

The firmware is **la16fw**, an open-source firmware for Logic16-compatible boards (<https://github.com/gregani/la16fw>),
the FX2 part only, built from source by this project without changes in function. It is licensed under the GNU **GPL**
version 2 or later (the fx2lib parts inside it under the LGPL 2.1 or later). It ships inside the application: nothing
is downloaded and nothing is read from any other software, the vendor's included. The exact commit, the checksum, the
build script and the licence texts are in `crates/driver-logic16/firmware/SOURCE.md`; the application's own notice is
in `docs/third-party-notices.md`. The image is loaded into the analyzer's own processor as data; it is not part of the
program.

## Verifying a board

[logic16-verification.md](logic16-verification.md) is the step-by-step procedure with the expected result of each
step, and a record template. `rig/arduino-nano/README.md` describes the Arduino Nano pattern generator used for it.
