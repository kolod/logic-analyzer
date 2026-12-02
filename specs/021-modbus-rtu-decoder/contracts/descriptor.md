# Contract: the Modbus RTU decoder in the decoder API

## The decoder

| | |
|---|---|
| id | `modbus` |
| input | `ItemRoles { kind: "uart", roles: ["tx", "rx"] }` |
| outputs | `["modbus"]` |
| signals | none |
| lane | `lane_rows: 1`, `block_outline: Hexagon` |
| generator | yes (stacked) |

| Option | Kind | Values | Default |
|--------|------|--------|---------|
| `silence_us` | integer | 0 to 1,000,000 | 0 (automatic) |
| `check` | boolean | | on |
| `registers` | choice | `hex`, `dec` | `hex` |

Output item kind: `modbus` (layout in the data model). Nothing is drawn on a channel.

## Framework changes (decoder API 1.4, additive)

- `descriptor::Input::ItemRoles { kind, roles }`. Descriptor validation: `kind` an identifier; one to four roles,
  identifiers, unique. Decoders with `Input::Signals` or `Input::Items(kind)` are unchanged.
- `setup::Setup::inputs: BTreeMap<String, InstanceId>` and `Setup::below()`. Validation errors name the setting:
  `inputs.<role>: unknown input`, `...: the instance does not exist`, codes `decoder.stack_incompatible`,
  `decoder.stack_cycle`, `decoder.stack_too_deep`; a complete setup without an input is `decoder.invalid_setup`
  `inputs.tx: an input is required for at least one of the roles`.
- `stack::ItemInput` (merge), `input::ItemChunk { items, from, covered, sample_rate_hz }`; `Run::process_items` is
  unchanged in shape; a decoder with one input sees `from` all zero.
- `run::JobSpec::inputs: Vec<(u8, ItemStream)>` replaces `input: Option<ItemStream>`.
- `persist::deco`: payload version 2, flag bit 1 of a record = an inputs block follows the flags byte; version 1 is
  still read and is still written when no record has the bit.
- `registry::Registry::register_stacked_generator(id, make)`; `claims` drops the claims of other generators that cover
  a channel the stacked claim covers.
- `generators::uart::Framer` public.
- Host: `Command::SetDecoderInput { id, role, source }`; the catalogue entry lists the roles; removal and restart rules
  use `below()`/`dependants`.

## Registration

`decoders::modbus::DESCRIPTOR` and `modbus::create` are registered in `Registry::builtin` with the stacked generator
`generators::modbus::claim`.
