# Research: UART Decoder and Generator

## R1. The signal and the options

- **Decision**: one signal, `line` (required). Options, in the order shown: `baud` (integer 1 to 100,000,000; default
  9600), `data_bits` (integer 5 to 9; 8), `parity` (choice `none`, `even`, `odd`, `mark`, `space`; `none`),
  `stop_bits` (choice `1`, `1.5`, `2`; `1`), `order` (choice `lsb`, `msb`; `lsb`), `invert` (boolean; false), `mode`
  (choice `normal`, `address_msb0`, `address_msb1`; `normal`). The lane has one row (`lane_rows: 1`), the outline is
  `Hexagon`, there is a generator, no `needs_one_of`.
- **Rationale**: the descriptor already offers `Choice`, `Integer` and `Boolean` options with validation, saving by
  id and re-running on change (feature 007), and the number input of 019 serves `baud` and `data_bits`. The ids `1`,
  `1.5`, `2` are valid identifiers (digits and a dot). The upper limit of the baud rate is a sanity limit: whether a
  rate can be read depends on the sample rate of the capture (R3), which the setup does not know.
- **Alternatives**: a list of common baud rates (9600, 115200, ...) — rejected: the user must be able to enter any
  rate; a free text for the stop bits — rejected: three values only.

## R2. Exact bit instants

- **Decision**: for a frame whose start edge is the sample `e` (the first sample at the start level), with the sample
  rate `R` and the baud rate `B`, the bit `n` (the start bit is 0) is read at the sample
  `e + ((2n + 1) · R) / (2 · B)` (integer division, 128-bit intermediates), and the frame ends at
  `e + (T · R) / B` where `T` is the number of bit times of the frame (1 start, the data bits, the parity bit if
  any, the stop bits: 1, 1.5 or 2, so `T` is kept in half bits: `2T = 2 + 2·data + 2·parity + stops·2` and the
  formulas use `2T`). Nothing is rounded to a whole number of samples per bit.
- **Rationale**: the baud rate seldom divides the sample rate (115200 at 1 MHz is 8.68 samples to a bit), and a
  frame of eleven bits would drift by a bit if the bit time were rounded. Reading at the middle of the bit (as
  receivers do) leaves a margin of half a bit on both sides, which is what gives the tolerance of SC-004 (about
  ±5% over a ten-bit frame; the spec promises 2%).
- **Alternatives**: a floating-point bit time (loses exactness for long captures, and positions are 64-bit);
  re-synchronising on the edges inside the frame (as hardware UARTs do not, and which would hide a wrong baud rate).

## R3. The least samples to a bit

- **Decision**: 3. A rate with `R < 3 · B` leaves the decoder reading nothing, and one annotation says so: a point
  with an error flag at the first sample of the capture, text "The baud rate is too high for the sample rate of the
  capture". It is made at the first call, once the sample rate is known from the snapshot.
- **Rationale**: with three samples to a bit the middle sample is one sample from each bit boundary, so an edge that
  is quantised by one sample (the start edge is found only to the nearest sample) still leaves the instant inside
  the bit. With two samples the instant is on the boundary.
- **Alternatives**: 4 or more (loses rates that work: 3 samples to a bit read cleanly); no limit (reads garbage
  quietly).

## R4. The decoding as a state machine over edges

- **Decision**: the decoder reads the edges of `line` from its cursor. States: *unsynced* (the line has not been idle
  for a bit time), *idle* (synced), *frame* (reading). In *idle* an edge to the start level at `p` is a candidate
  start: the line must still be at the start level at the middle of the start bit (`p + R/(2B)`, FR-005); else the
  edge is ignored. A start is accepted only if the line has been idle for at least one bit time before `p`
  (FR-006; `idle_since` is the position of the last edge to idle, or the beginning of the capture or a gap). Once
  accepted, the bits are read at their instants with `reader.level` (O(log N) each); the frame ends at its computed
  end. If the stop bit was at the idle level the state is *idle* (a start edge at the end of the frame is allowed:
  back-to-back frames); otherwise the state is *unsynced* until the line is idle for a bit time. A frame is
  processed only when its end is inside the snapshot (`end ≤ reader.length()`): until then the cursor stays at its
  start and `final_through` is that cursor. At the end of a complete capture a frame that does not fit is shown
  incomplete.
- **Rationale**: the state is a few counters, so chunk invariance (FR-004) holds by construction: every decision
  depends on samples that are in the snapshot, and the incomplete case is decided only at the end. The cost per
  frame is constant.
- **Alternatives**: sampling every sample with a counter (O(N), forbidden by Principle VIII); a calibration pass
  for the baud rate (out of scope).

## R5. Break and idle

- **Decision**: after the bits of a frame are read, if every bit read, the stop bit included, was at the start level
  and the line is still at the start level at the end of the frame, the frame is a **break candidate**: the block of
  the break runs from `e` to the next edge to idle (`p_idle`), or to the end of the capture (grey, incomplete); no
  byte is produced; the state is *unsynced* from `p_idle` (FR-006 then needs a bit time of idle). A frame whose
  data bits are not all at the start level is not a break even if the stop bit is wrong: it is a framing error.
- **Rationale**: the common break (a line held low for longer than a frame) would otherwise be read as a run of
  `0x00` frames with framing errors; this reports it once, as the spec asks (FR-012).
- **Alternatives**: a break after a number of bit times (more settings); breaks of any length including shorter
  than a frame as framing errors (what the spec says: shorter ones are framing errors with value 0).

## R6. The lane, the marks and the text

- **Decision**: a frame is a `Part` block in the single row, from `e` to the end of the frame, drawn as a hexagon by
  the lane's `block_outline`. Colours: a byte yellow, an address frame blue, a data frame of an address mode
  yellow, a frame with a parity or framing error red, an incomplete one grey, a break red with the text "Break".
  The text is a message with the forms of 019 (`-full` key, the key, `-bare`): for a normal frame with a printable
  character `0x48 'H'`, `0x48`, `48` (keys `ann-uart-char-*`); without a printable character `0x0A`, `0x0A`, `0A`
  (`ann-uart-byte-*`); in an address mode `Address 0x05`, `0x05`, `05` (`ann-uart-address-*`) and `Data 0x41`,
  `0x41`, `41` (`ann-uart-data-*`). A framing or a parity error adds a point with a flag in the lane at the stop or
  the parity bit with its own text. Overlays on the channel of `line`: a `Dot` at `e` and an `Arrow` (a `Point` with
  the arrow shape) at every instant a bit was read.
- **Rationale**: the same visual language as the SPI lane; the shorter forms use the mechanism that exists
  (`annotation_text_fallbacks`). The character is shown only for printable ASCII (0x20 to 0x7E).
- **Alternatives**: showing the character for every value (control characters would be invisible or dangerous in
  the interface); two rows (a frame row and a mark row), rejected after 016 and 019.

## R7. The item for stacking

- **Decision**: one item kind `uart`, payload six bytes: tag (0 frame, 1 break), kind (0 byte, 1 address, 2 data), a
  flags byte (bit 0 parity error, bit 1 framing error, bit 2 incomplete, bit 3 the start of the frame was not seen
  (after a gap)), the number of data bits shown, and the value as two bytes little-endian. The item spans the frame
  (the break: its extent).
- **Rationale**: a stacked decoder needs the byte, its kind and whether to trust it; a fixed small layout is cheap
  and easy to test; the span is the frame so the watermark rules hold.
- **Alternatives**: a text payload — rejected (parsing for no reason).

## R8. The generator

- **Decision**: a pure function of the position, the seed and the sample rate. Time is cut into slots of one fixed
  length, long enough for a burst of up to three frames of the longest kind plus a break and the idle around them;
  in slot `k` a burst of one to three contiguous frames (no gap between them) begins at an offset drawn from the
  seed (at least two bit times after the slot starts, so the line is idle for a bit time before it), and the line
  is idle for the rest of the slot. The level of a sample of a frame is that of the bit
  `⌊(i − s) · B / R⌋` of the burst (exact, 128-bit), so a rate that does not divide the sample rate is exact. Frames
  carry random bytes, in an address mode about one in four is an address frame; with `errors` on, about one frame in
  `error_rate` carries one of: a wrong stop bit (the frame ends at the start level and an idle bit time follows), a
  wrong parity bit (when there is parity), or the slot holds a break (the line held at the start level for the length
  of a frame and four bits) instead of a burst. `expected` and `expected_errors` give the items and the planted errors
  for a setup, a seed, a sample rate and a length, so the round trip compares like with like.
- **Rationale**: purity makes the stream reproducible and independent of chunking; contiguous frames test the exact
  timing across frame boundaries; the slot length is fixed so `fill` is cheap and random-access.
- **Alternatives**: a stateful generator — rejected (not random-access, breaks chunked fill); whole numbers of
  samples to a bit — rejected (would not test the exact timing).

## R9. The claim learns the sample rate; channels shared by decoders

- **Decision**: `generators::composite::MakeSource` becomes `Fn(seed, sample_rate_hz)`; the three existing
  generators ignore the rate. The registry's group generator (019) is used for UART: `claims(setups)` makes one
  claim for each channel that has a UART setup (the first of the setups on it gives the settings), so two decoders
  on one channel read one signal and decoders on two channels get two.
- **Rationale**: the bit times depend on the sample rate, which only the factory knows (it is its argument); a
  claim per decoder on the same channel would be OR-ed into noise by the composite source.
- **Alternatives**: a global with the sample rate (hidden state); putting the rate into the setup (it belongs to the
  capture, not to the decoder).

## R10. Messages

- **Decision**: keys `decoder-uart-*` for the name, description, the signal, the seven options and their choices, and
  `ann-uart-*` for the annotation texts, in `resources/i18n/*/ui.ftl`; the values are formatted by the decoder and
  passed as arguments, so they are not locale dependent; the names `Address`, `Data`, `Break` and the errors are
  translated.
- **Rationale**: constitution VII; the way I2C and SPI do it. The i18n resource test formats every message with a
  fixed set of argument names, so the arguments are `value`, `second`, `third` as for SPI.
- **Alternatives**: none worth recording.

## R11. Tests and the benchmark

- **Decision**: an independent bus builder in `tests/common/uart.rs` (the frames of a list of bytes with the exact
  rational timing of its own, written separately from the decoder and the generator); recorded cases for each
  setting, malformed and truncated frames, a sender at ±2% and ±4%; the round trip over the whole grid (5 data
  sizes × 5 parities × 3 stop bits × 2 orders × 2 polarities × 3 modes = 900) with baud rates chosen by the seed
  from a set that divides the sample rate and one that does not, in at least a thousand runs; a chunk-invariance
  test over random splits; a random-signal test for panics; a stacking test with a test-only decoder; descriptor
  and setup tests; a host end-to-end test through the shell; a benchmark of frames per second with a baseline in the
  style of the SPI one.
- **Rationale**: SC-002 to SC-007; Principles III and IX.
- **Alternatives**: fewer combinations — rejected: the combinations are where the bugs of UART decoders are.

## R12. Documents

- **Decision**: `docs/decoder-api.md` gets a sentence that a claim receives the sample rate; `docs/user-guide.md` a
  section "Decoding UART"; `roadmap.md` the row 020 and UART removed from the "as needed" row.
- **Rationale**: the document is checked against the code by a test only for the version and the sections, but the
  generator paragraph must stay true.
