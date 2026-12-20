# Feature Specification: Channel buses

**Feature Branch**: `028-channel-buses`

**Created**: 2026-12-18

**Status**: Draft

**Input**: User description: "028-channel-buses" (the roadmap entry 028 and its section "Channel buses (028)" under
"Parallel bus and HD44780", as agreed with the owner)

## Overview

A parallel bus is eight, sixteen or thirty-two wires that carry one value. Today each wire is a lane of its own, so
to read a byte on D0 to D7 the user reads eight waveforms and adds up the bits in their head. To give the eight
lines to a decoder they choose them one by one, or use the "fill" buttons of 027.

This feature lets the user **group channels into a bus**, seen and chosen as one. It is a view feature, made before
the Parallel decoder (029), so that the buses of 029 to 031 are read as values and chosen in one step.

What the user gets:

- **A bus made from channels named alike** (`D0` to `D7`, `A8` to `A15`, `pcf8574_1.P4` to `P7`). The program checks
  the names, so a bus always has its bits in order.
- **Two ways to show a bus**:
  - **as lines**, its channels one by one under the name of the bus;
  - **as a value**, one lane with the value of the bus in hexadecimal (`0x3F`), as waveform viewers and datasheets
    show it.
- **The bus kept in the session**, with its name, its lines and how it is shown.
- **The bus offered to the decoders**: the channel picker of 027 lists the buses, and choosing one for a bus role
  (D, A) fills all its lines in one step.
- **A context menu on the lanes of the signal view**, and a selection of several lanes, through which buses are made
  and undone.

Out of scope:

- the Parallel, Logic expressions and HD44780 decoders (029 to 031);
- values shown in binary, decimal or as characters (a later feature; the session format leaves room for them);
- buses whose lines are not named by the rule (a bus of channels picked freely, with bit numbers given by hand);
- triggering on the value of a bus.

## Clarifications

### Session 2026-12-19

- Q: What does "Make a bus" on one lane, with no selection, take? → A: The longest unbroken run of channels with the
  clicked channel's prefix that holds it (`D3` among `D0` to `D7` takes all eight); a part of a run is made from a
  selection.
- Q: What happens when a line of a bus is renamed so that it no longer follows the rule (`D3` → `CLK`)? → A: The
  rename is refused with a message that says to ungroup the bus first; a rename that keeps the rule (`D3` → `D03`) is
  accepted. (Since the feedback below, `D3` → `d3` breaks the rule.)
- Q: Can a bus exist without some of its lines (a chip that uses only part of the width, or a channel not recorded),
  and what is a missing bit in the value? → A: Yes. A bus may have missing lines, from the start (made from a
  selection with a gap) or later (a physical line not recorded by the next capture). A line's bit is its number
  minus the lowest number of the bus, and a missing bit counts as 0. The header names the missing lines. A virtual
  channel's data stays while its decoder exists, so unchecking its lane does not take it out of a bus; while it is in
  a bus, unchecking it in the decoder's menu is refused with a message that says to ungroup the bus first.
- Q: In which pickers of a bus role are buses offered? → A: Only in the picker of the first line of the role; a bus
  chosen there fills the role from line 0. The pickers of the other lines offer no buses.
- Q: Is a bus shown in two modes switched in its menu, or always as a value with its lines unfolded under it? → A: Two
  modes, switched in the menu of the bus: as lines (a header with no waveform, its lines under it, foldable) or as a
  value (one lane in place of the lines).
- Agreed with the plan (2026-12-19): FR-031 narrowed to the lane menu and the picker, because the legend is operated
  with the mouse (research R13); a plain click on a name selects, and a second click renames (research R7, FR-032).

### Feedback from the manual run (2026-12-19)

- The names of buses, and the prefix of the rule, are case-sensitive: `d0` and `D1` are of two prefixes, and a bus
  `data` may sit next to a channel or bus `DATA`. Channel names among themselves still ignore case (FR-001, FR-008,
  FR-009).
- Long names did not fit the legend: its right edge is dragged to widen it, and the width is kept (FR-033).
- Renaming one channel after another took four clicks each: Tab goes on to the next channel, offering the next
  number, and a click on another name while editing edits that one (FR-034).
- The **Channels** button of a decoder that publishes virtual channels took a click before its channel buttons
  showed: the buttons are now always shown in its unfolded block, and the button is gone.
- The labels of the legend, and the names of decoders, are cut to the width of the legend, not to fixed counts.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read a parallel bus as a value (Priority: P1)

A user captured a microcontroller writing to an 8-bit port, on channels named `D0` to `D7`. They right-click the
name of `D3` in the legend and choose **Make a bus**. The eight lanes move together, in the order of their numbers,
under a header named `D`. They open the menu of the bus and choose **Show as a value**: the eight lanes are replaced
by one lane that shows `0x00`, `0x3F`, `0xA5` … with the usual crossed shape at each change. Zoomed out, the dense
parts are drawn as activity, like a channel.

**Why this priority**: it is the point of the feature. Reading eight waveforms to get one byte is slow and leads to
mistakes.

**Independent Test**: on a capture with eight channels named `D0` to `D7` carrying a known sequence of bytes, make a
bus, show it as a value, and compare the values drawn and their positions with the sequence.

**Acceptance Scenarios**:

1. **Given** channels named `D0` to `D7`, **When** the user chooses **Make a bus** in the context menu of any of
   them, **Then** a bus named `D` is made from the eight channels. Its lanes are placed together where the
   lowest-numbered lane was, `D0` first.
2. **Given** that bus shown as lines, **When** the user chooses **Show as a value** in its menu, **Then** one lane
   replaces the eight. It shows the value with `D0` as bit 0, in hexadecimal with the prefix `0x` and two digits.
3. **Given** a bus shown as a value, **When** any line changes, **Then** a new value begins at that moment, with the
   crossed shape at the change. When several lines change in the same sample, there is a single change.
4. **Given** a bus shown as a value, **When** the user zooms out until several changes fall in one pixel, **Then**
   that stretch is drawn as activity, never as a value it did not hold. **When** they zoom in, **Then** the values
   appear.
5. **Given** a bus shown as a value, **When** the value of a segment is wider than the room it has, **Then** the
   text is cut or left out, and the segment's shape is still drawn.
6. **Given** a bus shown as a value, **When** the user chooses **Show as lines**, **Then** the lanes of its channels
   come back in the same place, in the order of their numbers.
7. **Given** a bus shown as lines, **When** the user folds its header, **Then** its lines are hidden and only the
   header remains. **When** they unfold it, **Then** the lines come back.

---

### User Story 2 - Make a bus from the lines chosen (Priority: P1)

The same user wants only the high nibble of the port, `D4` to `D7`. They click the name of `D4`, Shift-click the name
of `D7`, and choose **Make a bus** in the context menu of the selection. A bus is made from those four. Later they
choose **Ungroup** in the menu of the bus, and the four lanes are separate again.

**Why this priority**: the lines of one port are often used as two buses, or the user wants a part of a wider bus.
Without a selection, only whole runs of names could form a bus.

**Independent Test**: select `D4` to `D7` among `D0` to `D7`, make a bus, check that it has four lines and the value
`0x0` to `0xF`, then ungroup it and check that the four lanes are separate and in place.

**Acceptance Scenarios**:

1. **Given** lanes in the legend, **When** the user clicks a name, **Then** that lane alone is selected. **When**
   they click the name of the selected lane again, **Then** its rename starts in place. **When** the user clicks a
   name with Ctrl held, **Then** that lane is added to the
   selection or removed from it. **When** they click a name with Shift held, **Then** every lane between the last
   one clicked and this one is selected. A selected lane is drawn highlighted.
2. **Given** a selection, **When** the user presses Escape or clicks a name without Ctrl or Shift, **Then** the
   selection is cleared, or holds only that lane.
3. **Given** several lanes selected, **When** the user chooses **Make a bus** in the context menu, **Then** the bus
   is made from exactly the selected channels if their names follow the rule. **Otherwise** no bus is made, and the
   message names the channel that breaks the rule and says why.
4. **Given** one lane right-clicked with no selection, **When** the user chooses **Make a bus**, **Then** the bus is
   made from that channel and every channel next to it in number with the same prefix: the longest unbroken run
   that holds it.
5. **Given** a bus, **When** the user chooses **Ungroup** in its menu, **Then** the bus is gone. Its channels are
   separate lanes again, in the place and order they had in the bus, and with their own colours, heights and names.
6. **Given** `A0` to `A12` and `A14` selected (a chip that does not use A13), **When** the user makes a bus, **Then**
   the bus `A[14:0]` is made with A13 missing. Its value has bit 13 at 0, and its header names A13 as missing.

---

### User Story 3 - Give a bus to a decoder in one step (Priority: P2)

A user has the bus `D` (`D0` to `D7`) and adds a decoder with a bus role, such as the test bus decoder now or Parallel
in 029. In the picker of the first line of the role they see a group **Buses** with `D (8 lines)`. They choose it,
and lines 0 to 7 of the role are `D0` to `D7`.

**Why this priority**: it removes eight choices per bus, but the fill buttons of 027 already make it short.

**Independent Test**: with a bus of eight lines and a decoder with a bus role of up to 16 lines, choose the bus in
the picker of line 0, and check that lines 0 to 7 are the bus's channels in order and that no further line is set.

**Acceptance Scenarios**:

1. **Given** a bus, **When** the user opens the picker of the first line of a bus role, **Then** a group **Buses**
   lists each bus that has no channel the role cannot take, with its name and its number of lines.
2. **Given** that picker, **When** the user chooses a bus, **Then** the lines of the role are its channels, bit 0
   first, and the lines of the role after the bus's width are cleared. A missing line of the bus gives its line of
   the role the constant `0`.
3. **Given** a bus wider than the role's maximum, **When** the user chooses it, **Then** the first lines up to the
   maximum are assigned, and a message says how many lines were left out.
4. **Given** pick mode for the first line of a bus role, **When** the user clicks the lane of a bus, **Then** the bus
   fills the role as if chosen in the picker. **Given** pick mode for a single-channel role, **When** the user
   clicks a bus shown as a value, **Then** nothing is assigned. A message says to show the bus as lines and pick a
   line.
5. **Given** the picker of a single-channel role, or of a line other than the first, **When** it opens, **Then** it
   lists no buses.
6. **Given** a role filled from a bus, **When** the bus is ungrouped or renamed later, **Then** the role keeps its
   channels. The setup refers to channels, not to the bus.

---

### User Story 4 - Keep buses with the capture (Priority: P1)

A user saves a session with two buses, one shown as a value and one as lines, folded. They close it and open the
file: both buses are there, with the same names, lines, places and ways of showing.

**Why this priority**: making buses again on every open would undo the time they save.

**Independent Test**: save a session with buses in each state, reopen it, and compare the buses, their lanes and
their order with what was saved.

**Acceptance Scenarios**:

1. **Given** buses in a capture, **When** the session is saved and opened, **Then** each bus comes back with its
   name, its channels, its place among the lanes, its way of showing, whether it is folded, its colour and its
   height.
2. **Given** a capture with buses, **When** it is copied to a tab of its own, or a tab is restored after the program
   was closed, **Then** the buses come along as they were.
3. **Given** a session saved before this feature, **When** it is opened, **Then** it opens as before, with no buses.
4. **Given** a saved bus with a line that is a virtual channel, **When** its decoder is gone from the file or no
   longer publishes the channel, **Then** that line leaves the bus. If the bus is left with fewer than two lines, it
   is ungrouped. One message names the buses changed.
5. **Given** a saved bus with a physical line, **When** the file's capture did not record that channel, **Then** the
   line stays in the bus as missing, and counts as 0 in the value. One message names it.

---

### User Story 5 - Make a bus of virtual channels (Priority: P2)

A user has an I2C port expander whose pins P4 to P7 drive the data lines of a display. They show P4 to P7 as lanes
(027), select them and make a bus. Shown as a value, it gives the nibble sent to the display at each write.

**Why this priority**: it is the main use of buses in the chain of 029 to 031, but it needs nothing beyond stories 1
and 2 for virtual lanes.

**Independent Test**: on an expander's capture with P4 to P7 shown, make a bus of them and compare its values with the
high nibble of the bytes written to the expander.

**Acceptance Scenarios**:

1. **Given** virtual lanes `pcf8574_1.P4` to `pcf8574_1.P7`, **When** the user makes a bus of them, **Then** a bus
   named `pcf8574_1.P` is made, with P4 as bit 0.
2. **Given** a line of the bus not yet decoded, or in a stretch where the decoder has no result, **When** the bus is
   shown as a value, **Then** that stretch is drawn as not known.
3. **Given** a bus of virtual channels, **When** the decoder that publishes them is removed, **Then** the bus is gone,
   and one message says so.
4. **Given** physical and virtual channels, **When** the user selects both and makes a bus, **Then** the names decide.
   Physical `P4` and virtual `pcf8574_1.P5` have different prefixes, so they cannot form a bus.

---

### User Story 6 - Measure on a bus (Priority: P3)

A user places a pair of markers on a bus shown as a value, to measure how long one value stays on the bus.

**Why this priority**: useful, but the same measurement can be made on the lines.

**Independent Test**: place markers on a bus lane and check that they snap to the changes of the bus and that the
measured time matches the edges of the lines.

**Acceptance Scenarios**:

1. **Given** a bus shown as a value, **When** the user places or drags a marker near a change of the bus, **Then** it
   snaps to that change, as it does to an edge of a channel.
2. **Given** a bus shown as a value, **When** the user uses the arrows at the ends of its lane, **Then** the view
   jumps to the next or the previous change of the bus.

---

### Edge Cases

- **The rule of names.** These are refused, with a message that names the channel and the reason:
  - a repeated number (`D1` and `D01`);
  - two prefixes (`D0`, `D1`, `A2`);
  - a name with no number at its end (`CLK`);
  - a channel already in another bus;
  - a single channel;
  - a span wider than 32 bits (`D0` and `D40`).

  The prefix is compared with its case. A gap in the numbers is allowed: the lines in it are missing.
- **Default names.** A channel with its default name (`Channel 3`) follows the rule like any other, and its prefix
  is the default label in the current language.
- **Two buses of one prefix.** When `D0` to `D3` and `D4` to `D7` are made into two buses, the second cannot be named
  `D`. It is named `D[7:4]`, and later ones with the same clash get the same form.
- **Renaming a bus.** A bus is renamed from its header in the legend, like a channel. The name follows the rules of
  channel names (no dot, no clash with a channel or another bus, case included), and an empty name gives the default
  back. A channel cannot be renamed to the name of a bus.
- **Renaming a line.** A line of a bus cannot be renamed in a way that breaks the rule. The rename is refused with a
  message that says to ungroup the bus first.
- **Bit 0 is not always 0.** For `A8` to `A15`, A8 is bit 0 of the value, and the value runs from `0x00` to `0xFF`. The
  header of the bus says which lines it holds (`A[15:8]`), so the value is read correctly.
- **Missing lines.** A missing line has no lane and counts as 0 in the value. The header names the missing lines
  (`A[14:0]`, without A13). The width of the bus is from its lowest to its highest number, missing lines included.
- **Digits.** As many hex digits as the width needs:
  - `0x3` for 2 lines;
  - `0xF` for 4;
  - `0x1F` for 5;
  - `0x3F` for 8;
  - `0x003F` for 16;
  - eight digits for 32.
- **Partly known values.** A value where any line is not known, before its first state, in a gap of the capture or
  in a stretch a decoder has not reached yet, is drawn as not known. A known value is never shown there. A missing
  line is not "not known": it counts as 0.
- **Moving.** Dragging the header of a bus moves the whole bus. A single line cannot be moved out of its bus or
  inside it, because the order of the lines is that of their numbers.
- **Hiding.** A bus is not hidden, and neither is a line of it on its own: to hide the lines, ungroup the bus first.
  Folding a bus shown as lines leaves only its header. A virtual channel
  in a bus cannot be unchecked in its decoder's menu; the message says to ungroup the bus first.
- **Width of 32 bits.** A bus may span up to 32 bits, the widest bus of the supported devices. A wider span is
  refused, and the message says the limit.
- **Channels not recorded.** A channel that is off in the Capture view has no lane, so it is not offered for a new
  bus. When the next capture leaves out a line of a bus, that line stays in the bus as missing, and comes back when a
  capture records it again.
- **Decoders and buses.** Making, showing or ungrouping a bus never starts decoding again. Decoders read channels,
  and a bus is only a way to see and choose them.

## Requirements *(mandatory)*

### Functional Requirements

**Making and undoing a bus**

- **FR-001**: A user MUST be able to make a bus from channels whose names follow the rule:
  - the same prefix, case included, followed by a decimal number;
  - no number repeated;
  - at least 2 channels, spanning at most 32 bits from the lowest number to the highest;
  - none already in a bus.

  The channel with the lowest number is bit 0, and a line's bit is its number minus the lowest number. Numbers left
  out between the lowest and the highest are missing lines.
- **FR-002**: The rule MUST be checked on the identifiers of the channels:
  - the name of a physical channel, its default label included;
  - `{decoder}_{n}.{channel}` for a virtual one.

  Physical and virtual channels, or the channels of two decoders, never share a prefix.
- **FR-003**: When the rule is broken, no bus MUST be made. The message MUST name the first channel that breaks it
  and the reason: repeat, other prefix, no number, already in a bus, too wide, or too few.
- **FR-004**: "Make a bus" MUST be offered in the context menu of a channel lane in the legend:
  - with no selection, it takes the longest unbroken run of the clicked channel's prefix that holds it;
  - with a selection that holds the clicked lane, it takes exactly the selected channels.

  It MUST be offered for physical and shown virtual lanes alike.
- **FR-005**: The legend MUST support a selection of lanes:
  - Ctrl-click toggles a lane;
  - Shift-click selects the range from the last lane clicked;
  - a plain click selects only that lane;
  - Escape clears it.

  Selected lanes MUST be drawn highlighted. The selection is not saved.
- **FR-006**: "Ungroup" in the menu of a bus MUST remove the bus and keep its channels as separate lanes, in the place
  and order they had, each with its own name, colour and height.
- **FR-007**: A bus, when made, MUST be placed where its lowest-numbered line was. Its lines MUST be in the order of
  their numbers, bit 0 at the top.

**Names**

- **FR-008**: A new bus MUST be named after its prefix:
  - with a trailing space, underscore or hyphen removed (`Channel ` → `Channel`);
  - when that clashes with a channel or another bus, `{prefix}[{high}:{low}]`, and then that name followed by ` 2`,
    ` 3` … until it is free.

  A default name is derived each time it is shown. When it clashes later, for instance after a change of language,
  the next free form of this list is shown.

  The user MUST be able to rename a bus from its header. Bus names MUST follow the rules of channel names: no dot,
  unique among channels and buses with the case counted, and an empty name gives the default back. A name the program gives
  may hold a dot, because the prefix of a virtual channel does (`pcf8574_1.P`).
- **FR-009**: A rename of a channel to the name of a bus MUST be refused. A rename of a line of a bus that would break
  the rule for that bus MUST be refused, with a message that says to ungroup the bus first. A rename that keeps the
  rule (the same prefix, case included, and number) MUST be accepted.

**Showing a bus**

- **FR-010**: A bus MUST have a header row in the legend with:
  - its name;
  - its lines in short form (`D[7:0]`), and the missing lines, if any;
  - a fold control;
  - a menu: Show as a value or Show as lines, Ungroup, Rename.

  The same menu MUST open with a right click on the header.
- **FR-011**: Shown as lines, the bus MUST show its lines as lanes under the header. Folded, only the header MUST
  remain.
- **FR-012**: Shown as a value, the bus MUST be one lane in place of its lines:
  - a segment for each stretch in which no line changes, with the crossed shape at each change;
  - inside the segment, its value in hexadecimal with the prefix `0x` and as many digits as the width needs (FR-013),
    when the text fits.
- **FR-013**: The number of hex digits MUST be the width of the bus (from its lowest to its highest number) divided by
  4, rounded up.
- **FR-014**: A stretch where any present line is not known (before its first state, in a gap of the capture, beyond
  what a decoder has published) MUST be drawn as not known, never as a value. A missing line MUST count as 0.
- **FR-015**: Where several changes of the bus fall in one pixel, the lane MUST be drawn as activity, as a channel's
  is. A value MUST never be drawn where the bus held more than one.
- **FR-016**: Drawing a bus lane MUST cost no more than drawing its lines one by one. The cost MUST be bounded by the
  number of lines and the width of the view, never by the number of samples (Principle VIII).
- **FR-017**: The choice between value and lines, and the folding, MUST be kept per bus.
- **FR-018**: A bus as a whole MUST be moved by dragging its header, and recoloured and resized like a lane. A bus
  is not hidden (ungroup it to hide its lines). Its colour MUST default to the colour of its bit 0. A line MUST NOT
  be moved on its own while it is in a bus.

**Markers and navigation**

- **FR-019**: Markers MUST snap to the changes of a bus shown as a value, as they do to the edges of a channel.
- **FR-020**: The arrows at the ends of a bus lane MUST jump to its next or previous change.

**Decoders**

- **FR-021**: The picker of the first line of a bus role MUST list a group **Buses**, after the physical channels and
  before the groups of the decoders. It shows each bus with its name and number of lines, and leaves out the buses
  with a line the picker would not offer (a channel that would close a cycle).
- **FR-022**: Choosing a bus there MUST assign its lines to the role, bit 0 to line 0, give a missing line the
  constant `0`, and clear the lines after its width. A bus wider than the role's maximum MUST fill up to the maximum, with a message that says how many lines
  were left out.
- **FR-023**: In pick mode for the first line of a bus role, a click on a bus lane (its header or its value lane) MUST
  fill the role from the bus. In pick mode for any other role, a click on a bus shown as a value MUST assign nothing,
  and the message MUST say to show the bus as lines.
- **FR-024**: A setup MUST refer to the channels assigned, not to the bus. Ungrouping, renaming or changing a bus MUST
  NOT change any setup and MUST NOT start decoding again.

**Session and tabs**

- **FR-025**: The session MUST store each bus in its view section:
  - its name, or none for the default;
  - its lines by their saved identity, as the assignments of decoders store them;
  - its way of showing and whether it is folded;
  - its colour, height and place.

  The format MUST leave room for more ways of showing (binary, decimal) without a change of version.
- **FR-026**: On open:
  - a virtual line MUST leave its bus when its decoder is gone or no longer publishes that channel;
  - a physical line the capture did not record MUST stay in its bus as missing.

  A bus left with fewer than two lines MUST be ungrouped. One message MUST name the buses changed, ungrouped, or
  with missing lines.
- **FR-027**: The same MUST hold while the program runs:
  - a decoder removed takes its lines out of their buses;
  - a capture that does not record a physical line leaves it in its bus as missing, and a later capture that records
    it brings it back;
  - unchecking a virtual channel that is in a bus MUST be refused, with a message that says to ungroup the bus first.

  A bus left with fewer than two lines is ungrouped, with one message.
- **FR-028**: A capture copied to a tab of its own, and a tab restored after the program was closed, MUST keep its
  buses.
- **FR-029**: A session saved before this feature MUST open with no buses and no message about them. A session file
  with a damaged bus section MUST open with no buses, a warning, and the capture intact.

**Interface**

- **FR-030**: Every new text (menu entries, messages, the Buses group, the header) MUST be in the six languages, with
  plurals where counts appear.
- **FR-031**: The legend stays operated with the mouse, as it has been since 006 (its gestures are listed as such
  in the keyboard coverage test). Making, ungrouping and editing a bus, and the selection, are legend gestures. Once
  open, the lane menu MUST be driven with the arrow keys, Enter and Escape. Choosing a bus for a decoder MUST be
  possible from the keyboard through the channel picker.
- **FR-032**: A plain click on a channel's name MUST select its lane. A second click on the name of a lane that is
  already selected MUST start the rename in place. Ctrl+click and Shift+click MUST never start a rename.
- **FR-033**: The right edge of the legend MUST be dragged to set its width, from 80 to 480 pixels; a double-click
  on it MUST give the default (112). The width MUST be kept in the settings.
- **FR-034**: While a channel name is edited, Tab MUST accept it and edit the next channel lane down (Shift+Tab: up),
  scrolled into view; with none, Tab only accepts. When the accepted name ends with a number, the next one MUST be
  offered with that number plus one, keeping its digits (`D07` → `D08`). A click on another channel's name while
  editing MUST accept and edit that one; any other click accepts.

### Key Entities

- **Bus**: a named group of at least 2 channels of one capture that follow the rule of names, spanning at most 32
  bits. Its attributes:
  - the name, given or default;
  - the lines, in the order of their numbers, bit 0 first, with the numbers in between that are missing;
  - the way of showing (lines or value) and whether it is folded;
  - colour, height and place among the lanes.

  A channel belongs to at most one bus.
- **Line of a bus**: a channel, physical or virtual, with its number in the rule and its bit in the value (the number
  minus the lowest number). A line is missing when no channel has its number, or when its physical channel was not
  recorded.
- **Bus value**: over time, the integer whose bit k is the level of the line of bit k, or 0 for a missing line. It is
  not known where any present line is not known. It changes at every change of any line.
- **Lane selection**: the lanes chosen in the legend, used by "Make a bus". It is not saved.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For 100% of the test captures, the values drawn on a bus lane equal the levels of its lines at every
  zoom level, sampled at every pixel. No value is drawn where a line is not known.
- **SC-002**: A person can turn eight channels named `D0` to `D7` into a bus shown as a value in under 15 seconds,
  without reading documentation.
- **SC-003**: Drawing a 16-line bus as a value takes no longer than drawing its 16 lines one by one over the same
  capture. The time to draw a frame stays under the limit of the rendering benchmarks.
- **SC-004**: Saving and reopening a session restores every bus with its name, lines, place and way of showing in
  100% of the test sessions. A session saved before this feature opens unchanged.
- **SC-005**: Every name refused by the rule (repeat, other prefix, no number, already in a bus, too wide, too few) gives a message that names the channel and the reason, in all six languages.
- **SC-006**: Choosing a bus in the picker fills a bus role with the same channels, in the same order, as choosing
  them line by line, in 100% of the test cases.

## Assumptions

- **Order of features.** 028 builds on 027: virtual lanes, the channel picker, its groups and pick mode, bus roles and
  their fill buttons, and the rules of channel names. A bus role exists only in the test bus decoder until 029, so the
  decoder part is checked with it.
- **Width.** The widest bus is 32 lines, the same maximum as a bus role in 027.
- **Value as hexadecimal only.** Binary, decimal and characters may come later, and the session leaves room for them
  (FR-025).
- **One bus per channel.** Overlapping buses (D0–D7 and D4–D7 together) are not supported. The user makes the one
  they need, or two that do not overlap.
- **Keyboard.** Legend rows have no keyboard focus. That gap is older than this feature, and it is recorded in the
  keyboard coverage test. Keyboard focus for the legend is left for a feature of its own. Ctrl-click and Shift-click
  select as in file managers.
- **Default label.** A channel's default label changes with the language. A bus whose name is the default follows it,
  and a bus with a given name keeps it.
- **Markers.** Markers snap to a change of the bus value, which is always an edge of one of its lines. So placing a
  marker on a bus never gives a time that the lines do not have.
- **References.** Waveform viewers (GTKWave, Saleae Logic, PulseView) are references for the behaviour only. No
  design or code is copied (Principle XII).
