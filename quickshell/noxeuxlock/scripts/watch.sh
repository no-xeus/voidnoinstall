#!/usr/bin/env bash
# noxeuxlock-watch: bridges logind (elogind on Void) to the lock screen
# (SPEC.md section 1). Started and restarted by scripts/run.sh.
#
#   Session.Lock signal (loginctl lock-session: SUPER+L, other tools) -> lock
#   Manager.PrepareForSleep(true)  -> lock, wait until locked, then release
#                                     our sleep-delay inhibitor so suspend goes on
#   Manager.PrepareForSleep(false) -> resumed: take the inhibitor again
#
# The lock screen itself (qs -c noxeuxlock) never unlocks from here: there
# is deliberately no IPC path to unlock.
set -uo pipefail

# Lock state lives in the runtime dir (tmpfs, wiped at logout/reboot) so a
# shutdown while locked does not re-lock right after the next login.
STATE="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/noxeuxlock"
mkdir -p "$STATE"

lock() { qs -c noxeuxlock ipc call noxeuxlock lock "$1" >/dev/null 2>&1; }
is_locked() { [[ "$(cat "$STATE/locked" 2>/dev/null)" == 1 ]]; }

inhibit_pid=""
take_inhibitor() {
  if [[ -n $inhibit_pid ]] && kill -0 "$inhibit_pid" 2>/dev/null; then return; fi
  elogind-inhibit --what=sleep --mode=delay --who=noxeuxlock \
    --why="Lock the screen before sleep" sleep infinity &
  inhibit_pid=$!
}
release_inhibitor() {
  [[ -n $inhibit_pid ]] && kill "$inhibit_pid" 2>/dev/null
  inhibit_pid=""
}
trap 'release_inhibitor' EXIT

# Our graphical session's object path, e.g. /org/freedesktop/login1/session/_31
session_id=$(loginctl show-user "$USER" -p Display --value 2>/dev/null)
SESSION=""
if [[ -n $session_id ]]; then
  SESSION=$(busctl --system call org.freedesktop.login1 /org/freedesktop/login1 \
    org.freedesktop.login1.Manager GetSession s "$session_id" 2>/dev/null | awk '{print $2}' | tr -d '"')
fi

take_inhibitor

while read -r line; do
  case "$line" in
    *"org.freedesktop.login1.Session.Lock ()"*)
      # Only our own session (any session if we couldn't resolve it).
      if [[ -z $SESSION || $line == "$SESSION:"* ]]; then lock manual; fi ;;
    *"org.freedesktop.login1.Manager.PrepareForSleep (true"*)
      lock sleep
      for _ in $(seq 30); do is_locked && break; sleep 0.1; done
      sleep 0.3          # let the lock surface reach the screen before sleeping
      release_inhibitor ;;
    *"org.freedesktop.login1.Manager.PrepareForSleep (false"*)
      take_inhibitor ;;
  esac
done < <(gdbus monitor --system --dest org.freedesktop.login1)
