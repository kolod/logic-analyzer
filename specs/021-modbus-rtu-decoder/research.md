# Research: Modbus RTU Decoder and Generator

## R1. Two inputs in the descriptor

- **Decision**: a new variant `Input::ItemRoles { kind: &'static str, roles: &'static [&'static str] }` next to
  `Input::Signals` and `Input::Items(kind)`. The Modbus descriptor has `roles: ["tx", "rx"]`, `kind: "uart"`, no
  signals, `outputs: ["modbus"]`. For this variant at least one role must be assigned for a setup to be complete (the
  rule `needs_one_of` has for signals); roles are identifiers, unique, one to four. The decoder API version becomes
  1.4 (additive).
- **Rationale**: `Input` is already how a descriptor says what a decoder reads; the existing code matches on it in a
  few places, so a new variant is found by the compiler. `Input::Items(kind)` keeps its meaning and its single
  `source`, so every existing decoder and test is unchanged (SC-006).
- **Alternatives**: `Input::Items` plus a `second_source` field (a one-off that does not generalise); an `inputs:
  &[InputSpec]` field on `Descriptor` replacing `input` (touches every descriptor literal and test for no gain).

## R2. Where a setup keeps the inputs

- **Decision**: `Setup::inputs: BTreeMap<String, InstanceId>` (role → instance). For an `ItemRoles` decoder `source`
  stays `Source::Capture` and is not used; for the others `inputs` is empty. A helper `Setup::below() -> Vec<InstanceId>`
  returns the instances it reads (the `source` instance, or the `inputs` values, deduplicated, in role order) and
  replaces every `Source::Instance(..)` test that asks "does this read instance X" (stack order, dependants, height
  above, removal guard, host restart, session usability).
- **Validation** (`Setup::validate`): for `ItemRoles`: every key of `inputs` is a role of the descriptor
  (`inputs.<role>: unknown input`); the instance exists and its decoder `outputs` contains `kind`
  (`stack_incompatible`); it is not the instance itself or a cycle (`stack_cycle`); the chain, counted along the
  longest branch, is at most 4 (`stack_too_deep`); a complete setup has at least one input
  (`inputs.tx: an input is required for at least one of the roles`); `source` must be `Capture` (`stack_incompatible`
  otherwise). The same instance for two roles is allowed and read once (R5).
- **Rationale**: one map, one helper; the depth rule keeps its meaning (a chain, not a tree: the longest branch).
- **Alternatives**: a `Source::Instances(Vec)` variant (breaks the persisted `source` number and every match);
  storing roles in `channels` (a channel number is not an instance id; validation would be wrong in both).

## R3. The merged input

- **Decision**: `stack::ItemInput` owns up to four `(role index, ItemStream, cursor, pending items)`. `read(max)`
  returns `InputRead { items, from, covered, ended }`: `from[i]` is the role index of `items[i]`. Items of the streams
  are merged by `(end, start, role index)`; an item is released when its end is at or below the **merged watermark**,
  the minimum over the streams of their watermark, where a stream that has ended counts as unbounded; when all streams
  have ended every item is released. `ended` is `Some(complete)` when all streams ended (`complete` = all complete).
  With one stream it behaves exactly as `ItemStream::read` does now, and `run_item_pass` takes an `ItemInput`.
  `ItemChunk` gains `from: Vec<u8>` (parallel to `items`, all 0 for one input) and `sample_rate_hz: u64` (from the
  snapshot the pass already has).
- **Rationale**: the decoder gets one ordered sequence whatever the number of inputs, and the result cannot depend on
  the order in which the lower passes happen to deliver (SC-005); the single-input path is the same code with one
  stream, tested against the old results.
- **Alternatives**: two separate `process_items` calls per input (the decoder would have to merge and to guess the
  watermark itself, in every future decoder); a global sort of the whole stream (not resumable).

## R4. Persisting the inputs

- **Decision**: the `DECO` section payload version 2 differs from 1 only in that a record may have **flag bit 1**
  set in its flags byte; then a block follows the flags byte: a count (1 to 4) and, for each, the role (identifier)
  and the instance id plus one, each referring to an earlier record, roles in ascending order. The writer writes
  version 1 when no record has the bit, so files that do not use item roles are byte-identical to before; version 2
  otherwise. The reader accepts 1 and 2; a version above 2 is `Rejection::Newer` as now. The chain-depth check follows
  every input. A version 1 reader meeting version 2 says "newer" and drops the section, as the contract already says
  for newer versions.
- **Rationale**: no change for existing files; the raw-record rule (unknown decoders are kept as bytes) still holds
  because the new bytes live inside the record.
- **Alternatives**: writing every file as version 2 (needless incompatibility with the previous release); encoding the
  inputs as options (they are not options: they name instances and must follow removal and cycle rules).

## R5. Running a pass with several inputs (host)

- **Decision**: `JobSpec` carries `inputs: Vec<(u8, ItemStream)>` instead of `input: Option<ItemStream>` (empty =
  reads signals). `start_pass` waits until every assigned input has a stream (the instances below started), as it
  waits for one now; the instances stacked on an instance are found with `dependants`/`below`. If two roles name the
  same instance one stream is passed and the decoder is told there is a single input (`inputs` has one entry), so no
  message is shown twice. `restart_decoders` starts the instances whose descriptor reads signals (until now: those with
  `Source::Capture`; an `ItemRoles` decoder has `Source::Capture` but reads items).
- **Rationale**: the existing start/wait/queue logic is reused; only "what is below me" becomes a list.
- **Alternatives**: a second worker per input feeding a channel (more threads and ordering problems for no benefit).

## R6. The command and the panel

- **Decision**: `Command::SetDecoderInput { id, role: String, source: Option<InstanceId> }` sets or clears one input
  (validated like `StackDecoder`, same refusals shown the same way); `StackDecoder` stays for the single-source
  decoders. The catalogue entry gets `inputs: Vec<InputRole { role, label }>` (empty for the others) and the panel shows
  one chooser per role (label from `decoder-<id>-input-<role>`: "Master line (TX decoder)", "Slave line (RX
  decoder)"), each listing "—" and the UART instances that would validate. A decoder with no complete input shows
  the "needs an input" line in place of "needs channels".
- **Rationale**: the same pattern as the channel choosers and the source chooser; one command with the role.
- **Alternatives**: one chooser with a pair of values (not how the panel works anywhere).

## R7. Cutting a message: the silence

- **Decision**: per input a *builder* collects the frames (UART items of `tag` frame) of the message in progress. A new
  frame starts a new message when its start is at least `silence` samples after the end of the last frame of the
  builder. `silence` is, per input: the option `silence_us` when it is not 0 (a number of microseconds converted with the
  sample rate, rounded up); else automatic: `char` = the span of the first frame of the builder (a frame is a character
  of the line: start, data, parity and stop bits), and `silence = 3.5 · char` when `char` is at least 573 µs (about
  19200 baud and below), else `1750 µs` (the protocol's fixed value above 19200 baud). `3.5 · char` is `(7 · char)/2`
  in integers. The builder is closed (the message finished) when a frame comes after a silence, when a UART break or
  an incomplete UART item ends it (R9), when the watermark passes `last_end + silence + char` (the extra `char` is
  because a frame that began just before the watermark has not been delivered yet), or at the end of the pass.
- **Rationale**: items carry spans, not the baud rate; the span of a frame is the time of a character, which is what
  the protocol measures its 3.5 characters in. The 1.75 ms rule is the serial-line specification's.
- **Alternatives**: asking the user for the baud rate again (a second source of truth that could differ from the UART
  decoder's); reading the options of the UART decoder (the decoder API gives a decoder no access to others' setups).

## R8. The option `silence_us`

- **Decision**: options: `silence_us` (integer, 0 to 1,000,000; default 0 = automatic; labelled "Silence between
  messages (µs, 0 = automatic)"), `check` (boolean; true; "Verify the check value"), `registers` (choice `hex`,
  `dec`; `hex`; "Register display"). The lane has one row, outline `Hexagon`, a generator, no signals.
- **Rationale**: the three settings of FR-003; 0 as "automatic" avoids an optional-number kind the descriptor does not
  have.

## R9. What the UART items mean to the decoder

- **Decision**: from a UART item of tag frame the decoder takes the byte `value` (it requires `bits == 8`; a frame of
  another width is a damaged byte of kind `NOT_BYTES` and the first one is reported once), the flags (parity and framing
  error → the message gets `LINE_ERROR` and names which; incomplete → `INCOMPLETE`), and the span. A UART break item or
  an incomplete frame closes the builder (the message so far is finished, `LINE_ERROR` for a break, `INCOMPLETE` for an
  incomplete frame) and the next frame starts a new message. The sample-rate-independent rules need nothing else.
- **Rationale**: it is all the UART item (feature 020) offers, and all the protocol needs.

## R10. Request, response and pairing

- **Decision**: with two inputs the role gives the direction (`tx` = request, `rx` = response). With one input
  (after the dedup of R5) a message is a response when a request is open (not a broadcast, no answer yet, and the new
  message begins before the request's wait is over), the slave is equal and the function is equal or equal with the top
  bit set; otherwise it is a request. A response whose slave or function does not fit the open request, or that arrives
  with no request open (two inputs only), is a response with `MISMATCH`; a request that arrives while another is open
  closes the open one as unanswered. A request is **unanswered** when the next message (of any input) starts without
  being its response, when the watermark passes `request_end + 1 s` of capture time, or at the end of the pass; a
  broadcast (slave 0) request is never open. The "no answer" mark is a point on the lane at `request_end + silence`,
  and an item of tag *unanswered*, emitted when it is decided.
- **Rationale**: the protocol is strictly master-driven, one request outstanding; one second is the usual master
  response timeout and only decides when the *mark* appears, not any message, so a long wait costs nothing.

## R11. Order of the results

- **Decision**: finished messages go to a `pending` queue ordered by `(end, start, input)`; the queue is released into
  the pairing stage when every open builder's start is at or after the message's end (so nothing earlier can still
  finish), or at the end of the pass. The pairing stage runs in that order, so request/response logic never depends on
  which input delivered first (SC-005). Annotations and items are written in that order, so item ends never go
  backwards, as the sink requires. `final_through` is the smaller of the watermark and the start of the oldest open
  builder or pending message.
- **Rationale**: one place orders everything; the sink's rules hold by construction.

## R12. Reading the data

- **Decision**: a table of functions in `functions.rs`: for 1, 2, 3, 4, 5, 6, 15, 16, 22, 23 and 43 (MEI type 14, read
  device identification) a `reading(direction, data, registers) -> Reading { key, args }` that returns the message key
  of the function and direction and up to three numeric arguments (all pre-formatted numbers, locale independent), and
  `None` when the data does not fit the layout (then the block shows the function name and the bytes, no error is
  invented by the table; a length that the function fixes and the data breaks gives the flag `BAD_LAYOUT`, shown as a
  warning mark). The exception codes 1, 2, 3, 4, 5, 6, 8, 10, 11 have names; any other code shows its number. A function
  not in the table is shown as `Function 0xNN` and its bytes.
- **Rationale**: the words belong in the resource files (translated), the numbers do not; one key per function and
  direction keeps each sentence translatable as a whole (word order differs by language).
- **Alternatives**: composing sentences from translated fragments (wrong in Japanese and German).

## R13. Texts and forms

- **Decision**: the three-form mechanism of feature 019 (`-full`, the key, `-bare`) is used: the long text is
  `17: Read Holding Registers, 10 from 100`, the middle `Read Holding Registers`, the short `17 · F03`. Arguments are
  `value` (the slave, decimal), `second` and `third` (numbers or short lists, formatted by the decoder). The spec's
  FR-010 says three forms for this reason.
- **Rationale**: the host and the i18n tests know three forms and named arguments; a fourth would be a framework change
  for nothing the user needs.

## R14. The generator above the UART generators

- **Decision**: `Registry::register_stacked_generator(id, fn(&Setup, &[Setup]) -> Option<Claim>)`: for each setup of
  the decoder, called with all setups. The claim covers the channels of the UART instances the setup reads (their
  `line` channels), and the registry removes from the result every claim of another generator that covers any of those
  channels. The Modbus claim's source is made from the UART settings of the two inputs, the Modbus options, the seed and
  the sample rate.
- **Content**: time is cut into **slots** of one fixed length (long enough for the longest conversation the generator
  makes, 16 registers or 128 coils, at the slowest of the two lines). In slot `k` hashes of the seed and `k` choose: the
  slave (1 to 247), the function (1, 2, 3, 4, 5, 6, 15, 16 and, less often, 22, 23, 43), the address and quantity, the
  values, whether the answer is an exception, and a pause. The request is rendered on the TX line starting a few bit
  times into the slot; the answer on the RX line (or the same line with one input) starts `silence + pause` after
  the request ends, with `silence` the protocol's for that line's settings. Frames are rendered by the UART renderer
  (R15), contiguous inside a message.
- **Planted errors** (generator options `errors`, `error_rate` as for the others): about one conversation in
  `error_rate` has one of: the CRC of the request or the answer flipped by one bit; the answer cut short (its last 1 to
  3 bytes dropped, choosing a cut whose CRC does not match by accident); no answer; an exception answer (not an error
  of the line, shown in the exception colour). `expected_errors` lists each with its place.
- **Rationale**: the same shape as the UART generator (pure function of position, seed, rate), so the signal does not
  depend on how it is asked for; the slot length is the only global quantity.

## R15. Rendering UART frames of chosen bytes

- **Decision**: `generators::uart` makes public a `Framer { settings, rate }` with `frame_samples(value) -> frame
  length`, `level(value, offset_in_samples) -> bool` (what `logical` does for one frame at a half-bit offset), exact in
  the same 128-bit way, and the existing slot generator is rewritten on top of it without changing its output (the UART
  tests, which compare against an independent builder, prove that).
- **Rationale**: one definition of what a frame looks like on the line, used by both generators; the Modbus generator
  cannot disagree with the UART decoder it feeds.

## R16. CRC

- **Decision**: CRC-16/MODBUS (polynomial 0xA001 reflected, initial 0xFFFF), bitwise (a table of 256 entries is a
  constant array computed at compile time); sent low byte first. Tested with the published example frames
  (`11 03 00 6B 00 03 76 87` and its answer `11 03 06 AE 41 56 52 43 40 49 AD`).

## R17. Items out

- **Decision**: kind `modbus`; payload `Bytes`: `[tag, direction, flags lo, flags hi, slave, function, data...]`
  (layout in the data model), at most 6 + 252 bytes; tag 1 is a message (span = first to last byte), tag 2 an
  unanswered request (zero span at the place of the mark). The sink's item rules apply.
