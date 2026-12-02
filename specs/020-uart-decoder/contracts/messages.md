# Contract: message keys of the UART decoder

All in `resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl`. Values are passed as already formatted text, so no locale
formatting applies to them. The arguments are named by position: `value`, `second`, `third`. The parity test of the
i18n crate checks that every key exists in all six languages, and the resource test formats every message with the
fixed set of argument names.

| Key | Used for | Arguments |
|-----|----------|-----------|
| `decoder-uart-name` | name in the list of decoders | none ("UART") |
| `decoder-uart-description` | description | none |
| `decoder-uart-signal-line` | label of the role | none |
| `decoder-uart-option-baud`, `-data-bits`, `-parity`, `-stop-bits`, `-order`, `-invert`, `-mode` | labels of the options | none |
| `decoder-uart-choice-parity-none`, `-even`, `-odd`, `-mark`, `-space` | choices of the parity | none |
| `decoder-uart-choice-stop-1`, `-1-5`, `-2` | choices of the stop bits | none |
| `decoder-uart-choice-order-lsb`, `-msb` | choices of the bit order | none |
| `decoder-uart-choice-mode-normal`, `-address-msb0`, `-address-msb1` | choices of the mode | none |
| `ann-uart-char-full`, `ann-uart-char`, `ann-uart-char-bare` | a byte with a printable character: `0x48 'H'`, `0x48`, `48` | value with its `0x`, the digits, the quoted character |
| `ann-uart-byte-full`, `ann-uart-byte`, `ann-uart-byte-bare` | a byte without one: `0x0A`, `0x0A`, `0A` | value with its `0x`, the digits |
| `ann-uart-address-full`, `ann-uart-address`, `ann-uart-address-bare` | an address frame: `Address 0x05`, `0x05`, `05` | value with its `0x`, the digits |
| `ann-uart-data-full`, `ann-uart-data`, `ann-uart-data-bare` | a data frame in an address mode: `Data 0x41`, `0x41`, `41` | value with its `0x`, the digits |
| `ann-uart-break` | the break block | none |
| `ann-uart-incomplete` | a frame the capture ended inside: the same forms as a byte, with this key when nothing is known | none |
| `ann-uart-error-parity` | the point at a wrong parity bit | none |
| `ann-uart-error-framing` | the point at a stop bit not at the stop level | none |
| `ann-uart-error-baud-too-high` | the baud rate is too high for the sample rate | none |
| `ann-uart-error-gap` | samples lost here | none |
| `ann-uart-start` | the dot at the start of a frame | none |
| `ann-uart-bit-read` | the arrow at the instant a bit is read | none |
