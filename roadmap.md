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
| 027+ | as needed | More decoders (1-Wire, ...), raw data export, `.sr` import/export, signing the installer and the package. | — |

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
