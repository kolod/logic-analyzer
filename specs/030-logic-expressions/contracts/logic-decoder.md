# Contract: the Logic expressions decoder and its generator

## Descriptor

| Field | Value |
|---|---|
| `id` | `logic` |
| `version` | 1 |
| `name` / `description` | `decoder-logic-name` ("Logic expressions") / `decoder-logic-description` |
| `input` | `Input::Signals` |
| `signals`, `buses` | none |
| `free_inputs` | `Some(FreeInputs { max_lines: 96, accepts })`: roles `{name}.{line}`, the name in lower case, `line` 0 to 31 |
| `options` | `formulas`: `Text { max_bytes: 16_000, multiline: true }`, default empty |
| `channels_of` | the output names of the formulas, in order |
| `check_text` | the issues of [language.md](language.md), for the option `formulas` |
| `outputs` | none (no items) |
| `generator` | true |
| `lane_rows` | 1 |
| `virtual_channels` | none (replaced by `channels_of`) |

## Run

- The setup is valid and complete: every input the formulas name has every line it needs.
- The pass walks the merged edges of every input line. At each position where a line changed, it evaluates, in order,
  the formulas that depend on a changed line or on an output that changed at that position, and writes each output
  whose value changed: `set_level(output, position, level)` or `set_unknown(output, position)`.
- At position 0 every output gets its first value, `U` where an input is not known.
- A gap of an input line: every output that depends on it is `U` from the start of the gap; at its end the formulas
  are evaluated again.
- No annotation, no item. The levels are final up to the end of each chunk (the output of a position depends only on
  the levels at that position).

## Host behaviour (host API 5.3)

| Action | Effect |
|---|---|
| `SetDecoderOption { option: "formulas", value: Text }` | `check_text`; issues → refused with `decoder.text_invalid` and the issues in `decoders.refusal.issues`; else applied: new inputs added and filled by names (029 R4) and marked in `filled`, channels remapped by name in every reader, lane and bus, removed outputs cleared from readers with `notice-outputs-removed`, new outputs shown as lanes unless hidden before |
| `RenameDecoderInput { id, from, to }` | renames the roles `{from}.{n}` to `{to}.{n}` and the names in the formulas (by their places), as one change; refused like a text with issues |
| `RemoveDecoderInput { id, name }` | clears the roles of the input; refused with `decoder.input_in_use` while a formula names it |
| `SetDecoderChannel { role: "a.3" … }`, `FillBus { prefix: "a." … }`, `AssignBus` | as for any bus role: `{name}.` is the prefix, the name in lower case |

## Generator

- Claims the physical channels of its inputs that no other claim takes; registered after every other generator.
- On each claimed line, a random walk from `instance_seed(seed, instance)`: the line holds for 16 to 4096 samples,
  drawn uniformly, then toggles; the first level is drawn too.
- Options: none (no errors to plant: a formula has no invalid output).
- Round trip: the outputs decoded equal an independent evaluation of the formulas on the generated input levels, at
  every sample.
- 031 extends it to pick the inputs a select needs.
