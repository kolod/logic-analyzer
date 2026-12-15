# Contract: the `VLAN` section (shown virtual lanes)

A new optional, non-critical host section, framed like `LAYT` and `VIEW` (feature 003 rules: CRC, preserved byte for
byte by a reader that does not know it). It is written only when at least one virtual channel is shown. It is read
after `DECO`, against the instances `DECO` created.

## Payload, version 1

```text
version            u8          = 1
lane_count         varint      1..=256
repeat lane_count times, in display order of the virtual lanes:
    instance       varint      an instance id of DECO
    channel        varint      < 32, a virtual channel that instance's descriptor declares
    flags          u8          bit 0 visible; bit 1 custom colour; bits 2..7 must be 0
    colour         u8 palette index (< PALETTE_SIZE)  when bit 1 is 0
                   u8 r, u8 g, u8 b                   when bit 1 is 1
    name           string      0..=256 bytes, sanitized form; empty = the channel name
    height         varint      0 automatic, or MIN_HEIGHT..=MAX_HEIGHT
    slot           varint      0..=65535, the place among the shown lanes
```

A `(instance, channel)` pair appears at most once.

## Reader

- Every byte is untrusted, and only the canonical form is accepted.
- If the payload is malformed, the section is dropped with a warning (`session.section_ignored`). The rest of the file
  opens. The lanes are a view preference, and the rule of `LAYT` applies.
- An entry whose instance is not in `DECO`, or whose channel the descriptor does not declare, is dropped. One warning
  (`notice-virtual-lanes-dropped`) names how many entries were dropped.
- A newer version is kept as bytes and written back unchanged, as `LAYT` does, with an information notice
  (`notice-virtual-lanes-newer`).

## Writer

The writer writes version 1, canonical, and only when there is at least one virtual lane.
