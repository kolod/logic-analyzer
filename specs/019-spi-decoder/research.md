# Research: SPI Decoder and Generator

## R1. Roles and options

- **Decision**: roles `clk` (required) and `enable`, `mosi`, `miso` (not required: the enable line may be left out, see R13; one of `mosi` and `miso` is needed, see R2). Options, in the
  order they are shown: `order` (choice `msb`, `lsb`; default `msb`), `bits` (integer 1 to 64; default 8),
  `cpol` (choice `0`, `1`; default `0`), `cpha` (choice `0`, `1`; default `0`), `enable_active` (choice
  `low`, `high`; default `low`). The labels of the choices say what they mean ("CPOL=0: clock idles low").
- **Rationale**: the descriptor already offers `Choice` and `Integer` options with validation, saving by id
  and re-running on change (feature 007), so the settings of the spec need no new kind. Choice ids are
  identifiers (`0`, `1` are digits and allowed), so the saved setup is readable and stable.
- **Alternatives**: the four modes as one choice (mode 0 to 3) — rejected: the user thinks in CPOL and CPHA
  as the description lists them, and device data sheets give them separately; a boolean option for the
  polarity of enable — rejected: "active low / active high" is clearer as a labelled choice.

## R2. "At least one of MOSI and MISO": one descriptor field

- **Decision**: add `needs_one_of: &'static [&'static str]` to `Descriptor` (decoder API 1.2 → 1.3): roles of
  which at least one must be assigned. `Setup::validate` refuses a complete setup in which none is assigned,
  with a message that names the roles (setting `channels.mosi`), `validate_partial` does not (the user is
  still choosing). The descriptor check requires the roles to exist and to be not required. I2C, the sample
  decoder and the test descriptors say `&[]`.
- **Rationale**: the rule must be where the Decoders panel validates, so that the user is told as the setup
  is made, as for a missing required channel; a check only in `create` would be seen late, when the pass
  starts. One field is the smallest thing that says it, and the requirement is general (many protocols have
  optional lines of which one is needed).
- **Alternatives**: refuse in `create` only (late, and the error would surface as a failed run) — rejected;
  make both data lines required (loses one-way devices, and the answer of the owner was A) — rejected; a
  general rule language for setups — rejected as more than needed (Principle V).

## R3. The decoding as a state machine over edges

- **Decision**: no calibration pass and no clock period. The decoder reads the merged edges of the roles
  `enable` and `clk` from where the last chunk stopped and keeps: whether a frame is open, its start, the
  count of bits read in the word being built, the two accumulators (MOSI, MISO), the start position of the
  word, and the position of the previous event. The edges of a chunk are processed in position order, and the edges at one position are
  handled together with the enable edge first (the decoder sorts them itself, so the order in which the
  descriptor lists the roles on screen, MOSI, MISO, clock, enable, does not matter): an enable that becomes
  active at the same sample as a clock edge opens the frame first, and one that becomes inactive at the same
  sample closes it first, so that clock edge is not read, as the spec says.
- **Rationale**: SPI has no timing the decoder needs; framing is the enable line. Constant state means chunk
  invariance (FR-009) holds by construction, `final_through` is the cursor, and the cost per edge is
  constant (Principle VIII).
- **Alternatives**: a pass that finds the clock period to ignore glitches (as I2C does for synchronisation) —
  rejected: SPI has no idle-time synchronisation and a glitch frame is shown as the spec says.

## R4. Where the clock is read and where the data is read

- **Decision**: the sampling edge follows the mode: with CPHA = 0 the first edge of a pulse (the one leaving
  the idle level CPOL), with CPHA = 1 the second. Concretely the edge is rising when `cpol == cpha` and
  falling otherwise (mode 0: rising, mode 1: falling, mode 2: falling, mode 3: rising). A clock edge that is
  not the sampling edge reads nothing. The data lines are read at the last sample **before** the edge
  (position − 1), the value a flip-flop at the edge would see.
- **Rationale**: the table is the standard one and is in the spec (FR-004). Reading just before the edge is
  the physical rule and it is right when the device changes data at the same sample as the other clock edge
  (a hold of zero samples), which would be read wrongly at the edge position itself. The generator keeps the
  data stable for at least two samples around the sampling edge, so both readings agree for valid traffic.
- **Alternatives**: read at the edge position (as the I2C decoder does; there SDA is stable while SCL is
  high) — rejected for SPI where the other edge of the same pulse is where the data changes; a majority of
  samples around the edge — rejected as unneeded cost.

## R5. The lane and the overlays

- **Decision**: `lane_rows: 2` as for I2C after 016. Upper band: one `Part` block per word over the clock
  pulses of its bits (from the previous reading edge's pulse start to the end of the last bit's pulse; the
  exact rule is in the data model), the row of MOSI, text the MOSI value. Lower band: one `Whole` block per
  word over the same time, the row of MISO, text the MISO value. There is no block for the frame (the owner
  asked for one row for MOSI and one for MISO instead of a combined row and a frame row); the dots on the
  enable line mark the frame. Overlays: an
  `Edge` annotation on the channel of `clk` at each reading edge; a `Dot` on the channel of `enable` at the
  first sample of the active level and at the first sample of the inactive level. Colours: MOSI words orange and MISO words
  yellow (as a write and a read of I2C); a word cut short is red when the enable line ended the frame and grey
  when the capture did.
- **Rationale**: the shapes and rows exist (decoder API 1.2); the user sees the same visual language as I2C.
  The order of the values on the block (MOSI first) follows the order of the names in the spec.
- **Alternatives**: a combined row with both values and a frame row below it (the first design) — replaced at
  the owner's request, since the two values are easier to read, and to compare, each in its own row; a
  separate lane per data line — rejected as it doubles the rows for no gain at the sizes a lane has.

## R6. Errors

- **Decision**: as error annotations, not `DecodeError`: (1) *incomplete word*: the frame ends with 1 to
  `bits − 1` bits read; a block from the start of the word to the frame end with the text "incomplete: n of m
  bits" and the bits read as a value; (2) *clock not idle*: when the frame opens and the level of `clk` is not
  `cpol`, an error mark at that sample with the text "clock not at idle level"; decoding continues with the
  configured edges; (3) *capture ends in a frame*: the open word, if any, is shown as incomplete (grey);
  no error is reported, and the item of the frame end is flagged incomplete; (4) a frame open at the first sample: it begins
  at the first sample and its start overlay is omitted (the start is not known). A frame with no sampling
  edge is drawn with no words and no error.
- **Rationale**: matches the spec's FR-008 and edge cases; an incomplete capture is the normal end of a
  growing capture, so it is not an error of the decoder (as for I2C).
- **Alternatives**: report a frame whose bit count is not a multiple of the word size as an error of the
  frame as a whole — rejected: the incomplete word is the precise place of the fault.

## R7. The item for stacking

- **Decision**: one item kind `spi`, payload (at most 64 bytes): a tag byte (`0` frame start, `1` word, `2`
  frame end), the number of bits of the word, a flags byte (bit 0: MOSI given, bit 1: MISO given, bit 2:
  incomplete word), and the two values as little-endian `u64`. A frame start has tag 0 at the first sample of
  the frame; a frame end tag 2 at the last (one past it for the `end` of the item); words are in between.
- **Rationale**: a stacked decoder needs the values and the positions and nothing about the drawing; a fixed
  small layout is cheap to produce and easy to test. The item `end` is the end of the word, so the watermark
  rules of the framework hold.
- **Alternatives**: one item per bit — rejected (volume); a text payload — rejected (parsing for no reason).

## R8. The generator

- **Decision**: a pure function of the sample position and the seed, as for I2C: time is divided into
  segments of fixed length, each an idle gap or a frame; a frame is a run of random words (1 to 8) with the
  random values of the lines that are given; the clock period is 16 samples (8 high, 8 low) so that data is
  stable for 4 samples either side of the sampling edge; the enable becomes active 8 samples before the first
  clock pulse and inactive 8 samples after the last. In CPHA = 0 the first data bit is valid from before the
  first pulse and changes at the trailing edge; in CPHA = 1 it changes at the leading edge. MISO is
  independent random data (a device answering). Errors on request (an error rate in the generator's own
  setup, as I2C): a frame cut after `k` bits of a word, and a clock held at the wrong idle level when the
  enable opens. `expected` and `expected_errors` give the items and the planted errors for a setup, seed and
  length, so the round trip compares like with like.
- **Rationale**: purity makes the stream reproducible and independent of chunking; fixed frame lengths keep
  `fill` cheap. The same shape as the I2C generator means the same reviewer knowledge.
- **Alternatives**: a stateful generator — rejected (not random-access, breaks chunked fill); sampling at
  the same sample as the other edge — rejected (the decoder reads before the edge, R4, so would hide a
  wrong reading).

## R9. Messages

- **Decision**: keys `decoder-spi-*` for the name, description, four signal labels, five option labels and
  their choices, and `ann-spi-*` for the annotation texts (word, frame, incomplete word, clock-not-idle),
  all in `resources/i18n/*/ui.ftl`; the values are formatted as hexadecimal numbers by the decoder and passed
  as arguments, so they are not locale dependent (the parity test of the i18n crate checks the six
  languages).
- **Rationale**: constitution VII; the way I2C does it.
- **Alternatives**: none worth recording.

## R10. The Decoders panel and optional signals

- **Decision**: to be checked at the first task that touches the panel: whether it marks a role that is not
  required (and the `needs_one_of` group) so the user knows which lines they may leave out. If the panel
  shows every role the same, a short note "(optional)" is added to the labels of `mosi` and `miso` in the
  message resources (no change in `crates/app`).
- **Rationale**: the first run of the owner's own panel decides; the cheapest fix is a text.
- **Alternatives**: a change in the panel — only if the text is not enough.

## R11. Tests and the benchmark

- **Decision**: unit tests of the state machine on hand-built edges; recorded fixtures for the four modes,
  both orders, 1, 8, 12 and 64 bits, truncated and malformed frames; the round trip over 1000 seeds for the
  combinations (4 modes × 2 orders × 2 polarities × bit sizes 1, 7, 8, 12, 32, 64 × data lines given:
  both, MOSI only, MISO only); a chunk-invariance test over random splits; a random-signal test for panics;
  a stacking test with a test-only decoder; the descriptor and setup tests for `needs_one_of`; a benchmark of
  edges per second with a recorded baseline in the style of the I2C one.
- **Rationale**: SC-002 to SC-006; Principles III and IX.
- **Alternatives**: fewer combinations — rejected: the combinations are where the bugs of SPI decoders are.

## R12. Documents

- **Decision**: `docs/decoder-api.md` gets version 1.3 and the field; `docs/user-guide.md` a paragraph on the
  SPI decoder and its settings; `roadmap.md` row 019; the host API is unchanged (the decoder is a registration).
- **Rationale**: the decoder contract document is checked against the code by a test (`decoder_api_doc`), so
  the version and the field must agree in the same merge.

## R13. Without an enable line, and the look of the words (the owner's changes after the first release)

(Added later: a word block that began at the previous clock edge was drawn across a long pause of the clock, so
it began far before its own pulses; a block now reaches one pulse width before its first reading edge and after
its last at most. The point of the hexagon has an angle of 120 degrees.)

- **Decision**: the enable line is optional (`required: false`). Without it the decoder takes the whole capture
  for one frame that began before it (like a frame active at the first sample): there is no dot on any enable
  line, the words are counted from the first reading edge and follow one another across the pauses of the
  clock, each from the clock edge before its first bit to the one after its last, and a word not finished when
  the capture ends is shown incomplete (grey, not an error). The generator, asked without an enable line, makes
  the same frames but does not drive the channel and plants no errors (it has no frames to cut). The words of
  the lane are drawn as hexagons with a point at each end, `<  MOSI: 0x9F  >`: a new descriptor field,
  `block_outline` (decoder API 1.3, with `needs_one_of`), says it for the whole lane, so no annotation and no
  file format changes (the style byte of a saved annotation has room for one more shape only, and two were
  needed, one for each band). The text of a block is, longest first, `MOSI: 0x9F`, `0x9F`, `9F`: the three forms
  are three messages made from one key (`-full`, the key itself, `-bare`), and the interface shows the first
  that fits.
- **Rationale**: SPI is often captured with the chip select not wired to the analyzer; the words are still
  right as long as the clock has no glitch. A lane-wide outline is a smaller change than new shapes, and it is
  the whole lane that should look alike. Shorter forms of the text lose nothing the row does not already say (a
  row is MOSI or MISO).
- **Alternatives**: cut the words at a pause of the clock longer than some number of periods (without an
  enable line) — rejected for this version: it needs a threshold the user would have to set; two new block
  shapes (`PartHex`, `WholeHex`) — rejected: a change of the file format of the results for no gain over a
  lane-wide outline; the text cut with an ellipsis — rejected: for a value a cut text misleads, so a block
  shows a whole form or none.

## R14. Several decoders on one bus (the owner's change)

- **Decision**: decoders that share a clock channel are the devices of one bus. The registry gives the
  setups of a decoder that asks for it to its generator together (`Registry::register_group_generator`,
  `MakeGroupClaims`), and the SPI generator makes one claim for each bus, covering the channels of all its devices.
  Time is cut into slots of one length, that of the longest frame of any device; in slot `k` one device is
  selected, drawn from the seed and `k`, its frame follows its own settings (mode, bit order, word size) and
  fills the start of the slot, and its enable line is active during the frame while the enable lines of the
  others are held inactive. The clock idles at the idle level of the selected device in its whole slot (a
  change of the idle level between two slots is a clock edge while no enable line is active, which every
  decoder ignores). `expected_in` and `expected_errors_in` give what the decoder of one of the setups must show.
  A device without an enable line cannot be selected: when some devices of a bus have one, only those are
  generated. A bus of one device is the plain generator as before (a test says the signal is the same).
- **Rationale**: the claims of two generators on the same channels are OR-ed by the composite source, which
  would garble the clock; one source for the bus is the only way to make a signal that no decoder objects to. A
  slot of one length keeps the signal a pure function of the position, so it does not depend on how it is asked
  for. Settings of each device make the bus plausible: a master does reconfigure the mode for each device.
- **Alternatives**: round robin instead of a random order — rejected: a random order is more like real traffic and
  is just as reproducible; every device with the settings of the first — rejected: the decoders would not be
  tried with their own settings; leaving the claims to be OR-ed — rejected as above.

## R15. The spin edit of a number option: `iced_aw`

- **Decision**: a number option of a decoder (for SPI the bits per word, 1 to 64) is edited with
  `iced_aw::NumberInput`, a field with buttons for a step down and up and the mouse wheel, that keeps the number
  inside the range it is given (the `min` and `max` of the option, taken from the catalogue) and fills the width
  of the panel as the lists of choices do. The dependency is `iced_aw` 0.14.1 with `default-features = false` and
  the feature `number_input`, in `crates/app` only. It brings `iced_fonts`, `iced_fonts_macros` and `num-format`
  (`num-traits` was there already). The host still validates the option (a number outside the range is
  refused), so the range is checked twice: by the widget so that the user cannot type or step outside it, by the
  host so that nothing else can set it.
- **Purpose**: `iced` has no number input of its own (checked in its documentation for 0.14); the first version
  of this feature made one from a text field and two buttons, and the owner asked for the library's, so that the
  limits are handled by the library.
- **Maintenance**: `iced_aw` is the additional-widgets crate of the `iced-rs` organisation, with a version for each
  `iced` (0.14 is served by 0.13 and 0.14); 0.14.1 was published on 2026-04-27, so it is older than two weeks as the
  project rules for new dependencies ask. It needs Rust 1.88, below the 1.92 of `la-app`; the core crates, where
  the MSRV job runs, do not depend on it. It does not support the web (the application does not run there).
- **Licence**: MIT for `iced_aw`, `iced_fonts` and `iced_fonts_macros`, MIT or Apache-2.0 for `num-format`: all in
  the allowed list of `deny.toml`.
- **Alternatives**: the text field with two buttons made here (removed: more code of our own, and the range was
  handled by hand); no spin edit (the field of the first version, 110 pixels wide and not aligned with the
  others).
