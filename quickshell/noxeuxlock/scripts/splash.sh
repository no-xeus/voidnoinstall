#!/usr/bin/env bash
# Shows the login splash (splash.qml) once per Hyprland session.
# Called from hypr/autostart.lua; a `hyprctl reload` re-running autostart
# must not show it again, so it remembers the Hyprland instance it ran for.
set -u
run="${XDG_RUNTIME_DIR:-/run/user/$UID}/noxeuxlock"
mkdir -p "$run"
sig=${HYPRLAND_INSTANCE_SIGNATURE:-none}
[[ -r $run/splash && $(<"$run/splash") == "$sig" ]] && exit 0
printf '%s\n' "$sig" > "$run/splash"
exec qs -p "$HOME/.config/quickshell/noxeuxlock/splash.qml"
