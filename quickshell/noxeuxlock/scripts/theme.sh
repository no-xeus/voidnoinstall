#!/usr/bin/env bash
# noxeuxlock theme adapter (SPEC.md section 2), sway port.
#
# Writes one normalized file, ~/.cache/noxeuxlock/theme.json, that the lock
# screen reads. This is the only place that knows where the theme comes from:
#   - colors: ~/.config/noxeuxlock/colors.toml if it exists (flat
#     `key = "#rrggbb"` lines, same keys as an Omarchy colors.toml:
#     background, foreground, accent, selection, ...), else built-in defaults
#   - wallpaper: what sway shows on each output (scripts/wallpaper.sh list)
# Needs: jq.
set -u

CFG="${XDG_CONFIG_HOME:-$HOME/.config}/noxeuxlock"
COLORS="$CFG/colors.toml"
OUT="${XDG_CACHE_HOME:-$HOME/.cache}/noxeuxlock/theme.json"
[[ -r $COLORS ]] || COLORS=/dev/null

# colors.toml is flat `key = "value"` lines; first listed key that is set wins.
color() {
    local def=$1 k v; shift
    for k in "$@"; do
        v=$(sed -nE "s/^[[:space:]]*$k[[:space:]]*=[[:space:]]*\"([^\"]*)\".*/\1/p" "$COLORS" | head -n1)
        [[ -n $v ]] && { printf '%s' "$v"; return; }
    done
    printf '%s' "$def"
}

wallpaper=""
unlock_img="$CFG/unlock.png"; [[ -e $unlock_img ]] || unlock_img=""
name="sway"

# The desktop wallpaper per monitor, decided in one place (wallpaper.sh).
walls=$("${0%/*}/wallpaper.sh" list 2>/dev/null || echo "{}")
[[ -n $(jq -r ".default // empty" <<<"$walls") ]] && wallpaper=$(jq -r .default <<<"$walls")
walls_json=$(jq -c ".outputs // {}" <<<"$walls")

text=$(jq -n \
    --arg name "$name" \
    --arg mode "$(color dark mode)" \
    --arg background "$(color '#101315' background)" \
    --arg darkBackground "$(color '#0c0e10' dark_background background)" \
    --arg foreground "$(color '#cacccc' foreground)" \
    --arg darkForeground "$(color '#4b4e55' dark_foreground)" \
    --arg accent "$(color '#798186' accent)" \
    --arg selection "$(color '#343d41' selection)" \
    --arg muted "$(color '#4b4e55' muted)" \
    --arg warn "$(color '#d9dbdc' yellow orange)" \
    --arg wallpaper "$wallpaper" \
    --argjson wallpapers "$walls_json" \
    --arg unlockImage "$unlock_img" \
    '{name: $name, mode: $mode, background: $background, darkBackground: $darkBackground,
      foreground: $foreground, darkForeground: $darkForeground, accent: $accent,
      selection: $selection, muted: $muted, warn: $warn,
      wallpaper: ($wallpaper | if . == "" then null else . end),   # fallback for monitors not listed below
      wallpapers: $wallpapers,                                      # {output: path}
      unlockImage: ($unlockImage | if . == "" then null else . end)}')

mkdir -p "${OUT%/*}"
[[ -f $OUT && "$(<"$OUT")" == "$text" ]] && exit 0    # unchanged: don't wake the file watcher
printf '%s\n' "$text" > "$OUT.tmp" && mv -f "$OUT.tmp" "$OUT"   # atomic: never half a file
