# Contract: decoder API 2.2, host API 5.3 and `DECO` 5

## Decoder API 2.2 (`docs/decoder-api.md`)

Additive: a decoder of 2.1 gets `dynamic: None`, and its behaviour is unchanged. The four hooks below live in one
descriptor field, `Descriptor::dynamic: Option<&'static Dynamic>`,
`Dynamic { check_text, channels_of, free_inputs, inputs_of, rename_input }` (each part `Option`), so that every existing
descriptor gains one line; `Descriptor::check_text`, `published`, `free_inputs` and `inputs_of` are the methods that
read it.

- `OptionKind::Text { max_bytes: u32, multiline: bool }` and `Value::Text(String)`. A text value is sanitised like a
  name (no control characters except LF and TAB when `multiline`) and at most `max_bytes` bytes. The default is
  empty.
- `Dynamic::check_text: Option<fn(&Setup, &str, &str, TextCheck) -> Vec<TextIssue>>` (setup, option id, text,
  when): `TextIssue { line: u32, column: u32, length: u32, key: &'static str, args: Vec<(&'static str, String)> }`.
  Called by the host with `TextCheck::Applied` when a text is applied or rewritten (every issue, an index beyond the
  channels of an input included), and by setup validation with `TextCheck::Kept` (the lines the channels do not give
  yet are to be chosen); a setup whose text has issues is not valid.
- `Dynamic::channels_of: Option<fn(&Setup) -> Vec<String>>`: the channels the instance publishes, in order, each
  a valid virtual channel name, at most `MAX_VIRTUAL_CHANNELS`. When set, `virtual_channels` must be empty, and every
  use of the published channels (validation of `ChannelRef::Virtual`, `Sink::set_virtual_channels`, the host's
  pickers and lanes) takes the names from `Descriptor::published(setup)`.
- `Dynamic::free_inputs: Option<FreeInputs { max_lines: u8, accepts: fn(&str) -> bool }>`: roles `{name}.{line}`,
  where `name` is accepted by the decoder and `line` is 0 to 31, the lines of one name from 0 without a gap; at most
  `max_lines` roles. A role is an identifier (lower case), so `logic` accepts names in lower case. The reader sees
  them as buses with the prefix `{name}.`; an edge of a free line has an empty `Edge::role` and the index of the line
  among the free lines as `Edge::line` (`SignalReader::free_line(index)` gives its name and line).
- `SignalReader::not_known_in(start, end) -> Vec<Gap>`: the not-known ranges of the channels of other instances
  the roles read; a level becomes known or not known at their bounds with no edge, so the pass of `logic` reads its
  lines again there, as at the bounds of a gap.
- `Dynamic::inputs_of: Option<fn(&Setup) -> Vec<NamedInput>>`: the free inputs the setup uses, in order of first
  use, `NamedInput { name, lines, indexed }` (the name as the roles write it, the lines it needs, whether it is used
  with an index or a slice). The host fills the new ones by names with it (research R8); `Descriptor::inputs_of`
  reads it.
- `Dynamic::rename_input: Option<fn(&str, &str, &str) -> String>` (text, from, to): the text with every use of the
  input `from` written `to`, by the token places of the lexer; `Descriptor::rename_input` reads it, `None` for a
  decoder without it.
- The registry checks: `channels_of` with an empty `virtual_channels`; `free_inputs` with no `signals` and no `buses`.

## Host API 5.3 (`docs/host-api.md`)

Additive:

| Command or field | Change |
|---|---|
| `SetDecoderOption` with `Value::Text` | checked by `check_text`; refused with `decoder.text_invalid`, the issues in `DecoderRefusal::issues` |
| `DecoderRefusal::issues` | new: `Vec<TextIssueView { line, column, length, text }>`, the message localised |
| `Shell::free_inputs(id)` | new: `Vec<FreeInputView { name, lines }>`, the free inputs the texts name and the channel of each line, for the block of the instance |
| `RenameDecoderInput { id, from, to }` | new, for a decoder with free inputs |
| `RemoveDecoderInput { id, name }` | new; refused with `decoder.input_in_use` while the text names it |
| channels by name | after a change of `channels_of`: readers, `VLAN` lanes and bus lines remapped by name; the removed ones cleared, one notice `notice-outputs-removed` |
| `CatalogueEntry::options` | text options with their limits |
| `InstanceView::channels` | the published names, from `channels_of` or the descriptor |
| lanes of new outputs | after a change of `channels_of`, a lane for each name that was not published before; the lanes of the others are kept as they are, hidden ones included |

New codes: `decoder.text_invalid`, `decoder.input_in_use`.

## `DECO` version 5

As version 4, except:

- an option value tag 3: `Text`, a string of 0 to 16 000 bytes, validated against the option's `Text` kind;
- **Writer**: version 5 when a record has a text value, else as before (4 or 3). The output stays canonical.
- **Reader**: reads 3, 4 and 5; version 5 with no record that needs it is `Invalid`. A version above 5 is
  `Rejection::Newer`. A text that `check_text` refuses keeps the record raw (`decoder.options_skipped`), as an option
  the reader does not know.
