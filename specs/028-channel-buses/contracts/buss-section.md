# Contract: the `BUSS` section (channel buses)

`BUSS` is an optional, non-critical host section, framed like `VLAN` (feature 003 rules: CRC; a reader that does not
know it keeps it byte for byte).
- **When it is written**: only when the capture has at least one bus.
- **When it is read**: after `DECO` and `VLAN`, against the channels of the capture and the instances that `DECO`
  created.

## Payload, version 1

```text
version            u8          = 1
bus_count          varint      1..=64
repeat bus_count times, in the order of Presentation::buses:
    name           string      0..=256 bytes, sanitized form; empty = the default name
    flags          u8          bit 0 visible; bit 1 folded; bit 2 custom colour; bits 3..7 must be 0
    mode           u8          0 lines, 1 hexadecimal; 2..=255 a later mode (read as hexadecimal, kept)
    colour         only when flag bit 2 is 1: see "Colour" below
    height         varint      0 automatic, or MIN_HEIGHT..=MAX_HEIGHT
    low            varint      the number of bit 0 (< 2^32)
    width          u8          1..=32
    line_count     u8          2..=width
    repeat line_count times, in increasing bit:
        bit        u8          < width, strictly increasing
        kind       u8          0 physical, 1 virtual
        channel    varint      physical: < the channel count of the capture
                               virtual:  an instance id of DECO, then
        vchannel   varint      (virtual only) < 32
```

**Colour**: written only when flag bit 2 is set. It is a tag byte, 0 for a palette colour (followed by `u8 index`,
less than `PALETTE_SIZE`) or 1 for RGB (followed by `u8 r, u8 g, u8 b`). Any other tag is malformed.

**Uniqueness**: a channel appears in at most one bus of the payload.

## Reader

- Every byte is untrusted, and only the canonical form is accepted, so an accepted payload re-encodes to the same
  bytes.
- **Malformed payload**: the section is dropped with `session.section_ignored`, and the rest of the file opens.
- **After decoding**, each bus is checked against the opened capture:
  - a virtual line whose instance is not in `DECO`, or whose channel the descriptor does not declare, is dropped;
  - a physical line at or beyond the channel count is dropped;
  - a physical line whose channel is not recorded (its flag is off) stays, as missing;
  - the rule of names (research R2) runs again on the names the file restored. A bus that fails it is dropped.
    This is not the bus being made, so `TooFew` here means fewer than two lines left.

  One warning, `notice-buses-changed`, names the buses dropped or with lines dropped.
- **A newer version** is kept as bytes and written back unchanged, as `VLAN` does, with an information notice
  (`notice-buses-newer`).
- **Ids**: the ids of the restored buses are assigned 1, 2, … in payload order, and `next_bus_id` follows them. Ids
  are not saved.

## Writer

The writer writes version 1, canonical, and only when there is at least one bus. A bus whose mode is `Other(m)`
writes `m` back.

## Tests

- **Round trip**: every flag, mode, colour form and line kind, with a missing bit and a width of 32.
- **Hostile payloads** are rejected, never panic:
  - truncated at every byte;
  - counts beyond the limits;
  - a bit out of order or `>= width`;
  - an unknown kind or colour tag;
  - non-zero reserved bits;
  - a channel twice;
  - a name with a dot or over 256 bytes.
- **Seeded random-input test** in the style of `crates/session/tests/fuzz.rs`.
- **Opening a file**: with a removed instance, a channel not recorded, a rule broken by a renamed channel, and a newer
  version kept.
