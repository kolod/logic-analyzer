# Test rig: Arduino Nano pattern generator

A small sketch that turns an Arduino Nano into a pattern generator for the eight inputs of the
WeAct LogicAnalyzer V1 and the sixteen inputs of the mcupro Logic16 clone. It is the signal source
of the manual verification procedures (`docs/drivers/weact-verification.md`) and of the opt-in
hardware tests (`cargo test -p la-driver-weact --test rig -- --ignored`, and the same for
`la-driver-logic16`).

## Wiring

| Analyzer input | Application channel | Nano pin | AVR port bit |
|----------------|---------------------|----------|--------------|
| first (CH1) | 0 | D2 | PD2 |
| second | 1 | D3 | PD3 |
| third | 2 | D4 | PD4 |
| fourth | 3 | D5 | PD5 |
| fifth | 4 | D6 | PD6 |
| sixth | 5 | D7 | PD7 |
| seventh | 6 | D8 | PB0 |
| eighth | 7 | D9 | PB1 |
| 9 | 8 | D10 | PB2 |
| 10 | 9 | D11 | PB3 |
| 11 | 10 | D12 | PB4 |
| 12 | 11 | D13 | PB5 (also the Nano's LED) |
| 13 | 12 | A0 | PC0 |
| 14 | 13 | A1 | PC1 |
| 15 | 14 | A2 | PC2 |
| 16 | 15 | A3 | PC3 |

The WeAct board uses the first eight rows; the Logic16 clone uses all sixteen. Both analyzers may be
wired at once (their inputs are high-impedance).

Join the Nano's **GND** to the analyzer's **GND** with a wire. The Nano's 5 V logic is inside the
input range of both analyzers (WeAct 0 to 5.5 V; the clone −0.9 to 6 V, threshold about 1.5 V). Do
not connect the Nano's 5 V pin to an analyzer.

The value of a pattern is written so that analyzer input *i* is bit *i* of the value, the same
convention as a sample word of the application. A 16-bit value is written to PORTD, PORTB and PORTC
one right after the other (one AVR cycle apart), so a capture may show one intermediate value at a
change; the checks drop runs shorter than two samples.

## Loading the sketch

Arduino IDE: open `la_rig/la_rig.ino`, choose the board **Arduino Nano**, the processor
**ATmega328P** (choose **ATmega328P (Old Bootloader)** for most clones), the port, and upload.

`arduino-cli`:

```text
arduino-cli compile --fqbn arduino:avr:nano:cpu=atmega328old rig/arduino-nano/la_rig
arduino-cli upload  --fqbn arduino:avr:nano:cpu=atmega328old -p COM7 rig/arduino-nano/la_rig
```

(Use `cpu=atmega328` for a Nano with the new bootloader; the maintainer's clone needs this one. If an upload fails with `not in sync`, try the other bootloader.) Close the Arduino IDE (or its Serial Monitor) before running the tests: it keeps the serial port open.

## Serial protocol

115200 baud, 8N1, ASCII lines ending in `\n`. Opening the port resets the Nano; after a reset it
prints `LA-RIG 2` once (version 1 had only the 8-bit commands). Every line you send is answered with
one line.

| Command | Answer | Effect |
|---------|--------|--------|
| `HELLO` | `LA-RIG 2` | identification and protocol version |
| `STOP` | `OK` | all sixteen pins low, pattern stopped |
| `HOLD <hex>` | `OK` | the byte `<hex>` (two hex digits) is held on the pins |
| `COUNTER <step_us>` | `OK` | an 8-bit up counter that wraps; changes every `step_us` microseconds |
| `WALK <step_us>` | `OK` | one-hot walk `01, 02, 04 … 80, 01 …`; changes every `step_us` |
| `SQUARE <step_us>` | `OK` | all eight pins toggle together every `step_us` |
| `LCDP <4\|8> <cols> <rows> <step_us>` | `OK` | an HD44780 on a parallel bus, see below |
| `LCDI <addr> <cols> <rows> <step_us>` | `OK` | an HD44780 behind a PCF8574 on I2C; `addr` is two hex digits (`27`) |
| `HOLD16 <hex4>` | `OK` | the 16-bit value (four hex digits) is held on the sixteen pins |
| `COUNTER16 <step_us>` | `OK` | a 16-bit up counter that wraps |
| `WALK16 <step_us>` | `OK` | one-hot walk `0001, 0002 … 8000, 0001 …` |
| `SQUARE16 <step_us>` | `OK` | all sixteen pins toggle together |
| anything else | `ERR` | nothing changes |

The 8-bit commands drive D2..D9 and leave D13 and A0..A3 low (D10..D12 carry only the upper data
lines of an 8-bit HD44780 bus).

## HD44780 modes (decoder test source)

Every second the sketch sends one script: the initialisation by instruction, then every instruction
of the controller (clear, home, the four entry modes, the eight display-control values, cursor and
display shifts, function set, CGRAM and DDRAM addresses), text and two custom characters, and reads
of the busy flag / address counter and of data. `cols` is 8..40, `rows` is 1, 2 or 4 (4 only up to
20 columns). A new command ends the script at once. For a parallel bus `step_us` is the length of
each of setup, E high and hold; for I2C one bit takes four steps (`LCDI 27 16 2 25` is 10 kHz).

| Analyzer input | `LCDP 4` | `LCDP 8` | `LCDI` |
|----------------|----------|----------|--------|
| 0 (D2) | RS | RS | SCL |
| 1 (D3) | RW | RW | SDA |
| 2 (D4) | E | E | - |
| 3 (D5) | D4 | D0 | - |
| 4 (D6) | D5 | D1 | - |
| 5 (D7) | D6 | D2 | - |
| 6 (D8) | D7 | D3 | - |
| 7 (D9) | - | D4 | - |
| 8 (D10) | - | D5 | - |
| 9 (D11) | - | D6 | - |
| 10 (D12) | - | D7 | - |

An 8-bit bus has ten lines, an eight-input analyzer sees eight: D5, D6, D7 of the display leave on
Nano **D10, D11, D12**, which are inputs 8..10 of an analyzer with more than eight inputs, and are
not captured by the WeAct. The I2C bytes are PCF8574 backpack bytes (P0 RS, P1 RW, P2 E, P3
backlight on, P4..P7 D4..D7); the address and each byte are acknowledged.

`step_us` is a decimal number from 20 to 1,000,000; outside that range the answer is `ERR`. A pattern
starts on the answer and runs until the next command. The sketch reads the serial port between steps,
so a command takes effect within one step. A step of 100 µs or less runs with interrupts off; longer steps keep them on, because the receiver of the serial port holds only two bytes. The Nano's clock is independent of the analyzer's, so a
capture is compared with a pattern by its structure (run lengths within a tolerance), never sample for
sample.
