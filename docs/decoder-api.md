# Decoder API

Version: 2.2

This is the authoritative description of the contract between the decoder framework (`la-decoders`)
and a decoder (constitution Principle IX). Its constant `la_decoders::DECODER_API_VERSION` and the
version line above must agree (a test checks it, together with the sections named below). The design
that led here is `specs/007-decoder-framework-annotations/contracts/decoder-api.md`; this document
replaces it as the source of truth.

The API is defined by this project: it is **not** compatible with, and does not depend on, PulseView,
sigrok or Logic 2 decoders. It is independent of any user interface toolkit. Decoders are built into
the application (version 1.0 adds no loading of decoders from files).

## Rules

1. **A decoder is untrusted-quality code.** The framework contains every way it can fail (an error, a
   panic, no response, too much memory, too many or invalid annotations) and none of them can affect
   the capture, another decoder or the unsaved-data protection.
2. **A decoder is read-only.** It sees the capture only through the reader it is handed and cannot
   write to it.
3. **A decoder is a resumable state machine.** It is called with one chunk after another and keeps its
   own state between calls; it never blocks waiting for data and never loops without returning.
4. **A decoder is deterministic.** The same setup and the same chunks give the same output, whatever
   the chunking (a test checks this for the built-in decoders).
5. **Documentation is English;** user-visible text is a message key (localized) or literal text from
   outside (shown as it is, sanitized and length-limited).

## What a decoder provides

A **descriptor** (`descriptor::Descriptor`, static data) and a way to create the state of one pass.

```text
Descriptor { id, version, name, description, signals, options, input, outputs, generator,
             lane_rows, needs_one_of, block_outline, buses, virtual_channels, presets, preset_option }
create(setup: &Setup) -> Box<dyn Run>      // the setup was validated by the framework
```

`run::Run` is the state of one pass:

```text
process(&mut self, chunk: &Chunk, reader: &SignalReader, sink: &mut Sink) -> Result<(), DecodeError>
finish(&mut self, end: End, reader: &SignalReader, sink: &mut Sink) -> Result<(), DecodeError>
```

- `process` is called for successive chunks `[start, end)` of positions with `start` equal to the
  previous `end`. A chunk is bounded in edges (at most 65,536) and in span so that one call takes
  milliseconds.
- `finish` is called once, when the pass ends: `End::Complete` when the capture is closed and all of it
  was processed, `End::Cut` when the pass was cancelled or stopped by a limit. A decoder uses it to
  flush a pending construct (a sample decoder ends an incomplete byte).
- A growing capture is just more chunks later: `finish` is called only at the real end.
- `final_through` (optional, version 1.1) tells the framework how far the decoder's output is final:

  ```text
  final_through(&self) -> Option<u64>      // default None: the end of the last chunk
  ```

  A decoder that holds work back (it waits for something that arrives later in the capture, or is
  catching up on a part it has already been given) returns the position it has actually processed. The
  framework reports `min(end of the chunk, final_through)` as the coverage of the results, never lets
  the coverage go back, and uses it as the watermark of a stack, so a decoder above never receives an
  item behind a watermark that passed it. A decoder drains what it holds in `finish`, which has the same
  deadline as a chunk, so holding work back is bounded by the time one call may take.

### Descriptor

| Field | Rules |
|-------|-------|
| `id` | ASCII lowercase letters, digits, `.` and `_`, at most 48 characters, unique in the registry |
| `version` | `u16`, starts at 1, raised on **any** change of the decoder's interface (signals, buses, options and their meaning, item kinds read or written, virtual channels) or of its results for the same input (2.0); the test `version_guard` fails when they change and the version does not |
| `name`, `description` | static message keys |
| `signals` | at most 16 `Signal { role, label, required, may_share, names }`; roles are identifiers, unique; `names` (2.1) see "Names and presets" |
| `options` | at most 24 (16 before 2.1) `OptionSpec { id, label, kind }`; `Choice` (non-empty list, default one of them), `Integer` (`min`, `max`, `default` inside), `Boolean`, `Text` (2.2: `max_bytes` 1 to 65 536, `multiline`; see "Texts, channels and inputs from the setup") |
| `input` | `Input::Signals` (reads channels), `Input::Items(kind)` (reads the output of another instance; has no signals) or `Input::ItemRoles { kind, roles }` (1.4: reads the output of up to four instances, one for each named role `InputRole { role, label }`; has no signals; see "Decoders that read several decoders") |
| `outputs` | the item kinds it produces |
| `generator` | whether a generator exists for it |
| `lane_rows` | the rows of spans and marks of its lane, 1 to 3 (1.2); 3 packs its annotations as before, 2 is for a decoder that draws blocks of the two bands |
| `block_outline` | how the blocks of its lane are outlined (1.3): `Rectangle` (the default, as the I2C lane) or `Hexagon` (a point at each end, for the values of a bus) |
| `needs_one_of` | roles of which at least one must be assigned in a complete setup (1.3); empty for a decoder with no such rule; each role exists and is not `required`, none is repeated |
| `buses` | the buses it reads (2.0), `Bus { prefix, label, min, max, names }`; see "Buses" |
| `virtual_channels` | the channels it publishes (2.0), at most 32 `VirtualChannel { name }`; see "Publishing virtual channels" |
| `presets`, `preset_option` | its presets and the option that selects one (2.1); see "Names and presets" |
| `dynamic` | `None`, or what the decoder decides from its setup (2.2): `Dynamic { check_text, channels_of, free_inputs, inputs_of, rename_input }`; see "Texts, channels and inputs from the setup" |

`Descriptor::validate` checks all of this; registering an invalid descriptor is refused and logged.
Since 2.0 it also checks that a virtual channel name is ASCII letters and digits, starts with a letter, is at most
16 bytes and is unique; that a bus prefix is ASCII letters, starts with a letter, is at most 8 bytes and is unique
among the buses, and that no signal role is named `{prefix}{digits}` of a bus; that `1 <= max <= 32` and
`min <= max`; that a decoder that reads items declares no buses; and that the single roles and the bus maxima
together are at most 96.

### Channel references (2.0)

```text
enum ChannelRef {
    Physical(u8),                                   // a channel of the capture, by index
    Constant(bool),                                 // the constant levels 0 (false) and 1 (true)
    Virtual { instance: InstanceId, channel: u8 },  // a channel another instance publishes
}
```

`Setup::channels` maps each assigned role to a `ChannelRef` (it was a channel number in 1.x). A decoder does not
need to know which kind of channel a role reads: it reads every kind through the `SignalReader`. It needs the
`ChannelRef` only to target an overlay at the channel of a role.

### Buses (2.0)

A bus is a group of ordinary roles `{prefix}0` to `{prefix}{max - 1}` (`d0`, `d1`, ...), declared once with
`Bus { prefix, label, min, max }`. The lines are entries of `Setup::channels` like any role; they are assigned from
the first with no gap, the length of the bus is the number assigned, and a complete setup has at least `min`. The
reader gives a bus as one input (see below), and the host offers one picker per line plus one for the next.

### Names and presets (2.1)

A role may declare the channel names it recognises: `Signal::names` (`RD`, `OE`) and `Bus::names`, the prefixes of
the lines (`D` for `D0`, `D1` …). Each name is upper-case ASCII letters and digits, at most 8 bytes, not repeated in
its role. **The host** matches them against the names of the channels when the decoder is added and when a preset is
chosen, and assigns the channel that matches alone; **a decoder never reads names while decoding**. The host
compares names with their case ignored, and takes off the marks of an active-low line first (a leading `/`, `#`,
`~`, or `n` before a capital letter; a trailing `#`, `_n`, `_N` or `'`) and any `/` inside (`R/W` is `RW`). When a
role is filled from a name with such a mark and the decoder has a `Choice` option `{role}_level` with the value
`low`, the host sets that option to `low`. A bus takes the one run of channels `{name}{n}` with numbers next to each
other, lowest first, as its lines from `{prefix}0` on, or the one bus of the capture (028) shown with that name; a
bus name that ends in a number (`P4`) starts the run at that number. No match, or two, leave the role empty.

A **preset** is `Preset { id, label, options, names }`: the `(option, value)` pairs it sets and, per role (a signal
role or a bus prefix), the names it looks for before the role's own. `Descriptor::preset_option` names the `Choice`
option that selects one; its choices are `none` (the default) and the preset ids, exactly. Choosing a preset sets
its options, clears the roles that a preset or a name filled, and fills the empty roles again; a role the user
assigned stays. `presets` is empty and `preset_option` is `None` for a decoder without presets; at most 16 presets.
`Descriptor::validate` checks all of this.

### Texts, channels and inputs from the setup (2.2)

A decoder whose interface depends on what the user writes (the Logic expressions decoder,
[decoders/logic.md](decoders/logic.md)) declares `dynamic: Some(&Dynamic { check_text, channels_of, free_inputs, inputs_of })`;
each part is `None` when it does not need it.

- **Text options.** `OptionKind::Text { max_bytes, multiline }` holds a `Value::Text`, empty by default: at most
  `max_bytes` bytes, and no character that the sanitising of names removes (control, bidirectional and invisible
  characters), except line feeds and tabs when `multiline`. A text that breaks this is refused with
  `decoder.invalid_setup`. `DECO` saves it from version 5, at most 16 000 bytes.
- **`check_text(setup, option, text, when) -> Vec<TextIssue>`** finds the problems of a text: each
  `TextIssue { line, column, length, key, args }` has its place (line and column from 1, in characters, at least
  one character long) and a message key of the decoder with its arguments. A text with an issue is refused with
  `decoder.text_invalid` and the setup is unchanged, so **a setup a decoder runs with never holds a text with
  issues**. A saved text the decoder refuses is kept in the raw record and counted as a skipped option. `when` is
  `TextCheck::Applied` when the host applies the text (or rewrites it, renaming an input): every issue, those of the
  channels included (an index beyond the lines an input has). It is `TextCheck::Kept` when the setup changes
  otherwise (a channel, a session read back, setup validation): a text applied before stays, and what the channels
  do not give yet is to be chosen, so the lines of one channel at a time can be picked.
- **`channels_of(setup) -> Vec<String>`** gives the channels the instance publishes, in order, in place of
  `virtual_channels` (which is then empty): `Descriptor::published(setup)` is what the framework, the host and the
  readers use for both kinds. A reader keeps `ChannelRef::Virtual { instance, channel }` by index; when a new text
  changes the list, the host maps every reference, lane and bus line to the channel of the same name, and clears the
  ones whose name is gone. The names follow the rules of `virtual_channels`.
- **`free_inputs: Some(FreeInputs { max_lines, accepts })`** replaces signals and buses (a decoder with free
  inputs declares neither): roles `{name}.{line}` for every `name` that `accepts(name)`, `line` 0 to 31 in decimal
  without leading zeros. The lines of one name are assigned from 0 with no gap, and there are at most `max_lines`
  (at most 96) in all; a gap or one line too many is refused with `decoder.bus_size`. The reader gives a free input
  as a bus with the prefix `{name}.` (`bus_len("cs.")`, `line_level("cs.", 0, p)`, `Levels::line_around`). An
  edge of a free line has an empty `Edge::role` and the index of the line among the free lines as `Edge::line`;
  `SignalReader::free_line(index)` gives its name and line, `free_lines()` their number (by name, then line). A
  role is an identifier, so a decoder that ignores the case of names accepts them in lower case.
- **`inputs_of(setup) -> Vec<NamedInput>`** lists the free inputs the setup uses, in order of first use:
  `NamedInput { name, lines, indexed }`, the name as the roles write it, the lines it needs (at least 1) and whether
  it is used with an index or a slice. The host fills the new ones by the names of the channels with the rules of
  presets and names: one used as one bit takes the one channel of its name (`E`), one that is `indexed` takes the one
  run `{name}0`, `{name}1`, … or the one bus of that name with at least `lines` lines (`A0` to `A15`, or a bus `A`).
  `Descriptor::inputs_of(setup)` is empty for a decoder without it. A complete setup has a channel on every line
  the inputs need.
- **`rename_input(text, from, to) -> String`** gives the text with every use of the free input `from` written
  `to` (names as the user writes them, case ignored; comments and constants untouched). The host renames the roles
  of the input and rewrites each text with it in one command; the new name is refused with `decoder.input_in_use`
  when another input or an output has it.

### Chunk

`Chunk { start, end, capture_length, gaps }`: the range of positions to process, the length of the
capture at the snapshot, and the gaps (lost samples) that intersect the range, sorted. A decoder must
not assume that a gap does not exist; it treats positions inside a gap as "no data" and must not guess
across it. A decoder with `Input::Items(kind)` receives `ItemChunk { items, covered }` instead of
edges: the items of that kind whose `end` lies in the chunk, in order, and the position up to which the
source has finished (the watermark).

### SignalReader (read-only access to the assigned channels)

```text
edges(start, end) -> iterator of Edge { position, role, line, rising }   // merged over the assigned roles, by position
edges_of(roles, start, end) -> the same, for the single roles named only (2.1)
level(role, position) -> Level                                    // High, Low or Missing; O(log N)
role_assigned(role) -> bool
length() -> u64
bus_len(prefix) -> u8                                             // 2.0: the lines assigned, from {prefix}0
line_level(prefix, line, position) -> Level                       // 2.0: level("{prefix}{line}", position)
levels() -> Levels                                                // 2.1: levels read with a cursor per role
free_line(index) -> Option<(name, line)>                          // 2.2: the free line of an edge with an empty role
free_lines() -> usize                                             // 2.2: the number of free lines
not_known_in(start, end) -> Vec<Gap>                              // 2.2: the not-known ranges of virtual channels read
```

A channel of another instance can be not known before its first state or for a while (an output that reads a gap
or a line not known yet); a level becomes known or not known at the bounds of these ranges with no edge there, so a
decoder that keeps the levels reads them again at each bound of `not_known_in`, as it does at the bounds of a gap.

**`Levels`** (2.1) reads the same levels as `level` and `line_level` with one cursor per role: a read at a
position at or after the last read of that role skips the transitions in between instead of searching, so a
decoder that samples many lines at increasing positions (Parallel samples every line of its buses at each strobe)
pays a few nanoseconds per read instead of a search. A read before the last one, of a virtual channel, or in a
capture with gaps searches as `level` does; the result is always the same.

```text
levels.level(role, position) -> Level
levels.line_level(prefix, line, position) -> Level
levels.line_around(prefix, line, edge) -> (Level, Level)          // just before the edge and at it: one read
levels.assigned(role) -> bool
levels.reader() -> &SignalReader
```

**Every kind of channel** (2.0) is read with the same calls:

| Call | Recorded | Virtual | Constant |
|---|---|---|---|
| `level(role, p)` | as in 1.x | `Missing` in a gap, in a not-known range, or at or beyond the source's watermark | the constant level; `Missing` at or beyond the capture length |
| `edges(start, end)` | as in 1.x | its transitions, merged by position | none |

`Edge::line` is 0 for a single role. For a bus line, `Edge::role` is the bus prefix and `line` its number, so a
decoder sees a bus as one input; simultaneous edges come in the order of the signals and buses of the descriptor,
then in line order.

An edge is the change between `position - 1` and `position`; it belongs to exactly one range of any
partition of the positions (position 0 has none). Simultaneous edges come in the order of the roles of
the descriptor. The reader reads the capture's snapshot of the moment the chunk was cut: positions at or
beyond its length, positions inside a gap and unassigned roles return `Missing`. It cannot be used to
change anything.

### Chunks of a decoder that reads virtual channels (2.0)

A chunk never extends beyond `min(capture length, the watermark of every source instance)`, so a decoder may treat
every level inside `[chunk.start, chunk.end)` as final, as for recorded channels. The pass ends `Complete` only when
the capture is closed and every source ended whole. If a source was cut, failed or was stopped by a limit, the pass
ends `Cut` at its watermark, and the results are incomplete with the reason `decoder.source_incomplete`.

### Sink (what a decoder writes)

```text
annotate(Annotation) -> Result<(), Limit>     // what is drawn
emit(Item)           -> Result<(), Limit>     // what a decoder above it in a stack reads
```

The shapes `Dot`, `Arrow`, `Bar`, `Flag` and `Cross` are drawn as marks or bars and packed into the free
rows of the lane. Two shapes are for ranges only (1.2): `Part` is a solid block of the **upper** band of the
lane and `Whole` a solid block of the **lower** band; they are not packed, a `Part` is always in the first
row and a `Whole` in the second (or the last when the lane has one row), whatever the columns of the blocks
before them (a decoder keeps the blocks of a band from overlapping; a block narrower than a pixel is a mark
that the interface does not draw). A message text may come in two forms: the key ending in `-long` is shown when
it fits in the block and the same message without that ending, which takes the same arguments, when only that
does. A key ending in `-full` has two shorter forms, the key without that ending and that key with `-bare`; a key
ending in `-max` (2.1) has three, `-full` in its place, then none, then `-bare`. The interface shows the longest form
that fits. The interface fills a block with the colour of its style, whatever the
error flag says (the flag makes the outline heavier and is counted), and draws its text only when all of it
fits.

An **annotation** has a kind (`Range { start, end }` with `start <= end`, `Point { at }` or
`Edge { at, rising }`), a target (`Lane` or an overlay on `Channel(c)`, where `c` is a `ChannelRef` since 2.0: an
overlay on a virtual channel is drawn on its lane when it is shown, one on a constant is accepted and never drawn,
and one on a channel the setup does not read is refused), a style (an optional colour 0 to 7
and a shape), a text (`Message { key, args }` with at most 4 arguments of at most 256 bytes, or `Literal` of at
most 256 bytes) and an error flag. A mark on a signal (an overlay) is drawn centred in the lane of its
channel; the arrow of an edge is always in the colour of that signal, and any other mark is too unless
the decoder names a colour, so a decoder need not know about the colours the user chose. An **item** has a kind the decoder declared, a span, a payload (an
integer, at most 264 bytes of bytes or text) and an error flag; the `end` of items never decreases.

Everything written is sanitized (control, bidirectional and invisible characters removed) and validated
against the capture (positions inside it, ordered ranges, an existing channel, a style from the fixed
sets, the limits above). An invalid record is **dropped and counted** (reported once per pass as
`decoder.invalid_output`), never stored, and is not an error of the decoder. The sink also enforces the
annotation count and memory budgets: past a budget `annotate` and `emit` return `Err(Limit)` and the
decoder must return at once (`Limit` converts into a `DecodeError` with `?`).

### Publishing virtual channels (2.0)

A decoder that declares `virtual_channels` writes their levels with

```text
set_level(channel, position, high) -> Result<(), Limit>
set_unknown(channel, position)     -> Result<(), Limit>
```

1. Every channel starts *not known* at position 0.
2. `position` never goes back, per channel, and lies in `[chunk.start, chunk.end]`. A write that breaks this is
   refused and counted (`Refusal::OutOfOrder`, `Refusal::OutOfChunk`), never stored, and the decoder carries on.
3. `set_level` with the current level is not a transition and stores nothing. After `set_unknown` the next
   `set_level` always stores.
4. **A transition lies at the position of an edge of a real channel that caused it**: the edge of an input channel,
   or an edge an item of the source reports (such as the I2C acknowledge edge). This is not checked at run time;
   every decoder that publishes channels proves it with a test.
5. The levels before the coverage of the pass (`final_through`) are final and are published to readers after each
   chunk.
6. Transitions are charged to the instance's memory budget and count towards the results limit like annotations;
   past the limit `Limit` is returned, as for `annotate`.
7. `channel` is an index into `virtual_channels` (into `channels_of(setup)` for a decoder that has it, 2.2); an
   index out of range is refused and counted.

A decoder that reads items may publish channels too (the I2C port expander does,
[decoders/pcf8574.md](decoders/pcf8574.md)). It learns of the gaps of the capture from `ItemChunk::gaps`: the gaps
that start in the chunk, sorted, each given once. It makes its channels not known from the start of a gap, because
the levels after a gap are not known until an item shows them again.

### Errors a decoder returns

`DecodeError` is a value with a short technical detail for the log (never shown to the user and never
containing signal data). The framework turns it into `decoder.failed`. A decoder reports a *problem in
the signal* (a framing error, a missing acknowledge) as an **error annotation**, not as a `DecodeError`:
only a decoder that cannot continue returns an error.

## What the framework guarantees a decoder

- `process` is called with increasing, contiguous chunks from position 0, each within the chunk bounds,
  never concurrently for one instance, always on a worker that may be abandoned if a call exceeds its
  deadline (then the instance is dropped and nothing more is read from it).
- The `level` and `edges` answers are consistent with the snapshot of the chunk.
- A stack gives an upper decoder only items that passed validation and that the lower decoder declared.
- What is stored before a failure, a cancel or a limit is kept and marked incomplete.
- The coverage of the results is the end of the last chunk, or less if the decoder says so with
  `final_through`; it never exceeds a chunk and never decreases.

## What a decoder must not do

- Block, sleep, spawn threads, perform I/O, read the clock or random sources (determinism), or keep a
  reference to the reader or the sink between calls.
- Allocate without bound: its state must be small (bounded by its options); the stored output is the
  framework's, counted and limited.
- Panic on any input. (If it does, the panic is caught and reported, but a decoder that panics is a bug
  that is fixed, not a way to signal errors.)

## Descriptor and message keys

A descriptor refers to texts by **static message keys** (string literals in the decoder's source), which
is what lets the localization parity check find them: `decoder-<id>-name`, `decoder-<id>-description`,
`decoder-<id>-signal-<role>`, `decoder-<id>-option-<option>`, `decoder-<id>-choice-<option>-<value>`, and
the standard annotation texts `ann-<id>-<kind>` with their arguments documented next to the key in the
English resource. Every key exists in all six languages.

## Generators

A decoder that can be used with the virtual device provides a generator (constitution Principle XI):

```text
generator(setup: &Setup, seed: u64, sample_rate_hz: u64) -> Box<dyn SignalSource>   // the device crate's trait
expected(setup: &Setup, seed: u64, length: u64) -> Vec<Item>                        // what a correct decode must yield
```

- `SignalSource::fill` is a deterministic function of the position for any chunking (the existing
  contract of the virtual device).
- `expected` returns the items (content) the generator produced up to `length`, which is what the
  round-trip test compares with the decoder's output. Planted errors are part of the expected result.
- A generator encodes at its own level; version 1.0 ships the single-level case and fixes the trait for
  the stacked one.

The I2C decoder (`decoders::i2c`, [decoders/i2c.md](decoders/i2c.md)) is the reference for a decoder
that uses `final_through`, items, overlays and a generator with planted errors.

Implemented as `generators::clocked_bits` (`source(setup, seed)`, `expected(setup, seed, length)`,
`expected_errors(setup, seed, length)` and `claim(setup)`) and combined with the random signals of the
device by `generators::composite::CompositeFactory`; the host builds the factory from the instances when
a capture starts on a simulated device. The generator options of an instance are kept in
`Setup::generator` (`errors`: 0 or 1, `error_rate`: about one byte in this many is cut short). The keys
`errors` and `error_rate` are the ones the application edits for every decoder that has a generator:
a generator reads them with the meaning "plant errors" and "about one unit of its own content in this
many", and ignores any other key it does not know.

A claim is made by a function of the capture seed and of the **sample rate** of the capture
(`MakeSource`: `Fn(seed, sample_rate_hz) -> Option<Box<dyn SignalSource>>`): a generator for a protocol
whose timing is in hertz, such as a UART, needs the rate to lay its bits out, and returns `None` when the
rate cannot show the signal (a baud rate too high for it). A generator that does not need the rate ignores
it. `generators::uart` is the reference: its signal is a pure function of the position, the seed and the
rate.

A generator that drives only what no other takes is registered with `Registry::register_last_generator`
(`MakeLastClaim`: `fn(&Setup, taken: u32) -> Option<Claim>`, 2.2): it runs after every other generator, for each
setup of its decoder, and is given the channels claimed so far. `generators::logic` is the one: random walks on the
physical lines of the free inputs that no other claim takes (a line holds for 16 to 4096 samples, then toggles), so
a Parallel instance on the same lines keeps its own signal; a virtual input or a constant is not driven. Its
round trip compares the outputs with an independent evaluation of the formulas on the generated levels, since a
formula has no invalid output to plant.

## Decoders that read several decoders (1.4)

A decoder with `Input::ItemRoles { kind, roles }` reads the items of kind `kind` of one instance for each of its
roles (the Modbus RTU decoder reads the UART decoder of the master as `tx` and that of the slave as `rx`). Each
role is optional and at least one must be given for a setup to be complete.

- **The setup** keeps them in `Setup::inputs` (role to instance); `Setup::below()` lists the instances an
  instance reads, whatever its input, and the stack rules (a chain is at most four deep along its longest branch,
  no cycle, a decoder that others read is removed only after asking) use it. `source` stays `Capture` and unused.
  The same instance may be given for two roles; the host then passes it once, and the decoder sees one input.
- **The merged input** (`stack::ItemInput`): the streams are merged by `(end, start, role index)`; an item is
  given only when its end is at or below the lowest watermark of the streams that are still going (a stream that
  has ended and been read to the end holds no one back). `process_items` gets an `ItemChunk` with the items,
  `from` (the index of the role of each item, all 0 for one input), the watermark `covered` and the
  `sample_rate_hz` of the capture. A decoder that holds work back says so in `final_through`, which is honoured
  for items as it is for signals.
- **The section `DECO`** is written as version 1 unless an instance has inputs; then a record has flag bit 1 and
  an inputs block, and the payload is version 2. A version 1 reader sees version 2 as newer.
- **The generator** of such a decoder is registered with `Registry::register_stacked_generator`: it is given the
  setup and all the setups, and its claim takes the place of the claims of the generators of the instances it
  reads where they cover the same channels.
  The frames are drawn with the renderer of the generator below: UART's `generators::uart::Framer` for Modbus, and
  since 2.0 I2C's `generators::i2c::I2cFramer`, which draws a `Transaction` (an address, its direction and data
  bytes, each acknowledged or not) for the port expander.
- **Items** may now carry a payload of up to 264 bytes, and a message argument may be up to 256 bytes (a list of
  values; the lane shows the longest form of a text that fits its block).

## Registering a decoder

Registering a descriptor (and its `create` and generator) in the registry (`registry::Registry`) is all
that is needed for it to appear in the list of decoders, its configuration dialog, its lane and its saved
setup: the application builds all of them from the descriptor. Registration validates the descriptor and
refuses an invalid one or a repeated id. A setup (`setup::Setup`) is validated as a whole against the
descriptor, the capture and the other instances: unknown decoder, channels that do not exist or are
missing or shared, options of the wrong type or range, a source that does not exist, does not produce
what the decoder reads, closes a cycle or makes a chain deeper than 4, and the limit of 8 instances. The
error code names the cause (`decoder.invalid_setup` names the setting; `decoder.stack_cycle`,
`decoder.stack_incompatible`, `decoder.stack_too_deep`, `decoder.too_many_instances`). Since 2.0, a
`Physical` channel at or beyond the channel count is refused with `decoder.invalid_setup`, a `Virtual`
channel of an instance that does not exist or that it does not declare with
`decoder.virtual_channel_unknown`, a reference that makes an instance read itself, directly or through others,
with `decoder.stack_cycle`, a bus with fewer than `min` lines, more than `max` or a gap with
`decoder.bus_size`, and a dependency tree (item sources and virtual channels together) deeper than 4 with
`decoder.stack_too_deep`.

## Results, lanes and overlays

The results of an instance are an annotation store with a time index (`store::Store`, readable through
immutable snapshots): window, rank (how many start before a position, and how many of those are errors)
and neighbour queries. The interface draws from a **plan** (`lanes::plan`) built per frame: spans (ranges
at least one column wide), marks (exact position) and dense cells (a count and an error count for what
shares a column or found no room), in at most `lane_rows` (up to 3) rows for a lane and 1 for the overlay of a channel plus
one row of dense cells. Every annotation intersecting the window is represented exactly once, in the
column it starts in; an error is never hidden in a dense cell without the error count; the cost does not
depend on how many annotations the store holds.

## Versioning

`DECODER_API_VERSION` is `2.2`. 2.2 (spec 030) adds text options (`OptionKind::Text`, `Value::Text`), the checks
of a text (`check_text`, `TextCheck`, `TextIssue`, `decoder.text_invalid`), the channels published by the setup
(`channels_of`, `Descriptor::published`) and free inputs (`free_inputs`, `inputs_of`, `rename_input`,
`decoder.input_in_use`, `SignalReader::free_line`, `SignalReader::not_known_in`) in the
descriptor field `dynamic`; a decoder of 2.1 declares `dynamic: None` and behaves as before. 2.1 (spec 029) adds the names a role recognises (`Signal::names`, `Bus::names`),
presets (`Descriptor::presets`, `Descriptor::preset_option`) and up to 24 options; a decoder of 2.0 declares empty
lists and `None` and behaves as before. 2.0 (spec 027) changes the meaning of two parts, so every built-in decoder was
updated with it: a channel assignment is a `ChannelRef` instead of a channel number, and an overlay targets a
`ChannelRef`. It adds constants, buses (`Descriptor::buses`, `bus_len`, `line_level`, `Edge::line`), virtual
channels (`Descriptor::virtual_channels`, `Sink::set_level`, `Sink::set_unknown`, `ItemChunk::gaps`) and chunks
limited by their sources. There is no adapter for 1.x decoders: all of them are built in. Before it (1.1 added the optional `final_through`; 1.2 added the shapes `Part` and `Whole` and the descriptor field `lane_rows`; 1.3 added the descriptor fields `needs_one_of` and `block_outline`; 1.4 added `Input::ItemRoles`, several item inputs of one decoder). Adding an optional capability that existing decoders can ignore is a
minor version; changing the meaning of a call, a chunk guarantee or a limit is a major version and
requires every built-in decoder to be updated in the same merge. Each decoder has its own `version`
(the descriptor field), raised on any change of its interface or of its results for the same input; saved
results of another version are not used, the decoder runs again (`docs/host-api.md`, `DANN`).
