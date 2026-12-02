# Quickstart: validating the UART decoder

## Automated

```text
cargo test -p la-decoders uart
cargo test -p la-decoders descriptors
cargo test -p la-i18n
cargo test -p la-host decoder
cargo bench -p la-decoders --bench decode_uart     # compare with the recorded baseline
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
```

Expected: all pass; the round trip covers every combination of data bits, parity, stop bits, bit order, polarity and
mode over at least a thousand seeds, with baud rates that divide the sample rate and ones that do not; the benchmark is
within its limit of the baseline.

## Manual (virtual device, no hardware)

1. Start the application, choose the virtual device, enable at least one channel.
2. In the Decoders panel add **UART**, assign **Line** to the channel and leave the settings at their defaults
   (9600 baud); capture a few hundred thousand samples at a high sample rate. The lane shows hexagonal blocks with
   bytes; a dot marks the start of each frame and arrows mark the middle of each bit. (US1, SC-001)
3. Change the baud rate to half: the blocks turn red with framing errors or show other bytes; set it back and they
   return. Change the data bits, the parity, the stop bits and the bit order; each change decodes again. (US2, SC-003)
4. Set the simulated device to a sample rate that is not a multiple of the baud rate (for example 115200 baud at
   1 MHz): the bytes still read right over a long capture. (US3)
5. Tick the generator's option for errors: wrong stop bits, wrong parities and breaks show where they were planted.
   (US4, SC-005)
6. Choose the mode address indicated by MSB = 1 with 9 data bits: address and data frames show in two colours with the
   words *Address* and *Data*. (US5)
7. Add a second UART decoder on another channel: each channel carries its own traffic. Add a second decoder on the same
   channel with other settings: both read the same signal. (FR-018)
8. Save the session, close and open it: the decoder and its settings come back. Switch the language to German and
   Ukrainian: names, options and texts are translated.
9. Zoom out until the blocks are narrow: the text shortens (`0x48 'H'`, `0x48`, `48`) and then disappears.
