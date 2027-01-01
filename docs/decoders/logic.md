# The Logic expressions decoder

Decoder id `logic`, version 1. Implemented in `crates/decoders/src/decoders/logic/` (the lexer, parser, compiler and
pass), its generator in `crates/decoders/src/generators/logic.rs`. The contract it is written against is
[decoder-api.md](../decoder-api.md) (2.2); the design is in `specs/030-logic-expressions` (`contracts/` and
`research.md`).

It computes channels from channels. The user writes the glue logic of a board, such as an address decoder, as
formulas in a small subset of VHDL; each formula is an **output**, a virtual channel the instance publishes, that any
other decoder can read as a signal. A Parallel instance can take a chip select that exists on the board only as a
formula of the address lines:

```vhdl
-- address decoding of the board
CS_LCD <= '1' when A(15 downto 12) = x"8" and E = '1' else '0';
RD     <= E and not RW;
```

## The formulas

The option `formulas` is one text of at most 16 000 bytes. Each line in it, up to `;`, is an assignment
`NAME <= expression;`. Spaces, tabs and line ends are ignored, `--` starts a comment to the end of the line, and
the case of names and words is ignored.

| Form | Meaning |
|---|---|
| `'0'`, `'1'` | a bit |
| `"1010"`, `b"1010"`, `x"8"`, `x"3_F"` | a constant of 1 to 32 bits (`x` gives 4 bits per digit; `_` between digits) |
| `E`, `A(3)` | an input of one line, or one line of an input |
| `A(15 downto 12)` | a slice of an input: a vector of 4 bits, the first index the highest |
| `not`, `and`, `or`, `nand`, `nor`, `xor`, `xnor` | the logic operators, on bits |
| `=`, `/=` | a comparison of two vectors of the same width, or of two bits; gives a bit |
| `X when C else Y` | `X` when the bit `C` is 1, else `Y`; chains read to the right |
| `( … )` | grouping |

The rules are those of VHDL with two limits that keep a formula unambiguous:

- one binary operator in a sequence: `A and B or C` is an issue; write `(A and B) or C`;
- `nand` and `nor` are not chained: `A nand B nand C` is an issue.

`not` binds tighter than the operators, and a comparison tighter than them too, so
`A(3 downto 0) = x"5" and E = '1'` needs no parentheses.

A **name** is a Latin letter, then letters, digits and single underscores, not ending in one, at most 16 characters.
The words of the language and the other reserved words of VHDL-2008 (`to`, `signal`, `process` …) are not names.

**Types.** A bit is `'0'`, `'1'`, an input of one line, `A(n)`, an output, a comparison or a logic operation. A vector
is a constant, an input of several lines written whole, or a slice. The right side of a formula and the condition of
`when` are bits. A constant of one bit (`"1"`) is a vector: it compares with a slice of one line, and `'1'` compares
with a bit.

**Outputs.** The name of an assignment is an output. Outputs are unique, differ from every input name, and may be
read by the formulas below them: a formula can read `CS_LCD` once `CS_LCD` is assigned above. Reading an output
before its formula, or in it, is an issue. At most 32 outputs.

The full grammar, the types and every issue are in `specs/030-logic-expressions/contracts/language.md`.

## Inputs

Every other name in the formulas is an **input**. An input is a role `{name}.{line}` of the instance, the name in
lower case (`a.0` to `a.15`, `e.0`), so it takes any channel: one of the capture, a virtual channel of another
decoder, a bus line or a constant.

- **Applying the formulas** adds the inputs they name that have no channel, and fills them by the names of the
  channels: an input used as one bit takes the one channel of its name (`E`), one used with an index or a slice the
  one run `A0`, `A1`, … or the one bus named `A`, with at least the lines it needs. None, or two candidates, leave it
  without a channel.
- **An input without a channel** is shown *to be chosen*, and nothing is computed until every line it needs has
  one.
- **A channel chosen by hand** stays when the formulas are applied again. An input no formula names keeps its
  channels until it is removed.
- **The width of an input** is what its channels give: `A` with 16 channels is 16 bits. An index beyond the lines of
  an input that has channels is an issue when the formulas are applied (`logic-error-index`); while the channels are
  being chosen, the lines still without one are to be chosen.
- In the block each input has a picker per line, the fill buttons and a bus for its first line (as the buses of a
  decoder), a field to rename it and a bin. **Renaming** an input renames its roles and every use of it in the
  formulas in one change, comments and constants untouched; a name another input or an output has is refused with
  `decoder.input_in_use`. **Removing** an input is refused while a formula names it. **Add input** adds one with no
  channel; it is kept once a channel is chosen.

At most 96 input lines in all, 32 in one input.

## Applying

The formulas are edited as a draft. **Apply**, Ctrl+Enter (Cmd+Enter on macOS), or leaving the field (a click
elsewhere, Escape) applies it. A text with issues is refused as a whole: the setup and the outputs stay as they
were, and every issue is listed with its line and column, in the language of the application. The mark *Changes
not applied* shows while the draft differs from the setup.

When the outputs change, everything that reads them follows their **names**: a reader of `CS_LCD`, its lane and a
bus line that holds it keep it when the formulas are reordered, or when another output is renamed. A reader of an
output that is gone loses it and becomes incomplete, and one notice names them. An output that is new gets a lane.

## The values

Three values, `0`, `1` and `U` (not known). An input is not known in a gap of the capture, and a virtual channel
before its first state or where its decoder writes none. A known value wins where it decides the result:

| Operation | Result |
|---|---|
| `a and b` | `0` if either is `0`; `1` if both are `1`; else `U` |
| `a or b` | `1` if either is `1`; `0` if both are `0`; else `U` |
| `a xor b`, `not a` | `U` if an operand is `U` |
| `v = c` | `0` if a known bit differs; `1` if every bit is known and equal; else `U` |
| `a when c else b` | with `c` = `U`: `a` if `a` and `b` are the same known value, else `U` |

The pass walks the edges of the input lines and evaluates, at each position where a line changes, the formulas that
depend on it, in order. An output changes only where an input changes, and lines that change in the same sample
give one evaluation, so no glitch. A gap makes the outputs that read a line in it `U` from its start, and they are
evaluated again at its end; the bounds of a not-known range of a virtual channel are evaluated the same way.

## The generator

On the virtual device each physical line of an input that no other generator claims is a random walk: it holds its
level for 16 to 4096 samples, drawn uniformly, then toggles; the first level is drawn too. It is registered after
every other generator, so a line a Parallel instance also reads keeps the Parallel generator's signal, and a virtual
input or a constant is not driven. The same seed gives the same signals. There are no errors to plant: a formula has
no invalid output. The round trip (`crates/decoders/tests/logic_round_trip.rs`) compares the outputs with an
independent evaluation of the formulas on the generated levels, for 100 seeds.

## Performance

`cargo bench -p la-decoders --bench decode_logic`: 16 formulas over 16 lines that change every 2 to 40 samples take
0.7 to 0.8 times as long per input edge as the I2C decoder on a capture of as many edges (SC-004 asks for at most 2).

## Limits

| What | Limit | Issue |
|---|---|---|
| the text | 16 000 bytes | `logic-error-too-long` |
| outputs | 32 | `logic-error-too-many` |
| lines of one input | 32 | `logic-error-too-many` |
| input lines in all | 96 | `logic-error-too-many` |
| a constant | 32 bits | `logic-error-bits` |
| a name | 16 characters | `logic-error-name` |
| nesting of parentheses and `when` | 64 | `logic-error-too-deep` |
| issues listed | 200, then a count of the rest | `logic-error-more` |

Not in the language: processes, `if`, `case`, `to` ranges, `std_logic` values other than `0` and `1`, arithmetic,
and outputs that read themselves (latches).
