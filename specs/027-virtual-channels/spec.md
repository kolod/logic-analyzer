# Feature Specification: Virtual channels and the I2C port expander

**Feature Branch**: `027-virtual-channels`

**Created**: 2026-12-15

**Status**: Draft

**Input**: User description: "027-virtual-channels" (the roadmap entry 027 and its section "Parallel bus and
HD44780", as agreed with the owner)

## Overview

Some signals the user wants to decode never appear on a wire the analyzer can probe. The commonest case is a
character display on an I2C "backpack": the display's E, RS and data lines are pins of a PCF8574 port expander,
and the only wires on the board are SCL and SDA. The state of those pins is known only by decoding the I2C bytes
written to the expander. Today a decoder reads either channels or the items of other decoders of one kind, so a
decoder written for pins (a parallel bus, a bit-banged SPI, a display) cannot read pins that only exist inside an
expander.

This feature lets a decoder **publish channels of its own, virtual channels**, which every other decoder reads
exactly like physical ones. It is the foundation of the decoder chain planned in the roadmap (029 Parallel,
030 Logic expressions, 031 HD44780); here it comes with its first user, the **I2C port expander** decoder.

What the user gets:

- **An "I2C port expander" decoder** (PCF8574 and PCF8574A) on top of an I2C decoder. It publishes the expander's
  pins P0 to P7 as virtual channels, so any decoder can be put on them: an SPI decoder on a bit-banged bus through
  an expander, and later the Parallel and HD44780 decoders.
- **Virtual channels anywhere a channel can be chosen**, under an identifier that says where they come from
  (`pcf8574_1.P0`), next to the physical channels.
- **Virtual channels on screen**: from the menu of a decoder, any of its virtual channels can be shown as a signal
  lane among the physical ones, and behaves like one.
- **Two constant channels, `0` and `1`**, for a line tied to a level on the board.
- **A channel picker** for every signal role of every decoder: grouped, filtered as one types, with a way to pick a
  lane straight from the signal view.
- **Inputs with no fixed count** of channels, for the decoders that need a bus of any width (the Parallel decoder
  of 029 and the formulas of 030 are the first users).

Out of scope: the Parallel, Logic expressions and HD44780 decoders themselves (029 to 031) and the chain recipes
(031); buses of channels in the signal view, shown as lines or as one hexadecimal value lane (028); virtual channels
published by the existing decoders (I2C, SPI, UART, Modbus publish none); port expanders other than the PCF8574 and
PCF8574A (MCP23008, MCP23017, 74HC595 and others may come later); export of virtual
channels as raw signals and in `.sr` files; a virtual channel as the trigger of a capture (it exists only after
decoding).

## Clarifications

### Session 2026-12-15

- Q: Where do the constants `0` and `1` appear in the channel picker? → A: In a group of their own, "Constants",
  apart from the physical and the virtual channels.
- Q: What happens to a session whose physical channel names repeat, are `0` or `1`, or that was saved before this
  feature? → A: `0` and `1` are valid names for physical channels, because the constants live in a group of their
  own. Sessions saved before this update are not converted. A session is expected to have unique names because the
  current version wrote it. A session that breaks this (repeated names, or a form this version cannot read) is
  refused with an error that says why, and the program does not crash. *(For files of the previous version and for
  repeated names, superseded by the last answer of this session: only a file that cannot be read at all is refused.)*
- Q: Where does the lane of a virtual channel appear when it is checked in the decoder's menu? → A: Right under the
  lane of the decoder that publishes it; several channels of one decoder stay together in their order (P0 to P7).
  The user can then move the lane anywhere, like any other.
- Q: What happens to the unsaved captures in the temporary tab files of the previous version? → A: They are kept. A
  file whose decoder sections are of an older version opens with its capture, view, markers and layout, without
  decoders, and says so. Only the decoders are not carried over (Principle I). The same holds for repeated channel
  names in such a file: the repeats are cleared, not the file refused.
- Q: A decoder may change after a session was saved, in its interface or in the logic that makes its results. What
  becomes of the saved results? → A: Saved results are a cache. Every decoder has a version, raised on any change of
  its interface or of its results. Saved results are used only when the decoder, and every decoder it reads, has the
  version they were saved with; otherwise they are dropped, the decoders run again on the capture, and a message says
  so. The setups are kept.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Decode the pins of an I2C port expander (Priority: P1)

A user captured SCL and SDA of a board where a microcontroller drives a bit-banged SPI device through a PCF8574 at
address 0x20: P0 is the clock, P1 the data and P2 the chip select. They add an I2C decoder on SCL and SDA, then an
**I2C port expander** decoder on top of it with the address 0x20. The expander's lane shows the state of P0 to P7
after each byte. They add an SPI decoder and, in its setup, choose `pcf8574_1.P0` for the clock, `pcf8574_1.P1` for
MOSI and `pcf8574_1.P2` for the chip select. The SPI lane shows the bytes that were sent through the expander.

**Why this priority**: it is the point of the feature. Without it a decoder cannot read pins that are reachable
only through I2C.

**Independent Test**: decode a capture of I2C writes to a PCF8574 that bit-bang a known SPI byte sequence, with an
SPI decoder assigned to the expander's virtual channels, and compare the decoded bytes with the sequence.

**Acceptance Scenarios**:

1. **Given** an I2C decoder on SCL and SDA, **When** the user adds an I2C port expander decoder, **Then** its setup
   offers the I2C decoders of the capture as its source, the chip type (PCF8574, addresses 0x20 to 0x27, or
   PCF8574A, 0x38 to 0x3F) and the address. **Then** its lane shows, for every byte written to that address, the
   new state of P0 to P7 in hexadecimal and as bits.
2. **Given** that expander decoder, **When** the user opens the channel picker of any signal role of another
   decoder, **Then** P0 to P7 of the expander are offered under the identifiers `pcf8574_1.P0` to `pcf8574_1.P7`, in
   a group of their own beside the physical channels.
3. **Given** an SPI decoder whose clock, data and chip select are assigned to P0, P1 and P2 of the expander,
   **When** decoding runs, **Then** the SPI lane shows the bytes that the writes to the expander encode, and the
   result equals the result of the same SPI signal captured on physical channels.
4. **Given** bytes written to other addresses on the same bus, **When** decoding runs, **Then** they do not change
   the expander's pins.
5. **Given** a byte read from the expander, **When** decoding runs, **Then** it is taken as the state of the pins at
   that moment, as the chip reports them.
6. **Given** a byte written that equals the current state, **When** decoding runs, **Then** no pin has a
   transition there. A virtual channel changes only when its level changes.

---

### User Story 2 - See a virtual channel as a signal (Priority: P1)

A user wants to see what the expander's pins did, as waveforms, to find out why a device misbehaves. From the menu
of the expander decoder they choose its virtual channels P0, P1 and P2. Three new signal lanes appear among the
channels, named after them. The user zooms, scrolls, puts markers on their edges and measures between them, as on
any physical channel.

**Why this priority**: a virtual channel that cannot be seen cannot be checked. Wrong wiring of a backpack is found
by looking at its pins.

**Independent Test**: show a virtual channel from a decoder's menu and check that its lane shows the same
transitions as the virtual channel holds, at every zoom.

**Acceptance Scenarios**:

1. **Given** a decoder that publishes virtual channels, **When** the user opens its menu, **Then** the menu lists
   them with a check mark each, none checked at first.
2. **Given** that menu, **When** the user checks a virtual channel, **Then** a signal lane for it appears right
   under the lane of that decoder, after the channels of that decoder already shown and in their order (P0 to P7),
   with its name, a colour, and a mark that tells it is virtual. **When** the user unchecks it, **Then**
   the lane goes away and nothing assigned to that channel changes.
3. **Given** a shown virtual channel, **When** the user zooms, scrolls, moves the lane, hides it, renames it in the
   view or puts markers on its edges, **Then** it behaves as a physical channel does.
4. **Given** shown virtual channels, **When** the session is saved and opened again, **Then** the same virtual
   channels are shown in the same places.
5. **Given** a capture that is still being decoded, **When** a virtual channel is shown, **Then** its lane shows
   what is decoded so far and grows as decoding goes on. The part not yet decoded is drawn as not known, not as a
   level.

---

### User Story 3 - Choose a channel among many (Priority: P2)

With 16 or 32 physical channels and the virtual channels of several decoders, a plain list of channels gets long.
The user opens the channel picker of a role, types `p2` and sees only the channels whose names or identifiers
contain it. Or they press the pick button beside the field and click the lane of the channel they see in the
signal view.

**Why this priority**: the chain planned for 029 to 031 needs many assignments. Without a good picker it is slow
and error-prone, but the feature works with a plain list.

**Independent Test**: on a capture with physical and virtual channels, assign roles by typing, by choosing from
the groups and by picking a lane, and check each assignment.

**Acceptance Scenarios**:

1. **Given** a role's picker, **When** it is closed, **Then** it shows the colour of the assigned channel's lane, its
   name and, dimmed, its identifier. **When** nothing is assigned, **Then** it says so.
2. **Given** a role's picker, **When** it is opened, **Then** the channels are grouped in this order:
   - "none", at the top, when the role is optional;
   - "Constants": `0` and `1`, a group of their own;
   - the physical channels;
   - one group for each decoder that publishes virtual channels, named after that decoder.
3. **Given** the open picker, **When** the user types, **Then** only the channels whose name or identifier contains
   the text, ignoring case, stay in the list. **When** the user presses Enter, **Then** the first one is chosen.
4. **Given** a channel already assigned to another role of the same decoder, **When** the picker is open, **Then**
   that channel is dimmed and names the role it is assigned to, and can still be chosen.
5. **Given** a channel that would make a decoder depend on itself, directly or through other decoders, **When** the
   picker is open, **Then** that channel is not offered.
6. **Given** the pick button of a role, **When** the user presses it and clicks a signal lane, **Then** that
   lane's channel is assigned to the role. **When** the user presses Escape or clicks elsewhere, **Then** nothing
   changes.

---

### User Story 4 - Tie a line to a constant level (Priority: P2)

On many boards a line is not driven but tied: the RW pin of a display to ground, a chip select to its active
level. A decoder that expects that line still needs a channel for it. The user chooses the constant channel `0`
or `1` for the role.

**Why this priority**: without it, a decoder with a required role cannot be used on such a board. It is small and
stands on its own.

**Independent Test**: assign `0` and `1` to roles of a decoder and check that the decoder reads a level that never
changes.

**Acceptance Scenarios**:

1. **Given** any signal role, **When** the picker is open, **Then** `0` and `1` are offered in a group of their
   own, "Constants".
2. **Given** a role assigned to `0` (or `1`), **When** decoding runs, **Then** the decoder reads a low (or high)
   level over the whole capture, with no edges and no gaps.
3. **Given** a chip select role of an SPI decoder assigned to its active level, **When** decoding runs, **Then** the
   decoder behaves as if the chip select were active over the whole capture.

---

### User Story 5 - Choose any number of channels for a bus (Priority: P3)

A decoder may need a bus whose width the user decides: 4, 8 or 16 data lines. Its setup shows one picker for the
first line. When it is chosen, a picker for the next line appears. When the user chooses D0, they can fill in the
rest of the bus in one step: with the channels that follow D0, or with the channels named like the next lines
(`D1`, `D2` ...).

**Why this priority**: no decoder of this feature needs it. The first users are 029 and 030, but the setup must
support it before them.

**Independent Test**: with a test decoder that declares a bus of up to 32 lines, choose lines one by one, remove
the last, and fill a bus in one step. Check the assignments each time.

**Acceptance Scenarios**:

1. **Given** a decoder with a bus of up to N lines, **When** its setup is opened, **Then** one picker is shown, for
   the first line.
2. **Given** that a line is chosen, **When** fewer than N lines are chosen, **Then** a picker for the next line
   appears below it. The last chosen line has a button that removes it.
3. **Given** the first line is chosen, **When** the user asks to fill the bus with the following channels, **Then**
   the next lines get the channels that follow it in the order of the channel list, until N lines are chosen or
   the channels run out.
4. **Given** the first line is chosen and the channels have names that end in a number, **When** the user asks to
   fill the bus by names, **Then** each next line gets the channel whose name has the same prefix and the next
   number. Filling stops at the first number that has no channel.
5. **Given** a bus with lines chosen, **When** the session is saved and opened again, **Then** the same lines are
   chosen in the same order.

---

### User Story 6 - Keep the chain consistent (Priority: P1)

Decoders that read virtual channels depend on the decoders that publish them. The user deletes or changes a
decoder in the middle of a chain, saves and opens the session, captures again, or captures with lost samples. The
chain stays right in every case.

**Why this priority**: a chain that silently decodes the wrong data, or decodes from a deleted source, would break
the user's trust in every result (Principle I).

**Independent Test**: build a chain I2C → expander → SPI, then change, delete, save, reload and re-capture. After
each step, check the results and the messages.

**Acceptance Scenarios**:

1. **Given** a decoder that reads virtual channels of one or more decoders, **When** any of those decoders is
   changed or decoded again, **Then** the decoder is decoded again from the new channels.
2. **Given** a decoder reads virtual channels of a decoder, **When** that decoder is deleted, **Then** the roles
   that used its channels become unassigned. The setup becomes incomplete with a message that names the deleted
   source, and the reading decoder's previous results are cleared, not kept as if valid.
3. **Given** a chain, **When** a decoder in it fails, stops or hits a limit, **Then** the decoders that read its
   virtual channels decode only as far as it got. Their lanes say why the rest is missing. Other decoders are not
   affected.
4. **Given** a decoder reads virtual channels of two decoders, **When** they finish at different times, **Then** it
   decodes only as far as both have finished.
5. **Given** an I2C capture with lost samples (a gap), **When** an expander decodes it, **Then** its virtual
   channels have a gap where the I2C data they depend on was lost. A decoder reading them sees that gap as it
   would on a physical channel.
6. **Given** a chain, **When** the session is saved and opened again, **Then** every assignment, physical, virtual
   or constant, is restored and decoding gives the same results.
7. **Given** a session file saved before this feature, with decoders (also a temporary tab file of the previous
   version), **When** it is opened, **Then** its capture, view, markers and layout open without the decoders, and a
   message says that its decoders were saved by an earlier version and were not carried over.
8. **Given** a session file with two physical channels of the same name (ignoring case), or a name with a dot,
   **When** it is opened, **Then** it opens with the repeated or invalid names cleared (those channels show their
   default labels) and a message naming them. **Given** a file this version cannot read at all, **When** it is
   opened, **Then** it is refused with an error that says why. In both cases the program goes on running with
   everything else it had open.

---

### User Story 7 - Try it without hardware (Priority: P2)

A user without a board adds, on the virtual device, an I2C decoder and an I2C port expander decoder on top of it,
and captures. The virtual device produces I2C writes to the expander that change its pins in a reproducible
pattern from a seed, and the expander decoder reads back exactly what was generated.

**Why this priority**: required by Principle XI for every decoder that can be used on the virtual device, and the
basis of the hardware-free tests.

**Independent Test**: generate with a seed, decode, and compare the decoded pin states with the generated ones.
Generate again with the same seed and compare the signals.

**Acceptance Scenarios**:

1. **Given** an expander decoder on an I2C decoder on channels of the virtual device, **When** a capture is made,
   **Then** the signals carry I2C writes to the expander's address. The decoded states of P0 to P7 equal the
   generated ones, in order and at the generated times.
2. **Given** the same seed and settings, **When** two captures are made, **Then** the signals are identical.
3. **Given** the generator is asked for errors, **When** a capture is made, **Then** the deliberate errors are there
   (writes to another address, a byte not acknowledged) and are reported or ignored by the decoder as described in
   the requirements.

---

### Edge Cases

- **A byte not acknowledged**: a write to the expander that the chip does not acknowledge does not change its pins,
  and is marked in the expander's lane.
- **A capture that starts mid-exchange**: the state of the pins before the first byte written or read is not known.
  The virtual channels are drawn as not known up to that byte, and a decoder reading them sees no level there
  (as in a gap), not a guessed one.
- **A repeated start or a write of several bytes in one transfer**: each byte is a new state of the pins, at its own
  moment.
- **A read of several bytes**: each byte is the state of the pins at its own moment.
- **Two expanders at two addresses on one bus**: two decoders, `pcf8574_1` and `pcf8574_2`, each with its own
  channels.
- **A virtual channel shown but its decoder deleted**: its lane goes away with the decoder.
- **A decoder renamed by the user**: the identifiers of its virtual channels do not change. The group in the picker
  and the lanes take the new name.
- **A physical channel renamed**: every role assigned to it stays assigned to it, under the new name.
- **A physical channel given a name already used, or a name with a dot**: renaming is refused, with a message that
  says why, because names identify channels. In a file being opened, such names are cleared instead (FR-010). The
  names `0` and `1` are allowed: the constants are in a group of their own and are not confused with them.
- **A cycle**: a decoder cannot read, directly or through others, the virtual channels of a decoder that reads its
  own. Such a channel is not offered, and a session that holds one (written by hand) opens with the roles that close
  the cycle unassigned and a message.
- **Many dependents**: one expander read by several decoders is decoded once. Its channels are not decoded again
  for each reader.
- **The lower layer fails**: when the I2C decoder under an expander fails, the expander and everything above it
  stop at the same point and say so.
- **Gaps longer than an exchange**: a gap in the I2C signal makes the state of the pins not known until the next
  byte after it.
- **A decoder that publishes no virtual channels**: its menu has no channel list.
- **Copy of decoders to another tab** (026): virtual channel assignments and the shown virtual lanes are copied with
  the decoders they depend on. When a source is not copied, the role becomes unassigned.

## Requirements *(mandatory)*

### Functional Requirements

#### Virtual channels

- **FR-001**: A decoder MUST be able to declare virtual channels, each with a name, and publish its output on them as
  levels that change over the timeline of the capture.
- **FR-002**: Every decoder that reads channels MUST be able to read a virtual channel through any of its signal
  roles. It reads the channel's edges, levels and gaps exactly as it reads a physical channel, and needs no change
  to do so.
- **FR-003**: Every transition of a virtual channel MUST lie at the position of a transition of a real channel that
  caused it. For the I2C port expander, this is the SCL edge after which the chip's pins change, as its datasheet
  gives it.
- **FR-004**: A virtual channel MUST have a gap wherever the real data it depends on was lost. It MUST be "not known"
  wherever its decoder cannot yet tell its level (before the first byte, after a gap, past the point decoded). A
  reading decoder MUST see both as it sees a gap on a physical channel.
- **FR-005**: A virtual channel MUST change only when its level changes. A new state equal to the last one gives no
  transition.

#### Identifiers and the registry of channels

- **FR-006**: Every channel MUST have an identifier:
  - the name of a physical channel;
  - `{decoder}_{n}.{channel}` for a virtual one, where `{decoder}` is the id of the decoder, `{n}` the number of the
    instance among the instances of that decoder in the capture, and `{channel}` the name of the virtual channel
    (for example `pcf8574_1.P0`);
  - for the constants, an identity of their own, shown as `0` and `1` in the "Constants" group, which is never
    confused with a physical channel that is named `0` or `1`.

  An instance MUST keep its number for its life. A number freed by a deleted instance MUST NOT be given to a new
  one in the same capture.
- **FR-007**: The setups of decoders, and the sessions, MUST refer to channels by an identity that survives renaming
  a physical channel or a decoder instance.
- **FR-008**: Physical channel names MUST be unique within a capture. A name already used, or a name containing a dot,
  MUST be refused with a message that says why. Names are compared ignoring case, and with the default labels of
  the channels that have no name. The names `0` and `1` MUST be allowed.
- **FR-009**: The application MUST keep a registry of the channels of a capture: physical, constant and virtual. For
  each channel the registry MUST give its identifier and name and, for a virtual channel, the decoder that publishes
  it. The registry MUST be readable through the host interface, so that a decoder's setup can be completed from
  the names of the channels. The names a decoder recognises for its roles are declared with the decoder (feature
  029); decoders do not read channel names while decoding.
- **FR-010**: Decoder setups saved before this feature MUST NOT be converted. A session file whose decoder sections
  are of an older version MUST open with its capture, view, markers and layout and without decoders, with a message
  that its decoders were saved by an earlier version and were not carried over. A file whose physical channel names
  repeat (ignoring case) or contain a dot MUST open with those names cleared (the channels show their default
  labels) and a message naming them. A file this version cannot read at all MUST be refused with an error that says
  what is wrong. In every case the program MUST NOT crash, and MUST keep everything else it has open; no capture is
  lost by opening a file (Principle I).

#### Dependencies

- **FR-011**: The dependencies between decoders MUST be rebuilt from the channels each decoder reads (and from the
  item sources it reads, as today). A decoder MUST be able to read virtual channels of several decoders.
- **FR-012**: An assignment that would make a decoder depend on itself, directly or through others, MUST be refused.
  The picker MUST NOT offer it. A session that holds one MUST open with the roles that close the cycle unassigned
  and a message.
- **FR-013**: A decoder MUST decode only as far as every decoder whose virtual channels it reads has finished.
  When a source is changed, decoded again, fails or stops, its dependents MUST be decoded again or stop at the same
  point, with the reason shown in their lanes.
- **FR-014**: Deleting a decoder MUST leave the roles that used its virtual channels unassigned and the setups that
  held them incomplete, with a message naming the deleted source. Their earlier results MUST be cleared.
- **FR-015**: A decoder whose virtual channels several decoders read MUST be decoded once for all of them.

#### Constant channels

- **FR-016**: The registry MUST always hold two constant channels, `0` (low) and `1` (high), over the whole capture,
  with no transitions and no gaps. They MUST be offered for every signal role.

#### Showing virtual channels

- **FR-017**: The menu of a decoder that publishes virtual channels MUST list them, each with a check mark. Checking
  one MUST show it as a signal lane right under the lane of that decoder, the shown channels of one decoder together
  in their order; the user MUST be able to move it anywhere afterwards. Unchecking it MUST remove the lane. None is
  shown until the user asks.
- **FR-018**: A shown virtual channel MUST look like a physical channel with a mark that tells it is virtual. It MUST
  behave like one in the signal view: zoom, scroll, move, hide, rename in the view, markers and measurements. Its
  part that is not yet decoded or not known MUST be drawn as not known.
- **FR-019**: Drawing a shown virtual channel MUST keep the rendering bound of Principle VIII. Zooming and scrolling
  a virtual lane MUST cost no more than a physical one.
- **FR-020**: Which virtual channels are shown, their order, names in the view and colours MUST be saved with the
  session.

#### The channel picker

- **FR-021**: Every signal role of every decoder MUST be chosen with the channel picker. When closed, the picker
  shows the colour of the assigned channel, its name and its identifier, or that nothing is assigned.
- **FR-022**: The open picker MUST group the channels:
  - "none" first, for an optional role;
  - "Constants": `0` and `1`, a group of their own, apart from the physical and the virtual channels;
  - the physical channels;
  - one group for each decoder that publishes virtual channels, named after that decoder.
- **FR-023**: Typing in the open picker MUST keep only the channels whose name or identifier contains the text,
  ignoring case. Enter MUST choose the first one, and Escape MUST close the picker without change.
- **FR-024**: In the open picker, a channel already assigned to another role of the same decoder MUST be dimmed and
  name that role, and stay selectable. Channels that would make a cycle MUST NOT be offered.
- **FR-025**: Beside every picker, a pick button MUST let the user assign a channel by clicking its lane in the
  signal view. Escape or a click outside the lanes MUST cancel.

#### Inputs with no fixed count

- **FR-026**: A decoder MUST be able to declare a bus: a group of ordinary signal roles named by one prefix and
  consecutive numbers from 0 (`D0` to `D31`, `A0` to `A31`), with a maximum number of lines (up to 32). Each line is
  assigned and saved like any other role, and the lines are always assigned from line 0 with no gap.
- **FR-027**: The setup of a bus role MUST show one picker for the first line. Once a line is chosen, a picker for
  the next one MUST appear, up to the maximum. The last chosen line MUST be removable.
- **FR-028**: Once the first line of a bus is chosen, the setup MUST offer to fill the rest in one step:
  - with the channels that follow it in the channel list;
  - by name: with the channels whose names share its prefix and carry the next numbers.

  Filling MUST stop at the maximum or at the first channel missing.
- **FR-029**: The decoder MUST receive the lines of a bus in order, with their count.

#### The I2C port expander decoder

- **FR-030**: An "I2C port expander" decoder MUST read the items of an I2C decoder chosen as its source. Its options
  MUST be the chip (PCF8574 or PCF8574A) and the address (0x20 to 0x27, or 0x38 to 0x3F).
- **FR-031**: It MUST publish eight virtual channels, P0 to P7. Every byte written to its address and acknowledged
  MUST become the new state of P0 to P7 (bit 0 = P0). Every byte read from its address MUST be taken as the state
  of the pins at that moment. Bytes to other addresses MUST be ignored.
- **FR-032**: Its lane MUST show each new state in hexadecimal and as bits. A write not acknowledged MUST be marked
  and MUST NOT change the pins.
- **FR-033**: Before its first byte, and after a gap until the next byte, the state of its pins MUST be not known.
- **FR-034**: It MUST provide a generator for the virtual device. When stacked on an I2C decoder on channels of the
  virtual device, it MUST produce writes and reads to its address that change P0 to P7 in a pattern from a seed.
  - The same seed and settings MUST give identical signals.
  - Optional deliberate errors: writes to another address, a byte not acknowledged.
  - The decoded states MUST equal the generated ones.

#### General

- **FR-035**: A fault in a decoder that publishes virtual channels MUST be contained as for any decoder (Principle
  IX). It MUST NOT affect the signal data or decoders that do not depend on it.
- **FR-036**: Every new text of the user interface MUST be localized in every language the application supports
  (Principle VII).
- **FR-037**: The decoder interface contract and the host interface contract MUST document virtual channels, the
  registry, bus roles and channel identifiers, with their versions raised (Principle IV).
- **FR-038**: Copying decoders to another tab (026) MUST copy their virtual channel assignments and shown virtual
  lanes. A role whose source is not copied MUST become unassigned.

#### Decoder versions and saved results

- **FR-039**: Every decoder MUST have a version that is raised on any change of its interface (roles, buses,
  options, virtual channels) or of the results it gives for the same input. A test MUST fail when a decoder's
  interface, or its results over a fixed set of inputs (its generator and its test fixtures), change and its version
  does not.
- **FR-040**: Saved decoder results MUST be treated as a cache of what decoding gives, never as data of their own.
  When a session is opened, the saved results of a decoder MUST be used only when that decoder, and every decoder
  whose items or virtual channels it reads, directly or through others, has the same version as when they were
  saved. Otherwise those results MUST be dropped and the decoders run again on the capture, with one message naming
  the decoders concerned. Their setups MUST be kept as far as the current version understands them.

### Key Entities

- **Channel**: anything a signal role can read. It has an identifier, a name, a kind (physical, virtual or
  constant) and, for a virtual one, the decoder instance that publishes it. Over the timeline it has levels,
  transitions, gaps and parts not known.
- **Virtual channel**: a channel published by a decoder instance. Each transition lies on a transition of a real
  channel.
- **Registry of channels**: the channels of one capture, with their identifiers and names. The application keeps
  it; the user interface and the setups of decoders read it. Decoders do not read it while decoding.
- **Signal role assignment**: a role of a decoder instance and the channel it reads. Each line of a bus is a role
  of its own.
- **Bus role**: a group of signal roles named by a prefix and a number (`D0`, `D1`...), with a maximum; its width is
  the number of lines assigned from line 0.
- **Dependency**: a decoder instance reads the virtual channels or the items of another. Together they form a tree
  without cycles.
- **Shown virtual lane**: a virtual channel the user chose to see, with its place, name in the view and colour.
  Saved with the session.
- **I2C port expander instance**: reads I2C items. Its chip, address and state of P0 to P7 over time are published
  as virtual channels.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An SPI signal bit-banged through a PCF8574 decodes, from SCL and SDA alone, to the same bytes as the
  same SPI signal captured on physical channels, in 100% of the test captures.
- **SC-002**: A person can build the chain I2C → expander → SPI on the expander's pins, from an empty set of
  decoders, in under 2 minutes, without reading documentation.
- **SC-003**: A person can assign any of 32 physical and 24 virtual channels to a role in under 5 seconds by typing
  part of its name or by picking its lane.
- **SC-004**: A shown virtual lane zooms and scrolls as smoothly as a physical lane over the same capture length.
  The time to draw a frame differs by no more than 10% in the rendering benchmarks.
- **SC-005**: Saving and reopening a session with virtual assignments, shown virtual lanes and bus roles restores
  every one of them, and gives identical decoding results, in 100% of the test sessions. A session saved before this
  feature opens with its capture and without its decoders; no capture is ever lost by opening a file, and no file
  crashes the program. Results saved by a decoder whose version has changed since are never shown as current.
- **SC-006**: Deleting, changing or failing a decoder in a chain never leaves a dependent decoder showing results
  from the old source. Every such case is covered by a test.
- **SC-007**: Generation from the same seed gives identical signals. The expander decoder reads back 100% of the
  generated pin states.

## Assumptions

- `{decoder}` in an identifier is the id of the decoder (`pcf8574`, the same for the PCF8574A option), not the name
  the user gives the instance. Renaming an instance does not change its identifiers. `{n}` counts from 1 within one
  capture.
- When the user renames a physical channel, the assignments follow it. Identifiers shown in the interface change
  with the name, while the saved identity does not.
- The PCF8574 is quasi-bidirectional: a read gives the levels of the pins, which may differ from what was written
  when something outside pulls a pin low. The decoder takes a read as the state at that moment.
- The moment the pins change is taken from the datasheets of the PCF8574 and PCF8574A, at the acknowledge of the
  byte. The plan confirms the exact edge.
- Virtual channels are not stored in the capture's sample storage as recorded data. They are derived from decoding
  and can be rebuilt, and saving a session does not store their samples.
- A bus role's lines are counted from 0, and the maximum is 32 lines (the widest bus of the supported devices).
- The existing decoders (I2C, SPI, UART, Modbus) keep their roles. Their single-channel roles get the new picker
  with no other change.
- Decoding a capture again always gives what the current decoders give, so dropping saved results loses no user
  data; only the time to decode again is spent.
- Saleae Logic and PulseView are references for the behaviour only. No design or code is copied (Principle XII).
