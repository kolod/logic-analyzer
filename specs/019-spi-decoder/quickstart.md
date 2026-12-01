# Quickstart: validating the SPI decoder

## Automated

```text
cargo test -p la-decoders spi
cargo test -p la-decoders descriptors
cargo test -p la-decoders --test decoder_api_doc
cargo test -p la-i18n
cargo test -p la-host decoder
cargo bench -p la-decoders --bench spi       # compare with the recorded baseline
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
```

Expected: all pass; the round trip covers every mode, bit order, enable polarity, word size and data-line
choice over at least a thousand seeds; the benchmark is within its limit of the baseline.

## Manual (virtual device, no hardware)

1. Start the application, choose the virtual device, enable at least four channels.
2. In the Decoders panel add **SPI**. Assign Clock, Enable and MOSI and MISO to four channels. Leave the
   settings at their defaults and capture a few thousand samples.
3. The lane shows the MOSI words in the upper row and the MISO words in the lower, each with its value; the clock channel shows
   a mark at each reading edge and the enable channel a dot at each frame start and end. (US1, SC-001)
4. Change CPOL or CPHA: the decoder runs again and the words become wrong (the generator is not forgiving);
   set them back to the generator's mode and the words return. Change the bit order and the word size
   (try 1, 12, 64). (US2, SC-003)
5. Unassign both MOSI and MISO: the panel refuses the setup and names the problem; assign one: it works and
   the words show one value. Try assigning one channel to two roles: refused. (FR-001)
6. Ask the generator for errors: each planted error shows where it was planted, a truncated word reads
   "incomplete: n of m bits". (US4, SC-004)
7. Save the session, close and open it: the decoder and its settings come back. Switch the language to German
   and Ukrainian: the names, options and annotation texts are translated.
8. Stack a decoder on the SPI decoder if one is available (010 or a test one) and check that it receives the
   words. (US5)
