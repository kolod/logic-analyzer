# Feature Specification: Logic expressions

**Feature Branch**: `030-logic-expressions`

**Created**: 2026-12-31

**Status**: Draft

**Input**: User description: "030-logic-expressions" (the roadmap entry 030 and its section "Logic expressions (030)"
under "Parallel bus and HD44780")

## Overview

On a processor board, a peripheral is selected by glue logic: an address decoder that turns the top address lines and
an enable signal into a chip select, a gate that inverts a line, a few gates that combine two strobes. The analyzer
records the address lines and the strobes, but not the chip select a decoder chip makes from them, and often that
signal is not on any pin the probe can reach. Today the user has to work out by eye where the chip select would be
active, and a decoder such as Parallel cannot be told to take only the cycles of one chip.

This feature adds a **Logic expressions** decoder. The user writes formulas in a syntax borrowed from VHDL, the
language such glue logic is described in, and each formula becomes a channel that other decoders read and that can
be shown as a lane:

```text
CS_LCD <= '1' when A(15 downto 12) = x"8" and E = '1' else '0';
nRD    <= not RD;
```

What the user gets:

- **Channels computed from channels**, physical or virtual, as exact in time as the channels they come from.
- **The syntax of VHDL** for the formulas: the logic operators, slices of a bus compared with constants, and
  conditional assignment.
- **Errors in a formula shown where they are**, before anything is decoded, in the six languages.
- **The outputs as channels of the capture**: chosen in the picker of any other decoder (Parallel's chip select
  first), shown as lanes, saved with the session.

Out of scope:

- logic with memory: latches, flip-flops and `rising_edge` (a formula gives a value from its inputs at the same
  sample only; Parallel latches the address on ALE itself);
- making the inputs give the outputs a decoder above needs (an address that selects the display): extended in 031;
- outputs of several bits (a bus as the result of a formula); each output is one line;
- arithmetic on buses (`A + 1`), and the rest of VHDL: entities, processes, variables, types, functions, libraries;
- delays (`after 10 ns`): an output changes in the same sample as the input that changed it;
- the HD44780 decoder (031) and the chain recipes.

## Clarifications

### Session 2026-12-31

- Q: Does a formula describe only combinational logic, or also latches and flip-flops? → A: Combinational only: an
  output depends only on its inputs at the same sample. Memory can be added later without changing the language.
- Q: How does the user give the decoder its inputs and the names the formulas use? → A: Inputs the user adds in the
  block, each with a name and its channels (one line, or the lines of a bus); the inputs a formula names are filled
  from the channels of the same names, as the roles of 029, marked as found by name, and each can be changed by hand.
- Q: What does the generator of the decoder do on the virtual device? → A: It drives with random levels the inputs no
  other generator drives, so the outputs change; the outputs are checked against a reference evaluation. Making the
  inputs give the outputs a decoder above needs is left to 031, which extends this generator.
- Q: Is a new output shown as a lane at once? → A: Yes: an output that applying the formulas creates is shown as a
  lane under the decoder's lane; an output that leaves the formulas takes its lane with it; a lane the user hid is not
  shown again when the formulas are applied again.
- Q: When do the formulas take effect? → A: When the user applies them: the **Apply** button, Ctrl+Enter in the
  field, or leaving the field; not while typing.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Make the chip select of a display on a processor bus (Priority: P1)

A user has a 6800-type processor that reaches a character display at the addresses 0x8000 to 0x8FFF: the display
is selected when A15 to A12 are `1000` and E is high. The address lines A0 to A15 and E are recorded; the chip select
is made inside a decoder chip and cannot be probed. The user adds **Logic expressions**, writes
`CS_LCD <= '1' when A(15 downto 12) = x"8" and E = '1' else '0';` and applies it: the inputs `A` and `E` are filled
from the channels of those names, and a new channel `CS_LCD` appears, shown at once as a lane. The user chooses it as
the chip select of a Parallel decoder, which then shows only the cycles of the display.

**Why this priority**: this is why the decoder is on the roadmap: the select of a device on a processor bus, which
Parallel (029) and HD44780 (031) need.

**Independent Test**: on a synthetic capture with A0 to A15 and E, write the formula; the lane of `CS_LCD` is high
exactly where A15 to A12 are `1000` and E is high, and a Parallel decoder with `CS_LCD` as its chip select makes
cycles only there.

**Acceptance Scenarios**:

1. **Given** the address lines named `A0` … `A15` and a line `E`, **When** the user writes the formula above, **Then**
   one output `CS_LCD` is offered, and its value at every sample is what the formula gives for the inputs at that
   sample.
2. **Given** the output, **When** the formulas are applied, **Then** it is shown as a lane under the decoder, each
   of its edges lies on the edge of the input line that changed it, and a marker snaps to it as to a recorded edge.
3. **Given** a Parallel decoder, **When** the user chooses `CS_LCD` as its chip select, **Then** it makes cycles
   only where `CS_LCD` selects the chip, and it decodes again whenever the formula changes.

---

### User Story 2 - See at once what is wrong in a formula (Priority: P1)

The user types a formula with a mistake: a missing `else`, a name that is not an input, a slice wider than the bus,
a constant of four bits compared with a slice of three. The block of the decoder says what is wrong and where (the
line and the place in it), in the user's language, and nothing is decoded until the formulas are right. The outputs
of the formulas that were right before keep their channels, so the decoders that read them are not cut off while the
user types.

**Why this priority**: a formula language with silent or vague errors is worse than none; the user must be able to
write a formula without knowing VHDL well.

**Independent Test**: for each kind of error, enter a formula that has it: the message names the kind and the place,
and no output changes until the error is fixed.

**Acceptance Scenarios**:

1. **Given** a formula with a syntax error, **When** the user applies it, **Then** the block shows the error with its
   line and column and a short message, and the previous outputs stay as they were.
2. **Given** a formula that names `B(3)` and no input `B`, **When** the user applies it, **Then** the message says
   that `B` is not an input.
3. **Given** `A(15 downto 12) = x"80"`, **When** the user applies it, **Then** the message says that a slice of 4
   bits is compared with a constant of 8 bits.
4. **Given** two formulas that assign the same output, **When** the user applies them, **Then** the message names the
   output assigned twice.
5. **Given** the errors fixed, **When** the user applies the formulas, **Then** the messages go and the outputs are
   computed.

---

### User Story 3 - Write the glue logic of a whole board (Priority: P2)

A board has more than one device on its bus: a ROM at 0x0000 to 0x7FFF, a RAM at 0x8000 to 0xBFFF, two
peripherals above, and an inverted strobe. The user writes one formula per signal in the same decoder, a dozen
lines, and gets one output for each. A formula may use an output defined above it (`CS_IO <= not A(15) nand
A(14);` then `CS_UART <= CS_IO and not A(3);`).

**Why this priority**: real boards decode several selects at once; one decoder per signal would fill the decoder
list and the limit of instances.

**Independent Test**: twelve formulas in one decoder give twelve outputs, each equal to its formula on a synthetic
capture; a formula that uses an output defined below it, or itself, is refused with a message.

**Acceptance Scenarios**:

1. **Given** twelve formulas, **When** applied, **Then** twelve outputs are offered, in the order of the formulas.
2. **Given** a formula that uses an output defined in an earlier formula, **When** applied, **Then** it is computed
   from that output's value.
3. **Given** a formula that uses its own output, or one defined after it, **When** applied, **Then** the message
   names the loop or the order, and nothing changes.
4. **Given** an output renamed in its formula, **When** applied, **Then** the decoders that read the old name lose
   that channel, as when a channel is removed, and a message names them.

---

### User Story 4 - Choose the inputs and their names (Priority: P2)

Each input of the decoder has a name the formulas use (`A`, `E`) and its channels: one line, or the lines of a bus,
bit 0 first. When the formulas are applied, an input they name that does not exist yet is added and filled from the
channels of the same name, as the roles of Parallel (029): `A` from `A0`, `A1` … or from a bus of the capture named
`A`, `E` from the channel `E`; such channels are marked as found by name. The user can add, rename and remove inputs
and change any channel by hand, in the same pickers as the other decoders; a channel chosen by hand keeps its choice.

**Why this priority**: every formula depends on it, but a capture whose channels are already named is the common
case, so the default must be quick and the rest must stay in the user's hands.

**Independent Test**: on a capture with `A0` … `A15` and `E`, applying a formula on `A(15 downto 12)` and `E` adds
the inputs `A` (16 lines) and `E`, filled and marked; changing `E` by hand keeps that choice when the formulas are
applied again.

**Acceptance Scenarios**:

1. **Given** the channels `A0` … `A15` and `E`, **When** the user applies a formula on `A(15 downto 12)` and `E`,
   **Then** the inputs `A` with the 16 lines (bit 0 `A0`) and `E` are added, each channel marked as found by name.
2. **Given** a bus of the capture (028) named `A`, **When** a formula names `A(3)`, **Then** the input `A` takes the
   lines of that bus, and `A(3)` reads its fourth line.
3. **Given** a formula that names `CS` and no channel named `CS`, **When** applied, **Then** the input `CS` is added
   with no channel, the block says it must be chosen, and nothing is computed until it is.
4. **Given** an input chosen by hand, **When** the formulas are applied again, **Then** it keeps its channels.
5. **Given** an input that no formula names any more, **When** applied, **Then** it stays, so its channels are not
   lost, and the user can remove it.
6. **Given** a formula that names `A(17)` with an input `A` of 16 lines, **When** applied, **Then** the message says
   that line 17 is outside the input.

---

### User Story 5 - Know where an output is not known (Priority: P3)

A capture starts with an input that has no level yet (a virtual channel before its first state) and has lost samples
in the middle. Where the value of an output depends on an input that is not known, the output is not known and is
drawn so; where the inputs that are known fix it (`'0' and anything` is `'0'`), it is known.

**Why this priority**: a wrong level shown as certain would mislead the decoders above; a not-known level that the
known inputs fix would hide real cycles.

**Independent Test**: on a capture with a gap and a virtual input before its first state, the output is not known
exactly where the formula cannot be decided from the known inputs.

**Acceptance Scenarios**:

1. **Given** `Y <= A and B;` with `A` low and `B` not known, **Then** `Y` is low.
2. **Given** `Y <= A xor B;` with `B` not known, **Then** `Y` is not known.
3. **Given** a gap in the capture, **Then** every output that depends on a channel in the gap is not known there.

---

### User Story 6 - Try it on the virtual device (Priority: P3)

On the virtual device, the decoder's generator drives with random levels the inputs that no other generator drives,
so the outputs change and can be looked at; an input that another decoder's generator drives (the address lines of a
Parallel decoder) keeps that signal. The same seed gives the same signals.

**Why this priority**: the constitution asks every decoder usable on the virtual device to have a generator and a
round trip; for a decoder of pure logic the round trip is its outputs against a reference evaluation of its formulas.

**Independent Test**: on the virtual device, with a Logic expressions decoder alone, capture twice with one seed: the
inputs change, the two captures are equal, and the outputs equal the reference evaluation at every sample.

**Acceptance Scenarios**:

1. **Given** the virtual device and a Logic expressions decoder whose inputs no other decoder uses, **When** the user
   captures, **Then** its inputs carry random levels and its outputs equal the formulas at every sample.
2. **Given** a Parallel decoder on the address lines and a Logic expressions decoder on the same lines, **When** the
   user captures, **Then** the address lines carry the Parallel cycles, and the outputs follow them.
3. **Given** the same seed and setup, **When** the user captures twice, **Then** the signals are the same.

---

### Edge Cases

- A formula with no inputs (`ONE <= '1';`): a constant output, with no edges.
- An input line that is a constant channel `0` or `1`: read as that level.
- Inputs that change in the same sample: the output is computed once from the new levels, so a formula whose value
  does not change makes no edge and no glitch.
- A formula whose output never changes in the capture: a channel with no edge, shown at its level.
- Mixing operators without parentheses (`A and B or C`), which VHDL refuses: refused with a message that asks for
  parentheses.
- Names in another case (`a(3)` for `A(3)`, `Cs_Lcd`): VHDL ignores case; the formulas do too, and an output keeps the
  case it was written in.
- A name that is a word of the language (`and`, `else`) or not a VHDL name (`3X`, `A__B`): refused with a message.
- An output whose name is also the name of an input of the same decoder: refused. It may equal the name of a channel
  of the capture, since the pickers show it with its decoder (`logic_1.CS`).
- A slice in the wrong direction (`A(12 downto 15)`) or written with `to` (`A(12 to 15)`): refused, with a message
  that asks for `downto` with the higher index first, the order of the bits of a bus.
- A constant written as bits, in hexadecimal or as one bit (`"1000"`, `x"8"`, `b"1000"`, `'1'`), and `x"8"` against
  a slice of 3 bits: refused, the widths must match.
- Comments (`-- the LCD`) and empty lines: allowed anywhere.
- A formula text that is very long, or a great many outputs: refused above the limits, with a message.
- A decoder that reads an output while the formulas have an error: it keeps the output of the last formulas that were
  right.
- Removing the Logic expressions decoder while others read its outputs: as for any decoder that publishes channels
  (027), the readers lose those channels and a message names them.
- A session saved with formulas and opened by an older version without this decoder: kept and written back unchanged,
  as for any unknown decoder.

## Requirements *(mandatory)*

### Functional Requirements

**The decoder**

- **FR-001**: The application MUST offer a decoder **Logic expressions** that reads channels (physical, virtual or
  constant) and publishes one channel for each output of its formulas, which every other decoder can read and which
  can be shown as a lane, as the virtual channels of 027.
- **FR-002**: The decoder MUST take its formulas as text written in the block of the decoder, over several lines, and
  MUST apply them when the user presses **Apply**, presses Ctrl+Enter in the field, or leaves the field, and not while
  the user types. Until the text is applied, the block MUST say that it has changes not applied; the errors are
  checked and shown when it is applied.
- **FR-003**: Each input MUST have a name the formulas use and its channels, one line or the lines of a bus, bit 0
  first; the user MUST be able to add, rename and remove inputs and choose each channel in the pickers of 027,
  including a bus of the capture (028) for an input of several lines.
- **FR-003a**: When the formulas are applied, an input they name that does not exist MUST be added and filled from the
  channels of the same name (a bus or a run `A0`, `A1` … for a name used with an index or a slice; a channel of that
  name otherwise), with the matching rules of 029, and marked as found by name; a channel chosen by hand MUST keep
  its choice. An input left with no channel MUST be shown as to be chosen, and nothing is computed until it is.
- **FR-003b**: The number of lines of an input MUST be what its channels give; an index or a slice outside it MUST be
  an error.

**The language**

- **FR-004**: A formula MUST be a signal assignment `name <= expression;`, and the text MAY hold several, one output
  each; comments start with `--` and run to the end of the line.
- **FR-005**: The expressions MUST support the single bits `'0'` and `'1'`; the names of inputs and of outputs defined
  above; one line of a bus `A(3)`; the operators `not`, `and`, `or`, `nand`, `nor`, `xor`, `xnor`, with the precedence
  and the parentheses rules of VHDL (operators of different kinds, and `nand` or `nor` in a chain, need
  parentheses).
- **FR-006**: The expressions MUST support the comparison of a slice of a bus (`A(15 downto 12)`) or of a whole bus
  with a constant of the same width written in bits (`"1000"`, `b"1000"`) or in hexadecimal (`x"8"`), with `=` and
  `/=`, and the comparison of a single line with `'0'` or `'1'`; a comparison gives one bit.
- **FR-007**: The formulas MUST support conditional assignment `Y <= a when c1 else b when c2 else d;`, with any
  number of conditions, ending with `else`.
- **FR-008**: Names MUST follow the rules of VHDL basic identifiers (a letter, then letters, digits and single
  underscores, not ending in one) and MUST be compared ignoring case; an output keeps the case it is written in.
- **FR-009**: A formula MAY use an output defined in an earlier formula of the same decoder; a formula that uses
  its own output or one defined after it MUST be refused.

**Errors**

- **FR-010**: Each error MUST be shown in the block with the line, the column and a message in the user's language:
  a syntax error, a name that is not an input or an output above, an index or a slice outside its bus, a constant and
  a slice of different widths, an output assigned twice, a loop or a use before definition, an output name that
  clashes with an input, a word of the language used as a name, and a limit exceeded.
- **FR-011**: While the formulas have an error, the decoder MUST keep the outputs of the last formulas that were
  right, and MUST say that it shows those.
- **FR-012**: A decoder that reads an output that the new formulas no longer define MUST lose that channel, with one
  message that names the decoders, as when a decoder that publishes channels is removed (027).

**The outputs**

- **FR-013**: At every sample, an output MUST equal its formula applied to the levels of its inputs at that sample.
- **FR-014**: Each edge of an output MUST lie on an edge of the input whose change caused it; inputs changing in the
  same sample are applied together, so an output makes no edge that the levels after the sample do not give.
- **FR-015**: An output MUST be not known where its value depends on an input that is not known (before its first
  state, in a gap of the capture), and known where the known inputs fix it: the operators follow the logic of VHDL's
  `std_logic` for `'0'`, `'1'` and an unknown value (`'0' and` anything is `'0'`, `'1' or` anything is `'1'`), and a
  comparison is the `and` of the comparisons of its bits, so a known bit that differs makes it `'0'`, and otherwise an
  unknown bit makes it not known. A condition of `when` that is not known makes the result not known, unless every
  branch it could take gives the same known value.
- **FR-016**: The outputs MUST be named after their formulas (`CS_LCD`), with the identifier of the decoder before
  them as for every virtual channel (`logic_1.CS_LCD`), and offered in the pickers in the order of the formulas.

**The lane, saving and limits**

- **FR-017**: The lane of the decoder MUST show no annotation of its own: the formulas that apply never have an error
  (a text with errors is not applied, FR-011), and the decoder is marked incomplete while an input has no channel.
- **FR-017a**: An output that applying the formulas creates MUST be shown at once as a lane under the decoder's lane,
  in the order of the formulas; an output that leaves the formulas MUST take its lane with it; a lane the user hid
  MUST stay hidden when the formulas are applied again. Otherwise the lanes of the outputs behave as those of the
  virtual channels of 027 (renamed, recoloured, moved, shown and hidden from the decoder's block).
- **FR-018**: The formulas and the inputs MUST be saved with the session and restored when it is opened; the outputs
  are computed again.
- **FR-019**: The decoder MUST refuse, with a message, more than 32 outputs, a text of more than 16 000 bytes,
  more than 96 input lines in all, and more than 32 lines in one input.
- **FR-020**: The decoder MUST count as one instance and one level of the stack toward the existing limits (8
  instances, a stack 4 deep).
- **FR-021**: The decoder MUST have a generator that drives with random levels, reproducibly from the seed, the
  inputs that no other generator drives; an input another generator drives keeps that signal. The round trip MUST be
  the outputs against a reference evaluation of the formulas on the generated inputs. Choosing input values that give
  the outputs a decoder above needs is left to 031.

### Key Entities

- **Formula**: one signal assignment, with its output name, its expression and its place in the text (line and
  column), for the messages.
- **Output**: a channel published by the decoder, one per formula, named after it; its level at each sample is the
  formula's value, its edges lie on the edges of the inputs.
- **Input**: a channel (or the lines of a bus) the formulas read, with the name the formulas use for it.
- **Formula error**: a kind, a line, a column and a message; the decoder lists them all and decodes nothing new until
  there are none.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every formula in the test set (each operator, slice comparisons in bits and hexadecimal, chained
  `when … else`, outputs used by later outputs), the output equals a reference evaluation at every sample of a
  synthetic capture of at least 100 000 samples, with inputs not known and a gap included.
- **SC-002**: A user who knows the address map can make the chip select of User Story 1 and choose it in a Parallel
  decoder in under two minutes, from opening Add decoder.
- **SC-003**: Every error kind of FR-010 is reported with the right line and column, and in each of the six
  languages.
- **SC-004**: Computing the outputs of 16 formulas over 16 input lines takes at most twice as long per input edge as
  the I2C decoder takes per edge on a capture of the same number of edges.
- **SC-005**: A session saved with formulas reopens with the same formulas, inputs and outputs, and every decoder that
  reads an output decodes the same as before.

## Assumptions

- The inputs are ordinary channels of 027 (physical, virtual or constant), so an output can stand on the pins of an
  expander or on another Logic expressions decoder.
- The keywords of the language are those of VHDL in English in every language of the application; only the messages
  are translated.
- The decoder API gains what this decoder needs: options that hold text, and virtual channels whose number and names
  come from the setup instead of the descriptor. The plan decides the shape, and the versions of the decoder and
  host APIs change with it.
- Delays are not modelled: the outputs change in the sample of the input edge, as the hardware does at the time scale
  of a logic analyzer.
- The limits of instances and of the stack depth of 027 stay; a chain I2C → expander → Parallel → HD44780 with Logic
  expressions beside it fits.
