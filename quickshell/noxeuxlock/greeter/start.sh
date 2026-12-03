#!/usr/bin/env bash
# greetd's default_session command (/etc/greetd/config.toml), run as the
# `_greeter` user. Its home isn't writable, so sway and Quickshell get a
# private, writable one.
export HOME=/var/lib/noxeuxlock-greeter
export XDG_CACHE_HOME=$HOME/.cache XDG_CONFIG_HOME=$HOME/.config
export XDG_STATE_HOME=$HOME/.local/state XDG_DATA_HOME=$HOME/.local/share
export NOXEUXLOCK_ETC=/etc/noxeuxlock
[[ -r /etc/noxeuxlock/greeter/env ]] && . /etc/noxeuxlock/greeter/env   # NOXEUXLOCK_DEFAULT_USER, cursor
exec sway --config /etc/noxeuxlock/greeter/sway.conf
