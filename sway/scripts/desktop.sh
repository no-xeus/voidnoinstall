#!/bin/sh
# Per-monitor desktops, ported from hypr/desktops.lua.
#
# Every monitor has its own desktops 1..$DESKTOPS instead of sharing sway's
# global workspace numbers. Monitor k owns the workspaces (k-1)*10 + n,
# named "<id>:<n>" (e.g. "11:2" = desktop 2 of monitor 2); the bar strips the
# number so it only shows "2".
#
#   desktop.sh focus N        go to desktop N of the focused monitor
#   desktop.sh move N         move window there and follow it
#   desktop.sh move-silent N  move window there, stay here
#   desktop.sh monitor K      focus monitor K (mouse goes with it)
#   desktop.sh send K         send window to monitor K's current desktop

# Number of desktops per monitor (Hyprland: Settings > Workspaces)
DESKTOPS=3

# Monitors in order (k = 1, 2, ...): "make model serial", as in the sway
# config's $primary / $secondary.
MONITORS='HKC OVERSEAS LIMITED 24E3 0000000000001
BNQ BenQ EX240N ETX8P03703SL0'

# Position (1-based) of a monitor description in $MONITORS, or empty
index_of() {
    printf '%s\n' "$MONITORS" | grep -nxF -- "$1" | cut -d: -f1
}

# Description of the focused output, from: Output DP-3 'make model serial' (focused)
focused_desc() {
    swaymsg -p -t get_outputs | sed -n "s/^Output [^ ]* '\(.*\)' (focused)\$/\1/p"
}

# Workspace name of desktop N on the focused monitor
ws_name() {
    n=$1
    [ "$n" -ge 1 ] && [ "$n" -le "$DESKTOPS" ] || exit 0
    k=$(index_of "$(focused_desc)")
    [ -n "$k" ] || k=1   # unknown monitor: behave like monitor 1
    printf '%s:%s' $(( (k - 1) * 10 + n )) "$n"
}

monitor_desc() {
    printf '%s\n' "$MONITORS" | sed -n "${1}p"
}

case $1 in
    focus)       ws=$(ws_name "$2"); [ -n "$ws" ] && swaymsg -q workspace "$ws" ;;
    move)        ws=$(ws_name "$2"); [ -n "$ws" ] && swaymsg -q "move container to workspace $ws; workspace $ws" ;;
    move-silent) ws=$(ws_name "$2"); [ -n "$ws" ] && swaymsg -q move container to workspace "$ws" ;;
    monitor)     d=$(monitor_desc "$2"); [ -n "$d" ] && swaymsg -q focus output "\"$d\"" ;;
    send)        d=$(monitor_desc "$2"); [ -n "$d" ] && swaymsg -q move container to output "\"$d\"" ;;
    *) echo "usage: $0 focus|move|move-silent N | monitor|send K" >&2; exit 1 ;;
esac
