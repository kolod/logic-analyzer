# Feature Specification: mcupro Logic16 Clone Driver

**Feature Branch**: `012-driver-logic16-clone`

**Created**: 2026-12-08

**Status**: Draft

**Input**: User description: "012-driver-logic16-clone: a driver for the mcupro Logic16 clone, with the same requirements
as 013-driver-weact (the driver, tests on a recorded exchange, a manual hardware verification procedure, device access:
udev, the Windows driver). The analyzer is now connected to the computer (USB VID 21A9 PID 1001, 'Saleae Logic16 USB
Logic Analyzer', the WinUSB driver from Saleae) but not to the test rig (the Arduino Nano)." (Roadmap item 012:
"mcupro Logic16 clone driver, same requirements" as the other hardware drivers.)

## What the device is (study of the public sources)

The facts below were read from the sigrok wiki pages "mcupro Logic16 clone" and "Saleae Logic16", from the README of
the open-source alternative firmware `gregani/la16fw`, and from the maintainer's machine. They are inputs to this
specification, not requirements; the exact wire details belong to the plan and the contract that follow.

- The mcupro Logic16 clone is a copy of the Saleae Logic16: a USB 2.0 board with a Cypress CY7C68013A (FX2LP) USB
  controller and an FPGA that does the sampling. It has **16 channels**; the highest sample rate depends on how many
  channels are enabled: the enabled channels times the rate may not exceed **300 MHz** (so **100 MHz with up to 3
  channels, 16 MHz with all 16**; the table per channel count is in FR-005). The slowest rate listed by sigrok is
  500 kHz.
- Its inputs accept **-0.9 V to 6 V**; the clone's threshold is about **1.5 V** (it is made for 3.3 V logic). The
  original Logic16 has a threshold that can be set for 1.8 V to 3.6 V systems or for 5 V systems; the wiki does not say
  that the clone can change it.
- It has **no memory for samples**: it streams every sample to the computer while the capture runs, so a computer or USB
  path that does not keep up loses the capture (the board reports that its buffer overflowed). There is **no trigger** in
  the hardware.
- Several board variants are known (an Actel FPGA with on-chip flash; Altera Cyclone FPGAs with the design in an SPI
  flash; boards marked 2014-01-25, 2015-01-08 and 2018). On every clone variant the FPGA design is stored on the board,
  so the computer only has to load the **USB controller's firmware**; the original Saleae Logic16 instead needs the FPGA
  design (a "bitstream") to be uploaded as well, one of two files depending on the threshold.
- The USB controller **holds no firmware of its own**: the computer loads it each time the board is plugged in, after
  which the board disconnects and reappears ("renumeration"). The board's small EEPROM gives it the USB identity
  `21a9:1001` (Saleae's identity) before and after.
- The protocol is the Saleae Logic16 protocol: configuration commands on a bulk command endpoint, "encrypted" with a simple
  series of additions and XORs, and a stream of samples on a bulk endpoint, in which each enabled channel contributes
  16 bits (16 sample points) in turn.
- The firmware that Saleae's software loads is Saleae's own and **may not be redistributed**; sigrok asks its users to
  extract it from Saleae's software (version 1.2.10). An open-source replacement exists: `gregani/la16fw`, under the
  GPL version 2, with the source of both the USB controller firmware and an FPGA design for the original's FPGA, and
  prebuilt binaries in its repository. The sigrok wiki reports that its USB controller firmware works on the 2015-01-08
  and 2018 clone variants with sigrok's driver.
- On the maintainer's machine the board is listed as "Saleae Logic16 USB Logic Analyzer", `21a9:1001`, revision
  `0000`, with no product text and the WinUSB driver bound through an INF from Saleae: the board is plugged in and
  waits for its firmware. It is not wired to the test rig yet.
- **Checked on the maintainer's board during planning (2026-12-08)**: it is the **Actel** variant (PCB marked
  "Saleae16 v4.6 By mcupro", an Actel A3P125 FPGA with on-chip flash). The `la16fw` USB controller firmware, built from
  its source, loads and streams on it at the expected rates, **provided the FPGA is driven with the register layout
  that sigrok calls the "new bitstream" layout**; sigrok's own driver uses the other layout for mcupro boards, which is
  why it captures nothing on this board. The layout was learned by observing the USB exchange of the board's vendor
  software on the maintainer's machine; nothing of that software is used (see the plan's research).

## Clarifications

### Session 2026-12-08

- Q: Where does the firmware the board needs come from? → A: The application ships the open-source USB controller
  firmware of `gregani/la16fw` (GPL version 2), built from its source, so that a board works on a clean system and
  offline; its origin, version and licence are recorded in the plan. Files extracted from Saleae's software are not
  used, and nothing is read from folders of other software.
- Q: Which boards does the driver support? → A: Only the mcupro clones, whose FPGA design is stored on the board. The
  original Saleae Logic16 (which needs the FPGA design uploaded each time) is recognised and refused with a typed error.
- Q: How is the analyzer wired to the Arduino Nano of the rig? → A: Inputs 1 to 8 (application channels 0 to 7) go to
  D2 to D9, as for the WeAct board, and inputs 9 to 16 (channels 8 to 15) go to D10 to D13 and A0 to A3 in order, so
  that the rig tests cover all sixteen channels. The wiring is planned and not made yet.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Capture from a Logic16 clone (Priority: P1)

A user plugs in an mcupro Logic16 clone, starts the application and sees the device in the device list next to the
virtual device, with a name that says what it is. They choose the channels to record (up to sixteen), a sample rate
that the chosen number of channels allows, and the length, press Start, and the signals appear in the signal view
exactly as they do for the other devices: zoom, pan, markers, decoders, saving and opening a session all work on this
capture. The capture is not marked as simulated; the session records that it came from this device.

**Why this priority**: it is the reason the driver exists and one of the three devices the product must support; it is
also the product's first device with 16 channels and rates above 24 MHz.

**Independent Test**: with the device attached (manual) or with a recorded exchange replayed (automated), list devices,
pick the device, configure 16 channels at 1 MHz, capture 100,000 samples and compare the stored capture with the signal
that was fed in; the stored capture equals the input sample for sample. Repeat with 3 channels at 100 MHz.

**Acceptance Scenarios**:

1. **Given** a Logic16 clone that is plugged in and accessible, **When** the user lists the devices, **Then** it appears
   once, with a stable identity and a name that includes the model, and its capabilities are shown: 16 channels, the
   sample rates it supports and how the highest rate depends on the number of channels, no trigger.
2. **Given** the device is selected with a valid configuration, **When** the user presses Start, **Then** the capture
   begins within a short time, samples arrive in the signal view as the capture runs, and the progress is shown.
3. **Given** a running capture, **When** the user presses Stop, **Then** the capture ends promptly, what was captured is
   kept, and the device is ready for the next capture without unplugging it.
4. **Given** a finished capture, **When** the user saves and reopens it, **Then** it opens with every sample unchanged
   and marked as coming from a real device, not simulated.
5. **Given** a configuration the device cannot do (for example 100 MHz with 4 or more channels, a rate not in the list,
   or a channel that does not exist), **When** the user tries to apply it, **Then** it is refused before anything is
   sent to the device, with a message that says what to change (fewer channels or a lower rate).

---

### User Story 2 - First connection: the device prepares itself or says what is missing (Priority: P1)

The board has no firmware when it is plugged in. The user should not need to know that: the application loads what the
board needs, waits for it to come back, and shows the device as ready. When something is missing (the Windows driver is
not installed, a Debian user has no permission to open the device, another program such as PulseView or Saleae's
software holds the device), the application says exactly that and what to do about it, in the user's language.

**Why this priority**: a device that cannot be used on first connection is a device that is not supported; the
actionable error is required by the constitution (Principle VI, device access).

**Independent Test**: with a recorded exchange of a blank board, an already-prepared board, a board that never comes
back, a board whose permissions are refused and a board that is busy, check the outcome of each: ready, ready, a timeout
error, a permission error with the rule to add, an in-use error.

**Acceptance Scenarios**:

1. **Given** a blank board that is plugged in and accessible, **When** the application scans for devices, **Then** the
   firmware is loaded, the device reappears, and it is listed as ready, all within a few seconds and without any dialog,
   and without the list showing it twice or the selected device being lost when the board reappears.
2. **Given** a board that the application already prepared (it was used before and not unplugged), **When** the
   application scans again, **Then** it is used as it is, without loading the firmware again.
3. **Given** a board that already runs a firmware the application did not load (for example one loaded by another
   program), **When** the application first sees it, **Then** it loads its own firmware over it and the board becomes
   ready as in scenario 1; it never captures with a firmware it did not load.
4. **Given** a board that is present but cannot be opened because no driver is installed (Windows) or the user may not
   access it (Debian), **When** the application scans or the user starts a capture, **Then** a typed error says which of
   the two it is and the documentation it points to describes the fix for that system.
5. **Given** the board does not reappear after the firmware was loaded, **When** the allowed time has passed, **Then**
   the user gets a typed error that says the device did not come back and suggests unplugging it, and the application
   is not blocked while it waited.
6. **Given** the device is in use by another program, **When** the user starts a capture, **Then** the error says the
   device is busy and nothing else is affected.

---

### User Story 3 - Failures never lose data or stop the application (Priority: P2)

A cable is pulled in the middle of a capture, the computer is too busy to read the samples in time and the board's
buffer overflows, or a transfer fails. The capture that exists up to that point is kept and clearly flagged as
incomplete with the reason; positions that were never captured are recorded as lost and are never shown as signal; the
application stays responsive; and plugging the device back in makes it usable again without restarting the application.

**Why this priority**: data integrity and stability are non-negotiable (Principle I), and a streaming device at up to
100 MHz overflows whenever the USB path falls behind, so this is the normal failure mode of this hardware.

**Independent Test**: with injected failures in a recorded exchange (unplug, a short read, a timeout, a stalled
transfer, a reported buffer overflow), check after each that the stored samples plus the positions recorded as lost
equal the positions the capture claims, and that the application can start another capture.

**Acceptance Scenarios**:

1. **Given** a running capture, **When** the device is unplugged, **Then** the capture ends with a typed error naming
   the disconnect, the samples captured so far stay available and are marked incomplete, and the device disappears from
   the list.
2. **Given** a running capture, **When** the board reports that its buffer overflowed (or its stream stops), **Then**
   the capture ends with a typed error that says so and suggests fewer channels, a lower rate or another USB port; what
   was captured stays and is marked incomplete; and, for a capture of a set length, the positions never captured are
   recorded as one gap at the end so that the capture never claims samples it does not have.
3. **Given** the device was unplugged during a capture, **When** it is plugged in again, **Then** it is listed again and
   a new capture works without restarting the application.
4. **Given** the driver fails in any way (an error, a panic, a transfer that never returns), **When** it happens,
   **Then** it is contained: the user gets an error, the application does not crash or freeze, and the other devices and
   the virtual device are not affected.

---

### User Story 4 - The driver can be tested without hardware and verified by hand (Priority: P2)

A maintainer changes the driver and runs the test suite on a machine with no device: a recorded exchange with a real
board is replayed to the driver, failures are injected at chosen points, and the shared conformance tests of the device
abstraction run against it. A tester with a real board follows a written procedure to verify the same behaviour on
Windows and on Debian; the maintainer can also run opt-in automated tests on the test rig.

**Why this priority**: the constitution requires every driver to be testable without hardware and to have a documented
manual hardware verification procedure (Principle II); the maintainers have the hardware only occasionally.

**Independent Test**: run the test suite with no device attached; run the manual procedure with a device and record the
result.

**Acceptance Scenarios**:

1. **Given** no device attached, **When** the test suite runs, **Then** the driver passes the shared conformance suite
   and its own tests against the replayed recording, on Windows and on Debian.
2. **Given** a recorded exchange, **When** a failure is injected at each step of a capture, **Then** the outcomes are the
   ones of User Story 3 at every point.
3. **Given** a real board and a signal source of known content, **When** the tester follows the manual procedure,
   **Then** every step has an expected result, and the record of the run can be attached to the pull request.
4. **Given** the maintainer's rig and the opt-in switch set, **When** the hardware tests run, **Then** the test code
   starts a chosen pattern on the Nano, captures it with the analyzer, checks that the captured signal is the pattern on
   every channel wired to the Nano, and stops the Nano afterwards.
5. **Given** no rig or no opt-in switch, **When** the test suite runs, **Then** the hardware tests are skipped with a
   visible reason and the suite still passes.

---

### User Story 5 - Documentation: getting access, and what the device can and cannot do (Priority: P3)

A new user reads one page and learns how to get the device working on Windows 10/11 and on Debian 13: which driver to
install, which access rule to add, what the light on the board means, and what the limits are: 16 channels, the rate
that each number of channels allows, input levels and the fixed threshold, no trigger, no memory (so a slow USB path
ends the capture), and why a hub or a docking station can hurt.

**Why this priority**: the access steps are what stand between a user and a working device (constitution, Hardware
Support & Technology Constraints); the limits prevent wrong conclusions from a capture.

**Independent Test**: a person who has not used the device follows the page on a clean Windows 11 and a clean Debian 13
and gets a capture; the time taken is noted.

**Acceptance Scenarios**:

1. **Given** the documentation, **When** a user follows the Windows steps, **Then** the device can be opened by the
   application, also on a machine where Saleae's software was never installed.
2. **Given** the documentation, **When** a user follows the Debian steps, **Then** the device can be opened without
   administrator rights.
3. **Given** the limits section, **When** a user wonders why 100 MHz is not offered with 16 channels or why a 12 V signal
   must not be connected, **Then** the page answers both.

### Edge Cases

- A board that was prepared by another program (PulseView, Saleae's software) and left running: the application loads
  its own firmware over it when it first sees the board (the USB controller accepts a new firmware at any time); it
  never captures with a firmware it did not load.
- Two Logic16 boards at once: both are listed with stable, distinct identities (their position on the USB bus), and a
  capture on one does not touch the other.
- The board re-enumerates when its firmware is loaded: the device selected before the load must still be the selected
  one after it, and no "device disappeared" for the same physical board reaches the user as a failure.
- The original Saleae Logic16 and the clones share the USB identity `21a9:1001`: a board the driver does not support
  must be told apart and refused with a typed error, never captured from with a wrong setup.
- The rate limit changes with the number of channels: enabling a fourth channel at 100 MHz is refused (or the
  configuration says which rate it would use), never silently captured at a different rate.
- A USB 1.1 port, a hub or a docking station that cannot carry the stream of the chosen rate and channels: the board
  overflows and the capture ends early with the typed error of FR-017, flagged incomplete; it never reports a clean
  capture.
- The firmware image missing, damaged or of a version the driver does not know: a typed error, not a hang, and nothing
  is sent to the board.
- The first chunk of data arriving late, or the board sending nothing: the capture ends with a timeout error after a
  bounded time, not never.
- A capture whose length is reached: the capture finishes by itself and the board is left idle.
- A start while a capture already runs on that board, a stop while idle, a configuration change while running: each is
  refused with the answer the device contract defines.
- The device list is requested while a board is mid-renumeration: the call returns promptly and never blocks on a board
  that does not answer.
- Saleae's own WinUSB INF is already installed (as on the maintainer's machine) or is not: both cases work, and the
  application never depends on Saleae's software being present.

## Requirements *(mandatory)*

### Functional Requirements

**Discovery and identity**

- **FR-001**: The system MUST list a connected Logic16 clone among the capture devices, with a name that includes the
  model, through the common device abstraction, so that no application or interface code depends on this device.
- **FR-002**: Each board MUST have an identity that is stable while it stays plugged in at the same place, including
  across the re-enumeration that loading its firmware causes, and distinct for two boards plugged in at once.
- **FR-003**: Device listing MUST NOT block on a board that does not answer, and a board in the middle of
  re-enumeration MUST NOT make the list wrong for longer than the time re-enumeration is allowed.
- **FR-004**: The driver MUST accept only the USB identity `21a9:1001` and, behind it, only the boards this feature
  supports: the mcupro clones, whose FPGA design is stored on the board. The original Saleae Logic16 MUST be recognised
  and refused with the typed error of an unsupported device. The driver MUST NOT list as ready, configure or capture
  from a board it does not support, and MUST NOT send anything to any other USB device.

**Capabilities and configuration**

- **FR-005**: The driver MUST declare the capabilities of the board: 16 channels, the sample rates it can run (from
  500 kHz up to 100 MHz), the highest rate allowed for each number of enabled channels (the enabled channels times the
  rate at most 300 MHz, so: 100 MHz with up to 3, 50 MHz with up to 6, 40 MHz with 7, 32 MHz with up to 9, 25 MHz with
  up to 12, 20 MHz with up to 15, 16 MHz with 16), no trigger, and an acquisition that streams without memory on the
  device; the core MUST enforce them.
- **FR-006**: A configuration outside the capabilities (a channel above 15, a rate not in the list, a rate above what the
  number of enabled channels allows, no channel enabled) MUST be rejected before anything is sent to the board, with the
  typed error of the device contract, and the message MUST say which change makes it valid.
- **FR-007**: The configuration MUST report the sample rate the board will actually use when it differs from the one
  asked for.
- **FR-008**: The input threshold is fixed by the clone's hardware; the application MUST NOT offer a threshold setting
  for it, and the documentation MUST state the threshold and the input range.

**Preparing the board**

- **FR-009**: A board without firmware MUST be prepared by the system without user action: the firmware is loaded, the
  board is given a bounded time to reappear, and it is then listed as ready; the whole step MUST run off the interface
  thread and MUST NOT block the application.
- **FR-010**: A board that the application prepared and that stayed plugged in MUST be used as it is, without loading
  the firmware again. A board found running a firmware the application did not load in this run (another program's, or
  its own from an earlier run, which cannot be told apart reliably on every system) MUST be prepared again with the
  shipped firmware before it is used; after preparation the driver MUST check that the board answers as the firmware
  and a supported board do, and give a typed error otherwise.
- **FR-011**: The firmware the board needs MUST ship with the application: the open-source USB controller firmware of
  `gregani/la16fw` (GPL version 2), built from its source. It MUST be checked (present, complete, of the version the
  driver knows) before it is sent; a missing or invalid image MUST give a typed error and send nothing to the board.
  The application MUST NOT read firmware from folders of other software (including Saleae's) or from the network.
- **FR-012**: A board that does not reappear within the allowed time MUST give a typed error that says so and suggests
  unplugging it; the allowed time MUST be bounded and stated in the documentation.

**Acquisition**

- **FR-013**: Starting a capture MUST return immediately; all transfers MUST run off the interface thread; samples MUST
  flow into a capture of the signal storage core exactly as for every other device, with progress and events observable.
- **FR-014**: Stopping MUST take effect within the limit the device contract sets for every driver, close the capture
  with what was captured, and leave the board ready for the next one.
- **FR-015**: A capture MUST be able to finish by itself when its configured length is reached.
- **FR-016**: At most one capture runs per board; operations in the wrong state (start while running, stop while idle,
  configure while running) MUST be refused as the device contract defines.
- **FR-017**: When the board reports that its buffer overflowed, or the stream of samples stops before the capture is
  complete, the capture MUST end with a typed error that says so; for a capture of a set length the positions never
  captured MUST be recorded as one gap at the end; the capture MUST be marked incomplete and MUST never be presented as
  clean.
- **FR-018**: The samples stored plus the positions recorded as lost MUST equal the positions the capture claims, for
  every capture and every failure, and a capture with any lost position MUST be marked incomplete.
- **FR-019**: A capture whose first data does not arrive, or whose data stops, within a bounded time MUST end with a
  typed timeout error and keep what it has.
- **FR-020**: Samples MUST be stored in channel order as the user sees them (application channel 0 is the board's first
  input), whatever the order in which the board sends the enabled channels.
- **FR-021**: A capture from this board MUST NOT be marked as simulated, and the session MUST record the device and its
  configuration.

**Failures and containment**

- **FR-022**: On unplugging, a transfer error, a stall, or any driver error, the capture MUST end with a typed error,
  keep the samples captured so far marked incomplete, and leave the application responsive; plugging the board in again
  MUST make it usable without restarting the application.
- **FR-023**: A driver error, panic or transfer that never returns MUST be contained: it MUST NOT crash or freeze the
  application, MUST NOT lose user data, and MUST NOT change the behaviour of any other driver or of the virtual device.
- **FR-024**: Every failure MUST reach the user as a typed error with a stable code and a message in the user's language
  that says what to do; it MUST NOT contain signal data.
- **FR-025**: The errors MUST distinguish at least: no permission to open the device, no driver installed (Windows), the
  device in use by another program, firmware not available or invalid, a board that does not answer as the firmware
  should after preparation, the board did not reappear, the board disconnected, the board's buffer overflowed (or its
  stream stopped), a transfer failed, and the device is not a supported one.

**Device access on the two systems**

- **FR-026**: On Debian, the package MUST install an access rule for `21a9:1001` so that the logged-in user can open the
  board without administrator rights, as it does for the WeAct board; the rule MUST also be available for manual
  installation.
- **FR-027**: On Windows, the board MUST be usable through the WinUSB driver whether it was bound by Saleae's INF or by
  the user following the documentation; the application and the installer install no system driver (as for the WeAct
  board), and the documentation MUST describe the steps.

**Testing and documentation**

- **FR-028**: The driver MUST be testable without hardware: a recorded exchange with the board is replayed to it,
  failures are injected at chosen points (unplug, short read, timeout, stall, panic, hang, a reported overflow), and the
  shared conformance suite of the device abstraction runs against it, on both supported operating systems.
- **FR-029**: The repository MUST contain a manual hardware verification procedure for this device with an expected
  result for each step (list, configure, capture at several rates and channel counts including 3 channels at 100 MHz and
  16 channels at 16 MHz, all sixteen channels, a known signal, stop, unplug, replug, a hub or slow port, a busy device)
  and a place to record the run.
- **FR-030**: The documentation, in English, MUST describe how to get access to the device on Windows 10/11 and on
  Debian 13, the light of the board, the limits of the device (16 channels, the rate for each number of channels, input
  levels and the threshold, no trigger, no memory, hubs and docking stations), the errors of FR-025 with what to do for
  each, and the firmware's origin and licence.
- **FR-031**: Every new user-facing text (error messages, the device name, the notices) MUST exist in the six languages
  of the product and pass the parity check.
- **FR-032**: Adding this driver MUST NOT change the behaviour of the virtual device or of any other driver, and MUST NOT
  change the device contract.
- **FR-033**: Whatever is taken from another project (the firmware image, any protocol knowledge) MUST be recorded with
  its origin, version, licence and reason in the plan; no code of PulseView or libsigrok is to be copied: the driver is
  written from the protocol, and its parsers of data coming from the device are covered by tests of malformed, truncated
  and boundary input.
- **FR-034**: The repository MUST describe the test rig: the wiring table (analyzer input, application channel, Nano
  pin and port bit: inputs 1 to 8 to D2 to D9, inputs 9 to 16 to D10 to D13 and A0 to A3), the program for the Nano
  that produces the chosen patterns on those sixteen pins (extending the WeAct rig's program, which keeps working for
  the WeAct board on D2 to D9), and the way the test code asks the Nano to start and stop a pattern; the documentation
  of the wiring and of loading the program MUST be in English.
- **FR-035**: The automated hardware tests MUST be opt-in: they MUST NOT run unless the maintainer switches them on, MUST
  NOT run in continuous integration, MUST find the Nano's serial port from a setting rather than a value fixed in the
  code, MUST be skipped with a visible reason (not failed) when the rig is absent or the switch is off, and MUST leave
  the Nano and the analyzer idle when they end, also when they fail.

### Key Entities

- **Logic16 device**: a physical board with an identity (its place on the USB bus), a state (found and not yet
  prepared in this run, preparing, ready, failed with a reason such as unsupported, gone), and the capabilities of
  FR-005; "in use" is a property of an open board, not a state of the list.
- **Firmware image**: the program the board's USB controller needs each time it is plugged in; it has an origin, a
  version and a licence, and it is checked before use.
- **Capture configuration**: the enabled channels, the sample rate (and the rate actually used), and the length,
  validated against the capabilities, including the rate limit for the number of channels.
- **Recorded exchange**: a file of what was said between the application and a real board during a capture, used to
  replay the board to the driver and to inject failures.
- **Test rig**: the analyzer wired to the Arduino Nano of the WeAct rig, all sixteen inputs (D2 to D13, A0 to A3); the
  Nano produces known patterns on request and is the signal source of the manual procedure and of the opt-in hardware
  tests.
- **Verification record**: the filled-in result of the manual procedure for one device, one operating system and one
  run.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With the board plugged in and accessible, a user goes from starting the application to a capture showing
  in the signal view in under 15 seconds, including the preparation of a blank board, with no dialog in between.
- **SC-002**: In a capture of 16 channels at 1 MHz of a known signal, and in one of 3 channels at 100 MHz, 100% of the
  stored samples equal the signal that was fed in (replayed recording: sample for sample; real board: on the
  verification procedure).
- **SC-003**: In 100% of the tested failure scenarios (unplug at any point, short read, timeout, stall, a reported
  overflow, a firmware image that is missing or damaged, a board that does not come back, an unsupported board) the
  user gets a typed, explained error, the captured data is kept and marked incomplete where applicable, and the
  application stays responsive.
- **SC-004**: In 100% of tested scenarios the samples stored plus the positions recorded as lost equal the positions the
  capture claims.
- **SC-005**: A requested stop closes the capture within the limit the device contract sets for every driver (100
  milliseconds in the replayed tests).
- **SC-006**: 1,000 injected driver panics and hangs across varied points of an acquisition, preparation and listing
  never crash or freeze the application.
- **SC-007**: With no hardware, the shared conformance suite and the driver's own tests pass on Windows and on Debian in
  the continuous integration.
- **SC-008**: On a real board on a directly connected USB 2.0 port, a 60-second capture at the highest rate for 3, 6, 9
  and 16 channels ends either with every sample, or early with the typed error of FR-017 and the capture flagged
  incomplete with the never-captured positions recorded as a gap at the end; there is no third outcome.
- **SC-009**: A person who has not used the device follows the documentation on a clean Windows 11 and a clean Debian 13
  and gets a first capture in under 10 minutes on each.
- **SC-010**: A hot-plug sequence of 100 rapid plug and unplug events leaves the list showing exactly the boards that
  are present, with no board listed twice, and no application restart is needed.
- **SC-011**: On the maintainer's rig with the hardware tests switched on, every channel wired to the Nano is captured
  with a pattern that equals the one the Nano produced, in 100% of the runs of the hardware tests; on every other
  machine, and in the continuous integration, the same tests are skipped with a reason and the suite passes.

## Assumptions

- The WeAct driver (feature 013) already settled how the project reaches USB devices on both systems, loads FX2
  firmware, records and replays exchanges, and runs opt-in rig tests; this feature reuses those choices and does not
  revisit them unless the Logic16 needs something they do not give.
- The device contract, the acquisition behaviour, the test harness with recorded transports, the error model and the
  storage of lost samples are those of feature 004 and are not changed here.
- The board has no trigger and no memory, so the driver declares no trigger; triggering in the application, if ever
  wanted for this board, is another feature.
- The driver does not install an operating system driver or change system settings; it detects that one is missing and
  says what to do. The Saleae INF that is already installed on the maintainer's machine is one valid way to have WinUSB
  bound, not a requirement.
- Saleae's firmware and FPGA files are not free to redistribute; nothing of Saleae's software is copied into the
  repository or the packages, and the driver does not use them.
- The `gregani/la16fw` firmware is GPL version 2; it runs on the board, not inside the application, and is shipped
  alongside it with its source and notices, as the plan records. The sigrok wiki reports that it works on the
  2015-01-08 and 2018 clone variants; on the maintainer's Actel board it was checked during planning and works with the
  register layout described above.
- The clone variants differ in the FPGA and in where its design is stored; whether every variant uses the same register
  layout as the maintainer's board is not known. The driver supports the layout checked on the maintainer's board; a
  board that does not answer as that layout expects is refused with the typed error of an unsupported device, never
  captured from with a guessed setup.
- Nothing of Saleae's software was or will be copied: during planning the maintainer's own copy of it was run once on
  the maintainer's machine, and its USB exchange with the board was observed to learn the register layout (facts about
  the device, as sigrok learned the protocol); no file of it is kept in the repository or used by the application.
- The Nano of the WeAct rig is the signal source; it is not connected to this analyzer yet, and the wiring of the
  clarification is to be made before the rig tests can run. The Nano's pins can only be
  driven at a few MHz at most, so the rig exercises correctness at modest rates; 100 MHz is verified in the manual
  procedure with a source that can reach it, and is not claimed by the rig.
- The patterns on the Nano are produced by the Nano's own clock, which is not synchronised with the analyzer's: a test
  compares the captured signal with the pattern (its levels and the order and relative spacing of its changes), not
  sample for sample against a computed copy.
- No capture data or telemetry leaves the computer (constitution, privacy).
