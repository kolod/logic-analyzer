# Quickstart: validating the Modbus RTU decoder

## Automated

```text
cargo test -p la-decoders modbus
cargo test -p la-decoders input_merge deco_inputs stacking descriptors
cargo test -p la-i18n
cargo test -p la-host decoder
cargo bench -p la-decoders --bench decode_modbus     # compare with the recorded baseline
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
```

Expected: all pass; the published example frames read to the values of the specification; the round trip covers
the supported functions, exceptions, one and two inputs, 1200 to 115200 baud, none/even/odd parity and 1 or 2 stop
bits over at least a thousand seeds; the tests of single-input stacking give the old results; old session files
open unchanged.

## Manual (virtual device, no hardware)

1. Start the application, choose the virtual device, enable at least two channels.
2. Add two **UART** decoders (Line on channels 0 and 1, 19200 baud, 8 data bits, even parity, 1 stop bit).
3. Add **Modbus RTU**; choose the first UART decoder as **TX** and the second as **RX**. Capture a few hundred thousand
   samples. The lane shows request and response blocks in related colours with the slave, the function and the
   reading; zoom in and out to see the text shorten. (US1, SC-001)
4. Clear **RX**: the one line now carries both; the messages are still told apart. (US1.3)
5. Swap the inputs: requests read as responses and are marked. Set a silence of 100 µs: messages split. Turn the check
   off: wrong check values stop being errors. Set the register display to decimal. (US2, US5)
6. Tick the generator's option for errors: wrong check values, cut messages, missing answers show where planted;
   exceptions show in their own colour. (US3, US4)
7. Remove a UART decoder: the question about its dependants appears; accepting removes the Modbus decoder with it.
8. Save the session, close and open it: the decoders, the inputs and the settings come back; open a session saved by
   the previous version: it opens unchanged. Switch the language to German and Ukrainian: names, options, function
   names and texts are translated.
