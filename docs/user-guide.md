# User guide

Logic Analyzer records digital signals and shows them on a timeline you can zoom and measure. This
guide covers what the application does today. It works with the simulated device that is always
available; drivers for real hardware come in later features.

Supported systems: Windows 10 and 11, and Debian 13.

## Starting

Run `logic-analyzer` (after `cargo build --release -p la-app` the program is
`target/release/logic-analyzer`). The window opens with the signal area in the middle, a panel and a
strip of icons at the right edge, and a status line at the bottom. The window and the executable carry the application icon, and session files have an icon
of their own once an installer registers them (`packaging/`). The first
start uses your system language when it is one of English, German, French, Spanish, Japanese or
Ukrainian, and English otherwise; you can change it at any time in the settings.

## Devices and capturing

The **Device** list shows every device the application can use. **Virtual device (Simulated)** is
always there: it produces repeatable pseudo-random signals, so you can try everything without
hardware. A simulated capture is marked as such in the status line and in saved files, and the mark
cannot be removed.

Set up a capture in the **Capture** view of the panel at the right edge (see below):

| Control | Meaning |
|---------|---------|
| Sample rate (Hz) | samples per second. A device that can run only certain rates (the WeAct LogicAnalyzer, the mcupro Logic16 clone) shows a drop-down list of exactly those rates; the virtual device takes any number |
| Length (seconds) | when the capture stops by itself; type seconds such as `2.5` or `0.001` (a point or a comma, whatever the language; at most nine digits after it) and the number of samples is shown beside it. Changing the sample rate keeps the seconds and recalculates the samples |
| Seed | the simulated device repeats exactly the same signal for the same seed; empty means random |
| Signal | how busy the simulated signal is: Sparse, Normal or Dense |

A setting the device cannot do is explained under the settings and **Start** stays unavailable until
it is fixed. **Start** (F5) begins; **Stop** (Shift+F5) ends a running capture early and keeps what
was recorded. Under **Start** a bar shows how much of the memory limit the capture uses (it turns
red from 90 %); a capture that reaches the limit stops and keeps what it recorded. A long capture
from a device that streams is never refused in advance: memory grows with the changes of the
signal, not with the length, so only the limit decides. A capture into a device's own buffer
(the RP2350B analyzer) is refused when it might not fit the limit. The status line shows the state, the length, how
the capture ended, the sample rate, whether the data is simulated and whether there are unsaved
changes. A capture that lost samples or ended with an error is shown with its data and marked as
incomplete; it is never presented as a clean measurement.

### WeAct LogicAnalyzer

A plugged-in WeAct LogicAnalyzer V1 appears in the **Device** list as **WeAct LogicAnalyzer V1**. The
first time it is plugged in the application prepares it automatically, which takes a second or two.
It has 8 channels, up to 24 MHz and no trigger. If a capture ends early, with a message that the
stream stopped, the computer could not take the data fast enough: the capture is kept and marked as
incomplete; use a lower sample rate and plug the board directly into the computer. How to give the
program access (WinUSB on Windows, a udev rule on Debian) and what each message means is in
`docs/drivers/weact.md`.

### mcupro Logic16 clone

A plugged-in mcupro Logic16 clone (a 16-channel clone of the Logic16) appears in the **Device** list as **mcupro
Logic16 clone**. Every time the application first sees it, it loads its firmware into the board, which takes about two
seconds; until then a start says the board is being prepared. The board's LED stays off, which is normal. It has 16
channels, rates from 500 kHz to 100 MHz and no trigger, but the enabled channels times the rate may be at most 300 MHz:
all sixteen channels go up to 16 MHz, three channels up to 100 MHz; a setting above the limit is refused with the
highest rate for that number of channels. Like the WeAct board it has no memory, so a capture that ends early with a
message that the stream stopped is kept and marked incomplete; enable fewer channels, use a lower rate or plug the
board directly into the computer. Access (WinUSB on Windows, a udev rule on Debian), the input levels and what each
message means are in `docs/drivers/logic16.md`.

While a capture runs, **Capture → Follow latest data** (F6) keeps the newest data in view; moving
the view by hand turns it off.

## Zoom and pan

| Action | Mouse | Keyboard |
|--------|-------|----------|
| Zoom in or out around the pointer | mouse wheel | `+` and `-` (around the centre) |
| Move the view | drag, or Shift and the wheel | Left and Right (a tenth of the view), Shift+Left and Shift+Right (a whole view) |
| Show everything | | Ctrl+0 |
| Jump to the start or the end | | Home and End |

While you drag to move the view the pointer is a hand. The time of the point under the pointer is shown in a small box next to it, below and to the right of the crosshair (below and to the left near the right edge, above it near the bottom). While a capture runs, the numbers in the status line keep their width, so the line does not jump.

The time axis shows ticks with units that follow the zoom, from nanoseconds to minutes. Zoomed out,
a stretch with many changes is drawn as a hatched band and a stretch with no data (a gap) as a
dimmed one; neither is ever drawn as a level. A single glitch stays visible at every zoom: if you
see nothing there is nothing, and if you see a band, zoom in and the edges appear.

**Sample marks.** With **View > Show sample marks** (off by default, remembered) a small dot sits on the
line of every digital signal at each place where it was measured. The dot is three times as wide as the line.
There is no dot at a change of level (the edge already shows where the measurement was), and none at all
while the view is zoomed out so far that neighbouring samples are less than nine line widths apart: the
dots are either all drawn or none, and the menu entry stays ticked.

## The panel at the right edge

The panel and its strip of icons run from the menus down to the status line, which is as wide as the window; the
messages and the row of tabs are as wide as the signals. A strip of icons is always at the right edge: **Capture**, **Decoders** and **Markers** at the top, and a cog at the bottom that opens the **Settings**. Click
an icon to show that view in the panel next to it; click the icon of the view that is shown to hide the
panel and give the signals the room. Only one view is shown at a time. Drag the thin bar between the signals and the panel to make the
panel narrower or wider (220 to 480 pixels). The view and the width are remembered for the next start.

### The Capture view

It holds **Start** (it becomes **Stop** while a capture runs), the device, the sample rate, the length
in seconds, the settings of the simulated device and the **channels to record**: one button for each
channel, eight to a row, with **All** and **None** beside **Reset** to switch them all at once. A button with only a frame
and a number in the channel's colour is **off**; a filled one is **on**. Click one to switch the
channel. Any combination works (for example channels 0, 2 and 5 only); with none on, **Start** stays
unavailable and the view says why. The buttons are locked while a capture runs, because what that
capture records cannot change. A channel that is off has no lane, and the next capture does not record
it.

### Editing a channel in the legend

The legend is the strip at the left of the signals, one row for each channel:

- **Click the coloured bar** at its left edge to step to the next colour of the palette.
- The **name** is the main text of a row and, under it, small, the **number of the analyzer input**
  (`D0`, `D1`, …), which does not change when you move the row, so you can always tell which wire a
  signal is on. A very low row shows the number at its right edge instead.
- **Click the name** to select the lane (see [Buses](#buses) for what a selection is for); **click it
  again** once it is selected to rename the channel in place: Enter accepts, Escape cancels. Ctrl+click
  and Shift+click never rename. An empty name gives back the default one. Names are yours and are
  never translated. Two channels cannot have the same name (`CLK` and `clk` are the same name, and so
  is the default label of another channel, such as `Channel 2`), and a name cannot contain a dot,
  because the dot separates a decoder from its channel in names such as `pcf8574_1.P0`. A refused name
  says why, and the old one stays. `0` and `1` are allowed: they are still channels, not the constant
  levels. The name of a bus is taken too, and a line of a bus keeps a name that fits its bus (see
  [Buses](#buses)).
- **Renaming several channels**: while a name is edited, **Tab** accepts it and goes on to the next
  channel down (**Shift+Tab**: up), scrolling it into view. When the name you typed ends with a number,
  the next one is offered with the next number (`D0`, Tab, `D1` is offered; Tab again takes it). A click
  on another channel's name also accepts the name and edits that one.
- **Drag the name** up or down to move the channel; a line shows where it will land. Release outside
  the legend to cancel. A line of a bus moves only with its bus.
- **Drag the border** below a row to make the signal taller or shorter (24 to 240 pixels);
  **double-click** the border to give the height back to the program.
- The mouse wheel over the legend scrolls it when the signals do not fit.
- **Drag the right edge of the legend** to make it wider for long names (80 to 480 pixels);
  **double-click** the edge for the default width. The width is kept for the next start.
- **The lane of a decoder** (the row with its name, for example I2C) is a row like the others: drag its
  name to put it anywhere among the signals (under SDA and SCL, say), drag its border to make it taller
  or shorter, double-click the border for the height it needs. It has no colour bar and no name to edit.
  Its height is saved with the capture; its place, like the order of the channels, is not.

Names, colours, order and heights can be changed at any time, before the first capture included, and
they stay for the next capture. They are saved with a capture and come back when you open it; a file
written by an older version opens with automatic heights. **Reset** (in the Capture view)
brings back the default names, colours, order and heights, and removes the buses.

### Buses

A **bus** groups channels that carry one value, such as the eight data lines `D0` to `D7` of a parallel
port. It has one header row in the legend, and it can be shown as its lines or as one lane with its value
in hexadecimal.

**The rule of names.** The lines of a bus are found by their names: the same beginning (the prefix, case
included) followed by a number, such as `D0`, `D1`, `D2` or `DB4` to `DB7`; `d0` and `D1` have different
prefixes. The line with the lowest number is bit 0, and the bit of each line is its number minus that
one. A bus needs at least two lines, its numbers span at most 32, no number may appear twice, and a
channel is in one bus at most. The default labels (`Channel 0`, `Channel 1`…) follow the rule too. A
shown virtual channel can be a line: its name for the rule is `pcf8574_1.P4`, so the pins of one decoder
make a bus, but they never share a bus with recorded channels or with another decoder's pins. When the
rule is not met, no bus is made, and the message names the channel and says why.

**Missing lines.** A number left out between the lowest and the highest is a **missing line**: it counts
as 0 in the value, and the header lists it. A recorded channel that the next capture does not record stays
in its bus as missing, and comes back when a capture records it again.

**Making a bus.** Right-click the name of a channel or of a shown virtual channel and choose **Make a
bus**:

- with no selection, it takes the longest run of channels whose names continue the clicked one's
  (`D0`, `D1`, `D2`… around it, wherever they are in the legend);
- with a selection that holds the clicked lane, it takes exactly the selected channels. Click a name to
  select its lane alone, **Ctrl+click** to add or remove a lane, **Shift+click** to select the range from
  the last lane clicked. Selected lanes are tinted; Escape clears the selection.

When the menu cannot make a bus, it says why instead. The bus takes the place of its bit 0, with its lines
under it in the order of their numbers, bit 0 at the top. It is named after the prefix (`D`; `Channel` for
the default labels, in the language shown), or `D[7:0]` when that name is taken.

**The header** shows the name, the lines in short form (`D[7:0]`) and the missing lines, if any.

- Click the **arrow** to fold the lines away or bring them back.
- Click the **name** to rename the bus. No dot, and no name used by a channel or another bus; here the
  case counts, so a bus `data` can sit next to a channel `DATA`. An empty name gives back the default.
- Click the **coloured bar** for the next colour, drag the **border** below it for the height, and **drag
  the name** to move the whole bus. A bus is never hidden: ungroup it to hide its lines.
- **Right-click** it for **Show as a value** or **Show as lines**, **Fold** or
  **Unfold**, **Rename** and **Ungroup**. Once open, the menu takes the arrow keys, Enter and Escape.

**Shown as a value**, the bus is one lane: a segment for each stretch where no line changes, with its value
in hexadecimal (`0x3F`, as many digits as the width needs), crossed at each change. Where several changes
fall in one pixel, the lane shows activity; where a line is not known (before its first state, after lost
samples), it is drawn as not known, never as a value. Markers snap to its changes, on the edge of the line
that changed, and the arrows at its ends jump to the next or the previous change of any line.

**Ungroup** removes the bus. Its channels stay where they are, as separate lanes, each with its own name,
colour and height.

**Renaming a line.** A line of a bus can be renamed only to a name that keeps it in its bus, with the same
prefix and number; for any other name, `d3` for `D3` included, ungroup the bus first.

**Virtual lines.** A virtual channel that is a line of a bus stays shown: its button in the decoder's block
cannot be released, and it cannot be hidden, until the bus is ungrouped. Removing its decoder takes its
lines out of their buses, and one message names the buses changed; a bus left with fewer than two lines
is ungrouped.

**Saving.** The buses are saved with the session: name, lines, way of showing, folding, colour, height and
place. When a file is opened, a line that can no longer be found leaves its bus (a recorded channel the
capture did not record stays, as missing), a bus left with fewer than two lines is ungrouped, and one
message names the buses changed. A copy of the capture in its own tab, and a tab restored after the
program was closed, keep their buses. Files from before buses open with none.

### Jumping to the next edge

Move the pointer to the left or right end of a signal or of a bus: when that signal (for a bus, any of
its lines) has a change beyond the window on that side, a small button with an arrow appears. Click it and the view jumps, with the zoom
unchanged, so that the edge is a quarter of the window from the side it came from. Nothing appears
when there is no edge on that side. A change next to a gap (where samples were lost) is not counted
as an edge.

## Markers and measuring

There are two kinds of marker. A **single marker** (named **T1**, **T2**, ...) is one point in time:
a coloured pentagon arrow pointing down at the top of the signals, on a line through them. A
**pair marker** (**P1**, **P2**, ...) is an interval: two lines, a coloured square to the left of the
start line and one to the right of the end line. The two kinds are numbered separately, and a number
is never used twice in one capture. At most 64 markers fit (a pair counts as one).

**Placing.** The buttons at the top of the **Markers** panel (and **M** for a single marker,
**Shift+M** for a pair, or the **Markers** menu) only *start* a placement: nothing is added yet. A
dotted line in the colour of the marker follows the pointer. Click to fix a single marker; for a
pair click twice, the left of the two clicks becomes the start whichever came first. While the first
end of a pair is fixed, the squares jump to the side that suits the end the pointer would make.
**Esc**, the right mouse button or the same button again cancel. The line sits only on a whole
sample.

**Snapping.** With **Snap to transitions** (S, on by default) the line snaps to the nearest edge of
the signal the pointer is over, within about twelve pixels, and that edge is highlighted; over a bus it
snaps to the nearest change of any of its lines; over the ruler, the legend or another signal nothing
snaps. If many edges lie close together and you hold the
pointer still for about two seconds, the view zooms in by itself until the edges can be told apart;
click the one you want, or press Esc, and the view returns to what it was.

**Dragging.** Drag a marker's line or its mark to move it; a pair's two ends swap roles if you drag
one past the other.

**Actions.** Open them by clicking a marker in the panel (click again to close) or by right-clicking a mark. For
every marker: a colour (one of eight), a short comment (up to 80 characters) and delete. For a single marker: *Count time from here* (the ruler and all
times count from it; earlier points are negative), *Delete data to the left* and *to the right*,
*Scroll to it*. For a pair: *Trim to the pair* (keep only the data between its ends), *Fit the view
to the pair* and *Convert to two single markers*. For a single marker, **Make a pair** closes the list;
then click the second single marker, in the panel or on its mark in the view (pairs and the first one are shaded; Esc cancels). The deleting actions ask first, run in the background and **cannot be
undone**; a pair that would be left with one end is removed, and you are told how many. **[** and
**]** go to the previous and next marker, Delete removes the selected one, and **Markers → Remove
all markers** clears them.

A pair shows its **duration** and the **frequency** of that duration, formatted for your language;
the frequency shows only as many digits as the duration really resolves.

## Decoders

A decoder reads the signals of the capture on screen and says what they mean. Besides the I2C port
expander, UART and Modbus RTU described below, there are three:
**I2C**, which reads the two-wire bus (see "Decoding I2C" below), **SPI**, which reads the four-wire
bus (see "Decoding SPI" below), and the sample decoder **Clocked bits**, which samples a data channel
on every edge of a clock channel and groups the bits into bytes. The rest of this chapter holds for all
three.

In the **Decoders** panel each decoder is shown by its name. The arrow to the left of the name folds
its properties away (the state and the number of results stay) and unfolds them again; the bin at the
right removes the decoder.

1. Capture (or open) signals, then choose **Decoders → Add decoder** in the menu (or press **D**, which
   opens that menu with the list of decoders) and pick a decoder by name. The list **Add decoder** in the
   **Decoders** panel does the same.
2. In the **Decoders** panel choose the channel for each signal (here **Clock** and **Data**) and, if
   you like, the options: which clock edge, the bit order, the bits per byte and the idle limit in
   samples. The decoding starts as soon as the channels are chosen, and again whenever a channel or
   an option changes.
3. A **lane** with the decoder's name appears below the channels. A range is a byte (its value in
   hexadecimal), a dot is a bit, and an arrow on the clock channel marks every sampled edge; a dot on
   the data channel marks the first bit of a byte. Annotations drawn in red report a problem in the
   signal, such as a byte that was cut short or samples that were lost. When there are too many
   marks for the width of the view to tell them apart, none of them is drawn (the ranges that are wide
   enough still are); zoom in and they appear.
4. Point at an annotation to read its whole text in the box at the pointer, which
   shows the time everywhere else (there is nothing to click or select). **F8** and **Shift+F8** bring the next and the previous
   annotation into view.
5. The lane is always shown; the cross removes the decoder.

**Trying a decoder without hardware.** When the selected device is the simulated one, the virtual
device makes signals that are valid for the decoder on the channels you chose (the other channels stay
random), and the same seed gives the same signals. Add the decoder to a capture on screen, then start
the next capture: the decoder stays and decodes it from the start. Tick **Plant deliberate errors in the
simulated signals** in the decoder's block to cut some bytes short on purpose and look for the red
marks where they were planted.

### Decoding I2C

Choose **I2C** in the list, then choose the channels of **Data (SDA)** and **Clock (SCL)**.

- **The lane** has two bands of blocks. The upper one shows the parts of a transaction side by side:
  **Start** (blue), the address (`Address 0x50 (write)`), each data byte (`Data 0x12`), an **ACK** (green)
  or **NAK** (red) after each byte, a **Repeated start** where there is one, and **Stop** (blue).
  Address and data blocks are orange for a write and yellow for a read. The lower band is one block for the
  whole transaction (`Write to 0x50`, `Read from 0x50`), green if all went well and red if there was an
  error (the controller's NAK on the last byte it reads is normal). A block shows its text only if all of
  it fits; zoom in and it appears. Select the arrow on the clock line of a NAK to read what was not
  acknowledged.
- **On the signals** a dot on the data line marks every start and stop, and an arrow on the clock line
  marks every clock edge at which a bit was read (nine for a byte: eight bits and the acknowledge).
  Zoom in on a byte to see them; at wide zoom they are not drawn, as for any decoder.
- **Address notation.** The **Address notation** option shows the 7-bit address (`0x50`, the usual
  way) or the 8-bit value with the direction bit as many data sheets write it (`0xA0` to write, `0xA1`
  to read). **Number base** shows hexadecimal, decimal or binary. Changing either decodes again; the
  old results stay, marked outdated, until the new ones replace them. A 10-bit address is shown as one
  address.
- **Errors**, in red: an address or a written byte that was not acknowledged (the NAK with which a
  read ends is normal and is not one), a byte cut short by a stop or a start, a start followed by a
  stop with no clock between, and samples lost in the middle of a transaction. A transaction that is
  not finished when the capture ends is drawn to the end with the text *Incomplete transaction*; it is
  not an error.
- **Why nothing is shown at the beginning.** The decoder first finds the speed of the bus from the
  clock pulses (you do not set it), then looks for the first start after the bus was idle for at least
  one clock period. Anything before it, such as a capture that begins in the middle of a byte or
  before the microcontroller has set up its I2C interface, is ignored without a mark. While a capture
  is still running and too few clock pulses have been seen to know the speed, the lane stays empty
  and fills in as soon as they have.
- **Without hardware.** With the simulated device, I2C channels carry valid traffic with random
  addresses, directions and data; tick **Plant deliberate errors in the simulated signals** to get
  unacknowledged bytes and cut-short bytes too. The same seed gives the same traffic.

### Decoding SPI

Choose **SPI** in the list, then choose the channels of **Clock (SCLK)** and of one or both data lines, **Data out (MOSI)** and **Data in (MISO)**. A data line you leave out is
not read, and the words show only the one you gave.

**Enable (chip select)** is optional: choose it if you recorded it, and each time it is active is a
frame. Without it the whole capture is read as one frame: the words are counted from the first clock edge and
follow one another across the pauses of the clock, so a glitch of the clock shifts every word after it.

- **The lane** has two rows of blocks: the upper one for **MOSI** (orange), the lower one for **MISO**
  (yellow). In each, the **words** of every frame lie side by side, with the value on that line
  (`MOSI: 0x9F`, `MISO: 0x00`); a data line you leave out has no row. The blocks are hexagons, `<  MOSI: 0x9F  >`, and a block stays with its own clock pulses: a pause of the clock is not drawn as part of a word.
  When the text does not fit a block, the name of the line is left out (`0x9F`), then the `0x` (`9F`), and
  when even that does not fit the block has no text; zoom in and it appears. A **frame**, the time the enable line is active, is marked by the dots on
  the enable line.
- **On the signals** an arrow on the clock line marks every edge at which the data lines were read, and a
  dot on the enable line (if you chose one) marks where a frame begins and where it ends. Clock edges while
  the enable line is inactive are ignored without any mark.
- **The settings** are the ones the device you read has: **Bit order** (most or least significant bit
  first), **Bits per word** (1 to 64, 8 by default; type it, or step it with the buttons or the mouse wheel; it cannot go outside its range), **Clock polarity (CPOL)** and **Clock phase (CPHA)**,
  which together make the four SPI modes (the data is read at the rising edge in modes 0 and 3 and at the
  falling edge in modes 1 and 2), and whether the **Enable line** is active low or high. If the words come
  out wrong, the usual cause is the mode: try the others. Changing a setting decodes again; the old
  results stay, marked outdated, until the new ones replace them.
- **Errors**, in red: a frame that ends before the last word has all its bits (the bits read are
  shown), and a clock that was not at its idle level when the frame began, which usually means a wrong
  clock polarity. A word that is not finished when the capture ends is drawn grey to the end; it is not an
  error.
- **Without hardware.** With the simulated device, SPI channels carry valid frames in the mode you set,
  with random words. Add a second (third, ...) SPI decoder with the same clock and data channels and its own
  enable channel and the simulated bus has several devices: the master selects one at a time, with the mode
  and the word size of that decoder, and each decoder shows only the frames sent to its device. Tick **Plant deliberate errors in the simulated
  signals** to get cut-short words and a clock that is not idle. The same seed gives the same traffic.

### Decoding UART

Choose **UART** in the list, then choose the channel of the **Line**: the one wire that carries the
serial data (there is no clock; the decoder counts time from the baud rate you give). The capture must be
sampled at three times the baud rate at least, and ten times is better: at a lower rate the decoder says so
and reads nothing.

- **The lane** has one row of hexagonal blocks, one for each **frame**, with the byte read from it: its
  value in hexadecimal and, when it is printable, the character (`0x48 'H'`). When the text does not fit,
  the character is left out, then the `0x`, and when even that does not fit the block has no text; zoom in
  and it appears. A frame is read only when the line has been idle for a bit time before its start edge,
  so the decoder does not take the middle of a frame for the start of another.
- **On the signal** a dot marks the start edge of every frame and an arrow marks each instant a bit was
  read (the middle of every bit, the start bit included).
- **The settings** are the ones the device you read has: **Baud rate** (1 to 100,000,000; 9600 by
  default), **Data bits** (5 to 9, 8 by default), **Parity** (none, even, odd, mark or space), **Stop bits**
  (1, 1.5 or 2), **Bit order** (least or most significant bit first), **Signal inverted** (for a line that
  idles low, as RS-232 levels do) and the **Mode**. In the two **address** modes the top data bit is a flag
  that tells an address from data (`Address 0x05`, `Data 0x41`; the flag is not part of the value shown),
  as in 9-bit multiprocessor links; the normal mode shows every bit as data. If the bytes come out wrong,
  the usual cause is the baud rate, the number of data bits or the polarity. Changing a setting decodes
  again; the old results stay, marked outdated, until the new ones replace them. A number you type (the baud
  rate, the data bits) is applied when you press Enter or leave the field, not at every digit; a step with the
  buttons or the mouse wheel is applied at once.
- **Errors**, in red: a **parity error** (the value is still shown, with a mark at the parity bit), a
  **framing error** (the stop bit was not at the idle level; a mark at the stop bit), and a **break**
  (the line held at the start level for the whole frame and its stop time, which is no byte). A frame
  that is not finished when the capture ends or where samples were lost is drawn grey, as incomplete; it is
  not an error.
- **Without hardware.** With the simulated device, a UART channel carries valid frames, one to three
  at a time with pauses between, with random bytes and the settings you gave. Tick **Plant deliberate errors in the simulated
  signals** to get wrong parity bits, wrong stop bits and breaks. The same seed gives the same traffic. If
  two UART decoders share a channel they read the same signal, made from the first one's settings.

### Decoding Modbus RTU

**Modbus RTU** reads the conversation between a master (a PLC, a gateway, a PC) and its slaves, and it reads it
from **UART decoders**, not from channels: first add a **UART** decoder for each line you recorded (with the baud
rate, parity and stop bits of the link: 8 data bits), then add **Modbus RTU** and choose, in its block, the
**Master line (TX decoder)** and the **Slave line (RX decoder)**. Give both for a link with a line for each
direction. On a two-wire RS-485 bus, where requests and answers share the wires, give the one UART decoder as
TX and leave RX at "none": requests and answers come one after the other on that line and are told apart by
the protocol (an answer has the slave and the function of the request before it and the layout of an answer).
At least one of the two is needed; without one the decoder says what to choose and does not run.

- **The lane** has one row of hexagonal blocks, one for each **message**, with the slave, the function in words
  and what it asks or gives: `17: Read Holding Registers, 3 from 107`, `17: 3 registers: 0xAE41 0x5652 0x4340`.
  Requests are blue and answers green, an **exception** is orange (`17: Function 0x03 failed: Illegal Data
  Address`), a message that was cut is grey, and anything wrong is red. When the text does not fit, the function
  alone is shown (`Read Holding Registers`), then `17 · F03`, and then nothing; zoom in and it appears.
  Functions 1, 2, 3, 4, 5, 6, 15, 16, 22, 23 and 43 are read in their request and their answer; any other
  function shows its number and the length of its data, and is not an error.
- **Messages** are the bytes between two silences. The silence is three and a half characters (the character
  time of the UART decoder), or 1.75 ms when a character takes less than 0.4 ms (above 19200 baud), as the
  protocol says; set **Silence between messages** to a number of microseconds to use that instead (0 is
  automatic). A message has at least four bytes and at most 256; its last two bytes are the **check value** (CRC-16).
- **The settings**: **Silence between messages**, **Verify the check value** (on: a wrong one is an error; off:
  it is shown as it is) and **Register display** (hexadecimal or decimal).
- **Errors**, in red, each with a mark where it is: a wrong check value (the value found and the one expected), a
  message that is too short or too long, a byte with a parity or framing error on the line, a UART break,
  an answer that does not fit its request (or that came with no request, or the inputs the wrong way round), a
  frame that is not 8 bits wide, and a request that got **no answer** (marked where the answer should have
  begun; a request to slave 0, a broadcast, never expects one). A message cut by the end of the capture, by lost
  samples or by an incomplete UART frame is grey, not an error.
- **Without hardware.** With the simulated device, the channels of the UART decoders under a Modbus decoder carry
  valid conversations: a request of a function in common use on the master's line, the answer on the slave's
  (or both on one line), with correct check values and silences, with random addresses and values, and now and
  then an exception or a broadcast. Tick **Plant deliberate errors in the simulated signals** to get wrong check
  values, answers cut short and requests with no answer. The same seed gives the same traffic.
- **Removing** a UART decoder that a Modbus decoder reads asks first, because the Modbus decoder goes with it.

A decoder that fails never harms anything else: its block says what happened and what to do, the
results it had found before the failure stay (marked incomplete), the other decoders and the capture
are untouched, and it runs again by itself when you change a channel or an option. **Cancel** stops a running pass. A decoder that does
not answer in time is given up on after a few seconds; if several are stuck, restart the application.
The memory the results of all decoders may use is set in the settings (16 MiB to 4 GiB).

**Stacking.** A decoder that reads what another decoder produced (a higher-level protocol on top of a
lower one) has a **Reads from** chooser in its block, listing only what it can read. A chain is at most
four decoders deep and a decoder cannot read itself or one that reads it. When you run the lower
decoder again, the ones above show their old results (flagged as outdated) until the new ones arrive;
if the lower one fails, the results above are marked incomplete. Removing a decoder that others read
from asks first, because they go with it. Lanes are in stack order, lowest first.

### Choosing a channel for a signal

Each signal of a decoder has a **channel picker**: a button with the channel's name (or *not assigned*).
Click it for the list, which comes in groups:

- **(none)**, for a signal the decoder can do without;
- **Constants**: `0` and `1`, a level that never changes. Use them for a signal that is tied to a level on
  the board, such as the chip select of an SPI device wired to ground; nothing has to be recorded for it;
- **Channels**: the channels of the capture, with their colours. One that another signal of the decoder
  already reads is dimmed and says *used by* that signal; it can still be chosen. A channel that is
  assigned but not recorded in this capture is still listed, flagged, and the block says that the decoder
  does not run until it is recorded again;
- **Buses**, for the first line of a decoder's bus only: each bus (see [Buses](#buses)) with its name and
  number of lines. Choosing one fills the lines from bit 0, gives a missing line the constant `0` and
  clears the lines after it; a bus wider than the decoder takes is cut, and a message names the lines left
  out. The decoder keeps the channels, not the bus, so changing or ungrouping the bus later does not change
  it;
- one group for each other decoder that publishes **virtual channels** (below), named after it, for example
  `I2C port expander · pcf8574_1`. A decoder is never offered its own channels, nor those of decoders that read
  it, since that would make a loop.

Type to filter the list (by name or identifier); **Enter** takes the first match and **Escape** closes the
list. The crosshair button by the picker starts **pick mode**: click a lane in the signal view (a channel
or a virtual channel) and it becomes the signal's channel. The lane under the pointer is highlighted;
Escape, or a click on a decoder's lane, which shows no channel, leaves the channel as it was. For the
first line of a bus, a click on a bus fills the lines from it; for any other signal, a bus shown as a value
gives nothing (show it as lines and click the line).

**Buses.** A decoder that reads a bus of several lines (the **Parallel bus** decoder) shows a
picker for the first line; once a line is chosen, a picker for the next one appears, up to the most lines
the decoder takes. The bin by the last line removes it. Once the first line is chosen, two buttons fill the
rest in one step: **Fill with the following channels** takes the channels that come after it in the list,
and **Fill by names** takes the channels whose names carry the next numbers (`D0`, `D1`, `D2`…, or
`DB4`, `DB5`…, ignoring case). Filling stops at the most lines or at the first channel missing.

### Virtual channels

Some decoders work out the levels of signals that were not recorded and publish them as **virtual
channels**. The I2C port expander below publishes the eight pins of the chip, `P0` to `P7`. A virtual
channel is named `{decoder}_{n}.{pin}`, for example `pcf8574_1.P3`, where `n` numbers the decoders of one
kind in the order they were added; a removed decoder's number is not given again.

- **Another decoder can read it** like a recorded channel: choose it in the picker. The reader waits for
  the decoder that publishes it and decodes again whenever that one does. If that decoder is removed, the
  signals that read its channels become not assigned, and a message names it.
- **It can be shown as a lane**: the decoder's block shows its virtual channels as buttons in their
  colours, like the channels to record; a filled one is drawn as a lane under the
  decoder's lane, marked `virt`, and pressing it again removes the lane. It is renamed,
  recoloured, resized, hidden and moved in the legend like a channel, markers snap to its edges, and the
  arrow buttons at its ends jump to its next edge. Where its level is not known (before the first state,
  after lost samples) it is drawn dimmed, as a gap.

A virtual channel changes level only on an edge of a recorded channel that caused it, so a measurement
between its edges is as exact as one between recorded edges.

### Decoding through an I2C port expander

The **I2C port expander** follows the eight pins of a PCF8574 or PCF8574A from the I2C traffic to it (see
[decoders/pcf8574.md](decoders/pcf8574.md)). Add an **I2C** decoder for the bus first, then add **I2C port
expander**, choose that I2C decoder as its source, and set the **Chip** and the **Address pins A2 A1 A0**
(the block shows the full address). Its lane shows every byte written to the chip (its value and its
bits, `P7` to `P0`), every byte read back, and in red every byte the chip did not acknowledge.

A pin changes at the clock edge of the acknowledge bit of the byte that set it. A typical use is a display
or an SPI device driven through the expander: add that decoder and choose the expander's pins for its
signals, for example **SPI** with `pcf8574_1.P0` as the clock and `pcf8574_1.P1` as the data. With the
simulated device the expander has a generator of its own: its writes and reads, and with **Plant deliberate
errors** some writes to another address and some bytes not acknowledged.

### Decoding a parallel bus

The **Parallel bus** decoder reads a bus of data and address lines with read and write strobes: a memory or a
peripheral on a microprocessor bus, an 8051 with its multiplexed address, or a character display (see
[decoders/parallel.md](decoders/parallel.md)). It makes one **cycle** at each sampling edge of a strobe, with its
direction (read or write), its address and its data.

- **Adding it.** When you add **Parallel bus**, the signals whose channels are named as on a schematic are filled
  at once: `D0`, `D1` … or `DB0` … or `AD0` … for the data, `A0` … for the address, and `RD`, `WR`, `E`, `ALE`,
  `CS`, `RS`, `R/W` and the others in the decoder's block. Names are compared ignoring case, and a mark of an active
  low line (`/RD`, `#WR`, `nCS`, `CS#`, `RD_n`) sets that strobe's level to **Low**. A name shared by two channels
  fills nothing: choose the channel yourself. Only the data is required; every other signal is optional.
- **Found by name.** A channel the decoder found itself says *found by name* in its picker, closed or open. Choosing
  a channel yourself, filling a bus, assigning one from a bus or picking a lane removes the mark, and the decoder
  then keeps your choice.
- **Presets.** **Preset** sets the levels and edges of a known bus and fills the signals it names: **Memory** (RD,
  WR and CS active low), **Intel 8080** (with IO/M), **Motorola 6800** (E and R/W), **Intel 8051** (ALE, PSEN, the
  data on `AD0` …), **Multibus** (with XACK), **HD44780 display, wired directly** and **HD44780 display through a
  PCF8574 backpack**. Choosing a preset replaces the signals found by name and keeps the ones you chose yourself;
  choosing it again applies it again. You can change any setting after a preset: the preset stays what you chose
  last.
- **The settings.** For each strobe its **active level** and its **sampling edge** (**End of the pulse**, the
  usual one, or **Start of the pulse**); the levels of **CS**, of **R/W** for a read and of **IO/M** for I/O; and
  **Settle time without strobes**. With ALE, the end of each ALE pulse keeps the data lines as the low part of
  the address of the next cycle. Without any strobe, every change of the lines is a cycle, and changes closer
  than the settle time make one.
- **The lane** has hexagons over the strobe pulses: blue writes `W 0x1234 0x5A`, green reads `R 0x1234 0x5A`,
  grey cycles of unknown direction. `IO` or `PRG` comes before the address of an I/O or program cycle, and
  `RS=1` or `CS=0` gives the level of those lines when they are assigned. When the text does not fit, the address
  goes first, then the data, and then only `W` or `R` is left. An arrow on the strobe marks the edge that
  sampled each cycle. A pulse while CS does not select the chip makes no cycle.
- **Errors**, in red on the second row: **not stable** names the lines that changed in the very sample of the
  sampling edge (`not stable: D3`), and **read and write strobes together** marks where strobes of a read and
  of a write overlap; the cycles inside an overlap have no direction. A pulse cut by the start or the end of the
  capture, or by lost samples, makes no cycle.
- **A display behind an I2C backpack.** Add **I2C** for the bus, then **I2C port expander** on it (above), then
  **Parallel bus** with the preset **HD44780 display through a PCF8574 backpack**: RS, R/W, E and the four data
  lines are taken from the pins `P0`, `P1`, `P2` and `P4` to `P7` of the expander. With two expanders the preset
  cannot tell them apart and leaves those signals empty: choose the pins in the pickers.
- **Without hardware.** With the simulated device, the lines of a Parallel decoder carry one cycle every 24
  samples, reads and writes at random addresses, with the levels and edges of its settings; for the backpack, the
  I2C traffic to the expander carries the display's cycles. Tick **Plant deliberate errors in the simulated
  signals** to get unstable lines and overlapping strobes.


Other decoders can read the cycles of a Parallel decoder, as Modbus RTU reads UART.

### Computing signals with Logic expressions

The **Logic expressions** decoder computes channels from channels: the glue logic of a board, such as an address
decoder, written as formulas in a small part of VHDL (see [decoders/logic.md](decoders/logic.md)). Each formula is an
**output**, a channel other decoders can read. A Parallel decoder can then take a chip select that exists on the
board only as a formula of the address lines.

- **Writing the formulas.** Add **Logic expressions** and type in its editor, one formula a line:

  ```vhdl
  -- the select of the display
  CS_LCD <= '1' when A(15 downto 12) = x"8" and E = '1' else '0';
  RD     <= E and not RW;
  ```

  The name before `<=` is the output. You can use `not`, `and`, `or`, `nand`, `nor`, `xor`, `xnor`, `=`, `/=`,
  `when … else`, parentheses, the bits `'0'` and `'1'`, constants such as `"1000"` or `x"8"`, and the lines of an
  input, one (`A(3)`) or a slice (`A(15 downto 12)`). Case does not matter, and `--` starts a comment. Use
  parentheses between different operators: `(A and B) or C`.
- **Apply.** Press **Apply**, or Ctrl+Enter (Cmd+Enter on macOS), or click anywhere outside the editor. *Changes
  not applied* shows while what you typed differs from what the decoder uses.
- **The issues.** A text with mistakes is not applied, and the decoder keeps computing the formulas it had. Under the
  editor each issue is listed as `line:column` and what is wrong, such as a missing `;` or comparing 4 bits with 3:
  correct them and apply again.
- **The inputs.** Every other name in the formulas is an input. Applying fills each new one from the channels of its
  name: `E` takes the channel named `E`, and `A(15 downto 12)` takes `A0` to `A15` or a bus named `A`. An input with
  no channel of its name says *To be chosen*, and nothing is computed until every line has a channel. Each input has a
  picker per line, **Fill with the following channels** and **Fill by names** once its first line is chosen, and a
  bus in the picker of its first line. A channel you choose yourself stays when you apply the formulas again.
  **Rename to…** renames the input in its lines and in the formulas at once; the bin removes an input that no
  formula uses any more. **Add input** adds one by name before you write it in a formula.
- **The outputs** show as lanes under the decoder, marked `virt`, drawn dimmed as a gap where an output is not
  known: in lost samples, or while an input that is the channel of another decoder has no value yet. A known input
  can still decide it: `'0' and X` is 0 whatever `X` is. In the pickers of the other
  decoders they are listed under the instance, as the pins of a port expander are. A decoder that reads an output
  keeps it when you reorder the formulas or rename another output; if you delete the formula it reads, a message
  names what lost its signal.
- **Without hardware.** With the simulated device, the lines of the inputs carry random levels that change every 16
  to 4096 samples, the same for the same seed. A line another decoder's generator drives, such as a data line of a
  Parallel decoder, keeps that decoder's signal.


**Saving.** The decoders you set up are saved with the session and decode again when it is opened. The
setting **Save decoded results with the session** also saves what they found, so that it shows at once
when the file is opened (the file is larger); change a channel or an option to decode anew. Which signals were
found by name is saved too. A file from a newer
version keeps decoders this version does not have, and they are written back unchanged. The saved results of a
decoder are used only if that decoder and every decoder it reads are still the versions that found them; the
others decode again, and a message names them.

**Files saved before virtual channels.** The decoders of files (and of the temporary files of the tabs) saved
by versions before virtual channels cannot be read: such a file opens with its capture, channels, view and
markers, without its decoders, and a message says so. Add the decoders again. Channel names of an older file
that are no longer allowed (a name used twice, or one with a dot) show their default labels, and a message
names those channels.

Decoding never changes the capture. A dashed line along the bottom of a lane means that its results
are not whole (the decoder was cancelled or stopped).

## Tabs

Several captures can be open at once, each in a tab of the row under the signals, above the
status line.

- The first tab, **Capture**, receives every new capture. Starting a capture while another tab is
  shown switches to it first.
- The **»** button next to it keeps the capture: it moves into a new tab right after **Capture**,
  with its names, markers, zoom, decoders and file, and **Capture** is empty again, ready for the next
  one. Its channel names and decoder setups stay for that next capture.
- Every file you open gets a tab of its own at the right end. Opening a file that is already open
  just shows its tab.
- A tab shows **Capture**, the file name, or (no file yet) **Untitled 1**, **Untitled 2** and so on,
  with a dot `•` while it has unsaved changes. A tab keeps its number; a number frees up when its tab
  is closed. Hover over a tab to see the full path, or the sample rate and length of its capture.
- A right click on a tab opens its menu. **Close** closes the tab (asking
  **Save**, **Discard** or **Cancel** when it is unsaved); the **Capture** tab cannot be closed, its
  menu has **Clear** instead. **Copy to → Decoders**, **Channel settings** or **All settings** copies
  to another tab: the decoders replace that tab's decoders; the channel settings (names, colours,
  heights, order and which channels are shown) are matched by the analyzer input, so channel 3 goes to
  channel 3. The other tab is shown and marked unsaved; its markers, zoom and samples do not change.
- Ctrl+Tab or Ctrl+PageDown shows the next tab, Ctrl+Shift+Tab or Ctrl+PageUp the previous one, and
  Ctrl+W closes the tab on screen. With many tabs the row scrolls sideways and follows the tab shown.

While a capture runs, or a file is being saved or read, the tabs cannot be switched; their tooltip
says so.

Only the two tabs you used last keep their capture in memory, so many large files can be open
without running out of it. A tab that leaves memory and has its file saved is simply read again
from that file when you show it. A tab with unsaved changes is first written to a temporary file in
the program's data folder (`%LOCALAPPDATA%\logic-analyzer\data\tabs` on Windows,
`~/.local/share/logic-analyzer/tabs` on Debian) and read back from there. Such a tab keeps the
picture it showed last: when you show it, that picture appears at once, and the tab can be used
when its data have been read back, usually a moment later. Only if reading takes longer than two
seconds does the usual progress dialog appear; **Cancel** there takes you back to the tab you came
from.

## Saving and opening

The program saves a capture with its channel names, colours, order, markers and the zoom in a
`.lasession` file. **File → Save** (Ctrl+S) writes to the current file, **Save as…**
(Ctrl+Shift+S) asks for a name, **Open…** (Ctrl+O) opens a file, and **Recent files** in the File
menu opens a submenu with the last fifteen, newest first, each with its folder below its name. A file
that is gone is shown dimmed with a marker and cannot be opened; **Remove unavailable entries** and
**Clear the list** tidy the list (the files themselves are never touched). A progress dialog with **Cancel** shows while a big file is written or
read.

Saving never damages an existing file: it writes a new file and replaces the old one only when the
new one is complete, so a full disk, a crash or a power failure leaves the previous file as it
was. A damaged or truncated file is refused with a message that says what is wrong, and what you
had open stays open. If only the part of the file that stores your channel names and markers is
damaged, the capture still opens with the defaults and a warning. Files saved before markers had two
kinds open without their markers (and with that warning).

**Save** and **Save as…** save the tab on screen and nothing else. Saving as a file that is open in
another tab asks first: that tab then loses its file and keeps its data as unsaved.

You are never silently asked to lose data: a new capture over an unsaved **Capture** tab, **Clear**,
or closing an unsaved tab first asks **Save**, **Discard** or **Cancel**. A running capture is
stopped and its data kept while you decide. The window title shows the file name and a `*` while
there are unsaved changes.

Closing the window asks nothing. A running capture is stopped and kept, every unsaved tab is written
to its temporary file (the status line shows how far it is), and at the next start all the tabs come
back in the same order, with their unsaved marks, and the tab you had on screen is shown. If a tab
cannot be written (a full disk, for example), the program asks instead: **Save** it to a file,
**Close anyway** and lose it, or **Cancel** and go back.

Tick **Remember my choice** in that question and press **Save** or **Discard** to stop being asked:
that answer is applied from then on (a remembered **Save** still asks for a name when the capture
has no file yet). It is never used for closing the window, which asks nothing anyway. **Cancel** is never remembered: the box does nothing for it. The same box and the
two answers are in the **Settings**; untick it there to be asked again. Be careful with a
remembered **Discard**: it throws unsaved data away without a question.

### Opening files from outside the program

After installing (the Windows installer or the Debian package), `.lasession` files show as **Logic Analyzer
session** with their own icon. A double click opens the file in the program, in a tab of its own; **Open with** lists
the program too. Selecting several files and opening them opens each in its own tab, in order, and the last one is
shown.

From a terminal:

```text
logic-analyzer capture.lasession other.lasession
logic-analyzer -- -odd-name.lasession
```

Each file named opens in a tab of its own; a relative name is taken from the folder you are in; after `--` a name that
starts with `-` is a file too. An option the program does not know (anything else starting with `-`) is not opened: a
warning in the message area names it, and the files still open. A file that is already open in a tab is not opened
twice: its tab is shown. A file that is missing or damaged gives the same message as **File → Open…**, and the other
files still open. Without a file the program starts as usual, with the tabs of the last run.

Only one copy of the program runs for you at a time. Opening a file while it runs (a double click, **Open with**, or
the command again) hands the file to the running window: it opens in a new tab and the window comes to the front, even
from the task bar; nothing is asked and no other tab changes. While a capture, a save or a load runs, the files wait
(the status line shows how many) and open when it ends. Starting the program again without a file only brings its
window to the front. If the running copy does not answer, the new start says so and opens nothing: switch to the
window, or close it (or end it in the task manager) and try again.

## Language and settings

**File → Settings…** (Ctrl+,) opens the settings:

- **Language**: the whole interface changes at once, with no restart. The choice is remembered. Your
  channel and marker names stay exactly as you typed them.
- **Theme**: follow the system, light, dark or high contrast.
- **Interface scale**: 75 % to 200 %; Ctrl+= and Ctrl+- change it from anywhere.
- **Memory limit of a capture**: in MiB; a capture that reaches it stops and keeps its data. A new
  limit applies to the next capture, never to one that is running.

The settings, the window size and position and the list of recent files are stored in
`settings.json` in the per-user configuration folder (`%APPDATA%\logic-analyzer\config` on Windows,
`~/.config/logic-analyzer` on Debian). If that file is damaged the defaults are used and you are
told.

### Where things are after installing on Windows

The installer puts only the program in `%LOCALAPPDATA%\Programs\Logic Analyzer` (`logic-analyzer.exe`, the licence and
the uninstaller). The settings are in `%APPDATA%\logic-analyzer\config`, the log files in the folder that
**Help → Show log location** opens, and your captures and session files wherever you saved them: all outside the program
folder, so upgrading, repairing and uninstalling leave them as they are.

## When something goes wrong

Every failure is shown in the red bar under the toolbar in your language, in plain words, with what
you can do about it. Repeated identical failures are counted instead of piling up, and the bar can
list recent messages. The technical details go to the log, never to the screen. **Help → Show log
location** opens the folder with the log files; attach the newest one to a bug report. The log never
contains signal data, channel names or marker names.

## Keyboard summary

| Key | Action |
|-----|--------|
| F5 / Shift+F5 | start / stop |
| F6 | follow latest data |
| Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S | new, open, save, save as |
| Ctrl+Tab / Ctrl+PageDown, Ctrl+Shift+Tab / Ctrl+PageUp, Ctrl+W | next tab, previous tab, close the tab |
| Ctrl+, | settings |
| F1 | about |
| `+` `-` Ctrl+0 Home End Left Right (with Shift: a whole view) | the view |
| M Shift+M Esc `[` `]` Delete S | markers |
| D, F8, Shift+F8, Ctrl+F8 | add a decoder, next / previous / selected annotation |
| Ctrl+= Ctrl+- | interface scale |

Every menu entry shows its shortcut, and every command can be reached from the keyboard.

## Notes for Debian

- Japanese is built into the program, so the interface is readable without extra fonts. If you type
  other CJK text (in a channel name, for example) and see empty boxes, install a CJK font:
  `sudo apt install fonts-noto-cjk`.
- The window needs a working graphics driver (Vulkan or OpenGL, for example `mesa-vulkan-drivers`)
  and a desktop session (X11 or Wayland). File dialogs use the desktop portal when there is one
  (`xdg-desktop-portal` with the backend of your desktop).
- Installed from the package (see the README), the program is `/usr/bin/logic-analyzer`, the licence and notices are in
  `/usr/share/doc/logic-analyzer`, and your settings are in `~/.config/logic-analyzer/settings.json`; the logs are where
  **Help → Show log location** opens. Removing the package keeps all of them. The package depends on the libraries the
  window needs (X11 and Wayland client libraries, `libxkbcommon`, the Vulkan loader and a Mesa Vulkan driver), so nothing
  more has to be installed by hand.

## Real hardware

Each driver has its own page in `docs/drivers/`: how to give your user access to the device (a udev
rule on Debian, a driver on Windows) and how to connect it. So far: the WeAct LogicAnalyzer V1
(`docs/drivers/weact.md`) and the mcupro Logic16 clone (`docs/drivers/logic16.md`). The driver for the Raspberry Pi
Pico arrives in a later feature.
