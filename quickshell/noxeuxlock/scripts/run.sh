#!/usr/bin/env bash
# noxeuxlock supervisor for sway on Void (no systemd --user). Replaces the
# old noxeuxlock.service + noxeuxlock-watch.service (see .hyprland-orig/).
#
# Started once per session from the sway config:
#   exec ~/.config/quickshell/noxeuxlock/scripts/run.sh
#
# Keeps two things running for as long as sway does, restarting either one
# a second after it exits:
#   - the lock screen,  qs -c noxeuxlock   (Restart=always: the locker must
#     exist whenever the session does; a restart while locked re-locks)
#   - the logind bridge, scripts/watch.sh  (SUPER+L / idle / before sleep)
#
# A leftover supervisor from a previous sway session (sway doesn't stop what
# it started) is killed first, with everything it started. While
# $XDG_RUNTIME_DIR/noxeuxlock/paused exists the locker is not restarted
# (used by emergency-unlock.sh). Log: ~/.cache/noxeuxlock/run.log
set -u

# Own process group, so the whole tree can be stopped with one kill.
# (setsid execs in place when we're not a group leader: same PID.)
[[ $(ps -o pgid= -p $$ | tr -d ' ') == "$$" ]] || exec setsid "$0" "$@"

dir="$HOME/.config/quickshell/noxeuxlock"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
state="$XDG_RUNTIME_DIR/noxeuxlock"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/noxeuxlock"
mkdir -p "$HOME/.config/noxeuxlock" "$cache" "$state"
exec >"$cache/run.log" 2>&1

if [[ -r $state/run.pid ]]; then
    old=$(<"$state/run.pid")
    if [[ $old != "$$" ]] && kill -0 "$old" 2>/dev/null; then
        echo "stopping previous supervisor $old"
        kill -- "-$old" 2>/dev/null || kill "$old" 2>/dev/null
        sleep 0.5
    fi
fi
rm -f "$state/paused"
echo $$ > "$state/run.pid"

alive() { [[ -S ${SWAYSOCK:-} ]] && swaymsg -t get_version >/dev/null 2>&1; }

supervise() {
    local name=$1; shift
    while alive; do
        if [[ $name == locker && -e $state/paused ]]; then sleep 0.5; continue; fi
        echo "$(date '+%F %T') starting $name"
        "$@"
        echo "$(date '+%F %T') $name exited ($?)"
        sleep 1
    done
}

trap 'trap - TERM INT EXIT; [[ $(cat "$state/run.pid" 2>/dev/null) == "$$" ]] && rm -f "$state/run.pid"; kill 0' TERM INT EXIT

supervise locker qs -c noxeuxlock &
supervise watch "$dir/scripts/watch.sh" &
wait
