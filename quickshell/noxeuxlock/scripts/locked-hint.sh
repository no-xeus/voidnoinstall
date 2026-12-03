#!/usr/bin/env bash
# Tells logind whether our session is locked (LockedHint), so other tools
# (loginctl, idle daemons, the login screen later) see the real state.
# Usage: locked-hint.sh true|false
set -euo pipefail
id=$(loginctl show-user "$USER" -p Display --value)
path=$(busctl --system call org.freedesktop.login1 /org/freedesktop/login1 \
  org.freedesktop.login1.Manager GetSession s "$id" | awk '{print $2}' | tr -d '"')
busctl --system call org.freedesktop.login1 "$path" org.freedesktop.login1.Session SetLockedHint b "$1"
