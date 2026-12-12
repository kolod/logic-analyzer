# The firmware image of the mcupro Logic16 clone

The FX2 controller of the board has no firmware of its own. This application loads the image in this
directory into every board it first sees in a run (see `specs/012-driver-logic16-clone/research.md`, R2
and R8). The board's FPGA keeps its configuration in on-chip flash; nothing is loaded into it.

| | |
|-|-|
| File | `la16fw-fx2.fw` (raw binary, 16,312 bytes; it starts with an 8051 `LJMP` at address 0 and is loaded from address 0) |
| SHA-256 of the file | `6875bdcc8896fa9d47a5c1f7c0a6ff55ae275c1f3d1caebbac608c28dd6415eb` |
| What it is | the FX2 part of `la16fw`, an open-source firmware for Logic16-compatible boards (USB `21a9:1001`) |
| Built from | commit `1dd24a0de974cc55848f2ab7fe3db038bec94217` of <https://github.com/gregani/la16fw> (2015-08-14) |
| fx2lib | the submodule `fx2/fx2lib` at commit `e015d5c64dba30edaa6b9ecb8aee2ff01877a68d` of <https://github.com/djmuhlestein/fx2lib> |
| Fetched | 2026-12-08 |
| Modification | none in function (see below) |
| Built with | SDCC 4.5.0 by `build.sh` in this directory |

The prebuilt `bin/la16fw-fx2.fw` of the repository (built with an older compiler) is not shipped; the
image here was built from source. The FPGA part of la16fw (`bin/la16fw-fpga-*.bitstream`) is not
shipped either: the board this driver supports does not need it.

## What the build changes

Nothing in the source changes in function. `build.sh` rewrites two spellings of the old compiler in
the build copy only, because SDCC 4 rejects them: `__interrupt NAME` becomes `__interrupt(NAME)`, and
the bit addresses of `fx2lib/include/fx2regs.h` (`__at 0x88+1`) become parenthesised expressions
(`__at (0x88+1)`). The project's Makefile calls `sdcclib`, which SDCC 4 no longer has, so the script
calls the compiler, assembler, librarian and linker itself with the Makefile's options.

## Licence

The la16fw sources (`fx2/logic16.c`, `fpga.c`, `gpif_stuff.c`, `debug_i2c.c`) say, in their headers:

> This program is free software; you can redistribute it and/or modify it under the terms of the GNU
> General Public License as published by the Free Software Foundation; either version 2 of the
> License, or (at your option) any later version.

The fx2lib sources and the la16fw files taken from it (`fx2/fw.c`, `fx2/dscr.a51`) say:

> This library is free software; you can redistribute it and/or modify it under the terms of the GNU
> Lesser General Public License as published by the Free Software Foundation; either version 2.1 of
> the License, or (at your option) any later version.

The licence texts are next to the image: `COPYING` (GPL version 2, the `LICENSE` of la16fw) and
`COPYING.LESSER` (LGPL version 2.1, the version the headers name; the fx2lib repository itself ships
the version 3 text, which the "or any later version" grant also allows). The image as a whole is
GPL-2.0-or-later, which is compatible with the GPL-3.0-only licence of this project. The image is
loaded into another processor; it is shipped with the program as data and is not linked into it.

## Source

The complete corresponding source of this image is the repository above at the commit above with its
submodule. To build it, from a scratch clone:

```text
git clone https://github.com/gregani/la16fw
cd la16fw
git checkout 1dd24a0de974cc55848f2ab7fe3db038bec94217
git submodule update --init
cd ..
sh crates/driver-logic16/firmware/build.sh la16fw la16fw-fx2.fw
```

With SDCC 4.5.0 the result is byte-identical to the image in this directory.

## Checking it

`crates/driver-logic16/tests/firmware.rs` computes the SHA-256 of the embedded image and compares it
with the value in this file; change the image and this file together, or the test fails.
