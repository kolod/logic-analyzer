# Feature Specification: UART Decoder and Generator

**Feature Branch**: `020-uart-decoder`

**Created**: 2026-12-02

**Status**: Draft

**Input**: User description: "020 uart decoder. Settings: channel; baudrate; bits per frame; stop bits; parity bit; significant bit (LSB/MSB); signal inversion; mode (normal, address indicated by MSB=0, address indicated by MSB=1)."

## Overview

I2C (008) and SPI (019) are buses with a clock line. The oldest and commonest serial link has none:
**UART**, the line that carries debug consoles, GPS receivers, modems, Bluetooth modules and many
microcontroller-to-microcontroller links. Each byte is sent alone, framed by a start bit and one or more stop
bits, at a speed (the baud rate) that the two ends have agreed on beforehand and that the receiver finds
without a clock. This feature adds a **"UART" decoder** that is added to a capture like the I2C and SPI
decoders.

What the user gets:

- **A "UART" decoder** that reads **one channel**: the user says which channel carries the line and how it was
  set up (baud rate, data bits, parity, stop bits, bit order, inversion, and the mode for links that mark
  address frames). A link has a line for each direction; the user adds a decoder for each.
- **A decoder lane** that shows each **frame** as one block with the byte it carries, as its hexadecimal value
  and, when it has one, its character (`0x48 'H'`), in the look of the SPI lane (hexagonal blocks, a shorter
  text when the long one does not fit). In the address modes the block of an address frame is told from the
  block of a data frame by its colour and its text.
- **Overlays on the signal**: a dot at the start of each frame and an arrow at the instant each bit is read, so
  the user can check by eye that the baud rate is right (the arrows sit in the middle of the bits).
- **Honest errors**: a frame whose stop bit is not at the stop level (a framing error), a frame whose parity
  does not match, a line held at the start level for longer than a whole frame (a break) are reported where they
  happen and the decoder carries on. A capture that ends inside a frame shows the frame as incomplete, not as an
  error.
- **A generator for the virtual device**: when a UART decoder is configured on a channel, the virtual device
  produces random but valid serial traffic in the configured setup (reproducible from a seed), with deliberate
  errors on request, so the feature can be tried and tested without hardware (constitution Principle XI).
- **Output ready for stacking**: the decoder hands its frames on to a higher-level decoder (a text console, a
  GPS sentence reader) in the form the framework already defines.

The decoder is added by registering it, as feature 007 promised (`docs/decoder-api.md`); nothing in the
application shell changes.

Out of scope: finding the baud rate from the signal (the user enters it); the electrical levels of RS-232,
RS-422 or RS-485 (the decoder reads the logic levels the analyzer captured, with an inversion option for the
polarity); protocols carried by UART (Modbus, NMEA, AT commands); the two directions of a link in one decoder;
break and idle detection beyond what is stated here; export of the decoded log (feature 009).

## Clarifications

### Session 2026-12-02

- Q: When is a number typed into a number setting (baud rate, data bits) applied? → A: When the field loses the focus or
  Enter is pressed, not at every digit; a step with the buttons or the wheel applies at once. (Applies to the number
  settings of every decoder.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read the bytes of a serial line (Priority: P1)

A user captured the transmit line of a microcontroller that prints text to a debug console, and adds the UART
decoder on that channel. They enter the baud rate the firmware uses and leave the other settings at their
defaults (8 data bits, no parity, 1 stop bit, least significant bit first, line idle high, normal mode). The lane
shows each byte as a block with its value and character, and the text of the console can be read across the
blocks.

**Why this priority**: it is the whole point of the decoder: to read the bytes instead of the waveform.

**Independent Test**: decode a hand-built capture of the bytes `H`, `i`, `\r`, `\n` at 9600 baud and check each
frame's value, its place against the start and stop bits, and the marks.

**Acceptance Scenarios**:

1. **Given** a capture of four frames at 9600 baud with the default settings, **When** the decoder runs with
   9600 as the baud rate, **Then** the lane shows four blocks with the values `0x48`, `0x69`, `0x0D`, `0x0A`,
   each from the start of its start bit to the end of its last stop bit, and printable ones show their
   character.
2. **Given** the same capture, **When** the baud rate is set to 4800, **Then** the frames are not read as the
   same bytes (and framing errors or other values are shown), so a wrong baud rate does not pass unnoticed.
3. **Given** a frame, **When** the decoder runs, **Then** a dot marks the falling edge that begins it and an
   arrow marks each instant a bit was read (the start bit, each data bit, the parity bit if any, each stop bit),
   in the middle of the bit.
4. **Given** frames sent back to back with one stop bit and frames with a pause between them, **When** the
   decoder runs, **Then** both are read; the pause is not a frame.

---

### User Story 2 - Choose how the line was set up (Priority: P1)

The user sets the line up to match the device: the **baud rate** (any rate, 9600 by default), the number of
**data bits** in a frame (5 to 9, 8 by default), the **parity** (none, even, odd, mark or space; none by
default), the number of **stop bits** (1, 1.5 or 2; 1 by default), whether the **least or the most significant
bit** is sent first (least by default), and whether the **signal is inverted** (a line that idles low, as one
captured before a level converter often is). The settings are saved with the session like any other decoder
option, and a change re-runs the decoder under the rules of feature 007.

**Why this priority**: there is no standard setup; the same waveform reads as other bytes under a wrong setting,
so the settings are needed in the first release.

**Independent Test**: decode the same signal under each setting and check that only the matching one gives the
expected bytes and no error.

**Acceptance Scenarios**:

1. **Given** a capture with 7 data bits, even parity and 2 stop bits at 115200 baud, **When** the decoder is set
   to match, **Then** every frame reads without error; **When** any one of the settings is changed, **Then** the
   result differs (wrong values or errors).
2. **Given** the most significant bit first, **When** the decoder runs, **Then** the first bit read after the start
   bit is the top bit of the value, and the value is the bit-reversed value of the same capture read least
   significant bit first.
3. **Given** an inverted line (idle low, start bit high), **When** the setting says inverted, **Then** the frames
   read as they would on the normal line; **When** it does not, **Then** nothing sensible is read.
4. **Given** 1.5 stop bits, **When** a frame is read, **Then** it ends one and a half bit times after its last data
   (or parity) bit, and the next start bit may follow at once.
5. **Given** a value outside the range of a setting (0 baud, 4 or 10 data bits), **When** it is entered, **Then** it
   is refused with a message that says the range, and the old value stays.
6. **Given** the user changes any setting, **When** the change is made, **Then** the decoder runs again (the old
   results stay, flagged as outdated, until the new ones replace them) and the choice is restored when the
   session is reopened.

---

### User Story 3 - Test the decoder against traffic the virtual device made (Priority: P1)

With the virtual device, the user adds a UART decoder on a channel and sets it up, and the device produces
random but valid serial traffic in that setup, repeatable from a seed. The decoder reads it back and shows
exactly the bytes that were generated.

**Why this priority**: constitution Principle XI requires a generator for every decoder the virtual device can
feed, and it makes the decoder testable by everyone without a device.

**Independent Test**: for many seeds and every combination of baud rate, data bits, parity, stop bits, bit order
and inversion, generate a capture and check that the decoded frames equal the generated ones.

**Acceptance Scenarios**:

1. **Given** the virtual device with a UART decoder on one channel, **When** a capture is made, **Then** the
   channel carries serial frames in the configured setup and the decoder shows the generated bytes with no errors.
2. **Given** the same seed and setup, **When** the capture is made twice, **Then** the two captures are identical.
3. **Given** the baud rate is a rate that does not divide the sample rate (115200 baud sampled at 1 MHz: 8.68
   samples to a bit), **When** a long burst is decoded, **Then** every byte is read right (the timing does not drift).
4. **Given** the generator is told to plant errors, **When** the capture is decoded, **Then** each planted error is
   reported where it was planted and nowhere else.
5. **Given** two UART decoders on two channels, **When** a capture is made, **Then** each channel carries its own
   traffic (a console in each direction), independent of the other.

---

### User Story 4 - See the errors and the breaks (Priority: P2)

When the line misbehaves the decoder says so where it happens and goes on: a stop bit that is not at the stop
level (a framing error: the usual sign of a wrong baud rate or setup), a parity bit that does not match the data,
a line held at the start level for a whole frame or more (a break, shown once as a break, not as a run of zero
bytes with framing errors), a short dip of the idle line that is not a start bit (ignored). A capture that ends
inside a frame shows the frame as incomplete, not as an error of the decoder.

**Why this priority**: a decoder that hides a bad frame is worse than none; but the good case comes first.

**Independent Test**: decode hand-built captures with each fault and check the message, its place, and that the
frames before and after it are read.

**Acceptance Scenarios**:

1. **Given** a frame whose stop bit is at the start level, **When** it is decoded, **Then** its block is red with a
   framing error at the stop bit's place, and the frames after it are read.
2. **Given** parity even and a frame whose parity bit is wrong, **When** it is decoded, **Then** the block is red
   with a parity error at the parity bit's place, the value is still shown.
3. **Given** the line held at the start level for twenty bit times, **When** it is decoded, **Then** one break is
   shown over that time and no bytes are read from it, and the frame after the line returns to idle is read.
4. **Given** a dip of the idle line shorter than half a bit, **When** it is decoded, **Then** it is ignored without
   any mark.
5. **Given** a capture that ends inside a frame, **When** it is decoded, **Then** the frame is shown incomplete
   (grey), not as an error.
6. **Given** the line is already low when the capture begins, **When** it is decoded, **Then** nothing is read until
   the line has been idle for at least one bit time (the decoder cannot know where in a frame the capture began).

---

### User Story 5 - Links that mark address frames (Priority: P2)

On a multi-drop link a frame can mark an address: the most significant bit of the frame says whether it is an
address (the node to talk to) or data for it. The user chooses the mode **address indicated by MSB = 0** or
**address indicated by MSB = 1** (the **normal** mode has no such flag). In those modes the lane shows an address
frame as `Address 0x05` in one colour and a data frame as `Data 0x41` in another, so a conversation is read at a
glance; the most significant bit is the flag and is not part of the value shown.

**Why this priority**: it is a feature of many industrial and microcontroller links, and cheap once the frames are
read; the normal mode already serves most users.

**Independent Test**: decode a capture with address and data frames in each mode and check the kind, the colour,
and the value of each.

**Acceptance Scenarios**:

1. **Given** the mode address-indicated-by-MSB = 1 and 9 bits per frame, **When** a frame whose ninth bit is 1 and
   low eight bits are `0x05` arrives, **Then** it is shown as `Address 0x05`; a frame whose ninth bit is 0 and low
   bits `0x41` as `Data 0x41`.
2. **Given** the mode address-indicated-by-MSB = 0, **When** the same frames arrive, **Then** the roles are
   exchanged (ninth bit 0 is the address).
3. **Given** the normal mode, **When** the same frames arrive, **Then** each is shown as an ordinary byte with the
   whole value (nine bits).
4. **Given** the address modes and 8 bits per frame, **When** a frame arrives, **Then** its top bit is the flag and
   the value shown is the low seven bits.

---

### User Story 6 - Build on the result (Priority: P3)

A developer writing a decoder for a protocol carried over UART (a text console, a GPS reader) wants to read bytes,
not signals. The UART decoder offers its results to a stacked decoder as a sequence of items: for each frame, its
value, its kind (a byte, an address or a data frame), its flags (parity or framing error), and its exact position,
and for each break, its extent; a stacked decoder on it receives these and nothing else.

**Why this priority**: invisible to the user in this feature, cheap to get right now and expensive to change once
another decoder depends on it.

**Independent Test**: stack a test-only decoder on the UART decoder and check that it receives the items, in order,
with the values and positions the lane shows.

**Acceptance Scenarios**:

1. **Given** a stacked decoder on a UART decoder, **When** both run, **Then** the stacked decoder receives the frames
   and the breaks, in order, with their values, kinds, flags and spans, and nothing else.

---

### Edge Cases

- A baud rate so high for the sample rate of the capture that a bit is fewer samples than the decoder needs to
  read it reliably: the decoder says so once, in its lane, and reads nothing; it does not guess.
- A baud rate that does not divide the sample rate: the instant each bit is read is worked out from the start
  edge exactly (a fraction of a sample is kept), so a long burst does not drift.
- A frame sent a little faster or slower than the set rate (the clocks of two devices differ): read correctly
  within a stated tolerance (SC-004); beyond it the frame is read wrong or as a framing error.
- Frames with no pause between them (the stop bit and the next start bit meet): read.
- The start bit's falling edge is followed by a rise before the middle of the bit (a glitch): the start is
  discarded without a mark and the decoder waits for the next edge.
- Parity "none" with a frame whose parity position holds data: there is no parity position; it is a data bit or a
  stop bit by the setting. Parity mark or space: the bit is expected always 1 or always 0.
- 9 data bits, and the address modes with any frame length: the value is up to 9 bits.
- Samples lost in the capture (a gap): the frame in progress is shown incomplete and the decoder resynchronises
  after the gap on an idle line.
- A very long capture or many frames: decoding is in the background, cancellable and bounded in memory, as for
  I2C and SPI.
- The same channel chosen by two decoders (two readings of one line, with different settings): allowed, each
  reads it by its own settings.
- A channel the capture does not have: refused at setup with a message, as for other decoders.

## Requirements *(mandatory)*

### Functional Requirements

**Decoder and settings**

- **FR-001**: The application MUST offer a "UART" decoder, selectable in the same way as the I2C and SPI
  decoders, with one required signal, the line, assigned to one channel of the capture.
- **FR-002**: The decoder MUST offer the settings, with these defaults: baud rate (a whole number of bits per
  second at least 1; 9600), data bits per frame (5 to 9; 8), parity (none, even, odd, mark, space; none), stop bits
  (1, 1.5, 2; 1), bit order (least significant bit first or most significant first; least first), signal inverted
  (no), mode (normal, address indicated by MSB = 0, address indicated by MSB = 1; normal). Settings follow the rules
  for options of feature 007: validated with a message that names the range, saved with the session, a change
  re-runs the decoder.
- **FR-003**: A frame MUST be read as the line at its idle level, then a start bit (the other level) of one bit
  time, the data bits in the configured order, the parity bit if the parity is not none, and the stop bits; a bit
  MUST be read at the middle of its bit time, counted from the falling edge (the rising edge, if inverted) that
  begins the start bit. The idle level is high, or low when the signal is inverted.
- **FR-004**: The bit times MUST be worked out exactly from the baud rate and the sample rate of the capture, so
  that there is no drift however many frames follow each other, and the result MUST NOT depend on how the capture
  is divided into chunks or on how fast it grows (the resumable behaviour of feature 007).
- **FR-005**: A start bit MUST be accepted only if the line is still at the start level at the middle of the
  start bit; a shorter dip is ignored without any annotation.
- **FR-006**: The decoder MUST synchronise before it decodes: it reads a frame only after the line has been seen
  at its idle level for at least one bit time (at the beginning of the capture, after a gap, and after a break), and
  until then ignores edges without any annotation.
- **FR-007**: The decoder MUST say once, in its lane, when the baud rate leaves fewer samples to a bit than it
  needs to read reliably (the least number is defined in the plan), and MUST read nothing then.

**Display and marks**

- **FR-008**: In its lane the decoder MUST show each frame as one block, from the start of its start bit to the end
  of its last stop bit, drawn as the hexagon of feature 019's lane, with the value in hexadecimal at the width of
  the data bits and, for a value of printable ASCII, its character in quotes; the text of a block MUST be, longest
  first, value and character, the value, the digits of the value, and a block shows the first that fits entirely
  and no text when none does.
- **FR-009**: In the address modes the decoder MUST show an address frame and a data frame in different colours
  and with the words *Address* and *Data* in the long form of the text; the most significant bit of the frame is
  the flag and is not part of the value shown. In the normal mode a frame is a byte with its whole value.
- **FR-010**: The decoder MUST draw overlays on the channel of the line: a dot at the first sample of every start
  bit that is accepted, and an arrow at the sample at which each bit (start, data, parity, stop) is read.
  Overlays MUST be placed exactly on the sample of the event.

**Errors**

- **FR-011**: The decoder MUST report, at the place they occur and with a message that says what was wrong: a stop
  bit that is not at the stop level (a framing error, at the stop bit), a parity bit that does not match (a parity
  error, at the parity bit; the value is shown); and MUST continue after each. A frame with both is shown with both.
- **FR-012**: The decoder MUST report a line held at the start level for at least a whole frame (the start bit, the
  data, the parity and the stop bits) as one **break** over that time, MUST NOT read frames from it, and MUST
  resynchronise (FR-006) when the line returns to idle.
- **FR-013**: A capture that ends inside a frame MUST show the frame as incomplete, not as an error of the decoder;
  samples lost inside a frame MUST end it incomplete at the gap and the decoder MUST resynchronise after the gap.
- **FR-014**: A decoder fault, panic, hang or excessive memory use MUST be contained and reported without
  affecting the capture or other decoders, and decoding MUST run in the background and be cancellable
  (constitution Principle IX).

**Generator**

- **FR-015**: When a UART decoder is configured on a channel of the virtual device, the device MUST generate valid
  serial traffic on it in the configured setup: frames of random bytes with the configured baud rate (as exactly as
  the sample rate allows), data bits, parity, stop bits, bit order, inversion and mode (in an address mode a mix of
  address and data frames), with idle times of random length between them, from a seed so that the same seed and
  setup give the same signal.
- **FR-016**: The generator MUST be able to plant errors on request (a wrong stop bit, a wrong parity bit, a break),
  and the number planted MUST be known so a test can compare it with the errors the decoder reports.
- **FR-017**: The signals the generator makes MUST be labelled as simulated in the interface, in captures and in
  exports, as for the other generators (constitution Principle XI).
- **FR-018**: Several UART decoders on different channels MUST each get their own generated traffic. (Decoders that
  share a channel read the same traffic; the generator makes one signal for it.)

**Stacking and neighbours**

- **FR-019**: The decoder MUST offer its results to a stacked decoder as items: a frame (its value, its kind, its
  parity and framing flags, its span) and a break (its span); a stacked decoder on it receives these items and
  nothing else.
- **FR-020**: Adding the decoder MUST NOT change the application shell, the host API or the file formats beyond
  what registering a decoder does; its settings and results are saved with the session by the rules of feature 007.
- **FR-021**: The decoder's name, settings, messages and the texts of its annotations MUST be translated into every
  language the application ships with (constitution Principle VII).
- **FR-022**: The decoder MUST have tests with recorded signals, including malformed and truncated input, and a round
  trip with its generator over many seeds and all combinations of its settings (constitution Principles III and IX).

### Key Entities

- **Frame**: one byte sent on the line: the start bit, the data bits, the parity bit if any, the stop bits; has a
  value, a kind (byte, address or data), a flag for each of a parity and a framing error, and a span in time.
- **Break**: the line held at the start level for at least a frame; has a span in time.
- **UART setup**: the channel and the settings of one decoder instance: baud rate, data bits, parity, stop bits,
  bit order, inversion, mode.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user with a capture of a serial line can add the decoder, choose the channel and the baud rate and
  read the first bytes in under one minute, without reading documentation.
- **SC-002**: For every combination of 5 to 9 data bits, the five parities, the three stop-bit counts, both bit
  orders, both polarities and the three modes, with baud rates that divide the sample rate and rates that do not
  (including 115200 at 1 MHz and 3 000 000 at 24 MHz), a generated capture decodes into exactly the generated
  frames in 100% of the seeds tried (at least a thousand seeds in the test suite).
- **SC-003**: Under a setting that does not match the signal, the decoded frames differ from the generated ones in
  every combination tried, so a wrong setting cannot pass unnoticed.
- **SC-004**: Frames sent with a bit time up to 2% longer or shorter than the set one are read correctly in 100% of
  the cases tried.
- **SC-005**: Every planted error is reported exactly once and at its place, and a capture without planted errors
  has none reported, in 100% of the seeds tried.
- **SC-006**: The result for a capture is identical whether decoded in one pass or in pieces, in 100% of the cases
  tried.
- **SC-007**: Decoding a capture of 100 million samples does not block the interface and can be cancelled in under
  one second, and the display of the decoder's lane and overlays stays as responsive as for the I2C and SPI
  decoders on the same capture.

## Assumptions

- Features 007, 008 and 019 are merged: the decoder contract (`docs/decoder-api.md`), the model of a real decoder,
  its generator and its tests (008), and the hexagonal blocks with the shorter forms of their text (019) are the
  ones this decoder is built on.
- "Bits per frame" in the description means the data bits (the start, parity and stop bits are not counted), from
  5 to 9, as the controllers' settings give it.
- The baud rate is entered by the user as a number; the decoder does not find it from the signal. A rate of up to
  a third of the sample rate can be read; the least number of samples to a bit is fixed in the plan.
- The parity choices are the usual five (none, even, odd, mark, space); the stop bits are 1, 1.5 and 2.
- In the address modes the most significant bit of the frame (the last data bit sent least significant first, the
  first sent most significant first, as the bit order says; for 9 bits, the ninth) is the address flag, as on
  multi-processor links; it is not part of the value shown, so with 9 bits the value is 8 bits and with 8 bits 7.
- One decoder reads one line. A link with two directions is read with two decoders.
- The line idles at the logic level the analyzer captured: high, or low when "inverted" is on. Voltage levels are
  not interpreted.
- A break is a line held at the start level for at least as long as a frame with all its bits (start, data, parity
  and the stop bits).
- The generator chooses its own idle times and the share of address frames in an address mode; the user does not
  set them. The set of planted errors and the mapping of an error rate to a probability are defined in the plan;
  they do not change what a user sees of the decoder.
- Exporting the decoded log (feature 009) and the first decoder on top of UART are separate features; this
  feature's stacking test uses a test-only decoder.
- Translations are machine drafts reviewed by the owner before release, as for earlier features.
