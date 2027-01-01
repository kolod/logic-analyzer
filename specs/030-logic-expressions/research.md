# Research: Logic expressions

Decisions taken for the plan of [spec.md](spec.md). Each says what was chosen, why, and what was set aside.

## R1. One decoder `logic` that publishes channels

**Decision**: a decoder `logic` (name "Logic expressions"), `Input::Signals`, one lane row and no annotations of its
own (the host draws the incomplete mark), no items, and **virtual channels decided by its setup**: one per output of
the applied formulas, named after the output (`logic_1.CS_LCD`). Its run reads the inputs, evaluates the formulas at
each input edge and writes the levels through `Sink::set_level` and `Sink::set_unknown`, as the expander of 027
does.

**Why**: the publishing of channels, their snapshot, their gaps, their pickers and lanes already exist (027); only the
number and the names of the channels must come from the setup instead of the descriptor.

**Alternatives**: items of a new kind read by Parallel (Parallel would need an item input, and the outputs would not be
lanes); one decoder per output (the limit of 8 instances, and twelve blocks for one board).

## R2. Formulas held in a text option (decoder API 2.2)

**Decision**: a new option kind `OptionKind::Text { max_bytes, multiline }` and value `Value::Text(String)`. The
decoder has one option `formulas` (`multiline`, at most 16 000 bytes). The setup holds only **applied** formulas,
which are always valid (R4); the text being typed lives in the shell until it is applied.

**Why**: the formulas are a property of the instance, saved with it, validated with it, and copied with it to another
tab, like every option. A text option is general (a later decoder may take a filter or a format string).

**Alternatives**: a new field of `Setup` for formulas (a second path through validation, `DECO`, tabs and copying for
one decoder); one option per formula (a fixed count, and `MAX_OPTIONS`).

## R3. Channels decided by the setup (decoder API 2.2)

**Decision**: `Descriptor::channels_of: Option<fn(&Setup) -> Vec<String>>`. When it is `Some`, it gives the names of
the channels the instance publishes, in order, and replaces `virtual_channels` everywhere the host and the framework
ask for them (validation of `ChannelRef::Virtual`, the picker, the lanes, the sink's channel count). For `logic` it
parses the applied formulas and returns the output names; at most `MAX_VIRTUAL_CHANNELS` (32).

A reader keeps `ChannelRef::Virtual { instance, channel }` with the index, as before. When the formulas of an instance
are applied, the host **remaps by name**: for every other setup, every `VLAN` lane and every bus line that names a
channel of the instance, the old index is turned into the new index of the same name (case ignored), and a channel
whose name is gone is cleared from the reader (the reader becomes incomplete), its lane removed, its bus line removed,
with one notice `notice-outputs-removed` that names the readers (FR-012). Renaming an output is a removal and an
addition.

**Why**: the index stays the key everywhere (sessions, `DECO`, `VLAN`, buses), so nothing of 027 and 028 changes its
format; the remapping happens at one place, the command that changes the names.

**Alternatives**: references by name in `ChannelRef` (a break of decoder API 2.0, of `DECO` and `VLAN`); stable slots
kept in the setup (an extra table to keep, and an output removed in the middle would leave a hole the user sees).

## R4. Applying a text option: checked by the decoder, refused with every error

**Decision**: `Descriptor::check_text: Option<fn(&Setup, option, &str) -> Vec<TextIssue>>`, where `TextIssue` is
`{ line, column, length, key, args }` (a message key of the decoder and its arguments). `SetDecoderOption` with a
`Value::Text` runs it before anything else; with issues, the command is refused with the code
`decoder.text_invalid`, `decoders.refusal` holds the issues, and the setup does not change, so the last valid formulas
and their outputs stay (FR-011). `ConfigureDecoder` and opening a session run the same check: a session whose formulas
do not pass (an edited file) keeps the record raw, as an unknown option is kept, and the instance gets no formulas.

The lane of the decoder shows no error: the applied formulas never have one. The block shows the issues of the last
refused text under the field (FR-010). FR-017 is amended accordingly: the lane shows only the incomplete mark, while an
input has no channel.

**Why**: an instance whose setup is valid is the invariant of the host; refusing keeps it, and gives FR-011 for free.

**Alternatives**: accepting the text and letting the run report errors (the setup would be invalid, the outputs would
vanish while typing, and the remapping of R3 would run on every key).

## R5. The language: a hand-written parser of a VHDL subset

**Decision**: a lexer and a recursive-descent parser in `crates/decoders/src/decoders/logic/` (no dependency), with
the grammar of [contracts/language.md](contracts/language.md):

- `assignment := name "<=" conditional ";"`, `conditional := expression { "when" expression "else" expression }`;
- the logic operators of VHDL with its rules: `not` binds tightest; a sequence of binary operators must use one
  operator, and `nand` and `nor` cannot be chained (`A nand B nand C` is refused, as in VHDL); comparisons `=` and
  `/=` bind tighter than the logic operators and do not chain;
- operands: `'0'`, `'1'`, bit strings `"0101"`, `b"0101"`, `x"8F"` (underscores allowed between digits), names,
  `name(n)`, `name(h downto l)` with `h >= l`; `to` and a slice with `h < l` are refused (clarified);
- a comparison takes a vector and a constant of the same width, or a single bit and `'0'` or `'1'`; a vector is never
  a value of an output (one bit each);
- identifiers as VHDL basic identifiers, compared ignoring case; the reserved words of VHDL-2008 are refused as names;
- comments `--` to the end of a line; line and column count characters, from 1.

The parser returns every issue it can find in one pass (it resynchronises at `;`), with their places.

**Why**: the subset is small (the roadmap's list) and its errors must be precise and translated; a generator of
parsers would add a dependency (Principle V) and give poorer messages.

**Alternatives**: a parser crate (`pest`, `nom`: dependencies, and messages not ours); full VHDL expressions
(arithmetic, functions: out of scope).

## R6. Evaluation: compiled to steps over three-valued bits

**Decision**: each formula compiles to a short program of steps over a stack of three-valued bits (`0`, `1`,
unknown), with the outputs above it as inputs. A comparison of a slice with a constant is one step that reads the
bits of the slice. The rules of FR-015 of the spec: `and` with a known `0` is `0`, `or` with a known `1` is `1`, `xor`
with an unknown is unknown, a comparison is the `and` of its bit comparisons, and `when` with an unknown condition is
unknown unless both branches give the same known value.

The run walks the merged edges of every input line (as Parallel without a strobe, 029 R6), keeps the level of each
input line, and at each position where some line changed evaluates the formulas that depend on a changed line, in
order; an output whose value changed gets `set_level` or `set_unknown` at that position. A gap of the capture makes
every output that reads a line in the gap unknown from its start, and evaluates again after it.

**Cost**: per position, the steps of the formulas that depend on what changed; 16 formulas of ten steps over 16 lines
are a few hundred steps per edge at worst. SC-004 is measured by a bench `decode_logic`.

**Measured** (`cargo bench -p la-decoders --bench decode_logic`, Windows, 2027-01-01): 16 formulas over 16 lines
that hold 2 to 40 samples, 6.1 M edges, against I2C on a capture of as many edges. Two runs gave 162 and 157 ms per
million edges for `logic` and 223 and 192 ms for I2C: a ratio of 0.73 and 0.82, within the 2 of SC-004. The
baseline holds 156 924 µs per million edges.

**Why**: walking the edges keeps the output edges on the input edges (FR-014) and the cost bounded by edges, not
samples.

**Alternatives**: evaluating every sample (cost by samples, 1000 times more on a slow bus); bit-parallel evaluation of
64 samples at a time (faster on dense signals, but output edges would have to be found again).

## R7. Inputs: roles of the form `{name}.{line}`, filled by names (decoder API 2.2)

**Decision**: `Descriptor::free_inputs: Option<FreeInputs { max_lines }>`. A decoder with free inputs accepts any
role `{name}.{line}` where `name` is a name the decoder accepts (for `logic`, a VHDL identifier of at most 16 bytes)
and `line` is 0 to 31, the lines of one input numbered from 0 without a gap; at most `max_lines` (96, the limit of
channels read) in all. An input of one line is `E.0`; a formula reads it as `E`, or as `E(0)`.

The inputs are what the formulas name and what has channels: when formulas are applied, the host (R8) adds the inputs
they name that have no channel yet and fills them by name. An input no formula names keeps its channels until the
user removes it (FR-003a). The width of an input is the number of its lines that have channels, or, for one with
none, the width the formulas use (the highest index + 1, or 1).

Renaming an input in the block renames its roles and rewrites the names in the formulas (by the token places the
parser gives), and applies them in one command (`RenameDecoderInput`).

**Why**: roles are strings in `Setup::channels` already, saved in `DECO` and checked by validation; a role scheme for
free inputs needs no new field and keeps one path for channels.

**Alternatives**: inputs as a list in the setup (a new field, a new `DECO` block); inputs only by the names the
channels show, without roles (clarified out: the user must be able to change them).

## R8. Filling inputs by names: the matching of 029

**Decision**: the host fills a new input with the rules of `la-host::recognise` (029 R4): an input used with an index
or a slice (`A(3)`) is filled as a bus with prefix `A` (a run `A0`, `A1` …, or a bus of 028 named `A`); one used as a
bit (`E`) takes the one channel named `E`. The channels are marked in `Setup::filled`. An input that matches none,
or two, stays with no channel and the instance is incomplete until it has one (FR-003a). Hand choices leave `filled`
as in 029.

**Why**: the same rules the user already knows from Parallel, and the same mark.

## R9. The generator: random levels on the free inputs

**Decision**: `generators::logic` claims every physical channel of its inputs that **no earlier claim takes**: the
registry runs it after every other generator, and the composite gives it only the channels left. On those it makes a
random walk from the instance seed: each line holds for a random number of samples (16 to 4096) and toggles. A
virtual input or a constant is not driven. The round trip is the outputs against an independent evaluation of the
formulas on the generated inputs (FR-021). 031 extends it to choose the inputs a select must have (clarified).

**Why**: Principle XI asks for a generator; random levels on the free lines make the outputs change, and the lines a
Parallel generator drives keep their cycles.

## R10. The shell: a text editor in the block, Apply, Ctrl+Enter, leaving the field

**Decision**: in the block of a `logic` instance, an iced `text_editor` of the draft, a button **Apply**, and under
them the issues of the last refusal (`line:column  message`) and the inputs, each with its pickers (one per line,
as a bus role) and a rename field and a bin. `text_editor::key_binding` turns Ctrl+Enter into the apply message.
Leaving the field: iced 0.14 has no blur event for the editor, so the shell applies when the editor was focused and a
mouse press lands outside it or another widget takes the focus (a check in `update`, `T-check` in tasks). The block
says "changes not applied" while the draft differs from the setup.

*As built (T027)*: a thin widget around the editor sees each mouse press before the editor does; when the press is
outside the editor and an operation finds the editor focused, it sends "left the field". Escape in the editor drops
the focus and sends it too. A changed draft is then applied, an unchanged one is not sent again. Another widget can
take the focus only by a mouse press (Tab does nothing in the editor, and the shell moves the focus by program only
to fields it opens itself), so these two cases cover leaving the field.

New outputs are shown as lanes when the host accepts the formulas (FR-017a): the host adds a lane for each name
that the instance did not publish before. The lanes of the other outputs are left as they are, so one the user hid
stays hidden (its `VLAN` entry keeps it, remapped by R3); no new state is needed.

**Alternatives**: a single-line field per formula (the formulas are lines of one text in VHDL, and users paste them);
applying while typing (clarified out).

## R11. Versions and formats

**Decision**:
- decoder API **2.2** (minor): `OptionKind::Text`, `Value::Text`, `Descriptor::channels_of`, `check_text`,
  `free_inputs`, `TextIssue`;
- host API **5.3** (minor): `SetDecoderOption` with a text and its refusal, `RenameDecoderInput`, `RemoveDecoderInput`,
  the remapping of R3 and `notice-outputs-removed`, the lanes of R10 (no change to `VLAN`);
- `DECO` **5**: a value tag 3 for `Text` (a string of at most 16 000 bytes); written only when a record has a text
  value, else 4 or 3 as today, so older builds open files without Logic expressions. An older build that opens a
  version 5 section keeps it untouched, as for any newer version.

## R12. Limits

32 outputs (`MAX_VIRTUAL_CHANNELS`), output and input names of at most 16 bytes (`MAX_VIRTUAL_NAME_LEN`), 96 input
lines (`MAX_CHANNELS_READ`), 32 lines in one input, 16 000 bytes of formulas, 200 issues reported at most (the rest
counted). The decoder is one instance and one level of depth (FR-020).

## R13. Output names must not clash

An output name may not be an input name of the same instance, nor a reserved word. It may equal a channel name of the
capture: the picker shows virtual channels with their instance (`logic_1.CS`), so they can be told apart. The spec's
edge case is amended: a clash is refused only within the instance.

**Why**: refusing every channel name of the capture would make the formula depend on how other channels are named,
and the outputs of two instances could not share a name either; the identifiers are already unique.

## R14. Tests

- the lexer and parser: every rule of the grammar, every issue with its place, resynchronisation, the limits;
- the evaluation: every operator in three-valued logic, comparisons, `when`, outputs used by later ones, against a
  reference interpreter written separately in the tests (SC-001), on 100 000-sample captures with gaps and virtual
  inputs not known;
- the host: applying, refusing, the remapping of readers, lanes and bus lines, the notice, filling inputs by names,
  renaming an input, `DECO` 5 round trips and hostile text values;
- the generator: free lines only, the same seed, the round trip;
- `iced_test`: Apply, Ctrl+Enter, the issues shown, the draft mark;
- a bench `decode_logic` for SC-004.
