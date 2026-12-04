#!/bin/sh
# Build noxsettings. Pass "run" to start it after building.
set -e
cd "$(dirname "$0")"

# Odin's raylib bindings link with -lX11, which needs the libX11.so link from
# libX11-devel. Without it installed, point the linker at the runtime library.
LIBDIR=
if [ ! -e /usr/lib/libX11.so ]; then
    mkdir -p build/lib
    ln -sf /usr/lib/libX11.so.6 build/lib/libX11.so
    LIBDIR=-extra-linker-flags:-L"$PWD/build/lib"
fi

odin build src -out:noxsettings -o:speed -vet -strict-style $LIBDIR
[ "$1" = run ] && exec ./noxsettings
exit 0
