#!/bin/bash -l
# Starts the session picked on the login screen: session.sh <Exec words...>
# A login bash (-l in the shebang) sources /etc/profile and ~/.bash_profile,
# the same environment as logging in on the text console.
#
# Why a script: greetd joins the launch command list into one string and
# runs it through `sh -c`, so quoting like `bash -lc "exec ..."` falls apart
# (bash ran a bare `exec`, exited at once, and you landed back on the login
# screen). Plain words passed to this script survive that join.
#
# Void has no systemd user bus: give the session its own D-Bus session bus,
# the same as typing `dbus-run-session sway` on the console.
if [[ -z ${DBUS_SESSION_BUS_ADDRESS:-} ]] && command -v dbus-run-session >/dev/null; then
    exec dbus-run-session "$@"
fi
exec "$@"
