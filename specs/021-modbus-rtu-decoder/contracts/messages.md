# Contract: message keys of the Modbus RTU decoder

All in `resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl`. Arguments are named `value`, `second`, `third` and are numbers or
short numeric lists formatted by the decoder (decimal, or `0x` hexadecimal per the `registers` option), so no locale
formatting applies to them; every word is in the key. The forms follow the rule `-full` → key → `-bare`.

| Key | Used for | Arguments |
|-----|----------|-----------|
| `decoder-modbus-name`, `-description` | name and description | none |
| `decoder-modbus-input-tx`, `-rx` | labels of the two input choosers | none |
| `decoder-needs-inputs`, `decoder-input-none` | the panel line when no input is chosen, and the "none" entry of an input chooser (shared by every decoder with item inputs) | none |
| `decoder-modbus-option-silence-us`, `-check`, `-registers` | labels | none |
| `decoder-modbus-choice-registers-hex`, `-dec` | choices | none |
| `ann-modbus-req-<f>-full`, `ann-modbus-req-<f>`, `ann-modbus-req-<f>-bare` for f in 1, 2, 3, 4, 5, 6, 15, 16, 22, 23, 43 | a request: `17: Read Holding Registers, 10 from 100` / `Read Holding Registers` / `17 · F03` | slave; the address; the quantity (or the value) |
| `ann-modbus-rsp-<f>-full`, `ann-modbus-rsp-<f>`, `ann-modbus-rsp-<f>-bare` | a response: `17: 10 registers: 0x0001 0x0002 …` / `Read Holding Registers` / `17 · F03` | slave; the count; the values |
| `ann-modbus-fn-other-full`, `ann-modbus-fn-other`, `ann-modbus-fn-other-bare` | a function the table does not read: `17: Function 0x41, 6 bytes` | slave; the function; the length |
| `ann-modbus-exception-<code>-full`, `-`, `-bare` for the codes 1 to 6, 8, 10, 11 and `other` | an exception with the words of its code: `17: Function 0x03 failed: Illegal Data Address` | slave; the function (`0x03`); the code (`0x02`) |
| `ann-modbus-short-full`, `ann-modbus-short`, `ann-modbus-short-bare` | too short: `3 bytes: too short` | the bytes, the count |
| `ann-modbus-long` | too long | none |
| `ann-modbus-error-crc` | the mark at a wrong check: `Check value 0x1234, expected 0x5678` | found; expected |
| `ann-modbus-error-line` | a byte damaged on the line | none |
| `ann-modbus-error-mismatch` | a response that does not fit | none |
| `ann-modbus-error-no-answer` | the mark at an unanswered request | none |
| `ann-modbus-error-not-bytes` | a frame that is not 8 bits | none |
| `ann-modbus-incomplete` | a message cut by the end of the capture | none |
| `ann-modbus-error-bad-layout` | data that does not fit the function | none |

The i18n parity test checks that every key is in all six languages; the resource test formats each message with the
fixed set of argument names.
