# Roadmap

Planned feature specifications, in implementation order. Each item is one Spec Kit
feature developed in its own branch (`NNN-short-name`) and merged into `main` only
after tests pass. The order follows the constitution
(`.specify/memory/constitution.md`): everything up to the first hardware driver can be
built and verified without capture hardware, using the virtual device.

## Specifications

| No. | Branch | Scope | Depends on |
|-----|--------|-------|------------|
| 001 | `001-workspace-ci-foundation` (merged) | Rust workspace, MSRV, fmt/clippy/test/`cargo deny` in CI on Windows and Debian, size-bounded logging, error type, "no panic on external input" rule. | — |
| 002 | `002-signal-storage-core` (merged) | Transition-based signal storage with an index for O(log N) lookup, summaries for zoomed-out views, bounded memory, benchmarks with a recorded baseline. | 001 |
| 003 | `003-session-file-format` (merged) | Atomic write and safe read of the native session format, validation, fuzzing, "simulated" flag. Sigrok `.sr` import/export is a later, separate item. | 002 |
| 004 | `004-device-abstraction-virtual-device` (merged) | Common device abstraction (discovery, capabilities, configuration, sample stream), seeded virtual device, configuration validation, disconnect and buffer-overrun handling. | 002 |
| 005 | `005-i18n-foundation` (merged) | Choice of the shared resource format and library (Fluent is the leading candidate), six languages, CLDR plurals, locale formatting, runtime language switch, key-parity check in CI. | 001 |
| 006 | `006-ui-shell-signal-view` (merged) | UI toolkit choice, window shell, signal view (zoom, pan, markers), capture control, CJK and long German layout, user-facing error handling. | 002, 004, 005 |
| 007 | `007-decoder-framework-annotations` (merged) | Annotation model (lane and signal overlay: points, edge arrows, ranges), decoder stacking, fault isolation, background cancellable execution, indexed lookup. One sample decoder with its generator. | 002, 004, 006 |
| 008 | `008-i2c-decoder-generator` (merged) | I2C decoder with overlays (start/stop on SDA, sampling edge on SCL), generator for the virtual device, round-trip tests, deliberate errors (NAK). | 007 |
| 009 | `009-decoded-log-export` | Decoded log export (CSV/text), versioned locale-independent format, streaming write, range selection, errors included in output. | 008 |
| 010 | `010-high-level-decoder-stack` | First higher-level decoder on top of I2C (for example an EEPROM-like one) with its generator; validates end-to-end stacking. | 008 |
| 011 | `011-driver-pico-logic-analyzer` | gusmanb Raspberry Pi Pico driver, recorded-transport tests, manual hardware verification procedure, device access (udev, Windows driver). | 004 |
| 012 | `012-driver-logic16-clone` | mcupro Logic16 clone driver, same requirements. | 004 |
| 013 | `013-driver-weact` (merged) | WeAct LogicAnalyzer driver, same requirements. | 004 |
| 014 | `014-gui-improvements` (merged) | Interface rework (no change to the host API contract of decoding or storage), in one feature or split in two when planning: see the list under "GUI improvements" below. | 006, 007, 008 |
| 015 | `015-markers-rework` (merged) | Two kinds of marker, single (T) and pair (P), replacing the one kind of 006: lines with a pentagon-arrow or two squares, placed with the mouse and snapped to transitions, colours, comments, time origin, cutting and trimming the data, fit and scroll to a marker, duration and frequency of a pair; the Markers panel with two add buttons. | 006, 014 |
| 016 | `016-i2c-lane-blocks` | The lane of the I2C decoder as two bands of solid blocks: the parts of a packet (start, address, data, ack/nak, stop) above, the whole packet below, green or red; decoder API 1.2 (block shapes, rows of a lane). | 008 |
| 017 | `017-driver-rp2350b-32ch` | Driver for a 32-channel logic analyzer: the continuation of the [gusmanb/logicanalyzer](https://github.com/gusmanb/logicanalyzer) project on the RP2350B chip, on the WeAct RP2350B Core Board ([schematic](https://github.com/WeActStudio/WeActStudio.RP2350BCoreBoard/blob/main/HDK/RP2350B_SCH.pdf)), with 32 channels instead of 24, up to five boards chained (160 channels, so the application's limit of 32 channels per capture rises with it). It needs firmware written in Rust that extends the support from 24 to 32 channels: see "The 32-channel driver" below. Recorded-transport tests, manual hardware verification procedure, device access. | 004, 011 |
| 019 | `019-spi-decoder` | SPI decoder and generator: the clock, one or two data lines (MOSI, MISO) and an optional enable line; bit order, 1 to 64 bits per word, CPOL, CPHA, polarity of the enable line; the words as hexagons in a row for MOSI and one for MISO, marks on the clock and the enable line, items for stacking; decoder API 1.3 (`needs_one_of`, `block_outline`). | 007, 008, 016 |
| 020 | `020-uart-decoder` | UART decoder and generator: one line, baud rate, 5 to 9 data bits, parity (none, even, odd, mark, space), 1, 1.5 or 2 stop bits, bit order, inverted signal, normal and address (MSB = 0 or 1) modes; the frames as hexagons with the byte and the character, marks at the bits read, parity and framing errors, break, items for stacking; a generator that gets the sample rate of the capture. | 007, 008, 016, 019 |
| 021 | `021-modbus-rtu-decoder` | Modbus RTU decoder and generator: the first decoder that reads other decoders, with two inputs (the UART decoders of the master and of the slave, or one of them); messages cut at the silences, CRC-16, requests paired with answers, the common functions read in words, exceptions, errors and requests with no answer, items for stacking; decoder API 1.4 (item roles, merged input, stacked generators, `DECO` version 2). | 007, 019, 020 |
| 022 | `022-windows-installer` | The Windows installer (Inno Setup: per user, no administrator rights, upgrades in place, keeps the settings and captures, six languages) and `scripts/check-installer.ps1`, a one-command check that builds, packs, installs silently, starts the installed program and uninstalls. | 014 |
| 023 | `023-debian-package` | The Debian package (`logic-analyzer_<version>_amd64.deb`: menu entry, icons, udev rule, installs, upgrades and removes cleanly, byte-for-byte reproducible) and `scripts/check-package.sh`, a one-command check in a clean `debian:trixie` container. | 014 |
| 024 | `024-release-publishing` | Publishing releases: a version tag on `main` builds and checks the Windows installer and the Debian package and publishes them on GitHub Releases with a `.sha256` file each; trial runs by hand and on pull requests. | 022, 023 |
| 025 | `025-open-files-association` | Opening files given on the command line and the `.lasession` file association: each file opens in a tab of its own; one copy of the program per user, so a second start hands its files to the running window, which opens them in new tabs and comes to the front (open queue in the host, host API 3.1); the Windows installer registers the file type for the user, the Debian package installs the MIME type, its icon and a desktop entry for several files; both quick checks verify the association. | 026 |
| 026 | `026-capture-tabs` | Tabs at the bottom of the window: every capture goes into the Capture tab, `»` keeps it in a tab of its own, files open in tabs, Save saves the tab shown, the tab menu closes, clears and copies channel settings and decoders to another tab; only the two tabs used last stay in memory (unsaved ones go to temporary files); closing asks nothing and the next start restores every tab (host API 3.0). | 003, 006 |
| 027 | `027-parallel-port-expander` | Two decoders: **I2C port expander** over the I2C decoder (PCF8574 and PCF8574A: the state of P0 to P7 as `port` items, only when it changes) and a universal **Parallel** bus decoder over the channels or over `port` items: a data bus, an address bus (separate or multiplexed with the data and latched on ALE), the strobes and control lines (RD, WR, E, R/W, CS, ALE, PSEN, ...), with presets (memory ROM/RAM, i8080, 6800, i8051, Multibus, HD44780 direct and through a backpack); channels found by their names, the rest and the bits of an expander assigned by hand; one item per bus cycle with its address, data, direction and control lines; the bus cycles in the lane; the `port` and `parallel` item contracts. See "Parallel bus and HD44780" below. | 008, 021 |
| 028 | `028-hd44780-decoder` | HD44780 character display decoder over the bus cycles of Parallel, taking only the signals it needs: its select (a chip-select line, an address range decoded from the address on the bus, or every cycle), RS (a control line or an address bit), read or write, the data (4 or 8 bits); 4-bit nibble pairing and its synchronisation, the instructions, the characters (A00 or A02 character ROM), the display contents by geometry (16×2, 20×4 ...), CGRAM characters, a write while an instruction still runs; a generator; **chain recipes** in Add decoder (HD44780 through an I2C backpack, HD44780 direct) that build the whole stack, reusing a matching instance already there. See "Parallel bus and HD44780" below. | 027 |
| 029+ | as needed | More decoders (1-Wire, ...), raw data export, `.sr` import/export, signing the installer and the package. | — |

## Notes on the order

- 001–004 form a foundation that is fully verifiable without hardware. Until 011, all
  testing runs against the virtual device.
- Drivers come after the UI and decoders because they need physical devices. There is
  one specification per driver on purpose: under Principle II a change to one driver
  must not affect the others. They can be done in parallel after 004.
- 005 and 006 close the constitution's `TODO(UI_TOOLKIT_AND_L10N_FORMAT)`. The UI
  toolkit must be chosen with fast signal rendering in mind (possibly a custom canvas
  renderer, with the toolkit used for everything else).
- The host API contract (`TODO(HOST_API_CONTRACT)`) appeared in 006: it lives in
  [docs/host-api.md](docs/host-api.md), versioned and checked against the code by a test.
- The decoder contract appeared in 007: it lives in [docs/decoder-api.md](docs/decoder-api.md),
  versioned and checked against the code by a test. 008 and 010 add decoders by registering a
  descriptor (see "Adding a decoder" in [CONTRIBUTING.md](CONTRIBUTING.md)); they need no change to
  the application shell.

## GUI improvements (014)

What the feature covers, as asked by the owner; the plan decides the order and whether it is split.

- **Recent files as a submenu**: the File menu's "open recent" entry becomes a submenu of the 15 most
  recently used files.
- **Icons**: an application icon and icons for the session files (Windows file association and
  Debian desktop entry and MIME type). Original artwork only (Principle XII).
- **A right side panel, like the left bar of VS Code**: Decoders, Markers and the capture settings are
  views of one panel on the right; only one is visible at a time and an icon strip switches between
  them.
- **Channels edited in the left strip of the signals** (the Channels panel goes away): a click on the
  vertical colour bar left of a name (the bar the strip already draws, in the colour of the channel,
  next to the name in the same colour) changes the channel's colour; a click on the name renames it;
  the height of a signal changes by dragging its border; signals are reordered by dragging them.
- **Capture settings in a new right-hand panel**: device, sample rate, length (in seconds), the
  channels to capture (buttons, eight in a row; a disabled channel has the text and border in the
  channel's colour, an enabled one the border and the background in the channel's colour), and the
  other settings of the capture.
- **Quick scroll to the next edge**: when the mouse nears the left or the right end of a signal a
  button with an arrow appears; it scrolls to the next edge of that signal without changing the zoom.
  Going right puts the edge a quarter of the view from the left; going left, a quarter from the right,
  so that more of what follows is in view.
- **The decoder menu**: "Decoders > Add decoder" and the D key do nothing since a second decoder was
  added (feature 008, `verification.md`, "Known issues"); the menu offers one entry per decoder, or the
  key opens a choice.
- (More items may be added here before the specification is written.)

## The 32-channel driver (017)

What the feature covers, as asked by the owner; the specification decides the details.

- **The device**: a logic analyzer built as the gusmanb Raspberry Pi Pico one, but on an RP2350B chip,
  which has the pins for 32 channels, on the WeAct RP2350B Core Board. The board's schematic is the
  reference for which pins are free for the inputs.
- **The driver**: one specification and one driver of its own (Principle II), next to the gusmanb Pico
  driver of 011, whose protocol it continues; the number of channels is 32, not 24.
- **The firmware**: written in Rust, extending the support from 24 to 32 channels. Its functions must be
  at least as good as those of the original firmware, at least for 24 channels: nothing the original
  does with 24 channels may be missing or worse (the list of those functions is made from the original's
  documentation and behaviour at the start of the specification, and each one gets a test or a
  verification step).
- **Hardware verification**: a procedure for the owner, with the board, as for the other drivers.

**Status (2026-12-01): on hold, a deeper analysis of the hardware is needed first.** The stages that need
no board are done (the richer device abstraction, the protocol and firmware crates, the driver against
recorded transport, chain settings and their UI, the offline preparation); the stages that need the
board are not started. Before going on, the owner wants a more detailed analysis of what the hardware can
do: the speed and memory of the RP2350B at 32 channels, the external memory, the transfer to the host,
the USB identity and transport (`research.md` R13 is marked "to analyse later"), and the skew and the
resolution of chained boards. What is known so far is in
[specs/017-driver-rp2350b-32ch/research.md](specs/017-driver-rp2350b-32ch/research.md); until the
analysis is done the open points of "Risks and open questions" below stay open and no further 017 work
should be started.

## Parallel bus and HD44780 (027, 028)

What the features cover, as asked by the owner; the specifications decide the details.

An HD44780 display is wired straight to the pins of a microcontroller (4 or 8 data lines, E, RS, and RW
or ground), through an I2C converter (a PCF8574 "backpack"), or on the system bus of a processor, where
its select is decoded from the address on the bus. The display is read in layers, and each layer passes
to the next one only the data the next one needs:

```
channels ─► [I2C] ─► [I2C port expander] ─► items "port" ─► [Parallel] ─► items "parallel" ─► [HD44780]
channels ───────────────────────────────────────────────► [Parallel] ─► items "parallel" ─► [HD44780]
```

The bus cycles are taken in Parallel, which knows the bus and nothing of the display; HD44780 receives
the cycles, takes from them only the signals it needs, and knows nothing of the wiring.

- **I2C port expander** (027), over the I2C decoder: the PCF8574 (addresses 0x20 to 0x27) and the
  PCF8574A (0x38 to 0x3F). Every byte written to the address chosen is the new state of P0 to P7, a byte
  read is the state of the inputs. It passes a `port` item only when the state changes. Its lane shows
  the state of the pins, so the backlight of a backpack (P3) is seen there. Also useful on its own
  (buttons, relays, LEDs on an expander).
- **The `port` item**: a new state of the pins of an expander, `{value, width}`, given only at the times
  it changes; the first item is the state at the start.
- **Parallel** (027): a universal parallel bus decoder, over the channels or over `port` items. Not only
  for the display: the bus of ROM and RAM chips, of the i8080, the 6800, the i8051, Multibus and the
  like.
  - **The lines**, each optional except the data:
    - the data bus D0 to D31 (16 channels on the Logic16, 32 on the RP2350B);
    - the address bus A0 to A31, separate, or multiplexed with the data (AD0 to AD7 of the i8051) and
      latched on the edge of ALE;
    - the strobes, each with its active level and the edge that samples the bus: read (RD, OE, MRDC,
      IORC), write (WR, WE, MWTC, IOWC), a single E with R/W (6800, HD44780), PSEN (program memory of
      the i8051);
    - the other control lines, sampled with the cycle: chip selects (CS, CE), memory or I/O (IO/M), RS
      or D/C, READY or XACK.
  - **Presets** fill in the lines and their levels: memory (A, D, /CE, /OE, /WE), i8080 (A, D, /RD,
    /WR, IO/M), 6800 (A, D, E, R/W), i8051 (AD0 to AD7, A8 to A15, ALE, /RD, /WR, /PSEN), Multibus
    (/MRDC, /MWTC, /IORC, /IOWC, /XACK), HD44780 direct (E, RS, RW, D0 to D7 or D4 to D7) and HD44780
    through a backpack.
  - **Over the channels**, the channels are found by their names: the decoder tries to read the role of
    each channel from the name the user gave it (`D0`…`D7`, `DB4`, `A0`…, `AD0`…, `RD`, `WR`, `E`,
    `EN`, `RS`, `RW`, `CS`, `ALE`, `CLK` and the like); the channels it does not recognise the user
    assigns by hand.
  - **Over a port expander**, each bit of the port is assigned to a line. **For the backpack preset the
    common wiring is set by default** (P0 = RS, P1 = RW, P2 = E, P4 to P7 = D4 to D7) and **every bit
    can be changed by hand**, because the boards are not all wired alike.
  - Without a strobe, every change of any line is a cycle (a plain set of pins).
  - The lane shows each cycle: read or write, the address and the data in hexadecimal.
  - Where the timing is known (over the channels), data or an address that change in the same sample as
    the strobe edge, and a strobe pulse shorter than the width set, are reported as errors. Over a port
    expander the timing is that of the I2C bus and is not checked.
- **The `parallel` item**: one bus cycle, `{direction, address, address_width, data, data_width,
  strobe, lines}`: read, write or not known; the address when an address bus is assigned; the strobe
  that took the cycle; the level of each control line assigned, by its role (`cs`, `rs`, `io_m`, ...).
  A contract, like `contracts/i2c-items.md`, so that other readers can stand on it (an 8080 or 6800 TFT
  interface, a parallel ADC, a memory map of a processor).
- **HD44780** (028), over `parallel` items. It takes only the signals it needs, each chosen in its
  settings:
  - **its select**: a chip-select line of the cycle, **an address range decoded from the address on
    the bus at that moment** (a mask and a value, for a display on the system bus of a processor), or
    every cycle (direct wiring, backpack);
  - **RS**: a control line, or a bit of the address (often A0 on a processor bus);
  - **read or write**: the direction of the cycle, or the R/W line;
  - **the data**: 8 bits, or 4 bits (D4 to D7) from the bits chosen.

  Cycles that are not selected are ignored. Then: the nibbles of the 4-bit mode paired into bytes,
  synchronised on the initialisation sequence (0x3, 0x3, 0x3, 0x2), and marked as uncertain when the
  capture starts in the middle of an exchange; the instructions (clear, home, entry mode, display on/off,
  shift, function set, CGRAM and DDRAM addresses, busy flag); the characters through the chosen
  character ROM (A00 or A02); the contents of the display row by row for the chosen geometry (16×2,
  20×4 ...: the rows of a 20×4 are not consecutive in the DDRAM); the characters written to the CGRAM;
  a write while an instruction still runs (clear takes about 1.52 ms), from the times of the items.
- **Chain recipes** (028): the chain through a backpack is four decoders, each with its settings and its
  source, too many to build by hand. Add decoder offers recipes besides the single decoders:
  - **HD44780 through an I2C backpack**: I2C, I2C port expander, Parallel with the backpack preset and
    HD44780, already stacked; **HD44780 direct**: Parallel (lines found by the channel names) and
    HD44780.
  - One dialog asks only what the whole chain needs: SCL and SDA (or the channels of the bus), the
    address of the expander, the geometry of the display. The presets give the rest.
  - **An instance already in the capture is reused** when it matches the step: an I2C decoder on the
    same SCL and SDA, an expander on the same I2C instance and address, a Parallel on the same source
    with the same lines. The dialog shows, for each step, the instances that match and "create a new
    one"; a matching instance is chosen by default, the first one when there are several. A reused
    instance is not changed (its settings are the user's, and other decoders may stand on it); when
    none matches, a new one is created.
  - The result is ordinary instances, each open to change; the recipe only builds them. The lanes of
    the new intermediate instances start folded, so the text of the display is seen first; a reused
    instance keeps its lane as it was.
  - A recipe is static data in the decoders crate (the steps, their sources, the presets, the questions),
    not code of its own, so later stacks (Modbus over UART and the like) are recipes too. Recipes saved
    by the user may come later.
- **To check first**: whether a descriptor can declare a long list of optional channels (D0 to D31, A0
  to A31, the control lines), and where the decoder reads the names of the channels; a descriptor reads
  either the channels or items of one kind today, and Parallel must read either the channels or `port`
  items; how settings that depend on the preset (the lines shown, their levels and edges) are offered in
  the setup. Each may need an extension of the decoder API.
- **Tests**: a recipe on an empty capture creates every step; with a matching I2C decoder it reuses it
  and changes nothing in it; with an I2C decoder on other channels it creates a new one;
  HD44780 against synthetic `parallel` items, with no signals, direct and on a processor bus
  with an address decoded select; Parallel against synthetic `port` items and its own captures and
  generator, one per preset (a multiplexed i8051 bus among them); the expander against I2C items; the
  whole chain from the HD44780 generator, direct and through a backpack, giving the same display
  contents.

## Risks and open questions

- 003: native session format versus sigrok `.sr` from the start. A native format is
  easier to make robust (Principle I); `.sr` is convenient for exchange with PulseView.
- 013: the WeAct device protocol must be studied from its repository before the
  specification is written.
- 017: the protocol and the licence of the original gusmanb firmware must be studied before the
  specification is written; the Rust firmware is written from the behaviour of the protocol and not by
  copying its code (Principle XII). Whether the 32 channels fit the existing protocol or need an extension
  of it, and what the RP2350B's speed and memory allow at 32 channels, are open.
- 007 was the riskiest item: the annotation model determines overlays, export and
  generators. It is merged; the open points it leaves are in its pull request (the wording of
  Principle IX's overlay bound against Principle VIII, process isolation for future user-written
  decoders, and the manual checks on Debian).
