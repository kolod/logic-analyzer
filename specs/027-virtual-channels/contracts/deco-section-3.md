# Contract: `DECO` version 3 and `DANN` version 2

**Status**: replaces the payloads of [007's contract](../../007-decoder-framework-annotations/contracts/deco-section.md),
as extended by 021 (`DECO` v2: item inputs). The framing, conventions, ordering and write-back of unknown decoders are
unchanged.

**Older versions are not converted** (clarifications of 2026-12-15):
- `DECO` 1 and 2, and `DANN` 1, are read as `Rejection::TooOld`.
- The host drops both sections and opens the rest of the file (capture, `VIEW`, markers, `LAYT`) without decoders,
  with the warning `session.decoders_dropped`. Saving the file afterwards writes no old section back.
- The file itself is never refused for this reason, so no capture is lost (Principle I).

A newer version is handled as before (`session.decoders_newer`).

## `DECO` payload, version 3

```text
version            u8          = 3
ordinal_count      varint      0..=64
repeat ordinal_count times, in ascending decoder id order:
    decoder        string      1..=48 bytes of [a-z0-9._]
    next_ordinal   varint      1..=2^32-1; greater than every ordinal of that decoder in the records
instance_count     varint      0..=MAX_INSTANCES
repeat instance_count times, a record whose content is:
    id             varint      unique, < 2^32
    decoder        string      as v2
    decoder_ver    varint      as v2
    ordinal        varint      1..=2^32-1, unique among the records of the same decoder
    name           string      as v2
    source         varint      as v2
    flags          u8          bit 0 lane visible; bit 1 an inputs block follows; bits 2..7 must be 0
    [inputs block, as v2, when bit 1]
    channel_count  varint      0..=96
    repeat channel_count times, ascending role order:
        role       string      1..=48 bytes; single roles and bus lines (`D0`, `D1`...) alike
        channel    chref
    option_count, options, generator   as v2
```

`chref`, a channel reference:

```text
tag                u8          0 physical, 1 constant, 2 virtual
physical:  index   varint      < the channel count of the capture
constant:  level   u8          0 or 1
virtual:   instance varint     the id of another record of this payload (earlier or later)
           channel  varint     < 32
```

Validation, in addition to v2:
- every `chref` is well formed and in range;
- a `virtual` instance exists in the payload and is not the record itself;
- ordinals are unique per decoder, and below that decoder's `next_ordinal`;
- roles are unique and in ascending order;
- for a decoder this version knows: every role is a signal of its descriptor or a line `{prefix}{n}` of one of its
  buses with `n < max`, and the lines of each bus have no gap. For an unknown decoder the record is kept raw, as in
  v2.

There is no bus block: a bus is its line roles, so its width is bounded by `channel_count` and by the descriptor,
not by a count of buses.

**Cycles and depth are not format errors.** A `virtual` reference that closes a cycle, or that makes the chain deeper
than `MAX_STACK_DEPTH`, does not reject the payload. The payload loads, and the references that close the cycle or
exceed the depth are left unassigned: they are taken in record order, then role order, and the later reference loses.
`decoder.stack_cycle` or `decoder.stack_too_deep` is reported once per instance concerned. The result is
deterministic. Cycles through `source` or inputs cannot occur, because a source must name an earlier record.

A reference to a channel that the instance's descriptor does not declare (a decoder of an older version) is not a
format error: the role is left unassigned and the user is told (`decoder.virtual_channel_unknown`).

Records may refer to later records through `virtual`, unlike `source`, whose earlier-record rule stays. Loading
therefore creates every instance first and resolves the references afterwards.

## `DANN` payload, version 2

As version 1, except:

- each block gains `decoder_ver` (varint, `1..=65535`) right after `instance`: the version of the decoder that made
  the results;
- the `target` of an annotation:

```text
target             u8          0 lane, 1 physical, 2 virtual, 3 constant
physical:  index   varint
virtual:   instance varint, channel varint
constant:  level   u8
```

The stored items are unchanged. **Virtual channel levels are not stored**: a loaded instance publishes them again when
it is decoded. A loaded instance whose virtual channels are read by another is therefore decoded again when the
session opens, while its loaded annotations stay shown (flagged outdated) until the new pass replaces them. This is
the same rule as the restart of dependants.

**`DANN` is a cache** (research R17). A block is accepted only when:
- its `decoder_ver` equals the current version of its decoder, and the `DECO` record of its instance names the same
  decoder;
- the blocks of every instance below it (item sources and virtual sources, transitively) were accepted.

A block that is not accepted is dropped without failing the section, and its instance decodes again. The host shows
one information message, `session.results_outdated`, naming the decoders concerned.

## Writer

The writer always writes `DECO` 3 (and `DANN` 2) when there are decoder instances. The output is canonical, so a
loaded payload re-encodes to the same bytes.
