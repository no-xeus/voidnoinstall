#!/usr/bin/env bash
# noxeuxlock login screen: lists users and sessions as JSON for greeter.qml.
#   {"users": ["anza", ...], "sessions": [{"name": "Hyprland", "exec": "..."}]}
# Users: UID 1000-59999 with a real login shell.
# Sessions: /usr/share/wayland-sessions/*.desktop whose program is installed
# (so hyprland-uwsm is skipped while uwsm isn't). hyprland.desktop first.
# Needs: jq.
set -u

users=$(getent passwd | awk -F: '$3 >= 1000 && $3 < 60000 && $7 !~ /(nologin|false)$/ {print $1}' |
    jq -R . | jq -sc .)

field() { sed -nE "s/^$1=(.*)/\1/p" "$2" | head -n1; }
sessions='[]'
for f in /usr/share/wayland-sessions/hyprland.desktop /usr/share/wayland-sessions/*.desktop; do
    [[ -r $f ]] || continue
    [[ $(field Hidden "$f") == true || $(field NoDisplay "$f") == true ]] && continue
    name=$(field Name "$f"); exec=$(field Exec "$f"); try=$(field TryExec "$f")
    [[ -n $name && -n $exec ]] || continue
    prog=${try:-${exec%% *}}
    command -v "$prog" >/dev/null 2>&1 || continue
    # Exec field codes (%U etc.) mean nothing for a session; drop them.
    exec=$(sed -E 's/ ?%[fFuUdDnNickvm]//g' <<<"$exec")
    sessions=$(jq -c --arg n "$name" --arg e "$exec" --arg f "${f##*/}" \
        'if any(.[]; .file == $f) then . else . + [{name: $n, exec: $e, file: $f}] end' <<<"$sessions")
done

jq -nc --argjson u "$users" --argjson s "$sessions" '{users: $u, sessions: $s}'
