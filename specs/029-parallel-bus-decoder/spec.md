# Feature Specification: Parallel bus decoder

**Feature Branch**: `029-parallel-bus-decoder`

**Created**: 2026-12-20

**Status**: Draft

**Input**: User description: "029-parallel-bus-decoder" (the roadmap entry 029 and its section "Parallel (029)" under
"Parallel bus and HD44780", as agreed with the owner)

## Overview

A parallel bus moves a whole word at once: eight or sixteen data lines, often an address, and one or two strobes that
say when the word is valid. Memory chips, the processors of the i8080, 6800 and i8051 families, Multibus boards and
character displays such as the HD44780 all talk this way. Today the user can make a bus of the lines and read its
value (028), but has to find the strobe edges by eye and read the value at each one.

This feature adds a **Parallel** decoder: one universal decoder for such buses, over channels of any kind, physical
or virtual. It knows the bus and nothing of the device on it. What the user gets:

- **The bus cycles on a lane**: for each cycle, read or write, the address and the data in hexadecimal.
- **Presets** for the common buses, which set the lines and how they act: memory, i8080, 6800, i8051, Multibus,
  HD44780 direct, HD44780 through an I2C backpack.
- **Lines found by their names**: channels named `D0`, `A3`, `RD`, `E`, `RS` and the like are assigned to their roles
  when the decoder is added; the rest the user assigns by hand.
- **Errors where the timing is real**: data that changes on the strobe edge, two strobes at once.
- **The `parallel` items**: one per cycle, a contract the decoders above can rely on (the HD44780 of 031 first).
- **A generator** for the virtual device, so a bus can be tried without hardware and the decoder checks itself.

Out of scope:

- the HD44780 decoder and the Logic expressions decoder (030, 031);
- the meaning of a cycle for a given chip (what a write to an address of a memory map does);
- timing measured against a datasheet (setup and hold times in nanoseconds); only the checks named here are made;
- buses wider than 32 lines, and buses clocked on both edges (DDR);
- reading the bus from the items of another decoder; Parallel reads channels only;
- judging the width of a pulse, and filtering glitches; a filter can be a decoder of its own later.

## Clarifications

### Session 2026-12-20

- Q: Are the timing checks made on virtual lines, whose edges are those of the bus that carries them (I2C for an
  expander)? → A: The checks are tied to the signals that latch the values (the strobes and ALE) and their sampling
  edges. A virtual strobe is checked like a physical one, at the edges its decoder sets: for a backpack, data written
  in the same byte as the fall of E is a real fault of the firmware.
- Q: Does a strobe pulse shorter than a minimum width make a cycle? → A: Yes, every pulse makes a cycle, and the width
  is not checked at all: devices on one bus differ in speed, so "too short" is not defined. Filtering glitches can
  be a decoder of its own later. The clear fault is a latched line that changes in the same sample as the edge that
  latches it, because the value is then taken in an undefined state.
- Q: When another preset is chosen, what happens to the roles the previous preset or the names filled? → A: The roles
  filled by a preset or by a name are cleared and filled again for the new preset; the roles the user assigned by
  hand stay.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read the writes to a display wired to a microcontroller (Priority: P1)

A user has an HD44780 display wired to a microcontroller: eight data lines, E, RS and RW. The channels are named
`D0` … `D7`, `E`, `RS`, `RW`. They add Parallel, choose the preset **HD44780 direct**, and read the bytes written to
the display, each with the level of RS, without counting edges.

**Why this priority**: it is the first use in the chain to the HD44780 decoder, and the smallest bus with a strobe.

**Independent Test**: on a capture of a known sequence of writes to an HD44780 in 8-bit mode, add Parallel with the
preset, and compare the cycles on its lane with the sequence.

**Acceptance Scenarios**:

1. **Given** channels named `D0` … `D7`, `E`, `RS`, `RW`, **When** the user adds Parallel and chooses HD44780 direct,
   **Then** every one of these channels is assigned to its role and marked as found by its name, and the setup is
   complete.
2. **Given** that setup, **When** the decoder runs, **Then** its lane shows one cycle at each falling edge of E: write
   when RW is low, read when high, the data in hexadecimal, and the level of RS.
3. **Given** a display in 4-bit mode with only `D4` … `D7` wired, **When** the user assigns those four lines, **Then**
   each cycle has 4 bits of data (the pairing of nibbles is the work of the HD44780 decoder, 031).

---

### User Story 2 - Read a memory or processor bus with an address (Priority: P1)

A user probes a processor and a memory chip: an address bus, a data bus, a read strobe, a write strobe and a chip
select. They choose the preset **memory** or **i8080** and see every read and write with its address.

**Why this priority**: an address is what makes a bus readable beyond a display, and it is the general case the
roadmap asks for.

**Independent Test**: on a capture of known reads and writes at known addresses, compare the cycles with the list.

**Acceptance Scenarios**:

1. **Given** lines `A0` … `A15`, `D0` … `D7`, `/RD`, `/WR` and the preset i8080, **When** the decoder runs, **Then**
   each end of a pulse of `/RD` is a read and each end of a pulse of `/WR` is a write, with the address and the data
   sampled at that edge.
2. **Given** the preset memory with a chip select assigned, **When** a strobe pulse comes while the chip select is not
   active, **Then** no cycle is made for it (the chip was not addressed).
3. **Given** an IO/M line assigned (i8080), **When** a cycle is made, **Then** it says memory or I/O from the level of
   that line.

---

### User Story 3 - Read a display through an I2C backpack (Priority: P2)

A user has an HD44780 behind a PCF8574 backpack. With the I2C decoder and the I2C port expander of 027 already added,
they add Parallel with the preset **HD44780 through a backpack** and get the cycles of the display from the pins of
the expander.

**Why this priority**: it is the most common wiring of a hobby display, but it stands on 027 and adds little to
story 1 beyond the default wiring.

**Independent Test**: on a capture of an I2C bus driving a backpack with a known sequence, compare the cycles with
the sequence.

**Acceptance Scenarios**:

1. **Given** one expander whose virtual channels are `P0` … `P7`, **When** the user chooses the preset, **Then** the
   common wiring is assigned: P0 = RS, P1 = RW, P2 = E, P4 … P7 = D4 … D7, each marked as set by the preset.
2. **Given** a board wired otherwise, **When** the user assigns any line by hand, **Then** their choice is kept and
   the decoder runs with it.
3. **Given** firmware that writes the data with E high and then E low with the same data, **When** the decoder runs,
   **Then** no error is reported; **Given** firmware that changes the data in the same write as the fall of E,
   **Then** each such cycle is marked as not stable, as on physical lines.

---

### User Story 4 - Read a bus with the address multiplexed on the data (Priority: P2)

A user probes an i8051 with external memory: AD0 … AD7 carry the low byte of the address, latched on ALE, then the
data; A8 … A15 carry the high byte; `/PSEN` reads the program memory, `/RD` and `/WR` the data memory.

**Why this priority**: a classic bus that needs the latch; less common than stories 1 and 2 today.

**Independent Test**: on a capture of an i8051 fetching code and reading and writing external data, compare the
cycles with the expected addresses and data.

**Acceptance Scenarios**:

1. **Given** the preset i8051, **When** ALE falls, **Then** the low byte of the address is taken from the data lines,
   and the next cycle has the address made of that byte and of A8 … A15.
2. **Given** a pulse of `/PSEN`, **When** it ends, **Then** the cycle is a read of program memory.
3. **Given** a strobe with no ALE before it since the last cycle, **When** it ends, **Then** the cycle has its address
   marked as not known.

---

### User Story 5 - See what is wrong on the bus (Priority: P2)

A user chases a fault on a bus. Parallel marks the places where the timing breaks: the data changes on the edge
that samples it, or two strobes are active at once.

**Why this priority**: finding faults is what a logic analyzer is for, but the cycles come first.

**Independent Test**: on generated captures with each fault placed at a known time, check that each fault is
reported once, at its place, and nothing else is.

**Acceptance Scenarios**:

1. **Given** a data line that changes in the same sample as the edge that samples it, **When** the decoder runs,
   **Then** the cycle is marked with an error that says the data was not stable.
2. **Given** a strobe pulse of one sample, **When** the decoder runs, **Then** it makes a cycle like any other: what is
   too short depends on the devices on the bus, so the width is not judged.
3. **Given** the read and the write strobes active at the same time, **When** the decoder runs, **Then** that place is
   marked with an error, and the cycle's direction is not known.

---

### User Story 6 - Try a bus on the virtual device (Priority: P2)

A user with no hardware picks the virtual device, adds Parallel with a preset, and records: the device generates a
bus that the decoder reads back, cycle for cycle.

**Why this priority**: required for every decoder that can be used with the virtual device, and it is how the decoder
checks itself.

**Independent Test**: generate a capture for each preset, decode it, and compare the cycles with the ones generated.

**Acceptance Scenarios**:

1. **Given** the virtual device and Parallel with a preset, **When** the user records, **Then** the lines of the
   preset carry bus cycles, and the decoded cycles equal the ones generated.
2. **Given** a decoder stacked on Parallel (the test reader until 031), **When** the virtual device generates for that
   decoder, **Then** its content goes down through Parallel to the lines and decodes back equal.
3. **Given** errors asked of the generator (data changing on the edge, two strobes at once), **When** it records, **Then**
   each is reported where it was put.

---

### User Story 7 - Read a set of pins with no strobe (Priority: P3)

A user watches eight pins of a port with no strobe. Each change of any line is a new value on the lane.

**Why this priority**: useful, but a bus shown as a value (028) already shows much of it.

**Independent Test**: on a capture of eight pins changing, check that every change is one cycle with the new value.

**Acceptance Scenarios**:

1. **Given** data lines and no strobe, **When** the decoder runs, **Then** each change of any line is a cycle with the
   value after the change, direction not known.
2. **Given** a settle time set, **When** several lines change within it, **Then** they make one cycle with the value
   at its end.

---

### Edge Cases

- **A line in a gap.** A strobe edge, or the sampling of a line, that falls in a gap of the capture gives no cycle,
  and the gap is shown as it is for any decoder. A line not known at the edge (before its first state) makes the
  cycle's value not known, not a guess.
- **A strobe that never ends.** A pulse still active when the capture ends gives no cycle.
- **Both read and write strobes, and E with R/W.** A preset uses one scheme; if the user assigns both, each strobe
  makes its own cycles.
- **Data narrower than a byte, address of odd width.** Widths are those of the lines assigned (1 to 32); hexadecimal
  digits follow the width, as for a bus value in 028.
- **Missing lines in the middle of a bus.** A bus role is assigned from line 0 with no gap (decoder API 2.0). A
  missing middle line is assigned to the constant `0`.
- **A chip select that changes during a strobe pulse.** The level at the sampling edge counts.
- **ALE without a cycle after it.** The latched address is kept for the next cycle only; a second ALE replaces it.
- **A preset chosen after another.** The roles the first preset or the names filled are cleared and filled again; the
  roles the user assigned by hand stay, and the new preset fills around them.
- **Two expanders.** The backpack preset fills the roles only when exactly one decoder publishes `P0` … `P7`; with
  several, the user picks.
- **Virtual and physical lines mixed.** The checks look at the edges as they are, whatever the kind of line: a virtual
  line changes where its decoder set it, on a real edge (027).
- **Very many cycles.** A strobe every few samples over a long capture; drawn as activity when zoomed out, like the
  cycles of the other decoders.
- **The limits of instances.** The chain I2C → expander → Parallel → HD44780 is four deep, the most allowed; with
  Logic expressions beside it, five instances of the eight.

## Requirements *(mandatory)*

### Functional Requirements

**Lines and roles**

- **FR-001**: Parallel MUST offer these roles, each optional except the data:
  - the data bus, 1 to 32 lines;
  - the address bus, 0 to 32 lines;
  - the strobes: read, write, I/O read, I/O write, E with R/W, program read (PSEN), and ALE;
  - the control lines: chip select, memory or I/O (IO/M), register select (RS or D/C), and ready (READY or XACK).
- **FR-002**: For each strobe, the user MUST be able to set its active level and the edge that samples the bus: the
  start or the end of its pulse. The default is the end. For a chip select and for ALE, the active level.
- **FR-003**: A setup MUST be complete when the data bus has at least one line. Any other role may stay empty.

**Presets**

- **FR-004**: Parallel MUST offer the presets below. A preset sets the active levels and the sampling edges, and fills
  the empty roles from the names it knows:

  | Preset | Lines | Strobe and sampling |
  |--------|-------|---------------------|
  | none | as chosen | as chosen |
  | memory | A, D, /CE, /OE, /WE | end of /OE (read), end of /WE (write), only while /CE is active |
  | i8080 | A, D, /RD, /WR, IO/M | end of /RD, end of /WR |
  | 6800 | A, D, E, R/W | falling edge of E; read when R/W is high |
  | i8051 | AD0 … AD7, A8 … A15, ALE, /RD, /WR, /PSEN | address low byte latched at the fall of ALE; end of the strobes |
  | Multibus | A, D, /MRDC, /MWTC, /IORC, /IOWC, /XACK | end of each command; memory or I/O from the command |
  | HD44780 direct | E, RS, RW, D0 … D7 or D4 … D7 | falling edge of E; read when RW is high |
  | HD44780 backpack | P0 = RS, P1 = RW, P2 = E, P4 … P7 = D4 … D7 of one expander | as HD44780 direct |

- **FR-005**: Each role MUST remember whether it was assigned by hand or filled by a preset or a name. Choosing a
  preset MUST clear the roles filled by a preset or a name and fill them again for the new preset, and MUST NOT
  touch a role assigned by hand. A role filled by a preset or a name and then changed by the user counts as assigned
  by hand. Every role stays open to change by hand.

**Lines found by their names**

- **FR-006**: Each role MUST declare the channel names it recognises, compared with their case ignored: `D0` … `D31`,
  `DB0` …, `AD0` … for the data; `A0` … `A31` for the address; for the other roles the names of the table in
  `contracts/parallel-decoder.md` (`RD`, `OE`, `MRDC`, `MEMR`, `WR`, `WE`, `MWTC`, `MEMW`, `IORD`, `IORC`, `IOR`,
  `IOWR`, `IOWC`, `IOW`, `E`, `EN`, `RW`, `R/W`, `PSEN`, `ALE`, `CS`, `CE`, `IO/M`, `RS`, `DC`, `D/C`, `READY`, `RDY`,
  `XACK`). A name marks an active-low line with a leading `/`, `#`, `~`, or `n` before a capital letter, or a
  trailing `#`, `_n`, `_N` or `'`; the mark is not part of the name compared.
- **FR-007**: When Parallel is added, and when a preset is chosen, every empty role whose name matches exactly one
  channel MUST be assigned that channel, physical or virtual, and the picker MUST mark it as found by its name. A bus
  role MUST be filled from a bus of 028 or from channels named by the rule of names, bit 0 first. A role that matches
  several channels MUST stay empty.
- **FR-008**: A role found by a name that marks an active-low line (`/RD`, `nWR`, `CS#`) MUST get the active level
  low; otherwise the preset's level, or high.

**Cycles**

- **FR-009**: A cycle MUST be made at each sampling edge of a strobe whose pulse is complete, with:
  - the direction: read, write or not known (from the strobe, or the level of R/W for E);
  - the space: memory, I/O, program, or not known (from the strobe, IO/M, or PSEN);
  - the address, when an address bus is assigned or an address was latched, with its width;
  - the data, with its width;
  - the strobe that made it;
  - the level of each control line assigned, at the sampling edge.
- **FR-009a**: The levels taken at a sampling edge MUST be those the lines hold while the strobe is still active: at
  the end of a pulse, the levels just before the edge; at its start, the levels from the edge on. A line that changes
  in the same sample as the edge has no defined level there (FR-014).
- **FR-010**: When a chip select is assigned, a strobe pulse that ends while it is not active MUST make no cycle.
- **FR-011**: With the address multiplexed (ALE assigned), the low bits of the address MUST be the data lines at the
  end of ALE's active pulse, and the address bus MUST give the bits above them. A cycle with no ALE since the last
  cycle MUST have its address not known.
- **FR-012**: With no strobe assigned, each change of any assigned line MUST make one cycle with the values after it.
  With a settle time (an option in samples, default 0), a cycle MUST be made only once the lines have not changed for
  more than the settle time, with the values then; so changes closer together than it make one cycle.
- **FR-013**: A value whose line is not known at the sampling edge, or falls in a gap, MUST be not known, and no cycle
  MUST be made over a gap of the strobe.

**Errors**

- **FR-014**: Parallel MUST report, as error annotations at their place, with a message in the six languages:
  - a data or address line that changes in the same sample as the edge that samples it (for ALE, the edge that
    latches the address);
  - two strobes of different directions active at the same time.
- **FR-015**: The checks MUST be tied to the strobes and ALE and to their sampling edges, and MUST be made the same
  way for physical and virtual lines: a virtual line is checked at the edges its decoder set.

**What is shown**

- **FR-016**: The lane MUST show each cycle as a block from the start to the end of its strobe pulse (a single
  sample without a strobe), with its direction (`R`, `W`, or none), its space when known, the address and the data in
  hexadecimal with `0x` and as many digits as their widths need, and the levels of RS and of the chip select when
  assigned. Blocks MUST have the outline of bus values (hexagons).
- **FR-017**: Cycles too dense to read MUST be drawn as activity, as for the other decoders.

**Items for the decoders above**

- **FR-018**: Parallel MUST publish one `parallel` item per cycle, with the fields of FR-009, in time order, under a
  written contract like that of the I2C items.

**Generator**

- **FR-019**: Parallel MUST have a generator for the virtual device. For each preset it MUST produce cycles on the
  lines of the preset, with the levels and edges set, and encode the content of a decoder stacked on it.
- **FR-020**: The generator MUST be able to put each error of FR-014 at a chosen place.
- **FR-021**: Content generated and decoded back MUST be equal, for each preset (round trip).

**Interface**

- **FR-022**: Every new text (the name and description of the decoder, roles, presets, options, errors) MUST be in the
  six languages.
- **FR-023**: The setup of Parallel MUST be usable from the keyboard, as the setups of the other decoders are.

### Key Entities

- **Parallel setup**: the roles and their channels, with how each was assigned (by hand, by a preset or by a name),
  the preset, the active level and sampling edge of each strobe, the
  active level of the chip select and of ALE, and the settle time.
- **Bus cycle**: one transfer on the bus: when it was (the strobe pulse), direction, space, address and its width,
  data and its width, the strobe, the levels of the control lines, and whether an error was found in it.
- **`parallel` item**: a bus cycle as data for the decoders above, in a fixed layout described by a contract.
- **Preset**: a named set of roles with the names they look for, active levels and sampling edges.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For 100% of the generated captures of every preset, the decoded cycles equal the generated ones: count,
  order, direction, space, address and data.
- **SC-002**: With channels named as the preset expects, a person gets the cycles of an HD44780 on the lane in under
  30 seconds from opening Add decoder, without assigning a line by hand.
- **SC-003**: Every fault put in by the generator is reported once at its place, and a capture without faults reports
  none, on 100% of the test captures, with physical lines and through an expander.
- **SC-004**: Decoding a capture of 1 million cycles on a 16-line data bus with an address takes at most 1.5 times as
  long per edge as the I2C decoder takes on a capture of the same number of edges. (Revised 2026-12-31 from "no
  longer": a cycle samples every line of its buses and writes a block, an arrow and an item; see research R6.)
- **SC-005**: A setup saved in a session reopens with the same preset, channels, options and way each role was
  assigned in 100% of the test sessions.

## Assumptions

- The roles, buses, virtual channels, picker and constant channels of 027 and the buses of 028 are used as they are;
  the picker's mark for a role found by its name, kept for 029 since 027, is turned on here.
- The decoder API grows the names a role recognises, so it gets a new minor version; decoders that do not declare
  names are unchanged.
- The limits of 007 (8 instances, a chain 4 deep) are enough for I2C → expander → Parallel → HD44780 with Logic
  expressions beside it, so they are not raised here.
- The sampling edge default is the end of a pulse, because most buses latch then (the rise of /WR, the fall of E).
- Timing checks are made only in samples, against the capture's sample rate; nanosecond limits from datasheets are a
  later feature.
- The I/O read and write strobes count as separate roles so that Multibus is covered; other buses use what they need.
