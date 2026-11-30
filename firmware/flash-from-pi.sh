#!/bin/sh
# Flash an ELF to the RP2350 over SWD on CM4 GPIO12/13 (JP101/JP102).
set -e
[ $# -eq 1 ] || { echo "usage: $0 <elf>  (or: cargo pi --release --example <name>)" >&2; exit 1; }
exec openocd \
    -c "adapter driver linuxgpiod; adapter gpio swclk 12 -chip 0; adapter gpio swdio 13 -chip 0; transport select swd" \
    -f target/rp2350.cfg \
    -c "program {$1} verify reset exit"
