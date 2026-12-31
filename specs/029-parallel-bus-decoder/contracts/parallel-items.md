# Contract: the items of the Parallel decoder (`parallel`)

What a decoder stacked on Parallel reads (`Input::Items("parallel")`). It becomes part of `docs/decoders/parallel.md`
when the feature is implemented; a test builds items from the generator and checks them against this layout.

## One kind, 16 bytes

`Item.kind` is `"parallel"`. `Item.payload` is `Payload::Bytes` of exactly 16 bytes:

| Byte | Field | Values |
|---|---|---|
| 0 | direction | 0 write, 1 read, 2 not known |
| 1 | space | 0 memory, 1 I/O, 2 program, 3 not known |
| 2 | strobe | 0 none (no strobe assigned), 1 RD, 2 WR, 3 IORD, 4 IOWR, 5 E, 6 PSEN |
| 3 | flags | bit 0 address known; bit 1 data known; bit 2 error (`unstable` or `overlap`); bit 3 address truncated to 32 bits |
| 4–7 | address | u32, big endian; 0 when not known |
| 8 | address width | 0..=32 bits; 0 when no address |
| 9–12 | data | u32, big endian; the low `data width` bits; 0 when not known |
| 13 | data width | 1..=32 bits |
| 14 | controls assigned | bit 0 `cs`, bit 1 `io_m`, bit 2 `rs`, bit 3 `ready`, bit 4 `rw` |
| 15 | control levels | the same bits: the level at the sampling edge (1 high), 0 for a role not assigned |

Levels are the electrical levels, not "active": a reader that needs to know whether CS was active reads the option of
the instance it reads, or trusts that Parallel made no cycle for an inactive CS.

## Span

`start` is where the strobe pulse began (without a strobe: the position of the change); `end` is the sampling edge
+ 1. `end` never decreases from one item to the next.

## When an item is emitted

At the sampling edge of a complete pulse. A pulse that is cut by the end of the capture or by a gap gives no item.
`final_through` is the start of the pulse in progress, or of the pending change without a strobe.

## What a stacked decoder may rely on

- Items arrive in time order, never twice, one per cycle.
- `data width` is the same for every item of one pass (the assigned `d` lines); `address width` too, except that it
  is 0 for a cycle whose address is not known.
- For HD44780 (031): with `strobe` = E, bit 2 of byte 14 says whether RS is assigned, and bit 2 of byte 15 gives its
  level; 4-bit data has `data width` 4, its nibbles are paired by the reader.
