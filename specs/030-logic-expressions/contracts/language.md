# Contract: the language of the formulas

The text of the option `formulas` of a `logic` instance. A subset of VHDL-2008 concurrent signal assignments over
`std_logic` and `std_logic_vector`, with the rules below. Anything not listed is an error.

## Lexical rules

| Token | Form |
|---|---|
| space | spaces, tabs, line ends (LF, CR LF); ignored between tokens |
| comment | `--` to the end of the line |
| name | a letter, then letters, digits and `_`; no `__`, no `_` at the end; ASCII; at most 16 bytes; case ignored |
| bit | `'0'` or `'1'` |
| bit string | `"…"` or `b"…"` of `0` and `1`, or `x"…"` of hexadecimal digits (any case), `_` allowed between digits; 1 to 32 bits (`x` gives 4 bits per digit) |
| number | decimal digits, an index of a line (0 to 31) |
| symbols | `<=` `(` `)` `;` `=` `/=` |
| words | `and` `or` `nand` `nor` `xor` `xnor` `not` `when` `else` `downto` (case ignored) |

Every other reserved word of VHDL-2008 (`to`, `process`, `signal`, `if` …) is refused as a name with
`logic-error-reserved`.

## Grammar

```text
text         := { assignment }
assignment   := name "<=" conditional ";"
conditional  := logical { "when" logical "else" logical }
logical      := relation { and-op relation }      -- one operator only in a sequence
              | relation nand relation
              | relation nor relation
and-op       := "and" | "or" | "xor" | "xnor"
relation     := unary [ ( "=" | "/=" ) unary ]
unary        := "not" unary | primary
primary      := bit | bit-string | name | name "(" number ")" | name "(" number "downto" number ")" | "(" conditional ")"
```

`A when C1 else B when C2 else D` reads as `A when C1 else (B when C2 else D)`.

## Types

- A **bit**: `'0'`, `'1'`, an input of one line, `name(n)`, an output defined above, a comparison, a logic operation.
- A **vector** of width *w*: a bit string of *w* bits, an input of *w* > 1 lines, `name(h downto l)` with
  *w* = *h* − *l* + 1.
- Logic operators and `not` take bits. `=` and `/=` take two vectors of the same width, or two bits; they give a bit.
- The right side of an assignment, and the condition of `when`, are bits.
- A bit string of 1 bit (`"1"`) is a vector of width 1; it compares with a slice of 1 line (`A(3 downto 3)`), not with
  a bit (`'1'` does).

## Names

- An assignment's name is an **output**. Outputs are unique (ignoring case) and differ from every input name.
- A name in an expression is an **input** unless it is an output defined in an earlier assignment. Using an output
  before its assignment, or in its own, is an error.
- An input used as a bit has 1 line; one used with an index or a slice has at least the highest index + 1 lines. Once
  the input has channels, its width is the number of its lines, and an index beyond it is an error.

## Values

Three values, `0`, `1` and `U` (not known):

| Operation | Result |
|---|---|
| `not U` | `U` |
| `a and b` | `0` if either is `0`; `1` if both are `1`; else `U` |
| `a or b` | `1` if either is `1`; `0` if both are `0`; else `U` |
| `a xor b` | `U` if either is `U`; else the exclusive or |
| `nand`, `nor`, `xnor` | `not` of `and`, `or`, `xor` |
| `v = c` | `0` if a known bit differs; `1` if every bit is known and equal; else `U` |
| `v /= c` | `not (v = c)` |
| `a when c else b` | `a` if `c` is `1`; `b` if `c` is `0`; if `c` is `U`: `a` if `a` = `b` and known, else `U` |

## Issues

Each issue has a line and a column (from 1, counting characters), a length (the characters it covers, at least 1)
and a message key with arguments. Keys:

| Key | Arguments | When |
|---|---|---|
| `logic-error-syntax` | `expected`, `at`, `found` | a token not allowed there; `expected` is a code: `value`, `name`, `number`, `formula`, `bit`, `assign` (`<=`), `semicolon`, `close` (`)`), `else`, `downto` or `quote` (`"`); `at` is `token`, `end` (of the text) or `line-end`; `found` is the token as written (empty at an end) |
| `logic-error-mixed` | `first`, `second` | two binary operators in one sequence without parentheses |
| `logic-error-chain` | `operator` | `nand` or `nor` chained |
| `logic-error-reserved` | `name` | a reserved word used as a name |
| `logic-error-name` | `name` | a name that breaks the lexical rules or is longer than 16 bytes |
| `logic-error-bits` | `text` | a bit string with a digit that is not allowed, empty, or over 32 bits |
| `logic-error-downto` | — | `to`, or a slice whose first index is lower |
| `logic-error-index` | `name`, `index`, `width` | an index beyond the lines of an input |
| `logic-error-width` | `left`, `right` | a comparison of two widths |
| `logic-error-not-bit` | `name` | a vector where a bit is needed |
| `logic-error-twice` | `name` | an output assigned twice |
| `logic-error-order` | `name` | an output used before its assignment or in it |
| `logic-error-input-output` | `name` | an output with the name of an input |
| `logic-error-too-many` | `limit` | more than 32 outputs, 96 input lines or 32 lines in one input |
| `logic-error-too-deep` | `limit` | parentheses and `when` nested more than 64 deep |
| `logic-error-too-long` | `limit` | more than 16 000 bytes |
| `logic-error-more` | `count` | the issues past the 200th, counted in one |

The text with no assignment is valid and publishes no channel.
