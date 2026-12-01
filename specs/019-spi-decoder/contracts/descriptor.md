# Contract: the SPI decoder in the decoder API

## Descriptor field added (decoder API 1.3)

```text
Descriptor.needs_one_of: &'static [&'static str]
```

Roles of which at least one must be assigned a channel. Empty for a decoder that has no such rule (every
decoder before this one).

- `Descriptor::validate` refuses a descriptor whose `needs_one_of` names a role that does not exist or one
  that is `required` (a required role is always assigned, so the rule would be empty), or that repeats a
  role.
- `Setup::validate` refuses a complete setup in which none of the roles is assigned, with the error code
  `decoder.invalid_setup` and the setting `channels.<first role>`; `Setup::validate_partial` does not refuse
  it.
- `docs/decoder-api.md` gets version 1.3 and a row for the field; the version in the document and
  `DECODER_API_VERSION` agree (test `decoder_api_doc`). Adding the field is a minor version: a decoder that
  says `&[]` behaves as before.

## The decoder

| Role | Required | Shown as |
|------|----------|----------|
| `mosi` | no (one of `mosi`, `miso` needed) | MOSI |
| `miso` | no | MISO |
| `clk` | yes | Clock |
| `enable` | yes | Enable |

| Option | Kind | Values | Default |
|--------|------|--------|---------|
| `order` | choice | `msb`, `lsb` | `msb` |
| `bits` | integer | 1 to 64 | 8 |
| `cpol` | choice | `0`, `1` | `0` |
| `cpha` | choice | `0`, `1` | `0` |
| `enable_active` | choice | `low`, `high` | `low` |

Output item kind: `spi` (layout in the data model). Lane: two rows. Overlays: `Edge` on `clk` at each reading
edge, `Dot` on `enable` at the start and the end of each frame.

## Registration

`decoders::spi::DESCRIPTOR`, `spi::create` and the generator claim `generators::spi::claim` are registered in
`Registry::builtin`; no other crate changes.
