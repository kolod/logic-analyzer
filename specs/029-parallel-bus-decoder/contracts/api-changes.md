# Contract: decoder API 2.1, host API 5.2 and `DECO` 4

## Decoder API 2.1 (`docs/decoder-api.md`)

Additive: a decoder of 2.0 gets empty lists and `None`, and its behaviour is unchanged.

- `Signal::names`, `Bus::names`: the channel names a role recognises (research R4). The host matches them; a decoder
  never reads names while decoding.
- `Preset { id, label, options, names }` and `Descriptor::presets`, `Descriptor::preset_option` (research R3).
- `MAX_OPTIONS` rises from 16 to 24 (research R15).
- Convention: an option `{role}_level` with a choice `low` is set to `low` when the role is filled from an active-low
  name.
- The registry refuses at start-up a descriptor that breaks the rules of [data-model.md](../data-model.md).

## Host API 5.2 (`docs/host-api.md`)

Additive:

| Command or field | Change |
|---|---|
| `AddDecoder` | fills the empty roles by their names; the roles filled are in `Setup::filled` |
| `SetDecoderOption` | on the descriptor's `preset_option`: applies the preset (its options, then clears and refills the filled roles) |
| `SetDecoderChannel`, `AssignBus`, pick mode, the fill buttons | the role leaves `Setup::filled` |
| `Setup::filled` | new field: the roles filled by a preset or a name |
| `ChannelChoice::recognised` | now set: the channel of a role in `filled` |

## `DECO` version 4

As version 3 ([027 contract](../../027-virtual-channels/contracts/deco-section-3.md)), except:

- `flags` bit 2: a filled block follows the channels block; bits 3..7 must be 0;
- up to 24 options in a record (16 in version 3);
- the filled block:

```text
filled_count  varint   1..=channel_count
repeat filled_count times, ascending:
    role      string   a role of the record's channels block
```

Validation: each role appears in the channels block, roles are unique and ascending, the count is not 0 when bit 2
is set.

- **Writer**: writes version 4 when a record has a filled role or more than 16 options, else version 3. The output stays canonical.
- **Reader**: reads 3 and 4; a version-3 record has no filled role. Version 4 with no record that needs it is
  `Invalid` ("no record needs version 4"), so what is read writes back the same. A version above 4 is `Rejection::Newer`, as before.
- An unknown decoder's record is kept raw, as in 3.
