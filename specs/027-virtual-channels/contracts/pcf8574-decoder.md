# Contract: the I2C port expander decoder and its generator

## Descriptor

| Field | Value |
|---|---|
| `id` | `pcf8574` |
| `version` | 1 |
| `name` / `description` | `decoder-pcf8574-name` ("I2C port expander") / `decoder-pcf8574-description` |
| `input` | `Input::Items("i2c")` |
| `signals`, `buses` | none |
| `virtual_channels` | `P0`, `P1`, … `P7` |
| `outputs` | none (it publishes levels, not items) |
| `generator` | true (stacked); `false` until the generator below lands (T068) |
| `lane_rows` | 1 |
| `block_outline` | `Hexagon` |

Options:

| Id | Kind | Values | Default |
|---|---|---|---|
| `chip` | choice | `pcf8574` (label "PCF8574 (0x20–0x27)"), `pcf8574a` (label "PCF8574A (0x38–0x3F)") | `pcf8574` |
| `address` | integer | 0..=7, the pins A2 A1 A0; the panel shows the full address | 0 |

The address it answers is `0x20 + address` for `pcf8574` and `0x38 + address` for `pcf8574a`. 10-bit addresses are
never its own.

## Behaviour over the I2C items (contract of 008)

| Event | Effect |
|---|---|
| start / repeated start | disarm |
| address item, 7-bit, equal to its own, ACK | arm with the direction of the item |
| address item, other address or NAK | disarm |
| data byte, armed for write, ACK | new state = the byte, effective at `item.end − 1` (the SCL rising edge of the acknowledge bit) |
| data byte, armed for write, NAK | error mark `ann-pcf8574-nak-long` over the byte, no change, disarm |
| data byte, armed for read | state read back = the byte, effective at `end − 1` of the item before it in the transaction (the address item or the previous data byte): the SCL rising edge of the acknowledge clock pulse at which the port was sampled |
| stop | disarm |
| capture gap (from the chunk's `gaps`) | every pin becomes not known from the start of the gap until the next state |

The state is written to `P0`..`P7` (bit *n* = `Pn`) with `set_level`. The sink drops levels that do not change, so a
repeated state gives no transition. Before the first state every pin is not known (the sink's initial state).

**Checked against the datasheets** (T031, research R9): the outputs are valid at most `t_pv` = 4 µs after the
LOW-to-HIGH transition of SCL in the acknowledge clock pulse of the written byte, and a read samples the port at the
acknowledge clock pulse before the byte (`t_ps` set-up 0 µs, `t_ph` hold 4 µs). Both edges are ends of I2C items, so
the decoder reads items only and has no `scl` role.

## Lane

| Block | Text (long → short) | Style |
|---|---|---|
| write state | `0xA5 · 1010 0101` → `0xA5` → `A5` | colour 4 |
| read state | `read 0xA5 · 1010 0101` → `R A5` | colour 2 |
| NAK | `not acknowledged` → `NAK` | error (colour 0) |

A write block spans from the byte's `start` to its `end`. The text is localized, and the bits are written P7 to P0,
left to right.

## Generator (stacked on the I2C generator)

- **Registration**: `Registry::register_stacked_generator("pcf8574", generators::pcf8574::claim)`. It claims the SCL
  and SDA channels of the I2C instance below, and that instance's own claim gives way, as Modbus does with UART.
- **Frames**: the timing of `generators::i2c`, with a fixed frame length. The I2C frame drawing is exposed as
  `I2cFramer`, which draws a given transaction.
- **Frame `k`**, from `mix(seed, k)`:
  - when `k % 8 == 7`, a read of one byte;
  - otherwise a write of one byte, the previous state with 1 to 8 bits flipped.
- **Options**:
  - `errors` (0/1) and `error_rate` (as the I2C generator): a planted error is a write to another address or a write
    whose byte is not acknowledged;
  - `startup` is inherited from the I2C generator options.
- **`expected(setup, seed, length) -> Vec<(u64, u8, Kind)>`**: the states, their positions (by the rule above) and
  whether each was written or read.
- **Round trip (SC-007)**: for each seed of a set of 1 000 and each chip/address, generate, decode with I2C and the
  expander, and compare `P0..P7` with `expected`. The comparison covers the positions and levels of every transition
  and the not-known range before the first state.

## Messages (English source; translated into de, fr, es, ja, uk)

`decoder-pcf8574-name`, `decoder-pcf8574-description`, `decoder-pcf8574-chip`, `decoder-pcf8574-chip-pcf8574`,
`decoder-pcf8574-chip-pcf8574a`, `decoder-pcf8574-address`; the lane texts `ann-pcf8574-write-full` (with the shorter
forms `ann-pcf8574-write` and `ann-pcf8574-write-bare`), `ann-pcf8574-read-long` (`ann-pcf8574-read`) and
`ann-pcf8574-nak-long` (`ann-pcf8574-nak`). The arguments are `value` (the byte in hex) and `second` (its bits,
P7 to P0, in two groups of four).
