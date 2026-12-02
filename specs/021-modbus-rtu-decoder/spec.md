# Feature Specification: Modbus RTU Decoder and Generator

**Feature Branch**: `021-modbus-rtu-decoder`

**Created**: 2026-12-02

**Status**: Draft

**Input**: User description: "modbus rtu decoder. Options: tx uart decoder; rx uart decoder."

## Overview

The UART decoder (020) turns a serial line into bytes. Most people who capture a serial line in a factory,
a building or a lab are not after the bytes but after what they say: **Modbus RTU**, the oldest and commonest
industrial protocol, in which a master (a PLC, a gateway, a PC) asks and a slave (a meter, a drive, a sensor)
answers. This feature adds a **"Modbus RTU" decoder** that sits on top of UART decoders, the first decoder
in the application that reads another decoder's results instead of channels (the "stacking" of feature 007).

What the user gets:

- **A "Modbus RTU" decoder** with two inputs, both chosen from the UART decoders already in the capture: the
  **TX** decoder (the line the master sends on) and the **RX** decoder (the line the slave answers on). On a
  two-wire RS-485 bus, where requests and answers share one pair of wires, the user gives the one UART decoder
  as TX and leaves RX empty (or gives the same one for both); on a link with a line for each direction the user
  gives both. At least one of the two is required.
- **A decoder lane** that shows each Modbus **message** as one block: the slave address, the function in words
  (*Read Holding Registers*), and the main content (*registers 100 to 109*), with the check value verified. The
  block of a request and the block of the answer to it are drawn in related colours, and an error answer
  (an exception) is told from a good one at a glance.
- **A message in detail**: a message that is wider than the screen shows its parts (address, function, data,
  check value) and a one-line reading of the data (*10 registers from 100: 0x0001 0x0002 ...*), so the user can
  follow a conversation without a protocol table at hand.
- **Honest errors**: a message whose check value is wrong, a message that is too short, a message that is cut
  by a UART error or by the end of the capture, an answer that never came or came for another request, are
  reported where they happen, and the decoder carries on with the next message.
- **A generator for the virtual device**: when a Modbus RTU decoder is stacked on UART decoders on channels of
  the virtual device, the device produces valid Modbus conversations (a request on the TX line, the answer on
  the RX line, with correct check values and silences), reproducible from a seed, with deliberate errors on
  request, so the feature can be tried and tested without hardware (constitution Principle XI).
- **Output ready for stacking**: the decoder hands its messages on in the form the framework defines, for a
  later decoder or an export.

Out of scope: Modbus ASCII and Modbus TCP; the vendor-specific function codes beyond showing their number and
their bytes; the meaning of the registers of one device (the decoder shows numbers, not "temperature");
reading the capture without a UART decoder under it (the user adds the UART decoder first, as feature 020
describes); finding the baud rate or the parity from the signal; export of the decoded log (feature 009);
acting as a master or a slave.

## Clarifications

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read a request and its answer (Priority: P1)

A user captured the two lines between a PLC and a power meter, added a UART decoder on each line with the
settings of the link (say 19200 baud, 8 data bits, even parity, 1 stop bit), and adds the Modbus RTU decoder.
They choose the first UART decoder as **TX** and the second as **RX**. The lane shows the PLC's request
*Slave 17: Read Holding Registers, 10 from 100* followed by the meter's answer *Slave 17: 10 registers*, and
both blocks carry the same slave address and are drawn in related colours.

**Why this priority**: it is the whole point of the decoder: to read the conversation instead of the bytes.

**Independent Test**: decode a hand-built capture of one request and its answer on two lines and check each
message's fields, check value and span.

**Acceptance Scenarios**:

1. **Given** a capture with the request `11 03 00 6B 00 03 76 87` on the TX line and the answer
   `11 03 06 AE 41 56 52 43 40 49 AD` on the RX line, **When** the decoder runs with the two UART decoders
   chosen, **Then** the lane shows two messages, a request and a response, each with slave 17, function 3
   (*Read Holding Registers*), and the check value marked as correct; the request reads *3 registers from 107*
   and the answer *3 registers: 0xAE41 0x5652 0x4340*.
2. **Given** that capture, **When** the user looks at the lane, **Then** each message is one block from the start
   of its first byte to the end of its last byte, the request and the answer are drawn in related colours and
   say who sent them (master or slave).
3. **Given** a single-pair bus, **When** the user gives one UART decoder as TX and leaves RX empty, **Then**
   requests and answers, which come one after the other on that line, are all read, and an answer is told from
   a request by the rules of the protocol, not by the line.
4. **Given** neither input is chosen, **When** the setup is made, **Then** it is not complete and nothing runs,
   with a message that says at least one is needed; **When** an input is chosen that is not a UART decoder,
   **Then** it is refused with a message that says so.
5. **Given** a message, **When** the user zooms in, **Then** the block shows the parts of the message (address,
   function, data, check value) and a reading of the data, and at a smaller scale a shorter text fits the block,
   by the same rules as the other lanes.

---

### User Story 2 - Choose what to read (Priority: P1)

The user can say which side is which and how strict to be: the **TX decoder** and the **RX decoder** (each a UART
decoder of the capture), the **timing** the messages are told apart by, and whether the check value is
verified. The settings are saved with the session like any other decoder option; a change, and a change of the
UART decoders under it, re-runs the decoder under the rules of feature 007.

**Why this priority**: the link between a master and a slave comes with its own choices; without them the
decoder works only on the cases the author thought of.

**Independent Test**: decode the same capture with the sides swapped, with a wrong silence setting and with the
check turned off, and check that only the right setting gives the expected messages.

**Acceptance Scenarios**:

1. **Given** the two inputs, **When** the user swaps them, **Then** requests are read as answers and answers as
   requests, and the lane shows that (messages whose kind does not fit the rules of the protocol are marked).
2. **Given** the **silence between messages**, **When** it is left at its default (the time of 3.5 characters at
   the baud rate of the UART decoder, as the protocol says; at least 1.75 ms above 19200 baud), **Then** bytes
   closer together than that belong to one message and bytes further apart start a new one; **When** the user
   sets another time, **Then** that is used instead.
3. **Given** the option to **verify the check value** is off, **When** a message with a wrong check value is read,
   **Then** it is shown as a message without an error mark (its check value is shown as it is); with the option
   on (the default), it is shown as an error.
4. **Given** the UART decoder under the Modbus decoder is changed or removed, **When** it is, **Then** the
   Modbus decoder re-runs on the new results, or is flagged incomplete, by the stacking rules of feature 007.
5. **Given** the user changes any setting, **When** the change is made, **Then** the decoder runs again (the old
   results stay, flagged as outdated, until the new ones replace them) and the choice, with the inputs, is
   restored when the session is reopened.

---

### User Story 3 - Test the decoder against traffic the virtual device made (Priority: P1)

With the virtual device, the user adds two UART decoders and a Modbus RTU decoder on them, and the device
produces valid Modbus conversations on the two channels, repeatable from a seed. The decoder reads them back and
shows exactly the messages that were generated.

**Why this priority**: constitution Principle XI requires a generator for every decoder the virtual device can
feed, and it makes the decoder testable by everyone without a device.

**Independent Test**: for many seeds and many combinations of the UART settings and of the Modbus options, generate
a capture and check that the decoded messages equal the generated ones.

**Acceptance Scenarios**:

1. **Given** the virtual device with a Modbus RTU decoder on two UART decoders, **When** a capture is made,
   **Then** the TX channel carries requests and the RX channel the answers to them, with correct check values and
   the silences the protocol asks for, and the decoder shows the generated messages with no errors.
2. **Given** the same seed and setup, **When** the capture is made twice, **Then** the two captures are identical.
3. **Given** the generator mixes the functions in common use (reading coils, discrete inputs, holding registers and
   input registers; writing one and several coils and registers) and exception answers, **When** it is decoded,
   **Then** each is read as what it is.
4. **Given** a single-pair setup (one UART decoder as TX only), **When** a capture is made, **Then** the one channel
   carries the requests and the answers in turn.
5. **Given** the generator is told to plant errors, **When** the capture is decoded, **Then** each planted error
   (a wrong check value, a message cut short, a missing answer) is reported where it was planted and nowhere else.

---

### User Story 4 - See the errors (Priority: P2)

When the conversation goes wrong the decoder says so where it happens and goes on: a wrong check value, a message
too short to be one (fewer than four bytes), a message that one of the UART decoders reported a parity or framing
error in, a message cut at the end of the capture, a request with no answer within a time, an answer that does
not fit the request before it (another slave or another function, other than an exception to it), an exception
answer shown with its code in words (*Illegal Data Address*).

**Why this priority**: a decoder that hides a bad message is worse than none; but the good case comes first.

**Independent Test**: decode hand-built captures with each fault and check the message, its place, and that the
messages before and after it are read.

**Acceptance Scenarios**:

1. **Given** a message whose check value is wrong, **When** it is decoded, **Then** its block is red with a check
   error whose text shows the value found and the value expected, and the messages after it are read.
2. **Given** a message of three bytes, **When** it is decoded, **Then** it is shown as too short, in red, with its
   bytes.
3. **Given** a byte of a message that the UART decoder marked with a parity or framing error, **When** it is
   decoded, **Then** the message is marked as damaged on the line, with the error of the UART decoder named, and the
   next message is read.
4. **Given** a request and no answer before the next request, **When** it is decoded, **Then** the request is
   shown with *no answer* at the place where the answer should have begun; a broadcast request (slave 0) never
   expects one and is shown as a broadcast.
5. **Given** an answer whose function has the top bit set (an exception), **When** it is decoded, **Then** it is
   shown in the error colour of an exception (distinct from a damaged message) with the exception code in words.
6. **Given** a capture that ends inside a message, **When** it is decoded, **Then** the message is shown
   incomplete (grey), not as an error of the decoder.
7. **Given** a UART break or an incomplete UART frame, **When** it is decoded, **Then** the message in progress is
   ended there and the next one starts after it.

---

### User Story 5 - Read the data (Priority: P2)

For the common functions the decoder reads the data of a message and not only its bytes: the address and the
quantity of a read, the values of an answer (registers as 16-bit numbers, coils and discrete inputs as bits), the
address and the value of a write, the diagnostic and device-identification functions by name. The user chooses how
the register values are shown (hexadecimal or decimal), and sees the reading in the text of the block and, when the
block is large, in its detail.

**Why this priority**: it is what makes the conversation readable; but the framing and the checks come first and
give value alone.

**Independent Test**: decode a capture with each of the supported functions and check the reading in the text of
each block.

**Acceptance Scenarios**:

1. **Given** each of the functions 1, 2, 3, 4, 5, 6, 15, 16, 22, 23 and 43 (in a request and in its answer),
   **When** it is decoded, **Then** the block names the function in words and shows the address, the quantity and
   the values as the protocol defines them.
2. **Given** a function that is not in the list, **When** it is decoded, **Then** the block shows the function
   number, *Function 0x41*, and the bytes of the data, with no reading and no error (a vendor function is not a
   fault).
3. **Given** the register display set to decimal, **When** an answer is decoded, **Then** its registers are
   shown in decimal; the choice is saved with the session.
4. **Given** the answer to a read of coils, **When** it is decoded, **Then** the bits are shown from the first
   coil of the request, so the user sees which coil is on, when the request is known.

---

### User Story 6 - Build on the result (Priority: P3)

A developer writing a decoder for a device that talks Modbus (a particular power meter, a drive) wants to read
messages, not bytes. The Modbus RTU decoder offers its results to a stacked decoder as a sequence of items: for
each message its direction (request or response), slave address, function, data bytes, check state, flags and
exact position, and for each unanswered request its place; a stacked decoder on it receives these and nothing
else.

**Why this priority**: invisible to the user in this feature, cheap to get right now and expensive to change once
another decoder depends on it.

**Independent Test**: stack a test-only decoder on the Modbus decoder and check that it receives the items, in
order, with the values and positions the lane shows.

**Acceptance Scenarios**:

1. **Given** a stacked decoder on a Modbus RTU decoder, **When** both run, **Then** the stacked decoder receives the
   messages, in order, with their fields, check state, flags and spans, and nothing else.

---

### Edge Cases

- Two sources: the messages of the two inputs are merged by time; a request and an answer that overlap in time
  (a faulty bus, or two lines captured at slightly different moments) are read, each on its own line, and
  not run together.
- One line used for both inputs, or the same UART decoder given twice: read once; no message is shown twice.
- The two UART decoders have different baud rates or settings: allowed, each is read
  by its own results; the silence default is taken from the faster one.
- A message with more than 256 bytes (the protocol's maximum): shown as too long, in red, cut at the maximum, and
  the rest starts a new message after the silence.
- The silence is shorter than the bytes of one message (a slave that is slow to send its bytes): the message is
  cut in two; the decoder says so only through the errors the pieces give (a wrong check value) and the user
  can raise the silence setting.
- Bytes with no silence before them at the start of the capture: a message cannot be said to begin; the first
  bytes are read from the first silence on, and the partial message before it is shown as incomplete.
- A message with a correct check value but a function code the decoder does not know: shown as a message of an
  unknown function, not an error.
- Broadcast (slave 0): a request with no answer is normal; an answer from slave 0 is an error.
- A slave address above 247: shown as reserved, not as an error, since gateways and test devices use them.
- Samples lost in the capture (a gap): the UART decoders end their frame incomplete; the message in progress ends
  there and the decoder starts anew after the gap.
- A very long capture or many messages: decoding is in the background, cancellable and bounded in memory, as for
  I2C, SPI and UART.
- The UART decoder under it has not finished (or is outdated): the Modbus decoder follows the rules of feature
  007 for stacked decoders (its results are flagged outdated or incomplete until the lower one finishes).

## Requirements *(mandatory)*

### Functional Requirements

**Decoder, inputs and settings**

- **FR-001**: The application MUST offer a "Modbus RTU" decoder, selectable in the same way as the other
  decoders, that reads the results of **UART decoders** and no channels. It MUST have two inputs, **TX** and
  **RX**, each of which may be assigned one UART decoder of the capture; at least one MUST be assigned for the
  setup to be complete; an input that is not a UART decoder MUST be refused with a message that says so.
- **FR-002**: The framework MUST allow a decoder to have more than one input of results (here two, each optional,
  at least one required), saved with the session and subject to the stacking rules of feature 007 (a chain is at
  most four decoders deep, no cycle, a decoder that others read cannot be removed without asking); a decoder
  that has a single input MUST keep working unchanged, and nothing else in the application shell, the host API
  or the file formats MUST change beyond what this needs.
- **FR-003**: The decoder MUST offer the settings, with these defaults: silence between messages (**automatic**,
  which is 3.5 character times, or a number of microseconds the user gives), verify the check value (yes),
  register display (hexadecimal or decimal; hexadecimal). Settings follow the rules for options of feature 007:
  validated with a message that names the range, saved with the session, a change re-runs the decoder.

**Messages**

- **FR-004**: The decoder MUST cut the bytes of each input into messages at the silences, and MUST read a message
  as: the slave address (1 byte), the function (1 byte), the data (0 to 252 bytes) and the check value (2 bytes,
  CRC-16 of the protocol, low byte first), and MUST verify the check value when the setting says so.
- **FR-005**: A message MUST be shown as one block from the start of its first byte to the end of its last byte,
  and the result MUST NOT depend on how the capture is divided into chunks or on how fast it grows (the resumable
  behaviour of feature 007), nor on the order in which the two inputs deliver their results.
- **FR-006**: The decoder MUST tell a request from a response by the protocol: by the input it came from when
  there are two inputs, and by the order and the fit of the function and the address when there is one; it MUST
  show a message as a request or a response with the direction in its colour, and MUST mark an input pair whose
  messages do not fit (e.g. swapped inputs) rather than hide it.
- **FR-007**: The decoder MUST show an answer to a request with the same slave and function (or an exception to
  it) as related to the request, and MUST report a request that got no answer before the next request, or in a
  time the decoder takes from the silence setting, as *no answer*; a broadcast request MUST NOT expect one.
- **FR-008**: The decoder MUST read the data of the functions 1, 2, 3, 4, 5, 6, 15, 16, 22, 23 and 43 (in the
  request and in the answer) as the protocol defines them, in the text of the block, in the user's register
  display; a function it does not know MUST be shown by its number and its bytes, with no error.
- **FR-009**: The decoder MUST show an exception answer (function with the top bit set) with the exception code in
  words, in a colour of its own.

**Display**

- **FR-010**: In its lane the decoder MUST show each message as one hexagonal block (as in feature 019 and 020) with a
  text that, longest first, gives the slave, the function and the reading, then the function, then the slave and
  the function number, a block showing the first that fits entirely and no text when none does;
  requests and responses MUST be drawn in related colours, exceptions and errors in the error colours of the
  application.
- **FR-011**: The decoder MUST draw marks on the lane: where the check value begins, a mark for a wrong check
  value at its place, and *no answer* at the place the answer should have begun.
- **FR-012**: The decoder MUST NOT draw on the signal channels (it reads results, not channels); the UART decoders
  under it keep drawing theirs.

**Errors**

- **FR-013**: The decoder MUST report, at the place they occur and with a message that says what was wrong: a wrong
  check value (the value found and the value expected), a message too short (under 4 bytes) or too long (over 256),
  a byte that a UART decoder reported as damaged (named), a response that does not fit its request, a request
  with no answer; and MUST continue after each.
- **FR-014**: A capture that ends inside a message MUST show the message as incomplete, not as an error of the
  decoder; a gap, a UART break or an incomplete UART frame MUST end the message in progress there, and the decoder
  MUST resynchronise at the next silence.
- **FR-015**: A decoder fault, panic, hang or excessive memory use MUST be contained and reported without affecting
  the capture or other decoders, and decoding MUST run in the background and be cancellable (constitution
  Principle IX).

**Generator**

- **FR-016**: When a Modbus RTU decoder is stacked on UART decoders on channels of the virtual device, the device
  MUST generate valid Modbus RTU conversations on those channels, through the UART generators of feature 020 at the
  settings of those decoders: a request of a random function in common use, with random addresses and values, on
  the TX line, and its answer on the RX line (or both on the one line when only TX is given), with correct check
  values and silences of at least the protocol's, with idle times of random length between conversations, from a
  seed so that the same seed and setup give the same signal.
- **FR-017**: The generator MUST be able to plant errors on request (a wrong check value, a message cut short, a
  missing answer, an exception answer), and the number planted MUST be known so a test can compare it with the
  errors the decoder reports.
- **FR-018**: The signals the generator makes MUST be labelled as simulated in the interface, in captures and in
  exports, as for the other generators (constitution Principle XI); the UART decoders under the Modbus decoder
  MUST read them back to the bytes that were generated.

**Stacking and neighbours**

- **FR-019**: The decoder MUST offer its results to a stacked decoder as items: a message (direction, slave,
  function, data, check state, flags, span) and an unanswered request (its place); a stacked decoder on it receives
  these items and nothing else.
- **FR-020**: The decoder's name, settings, messages and the texts of its annotations MUST be translated into every
  language the application ships with (constitution Principle VII), the names of the functions and the exception
  codes included.
- **FR-021**: The decoder MUST have tests with recorded signals, including malformed and truncated input, and a
  round trip with its generator over many seeds and combinations of its settings and of the UART settings
  (constitution Principles III and IX).

### Key Entities

- **Message**: the bytes between two silences on one input: the slave address, the function, the data and the check
  value; has a direction (request or response), a check state, flags, and a span in time.
- **Conversation**: a request and the answer to it (or the lack of one); has the request, the answer if any, and
  a state (answered, no answer, exception, broadcast).
- **Modbus RTU setup**: the inputs (TX and RX UART decoders) and the settings of one decoder instance: silence,
  check verification, register display.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user with a capture of a Modbus RTU link and a UART decoder on its line can add the Modbus decoder,
  choose the UART decoder as its input and read the first conversation in under one minute, without reading
  documentation.
- **SC-002**: For every one of the supported functions (in the request and in the answer), with baud rates from
  1200 to 115200, the usual parities (none, even, odd) and one and two stop bits, and with one input and with two,
  a generated capture decodes into exactly the generated messages in 100% of the seeds tried (at least a thousand
  seeds in the test suite).
- **SC-003**: Every planted error is reported exactly once and at its place, and a capture without planted errors
  has none reported, in 100% of the seeds tried.
- **SC-004**: The published example messages of the Modbus specification (the reads, the writes and the exceptions
  of its application protocol guide) are read to the values the specification gives, with a correct check value, in
  100% of the cases tried.
- **SC-005**: The result for a capture is identical whether decoded in one pass or in pieces, and whatever the order
  in which its two inputs deliver their results, in 100% of the cases tried.
- **SC-006**: A decoder that has one input of results (the stacking of feature 007) behaves as before in every
  test of that feature.
- **SC-007**: Decoding a capture of 100 million samples with a UART decoder and the Modbus decoder on it does not
  block the interface and can be cancelled in under one second.

## Assumptions

- Features 007, 019 and 020 are merged: the decoder contract (`docs/decoder-api.md`) with its stacking, the
  hexagonal blocks with the shorter forms of their text (019), the UART decoder and its items and generator (020) are
  the ones this decoder is built on.
- "TX" is the line the **master** sends its requests on and "RX" the line the **slave** answers on, as seen from
  the master; the labels say so in the interface. On a two-wire bus one UART decoder serves as TX and RX is left
  empty.
- Both UART decoders of a two-line link have the same baud rate in practice; if they do not, each is read by its
  own settings (see Edge Cases).
- The silence of 3.5 character times (a character is 11 bits for the usual setting; the decoder takes the frame
  length of the UART decoder under it), and at least 1.75 ms above 19200 baud, is the one the protocol states; the
  time after which a request is reported unanswered is the user's silence setting multiplied by a number fixed in
  the plan, or taken from the protocol's response time, whichever the plan finds simpler for the user.
- The functions read in detail are those of the list in FR-008; the diagnostic function (8) and the others of the
  protocol are shown by name and bytes, with no further reading.
- A check value is the CRC-16 of the protocol (polynomial 0xA001, initial value 0xFFFF), sent low byte first.
- Slave addresses are shown in decimal, register values in the user's display, the bytes of data in hexadecimal.
- The generator chooses its own mix of functions, the sizes of the reads and the share of exceptions; the user does
  not set them. The set of planted errors and the mapping of an error rate to a probability are defined in the
  plan; they do not change what a user sees of the decoder.
- Exporting the decoded log (feature 009) and decoders for particular devices are separate features; this feature's
  stacking test uses a test-only decoder.
- Translations are machine drafts reviewed by the owner before release, as for earlier features.
