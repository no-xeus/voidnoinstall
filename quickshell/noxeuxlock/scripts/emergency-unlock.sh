#!/usr/bin/env bash
# Emergency unlock for noxeuxlock, for when the lock screen itself is broken.
#
# Run it from a text console (Ctrl+Alt+F2) or over SSH, logged in as the same
# user. That login already required your password, and that user could end
# the session anyway, so this adds no new way in.
#
#   ~/.config/quickshell/noxeuxlock/scripts/emergency-unlock.sh
#
# Then switch back with Ctrl+Alt+F1.
#
# Sway port: run.sh is paused (so it can't restart the locker and re-lock),
# a throwaway client takes over the session lock and releases it, the
# outputs are powered back on, then the locker is resumed unlocked.
set -uo pipefail
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
if [[ -z ${WAYLAND_DISPLAY:-} ]]; then
  WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-[0-9] 2>/dev/null | head -1)")
  export WAYLAND_DISPLAY
fi
if [[ -z ${SWAYSOCK:-} || ! -S ${SWAYSOCK:-} ]]; then
  SWAYSOCK=$(ls -t "$XDG_RUNTIME_DIR"/sway-ipc.*.sock 2>/dev/null | head -1)
  export SWAYSOCK
fi
dir="$HOME/.config/quickshell/noxeuxlock"
state="$XDG_RUNTIME_DIR/noxeuxlock"
mkdir -p "$state"

touch "$state/paused"                       # run.sh: don't restart the locker
pkill -f -- '^qs -c noxeuxlock$' 2>/dev/null
for _ in $(seq 20); do pgrep -f -- '^qs -c noxeuxlock$' >/dev/null || break; sleep 0.1; done
echo 0 > "$state/locked"
timeout 3 qs -p "$dir/emergency/shell.qml" >/dev/null 2>&1
swaymsg 'output * power on' >/dev/null
"$dir/scripts/locked-hint.sh" false >/dev/null 2>&1
rm -f "$state/paused"                       # run.sh starts a fresh, unlocked locker
logger -t noxeuxlock "emergency unlock used from $(tty 2>/dev/null || echo unknown)"
echo "Unlocked. Switch back with Ctrl+Alt+F1."
