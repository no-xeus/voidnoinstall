#!/usr/bin/env bash
# The desktop wallpaper, per monitor (sway port).
#
#   wallpaper.sh list    print {"default": path, "outputs": {name: path}}
#   wallpaper.sh apply   no-op under sway (kept for callers of the old script)
#
# Under sway the wallpaper is set by sway itself, through `output <match> bg
# <file> <mode>` lines: in ~/.config/sway/config and in the files it includes
# from your home (noxsettings.conf, written by Settings > Displays). This
# reads those lines in config order (later lines win, like in sway) and maps
# each match ("*", a connector name, or "make model serial") to the outputs
# connected right now. Only image backgrounds count (not `bg #rrggbb solid_color`).
# Needs: jq, swaymsg.
set -u

SWAYCFG="${XDG_CONFIG_HOME:-$HOME/.config}/sway/config"
# output <match> ... bg|background <file> ...   (match/file may be "quoted")
BG_RE='^output[[:space:]]+("[^"]+"|[^[:space:]]+)[[:space:]]+(.*[[:space:]])?(bg|background)[[:space:]]+("[^"]+"|[^[:space:]]+)'

# Print "match<TAB>file" for every `output ... bg ...` line, following
# include lines that point into $HOME (system config.d is skipped).
bg_lines() {
    local f=$1 line inc
    [[ -r $f ]] || return 0
    while IFS= read -r line || [[ -n $line ]]; do
        line="${line#"${line%%[![:space:]]*}"}"
        [[ $line == \#* || -z $line ]] && continue
        if [[ $line =~ ^include[[:space:]]+(.+)$ ]]; then
            inc="${BASH_REMATCH[1]}"; inc="${inc/#\~/$HOME}"; inc="${inc//\$HOME/$HOME}"
            [[ $inc == "$HOME"/* ]] || continue
            for g in $inc; do bg_lines "$g"; done
            continue
        fi
        if [[ $line =~ $BG_RE ]]; then
            local m="${BASH_REMATCH[1]}" p="${BASH_REMATCH[4]}"
            m="${m//\"/}"; p="${p//\"/}"; p="${p/#\~/$HOME}"; p="${p//\$HOME/$HOME}"
            [[ -f $p ]] || continue                # solid color, or a file that's gone
            printf '%s\t%s\n' "$m" "$p"
        fi
    done < "$f"
}

list() {
    local outs; outs=$(swaymsg -r -t get_outputs 2>/dev/null || echo '[]')
    bg_lines "$SWAYCFG" | jq -cRn --argjson outs "$outs" '
        reduce (inputs | split("\t") | {m: .[0], p: .[1]}) as $l ({default: null, outputs: {}};
            if $l.m == "*" then
                # like sway: a later "*" line overrides earlier per-output ones
                .default = $l.p | .outputs |= with_entries(.value = $l.p)
            else
                reduce ($outs[] | select(.name == $l.m or "\(.make) \(.model) \(.serial)" == $l.m) | .name) as $n
                    (.; .outputs[$n] = $l.p)
            end)'
}

case ${1:-} in
    list) list ;;
    apply) exit 0 ;;
    *) echo "usage: $0 list | apply" >&2; exit 2 ;;
esac
