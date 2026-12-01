# Contract: message keys of the SPI decoder

All in `resources/i18n/{en,de,fr,es,ja,uk}/ui.ftl`. Values are passed as already formatted hexadecimal
text, so no locale formatting applies to them. The parity test of the i18n crate checks that every key
exists in all six languages.

| Key | Used for | Arguments |
|-----|----------|-----------|
| `decoder-spi-name` | name in the list of decoders | none ("SPI") |
| `decoder-spi-description` | description | none |
| `decoder-spi-signal-mosi`, `-miso`, `-clk`, `-enable` | labels of the roles; the first two say "(optional)" (R10) | none |
| `decoder-spi-option-order`, `-bits`, `-cpol`, `-cpha`, `-enable-active` | labels of the options | none |
| `decoder-spi-choice-order-msb`, `-lsb` | choices of the bit order | none |
| `decoder-spi-choice-cpol-0`, `-1` | "CPOL=0: clock idles low", "CPOL=1: clock idles high" | none |
| `decoder-spi-choice-cpha-0`, `-1` | "CPHA=0: data read at the first edge", "CPHA=1: at the second edge" | none |
| `decoder-spi-choice-enable-active-low`, `-high` | "Active low", "Active high" | none |
| `ann-spi-word-both` | a word block with both lines | two arguments: the MOSI and the MISO value |
| `ann-spi-word-mosi`, `ann-spi-word-miso` | a word block with one line | the value |
| `ann-spi-frame` | the frame block | the number of words |
| `ann-spi-frame-incomplete` | a frame that the capture ended inside, or that lost samples | none |
| `ann-spi-word-incomplete` | the incomplete word | the bits read, the bits of a word, the value |
| `ann-spi-error-clock-not-idle-low`, `-high` | the clock was not at its idle level (low, high) when the frame began | none |
| `ann-spi-error-gap` | samples were lost here | none |
| `ann-spi-enable-start`, `ann-spi-enable-end` | the dots on the enable line | none |
| `ann-spi-clock-sample` | the mark on the clock at a reading edge | none |

The arguments of a message are text, so no plural form is used: the frame says `Frame, words: 3`.
