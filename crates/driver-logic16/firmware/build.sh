#!/bin/sh
# Builds the la16fw FX2 image for the mcupro Logic16 clone with SDCC, without make.
#
# usage: build.sh <checkout> <output.fw>
#
# <checkout> is a clone of https://github.com/gregani/la16fw with its fx2lib submodule
# (`git submodule update --init`). It needs `sdcc`, `sdas8051`, `sdar` and `makebin` (SDCC 4) on
# the PATH. The steps are those of the project's fx2/Makefile and fx2lib's lib/Makefile; that
# Makefile calls `sdcclib`, which SDCC 4 no longer has, so this script calls the tools itself.
# Use a scratch checkout: the build edits files in place.
set -eu
src=$1
out=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
cd "$src/fx2"
SDCC=${SDCC:-sdcc}
SDAS=${SDAS:-sdas8051}
SDAR=${SDAR:-sdar}
MAKEBIN=${MAKEBIN:-makebin}
L=fx2lib/lib
cinc="-Ifx2lib/include"

# SDCC 4 wants the interrupt number in parentheses and the address of a bit as a parenthesised
# expression; the SDCC 2 of the project's era took `__interrupt NAME` and `__at 0x88+1 IE0`. This
# changes the build copy only; nothing changes in function.
sed -i -E 's/__at (0x[0-9A-Fa-f]+) ?\+ ?([0-9]+) /__at (\1+\2) /' fx2lib/include/fx2regs.h
sed -i -E 's/__interrupt ([A-Z_0-9]+)/__interrupt(\1)/' fx2lib/include/*.h $L/*.c $L/interrupts/*.c ./*.c

objs=""
for f in delay eputils gpif i2c serial setupdat; do
	$SDCC -mmcs51 $cinc -c $L/$f.c -o $L/$f.rel
	objs="$objs $L/$f.rel"
done
for f in int4av usbav; do
	$SDAS -glos -Ifx2lib/include $L/$f.rel $L/$f.a51
	objs="$objs $L/$f.rel"
done
for c in $L/interrupts/*.c; do
	r=${c%.c}.rel
	$SDCC -mmcs51 $cinc -c "$c" -o "$r"
	objs="$objs $r"
done
rm -f $L/fx2.lib
$SDAR -rc $L/fx2.lib $objs

mkdir -p build
$SDAS -glos -Ifx2lib/include build/dscr.rel dscr.a51
rels="build/dscr.rel"
for f in fw logic16 fpga gpif_stuff debug_i2c; do
	$SDCC -mmcs51 $cinc -c $f.c -o build/$f.rel
	rels="$rels build/$f.rel"
done
$SDCC -mmcs51 --code-size 0x3c00 --xram-size 0x0200 --xram-loc 0x3c00 \
	-Wl"-b DSCR_AREA=0x3e00" -Wl"-b INT2JT=0x3f00" \
	-o build/logic16.ihx $rels $L/fx2.lib
$MAKEBIN -p < build/logic16.ihx > "$out"
ls -l "$out"
