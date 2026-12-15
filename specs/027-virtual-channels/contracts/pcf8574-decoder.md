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
| `generator` | true (stacked) |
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
| data byte, armed for write, NAK | error mark `pcf8574-nak` over the byte, no change, disarm |
| data byte, armed for read | state read back = the byte, effective at `item.start` (the SCL rising edge of the first bit) |
| stop | disarm |
| capture gap (from the chunk's `gaps`) | every pin becomes not known from the start of the gap until the next state |

The state is written to `P0`..`P7` (bit *n* = `Pn`) with `set_level`. The sink drops levels that do not change, so a
repeated state gives no transition. Before the first state every pin is not known (the sink's initial state).

**To check while implementing** (task before the decoder): the edge chosen for a write is checked against the NXP
PCF8574/PCF8574A and TI PCF8574 datasheets (the output valid time `t_v(Q)` / `t_pv` and its reference edge). If the
datasheets refer the change to the falling edge of SCL at the end of the acknowledge bit, that edge is used instead.
It is then found as the next SCL edge after `item.end − 1`, which needs SCL as a signal. In that case the decoder
gets a single optional `scl` role (sharing the I2C decoder's channel) and this contract is amended.

## Lane

| Block | Text (long → short) | Style |
|---|---|---|
| write state | `0xA5 · 1010 0101` → `0xA5` → `A5` | normal |
| read state | `read 0xA5 · 1010 0101` → `R A5` | a second colour |
| NAK | `not acknowledged` → `NAK` | error |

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
`decoder-pcf8574-chip-pcf8574a`, `decoder-pcf8574-address`, `pcf8574-state`, `pcf8574-state-short`, `pcf8574-read`,
`pcf8574-read-short`, `pcf8574-nak`, `pcf8574-nak-short`.
