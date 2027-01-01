# Data model: Logic expressions

The types this feature adds or changes, and their rules. The decisions behind them are in [research.md](research.md).

## Decoder API 2.2 (`la-decoders`)

| Type | Fields | Rules |
|---|---|---|
| `OptionKind::Text` | `max_bytes: u32`, `multiline: bool` | `max_bytes` 1 to 65 536 |
| `Value::Text` | `String` | at most `max_bytes` bytes; no control character except LF and TAB when `multiline` |
| `TextIssue` | `line`, `column`, `length: u32`; `key: &'static str`; `args: Vec<(&'static str, String)>` | `line`, `column` and `length` at least 1; `key` a message of the decoder |
| `FreeInputs` | `max_lines: u8`; `accepts: fn(&str) -> bool` | `max_lines` at most `MAX_CHANNELS_READ` |
| `Descriptor::dynamic` | `Option<&'static Dynamic>` | `None` for every decoder of 2.1 |
| `Dynamic::check_text` | `Option<fn(&Setup, &str, &str, TextCheck) -> Vec<TextIssue>>` | required when the decoder has a `Text` option whose value it must check; `TextCheck::Applied` or `Kept` |
| `Dynamic::channels_of` | `Option<fn(&Setup) -> Vec<String>>` | when `Some`, `virtual_channels` is empty; each name valid, at most 32 |
| `Dynamic::free_inputs` | `Option<FreeInputs>` | when `Some`, no `signals` and no `buses` |
| `Dynamic::inputs_of` | `Option<fn(&Setup) -> Vec<NamedInput>>` | the free inputs the setup uses, in order of first use; `NamedInput { name, lines, indexed }` |
| `Dynamic::rename_input` | `Option<fn(&str, &str, &str) -> String>` | the text with every use of an input renamed (text, from, to) |

A role of a free input is `{name}.{line}`: `accepts(name)`, `line` 0 to 31, the lines of one name from 0 with no gap.
The name is in lower case, since a role is an identifier.

An *issue* (`TextIssue`) is what the spec calls an error of a formula: the type the decoder returns and the host
shows.

## The decoder `logic`

| Entity | Fields | Rules |
|---|---|---|
| `Program` | `outputs: Vec<Output>`, `inputs: Vec<InputUse>` | built from the text by the parser; at most 32 outputs |
| `Output` | `name: String`, `steps: Vec<Step>`, `depends: LineSet`, `place: (line, column)` | `name` unique (case ignored), not an input |
| `InputUse` | `name: String`, `width: u8`, `place` | `width` = highest index + 1 used, or 1 for a bit |
| `Step` | `Bit(Tri)`, `Line(input, line)`, `Output(index)`, `Not`, `And`, `Or`, `Xor`, `Compare { input, high, low, value, equal }`, `When` | an `Output(i)` only for `i` lower than the output's own index |
| `Tri` | `Zero`, `One`, `Unknown` | the tables of [contracts/language.md](contracts/language.md) |
| `Issue` | as `TextIssue` | at most 200, then one `logic-error-more` |

## Run state

| Field | Meaning |
|---|---|
| `levels: Vec<Tri>` | the level of each input line now |
| `values: Vec<Tri>` | the value of each output now |
| `dependants: Vec<Vec<usize>>` | for each input line, the outputs that read it (directly or through an output above) |

## Host API 5.3 (`la-host`)

| Type | Fields | Rules |
|---|---|---|
| `DecoderRefusal::issues` | `Vec<TextIssueView>` | empty except for `decoder.text_invalid` |
| `TextIssueView` | `line`, `column`, `length: u32`; `text: String` | `text` the localised message |
| `Command::RenameDecoderInput` | `id`, `from`, `to: String` | `to` a valid name not used by another input or output |
| `Command::RemoveDecoderInput` | `id`, `name: String` | the formulas must not name it |
| `InstanceView::channels` | `Vec<String>` | the published names |

## `DECO` 5

Version 4 with the option value tag 3 (`Text`, a string of 0 to 16 000 bytes). Written only when a record holds a text
value. Details in [contracts/api-changes.md](contracts/api-changes.md).

## State changes when the formulas are applied

```text
draft text ──Apply──▶ check_text ──issues──▶ refused; setup and outputs unchanged; issues shown
                          │
                          └─ none ──▶ setup.options.formulas = text
                                      inputs named and new ─▶ filled by names (filled)
                                      channels_of old → new ─▶ readers, lanes, bus lines remapped by name
                                                               names gone ─▶ cleared, notice
                                                               names new  ─▶ lane shown
                                      the pass starts again; the readers after it
```
