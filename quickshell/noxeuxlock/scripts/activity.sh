#!/usr/bin/env bash
# noxeuxlock activity check (SPEC.md section 6).
#
# Called by the lock screen when the keyboard/mouse have been idle long enough
# to auto-lock. Prints JSON {"active": bool, "reasons": [...]}: anything listed
# means "someone is still using this machine, don't lock yet".
#
# Covered here:
#   - game windows (sway app_id, or X11 class/instance for XWayland, matching
#     one of the given regexes)
#   - an open microphone capture stream (voice call), monitor sources excluded
#     so audio visualizers like cava don't count
#   - logind "idle" block inhibitors
# Covered elsewhere: music (MPRIS, checked in QML) and fullscreen/video
# inhibitors (Wayland idle-inhibit, respected by the IdleMonitor itself).
#
# Usage: activity.sh [--calls] [GAME_CLASS_REGEX ...]     Needs: jq.
set -u

calls=false; patterns=()
for a in "$@"; do [[ $a == --calls ]] && calls=true || patterns+=("$a"); done

reasons=()
add() { while IFS= read -r r; do [[ -n $r ]] && reasons+=("$r"); done; }

# Games: client class (or initial class) matching any regex.
if ((${#patterns[@]})); then
    add < <(timeout 4 swaymsg -r -t get_tree 2>/dev/null | jq -r --args '
        ($ARGS.positional) as $p
        | [.. | objects | select(.pid? and (.type == "con" or .type == "floating_con"))
            | (.app_id // .window_properties.class // .window_properties.instance // "")]
        | unique | .[] as $c
        | select($c != "" and any($p[]; . as $re | $c | test($re)))
        | "game:\($c)"' "${patterns[@]}" 2>/dev/null)
fi

# Calls: a real app holding the microphone open.
if $calls; then
    sources=$(timeout 4 pactl -f json list sources 2>/dev/null || echo '[]')
    add < <(timeout 4 pactl -f json list source-outputs 2>/dev/null | jq -r --argjson src "${sources:-[]}" '
        ($src | map({key: (.index|tostring), value: (.name // "")}) | from_entries) as $names
        | .[] | (.properties // {}) as $p | ($p["application.name"] // "") as $app
        | select((.corked | not)
            # streams that open a capture but are not a person talking
            and ([$app] | inside(["PulseAudio Volume Control","pavucontrol","cava","Quickshell","quickshell"]) | not)
            and $p["media.name"] != "Peak detect"
            # PipeWire filter nodes (echo-cancel, voice isolation): no client app
            and ($app != "" or ($p["application.process.binary"] // "") != "")
            and $p["stream.capture.sink"] != "true"            # recording a speaker monitor
            and (($names[(.source|tostring)] // "") | endswith(".monitor") | not))
        | "mic:\(if $app != "" then $app else ($p["application.process.binary"] // "?") end)"' 2>/dev/null)
fi

# logind idle inhibitors in block mode.
add < <(timeout 4 busctl --system --json=short call org.freedesktop.login1 /org/freedesktop/login1 \
        org.freedesktop.login1.Manager ListInhibitors 2>/dev/null | jq -r '
    .data[0][]? | select((.[0] | split(":") | index("idle")) and .[3] == "block") | "inhibit:\(.[1])"' 2>/dev/null)

jq -cn '$ARGS.positional | {active: (length > 0), reasons: .}' --args "${reasons[@]}"
