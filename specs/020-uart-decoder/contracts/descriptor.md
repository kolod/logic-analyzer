# Contract: the UART decoder in the decoder API

## The decoder

| Role | Required | Shown as |
|------|----------|----------|
| `line` | yes | Line |

| Option | Kind | Values | Default |
|--------|------|--------|---------|
| `baud` | integer | 1 to 100,000,000 | 9600 |
| `data_bits` | integer | 5 to 9 | 8 |
| `parity` | choice | `none`, `even`, `odd`, `mark`, `space` | `none` |
| `stop_bits` | choice | `1`, `1.5`, `2` | `1` |
| `order` | choice | `lsb`, `msb` | `lsb` |
| `invert` | boolean | | off |
| `mode` | choice | `normal`, `address_msb0`, `address_msb1` | `normal` |

Output item kind: `uart` (layout in the data model). Lane: one row of hexagonal blocks (`lane_rows: 1`,
`block_outline: Hexagon`). Overlays on the channel of `line`: a `Dot` at each start, an arrow (a `Point` with the
arrow shape) at each instant a bit is read.

No descriptor field is added: the decoder API stays at 1.3.

## Generator interface (internal to `la-decoders`)

- `generators::composite::MakeSource` is `Arc<dyn Fn(seed: u64, sample_rate_hz: u64) -> Option<Box<dyn SignalSource>>>`:
  a generator may depend on the sample rate of the capture (a UART's bit times do). The generators of the clocked-bits,
  I2C and SPI decoders ignore it.
- `generators::uart`: `Params::from_setup(setup, seed, sample_rate_hz)`, `source`, `claims(setups)` (one claim for each
  channel that has a UART setup, the first setup on it giving the settings), `claim(setup)`, `expected(setup, seed,
  sample_rate_hz, length)` and `expected_errors(...)`.
- The registry registers it with `register_group_generator`, as the SPI decoder is.

## Registration

`decoders::uart::DESCRIPTOR` and `uart::create` are registered in `Registry::builtin` together with the group
generator `generators::uart::claims`; no other crate changes.
