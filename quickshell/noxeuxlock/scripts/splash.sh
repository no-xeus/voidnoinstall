#!/usr/bin/env bash
# Shows the login splash (splash.qml) once per sway session.
# Meant for `exec` in the sway config (not exec_always); it still remembers
# the sway instance (its IPC socket) it ran for, so running it twice is safe.
set -u
run="${XDG_RUNTIME_DIR:-/run/user/$UID}/noxeuxlock"
mkdir -p "$run"
sig=${SWAYSOCK:-none}
[[ -r $run/splash && $(<"$run/splash") == "$sig" ]] && exit 0
printf '%s\n' "$sig" > "$run/splash"
exec qs -p "$HOME/.config/quickshell/noxeuxlock/splash.qml"
