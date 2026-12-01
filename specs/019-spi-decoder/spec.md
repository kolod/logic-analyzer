# Feature Specification: SPI Decoder and Generator

**Feature Branch**: `019-spi-decoder`

**Created**: 2026-12-01

**Status**: Draft

**Input**: User description: "019 SPI decoder. The settings include: MOSI (choice of a channel); MISO (choice of a channel); Clock (choice of a channel, not required); Enable (choice of a channel); Significant Bit (MSB/LSB); Bits per Transfer (1..64, 8 by default); Clock State (CPOL=0/1); Clock Phase (CPHA=0/1); Enable Line (active low/high)."

## Overview

I2C (feature 008) reads a two-wire bus. The other protocol a logic analyzer is most often pointed at is
**SPI**, the four-wire bus that connects flash memories, displays, ADCs, radios and sensors: a clock, one
data line from the controller (MOSI), one from the target (MISO), and a line that selects the target
(enable, also called chip select). This feature adds an **"SPI" decoder** that is added to a capture like
the I2C decoder.

What the user gets:

- **An "SPI" decoder** with the settings below. The user says which channels carry the clock, the enable
  line and one or both data lines (MOSI, MISO), and how the bus is set up (bit order, number of bits in a word, clock polarity,
  clock phase, polarity of the enable line).
- **A decoder lane** that shows each **frame** (the time the enable line is active) and, in it, each
  **word** of the configured number of bits, with the value that went out on MOSI and the value that came
  in on MISO (those of the two lines that were given).
- **Overlays on the signals**: a mark on the clock at each edge where the data lines are read, and a point
  on the enable line where a frame begins and ends, so the user can check by eye that the decoder looked
  at the right place.
- **Honest errors**: a frame that ends in the middle of a word, a clock that is not at its idle level when
  the frame begins, a capture that ends inside a frame are reported where they happen, and the decoder
  carries on.
- **A generator for the virtual device**: when an SPI decoder is configured on the channels, the virtual
  device produces random but valid SPI traffic in the configured mode (reproducible from a seed), with
  deliberate errors on request, so the feature can be tried and tested without hardware (constitution
  Principle XI).
- **Output ready for stacking**: the decoder hands its words on to a higher-level decoder (a flash
  memory, for example) in the form the framework already defines.

The decoder is added by registering it, as feature 007 promised (`docs/decoder-api.md`); nothing in the
application shell changes.

Out of scope: protocols built on SPI (SD card, flash commands, displays); SPI with more than one data
line in each direction (dual, quad); detecting the bus speed or checking its timing; decoding without a clock; export of the decoded log (feature 009).

## Clarifications

### Session 2026-12-01

- Q: Which signals are required? The description marks Clock as "not required". → A: Clock is required; MOSI and MISO are each optional, but at least one of them must be given (a one-way transfer needs only one data line).
- Q: Is the enable line required? → A: No (the owner's change after the first release of the spec). Without it the whole capture is one frame that began before it, and the words follow one another from the first reading edge; the dots on the enable line are not drawn.
- Q: How are the words drawn? → A: As hexagons with a point at each end, `<  MOSI: 0x9F  >`, in a row for MOSI and a row for MISO; when the text does not fit, the name of the line is left out (`0x9F`), and when that does not fit either, the `0x` (`9F`); when not even that fits, no text. The point at each end has an angle of 120 degrees. A word does not begin earlier than one clock pulse width before its first reading edge, nor end later than one pulse width after its last, so a pause of the clock (a long enable time before the clock starts, a gap between two words, the end of a frame) is not drawn as part of a word.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read the words of an SPI transfer (Priority: P1)

A user captured an SPI bus on four channels and adds the SPI decoder. They choose the four channels (the
clock, the enable line, MOSI and MISO) and leave the other settings at their defaults (most significant bit first, 8 bits, clock idle low, data read
on the rising edge, enable active low). The lane has one row for MOSI and one for MISO: in each, the
words of every frame side by side, with the value on that line.

**Why this priority**: it is the whole point of the decoder: to see the bytes instead of the waveforms.

**Independent Test**: decode a hand-built capture of one frame of three bytes (for example a flash
"read ID" command and its answer) and check each word's two values and its place against the clock edges.

**Acceptance Scenarios**:

1. **Given** a capture with one frame of three 8-bit words, **When** the decoder runs with the default
   settings, **Then** the lane shows one frame with three words, each with its MOSI value and its MISO
   value, in order, placed over the eight clock pulses of the word.
2. **Given** two frames separated by the enable line going inactive, **When** the decoder runs, **Then** the
   lane shows two frames, and the first word of the second frame does not continue the last word of the
   first.
3. **Given** clock edges while the enable line is inactive, **When** the decoder runs, **Then** they are
   ignored without any annotation.

---

### User Story 2 - Choose how the bus is read (Priority: P1)

The user sets the way the bus is read to match the device: the clock polarity (idle low or high) and phase
(data read at the first or the second edge of a pulse), which together make the four SPI modes; whether
the most significant or the least significant bit comes first; the number of bits in a word, from 1 to 64
(8 by default); and whether the enable line is active low or high. The settings are saved with the session
like any other decoder option, and a change re-runs the decoder under the rules of feature 007.

**Why this priority**: SPI has no standard mode; the same bytes decode to different words under a wrong
setting, so the settings are needed in the first release. P1 because without them most real devices read
wrongly.

**Independent Test**: decode the same capture under each of the four modes and both bit orders and check
that only the setting that matches the signal gives the expected words, and that the data bits are read at
the edge the mode defines.

**Acceptance Scenarios**:

1. **Given** a capture in mode 0 (clock idle low, data read on the rising edge), **When** the decoder is set
   to mode 0, **Then** the words are the expected ones; **When** it is set to mode 1, 2 or 3, **Then** the
   words differ (and the clock marks sit on other edges).
2. **Given** the least significant bit first, **When** the decoder runs, **Then** the first bit read is the
   lowest bit of the word, and the value shown equals the byte-reversed value of the same capture read most
   significant bit first.
3. **Given** 12 bits per word, **When** the decoder runs, **Then** each word covers twelve clock pulses and is
   shown as a 12-bit value; with 1 bit, each pulse is a word; with 64 bits, the value shows all 64 bits.
4. **Given** an enable line that is active high, **When** the setting matches, **Then** frames are the times it
   is high; with the wrong setting the frames are the times between them.
5. **Given** a setting outside its range (0 or 65 bits), **When** it is entered, **Then** it is refused with a
   message that says the range, and the old value stays.
6. **Given** the user changes any setting, **When** the change is made, **Then** the decoder runs again (the old
   results stay, flagged as outdated, until the new ones replace them) and the choice is restored when the
   session is reopened.

---

### User Story 3 - Test the decoder against traffic the virtual device made (Priority: P1)

With the virtual device, the user adds an SPI decoder, chooses the channels and the settings, and the device
produces random but valid SPI frames in that mode, repeatable from a seed. The decoder reads them back and
shows exactly the words that were generated.

**Why this priority**: constitution Principle XI requires a generator for every decoder the virtual device can
feed, and it makes the decoder testable by everyone without a bus.

**Independent Test**: for many seeds and every combination of mode, bit order and word size, generate a
capture and check that the decoded words equal the generated ones.

**Acceptance Scenarios**:

1. **Given** the virtual device with an SPI decoder configured on four channels, **When** a capture is made,
   **Then** the signals on them are SPI frames in the configured mode, and the decoder shows the generated
   words with no errors.
2. **Given** the same seed and settings, **When** the capture is made twice, **Then** the two captures are
   identical.
3. **Given** the decoder settings are changed to another mode after the capture, **When** the decoder runs
   again, **Then** the words differ from the generated ones (the generator is not forgiving).
4. **Given** the generator is told to plant errors, **When** the capture is decoded, **Then** each planted error
   is reported where it was planted and nowhere else.

---

### User Story 4 - See the errors (Priority: P2)

When the bus misbehaves the decoder says so where it happens and goes on: a frame that ends before the last
word has all its bits, a clock that is not at its idle level when the frame begins (usually a wrong clock
polarity setting), a capture that ends inside a frame (shown as incomplete, not as an error of the decoder).

**Why this priority**: a decoder that hides a broken frame is worse than none; but the good case comes first.

**Independent Test**: decode hand-built captures with each fault and check the message, its place, and that
the words before and after it are decoded.

**Acceptance Scenarios**:

1. **Given** a frame of 20 clock pulses with 8 bits per word, **When** it is decoded, **Then** two words are
   shown and the last four bits are reported as an incomplete word at their place, with the bits read so far.
2. **Given** the clock is high when the enable line becomes active and the clock idle level is set to low,
   **When** it is decoded, **Then** an error says that the clock was not idle at its set level when the frame
   began, at that place, and decoding continues.
3. **Given** a capture that ends while the enable line is active, **When** it is decoded, **Then** the frame is
   shown as incomplete.
4. **Given** a frame with no clock pulse at all, **When** it is decoded, **Then** the frame is shown, empty,
   with no word and no error.

---

### User Story 5 - Build on the result (Priority: P3)

A developer writing a decoder for a device on SPI (a flash memory, for example) wants to read words, not
signals. The SPI decoder offers its results to a stacked decoder as a sequence of items: the start of a
frame, each word with its MOSI and MISO value and its exact position, and the end of a frame.

**Why this priority**: invisible to the user in this feature, cheap to get right now and expensive to change
once another decoder depends on it.

**Independent Test**: stack a test-only decoder on the SPI decoder and check that it receives the items,
in order, with the values and positions the lane shows.

**Acceptance Scenarios**:

1. **Given** a stacked decoder on an SPI decoder, **When** both run, **Then** the stacked decoder receives the
   frame starts and ends and the words with the values of the data lines given, and nothing else.

---

### Edge Cases

- Only one data line is given (a write-only or a read-only device): the words show the one value; the other
  is not shown, and the decoder reports nothing about it.
- Neither MOSI nor MISO is given: refused at setup with a message, as is a missing Clock.
- No enable line: the whole capture is one frame; a glitch of the clock shifts every word after it, and the
  decoder cannot tell (there is nothing to resynchronise on).
- A word whose bits are fewer than the setting at the end of a frame: reported, never padded silently.
- Two frames with no clock between them, or an enable line that glitches shorter than one clock pulse: shown
  as frames; the glitch frame has no words.
- The enable line is active at the very beginning of the capture: the frame begins at the first sample and
  is shown as having begun before the capture (its start is not known).
- MISO is high-impedance (floating) in the capture: its values are read as the levels the capture has; the
  decoder does not judge them.
- Clock edges during the time the enable line goes inactive: the edge at the same sample as the end of the
  frame is not read.
- The same channel is chosen for two signals, or a channel is chosen that the capture does not have: refused
  at setup with a message, as for other decoders.
- A very long capture or very many frames: decoding is in the background, cancellable and bounded in memory,
  as for I2C.
- 64-bit words: values wider than 32 bits are shown whole and exactly, in the same number base.
- Words per frame in the thousands: the lane stays readable zoomed out (as for other decoders: text hidden
  when it does not fit).

## Requirements *(mandatory)*

### Functional Requirements

**Decoder and settings**

- **FR-001**: The application MUST offer an "SPI" decoder, selectable in the same way as the I2C decoder, with
  the signals MOSI, MISO, Clock and Enable. Each is assigned to one channel of the capture.
  Clock MUST be given; MOSI and MISO are each optional, but at least one of them MUST be given; Enable is
  optional (see FR-003).
  A setup that breaks this, or that gives one channel to two signals, MUST be refused with a message that
  names the problem.
- **FR-002**: The decoder MUST offer the settings: bit order (most significant bit first, or least
  significant first; default most significant first), bits per word (a whole number from 1 to 64; default
  8), clock polarity CPOL (idle low = 0, idle high = 1; default 0), clock phase CPHA (0 or 1; default 0),
  and enable polarity (active low or active high; default active low). Settings follow the rules for options
  of feature 007: validated with a message that names the range, saved with the session, a change re-runs the
  decoder.
- **FR-003**: A frame MUST be the time the enable line is at its active level. Without an enable line the
  whole capture MUST be one frame that began before it: the words are counted from the first reading edge
  and follow one another across the pauses of the clock, and a word not finished when the capture ends is
  shown incomplete (not as an error). Clock edges outside a frame
  MUST be ignored without any annotation, mark or notice.
- **FR-004**: Within a frame the decoder MUST read MOSI and MISO at the **sampling edge** of each clock pulse:
  with CPHA = 0 the first edge of the pulse (the one that leaves the idle level), with CPHA = 1 the second.
  That is, in CPOL = 0 mode with CPHA = 0 the rising edge, CPOL = 0 with CPHA = 1 the falling edge, CPOL = 1
  with CPHA = 0 the falling edge, CPOL = 1 with CPHA = 1 the rising edge.
- **FR-005**: The decoder MUST group the bits read in a frame into words of the configured number of bits, in
  the configured bit order, separately for MOSI and MISO, and MUST show for each word the value of each data line that was given.
- **FR-006**: In its lane the decoder MUST have one row for MOSI and one for MISO, each a row of blocks: every
  word of every frame is a block over the clock pulses of its bits in the row of each data line that is given,
  with the value on that line as text. The blocks MUST be drawn as hexagons with a point of 120 degrees at each end. A block MUST begin no earlier than one clock pulse width before the first reading edge of its word and end no later than one pulse width after the last, so that a pause of the clock is not drawn as part of the word. There
  is no block for the frame itself: the dots of FR-007 mark where a frame begins and ends. The text of a
  block MUST be, longest first: the name of the line and the value (`MOSI: 0x9F`), the value (`0x9F`), the
  digits of the value (`9F`); a block shows the first of these that fits entirely, and no text when none
  does. Values are in hexadecimal with the width of the word.
- **FR-007**: The decoder MUST draw overlays on the signal channels: a mark on the Clock channel at every edge
  at which the data lines are read, and a point on the Enable channel at the start and at the end of every
  frame. Overlays MUST be placed exactly on the sample of the event.

**Errors**

- **FR-008**: The decoder MUST report, at the place they occur and with a message that says what was wrong:
  a frame that ends before the last word has all its bits (the bits read are shown), and a clock that is not at
  its set idle level when the frame begins. It MUST continue decoding after each. A capture that ends inside a
  frame MUST show the frame as incomplete, not as an error of the decoder.
- **FR-009**: The decoder MUST NOT depend on how the capture is divided into chunks or on how fast it grows:
  the result for a given signal MUST be the same decoded in one pass, in pieces or while the capture is still
  growing (the resumable behaviour of feature 007).
- **FR-010**: A decoder fault, panic, hang or excessive memory use MUST be contained and reported without
  affecting the capture or other decoders, and decoding MUST run in the background and be cancellable
  (constitution Principle IX).

**Generator**

- **FR-011**: When an SPI decoder is configured on channels of the virtual device, the device MUST generate valid
  SPI traffic on them in the configured mode, bit order, word size and enable polarity: frames of random
  words, MISO answering MOSI (for the lines that are given), from a seed so that the same seed and settings give the same signal.
- **FR-011a**: When several SPI decoders share the same clock channel (the same MOSI and MISO lines, and each its
  own enable channel: several devices on one bus), the virtual device MUST generate one bus for all of them, as
  a master would that addresses the devices in turn: in each slot of time one device is selected, its enable
  line is active during its frame and the enable lines of the others are inactive, and the frame follows the
  settings of the selected device (its mode, bit order and word size). Which device is addressed in a slot
  comes from the seed. Each decoder then shows the frames of its own device and ignores the others.
- **FR-012**: The generator MUST be able to plant errors on request (a frame that ends inside a word, a clock
  that is not idle at the start), and the number planted MUST be known so a test can compare it with the errors
  the decoder reports.
- **FR-013**: The signals the generator makes MUST be labelled as simulated in the interface, in captures and in
  exports, as for the other generators (constitution Principle XI).

**Stacking and neighbours**

- **FR-014**: The decoder MUST offer its results to a stacked decoder as items: frame start, word (with MOSI
  and MISO values, and position), frame end; a stacked decoder on it receives these items and nothing else.
- **FR-015**: Adding the decoder MUST NOT change the application shell, the host API or the file formats beyond
  what registering a decoder does; its settings and results are saved with the session by the rules of feature
  007.
- **FR-016**: The decoder's name, settings, messages and the texts of its annotations MUST be translated into
  every language the application ships with (constitution Principle VII).
- **FR-017**: The decoder MUST have tests with recorded signals, including malformed and truncated input, and a
  round trip with its generator over many seeds and all combinations of its settings (constitution Principles III
  and IX).

### Key Entities

- **Frame**: the time the enable line is active; has a start, an end (or none, if the capture ends first) and
  a list of words.
- **Word**: the bits read in a frame in groups of the configured size; has a place in time, a MOSI value and/or
  a MISO value (those given), and a bit count (less than the setting for an incomplete word).
- **SPI setup**: the channels and settings of one decoder instance: bit order, bits per word, clock
  polarity, clock phase, enable polarity.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user with a capture of an SPI bus can add the decoder, choose the channels and see the words of
  the first frame in under one minute, with the default settings, without reading documentation.
- **SC-002**: For every combination of the four modes, both bit orders, both enable polarities and word sizes
  1, 7, 8, 12, 32 and 64, a generated capture is decoded into exactly the generated words in 100% of the seeds
  tried (at least a thousand seeds in the test suite).
- **SC-003**: Under a setting that does not match the signal, the decoded words differ from the generated ones
  in every combination tried, so a wrong setting cannot pass unnoticed.
- **SC-004**: Every planted error is reported exactly once and at its place, and a capture without planted
  errors has none reported, in 100% of the seeds tried.
- **SC-005**: The result for a capture is identical whether decoded in one pass or in pieces, in 100% of the
  cases tried.
- **SC-006**: Decoding a capture of 100 million samples does not block the interface and can be cancelled in
  under one second, and the display of the decoder's lane and overlays stays as responsive as for the I2C
  decoder on the same capture.

## Assumptions

- Decoders that share a clock channel are the devices of one bus for the generator. A decoder with no enable
  line cannot be told apart from the others, so when some decoders of a bus have an enable line only those are
  generated, and a decoder without one reads whatever the bus carries.

- Feature 007 is merged and its decoder contract (`docs/decoder-api.md`) is the one this decoder is written
  against; feature 008 (I2C) is the model for the way a real decoder, its generator and its tests are built, and
  feature 016 for the block style of the lane.
- Frames are delimited by the enable line; without one the capture is a single frame (FR-003). The clock is
  required, since no bit can be read without it (see Clarifications).
- Both data lines, when given, are read at the same sampling edge; the values are shown for both even if one of
  the lines carries nothing meaningful (a write-only transfer has an idle MISO) — to see only the useful one,
  the user leaves the other out.
- The clock's idle level when the frame begins is expected to equal the set polarity; if not it is reported
  (FR-008), because it is the commonest sign of a wrong polarity setting, but decoding goes on with the
  configured edges.
- The values are displayed in hexadecimal; a choice of number base (offered by the I2C decoder) is not part of
  this list of settings and is not offered here, but the way values are shown can be extended later without a
  change of the decoder's results.
- Bit rates and timings are not measured or checked: the decoder reads at edges only, so it is correct for any
  clock speed the capture can resolve and in the presence of pauses between words.
- The generator chooses its own bit rate and gaps, readable at the capture's sample rate; the user does not
  set them. The set of planted errors and the mapping of an error rate to a probability are defined in the
  plan; they do not change what a user sees of the decoder.
- Exporting the decoded log (feature 009) and the first stacked decoder (feature 010) read the items defined
  here but are separate features; this feature's stacking test uses a test-only decoder.
- Translations are machine drafts reviewed by the owner before release, as for earlier features.
