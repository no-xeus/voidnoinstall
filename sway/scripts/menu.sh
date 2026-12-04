#!/bin/bash
# App launcher for $mod+r: wmenu-run, but it also lists installed apps by name
# (from their .desktop files) on top of the commands in $PATH.
#
# wmenu-run only knows $PATH, so apps that only ship a .desktop file (every
# Flatpak: Discord, Zen, ...) never showed up. The list is rebuilt on every
# run, so anything installed or removed (flatpak, xbps, ~/.local) shows up
# right away; no daemon needed.
#
# Apps start through gtk-launch (handles Exec field codes, Terminal=true,
# working dir); anything else typed is run as a command, like wmenu-run.
set -u

data_dirs="${XDG_DATA_HOME:-$HOME/.local/share}:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
# Flatpak's export dirs, in case the session was started without
# /etc/profile.d/flatpak.sh.
data_dirs="$data_dirs:$HOME/.local/share/flatpak/exports/share:/var/lib/flatpak/exports/share"

declare -A seen=() app=()   # desktop id -> 1 ; menu label -> desktop id
labels=()

IFS=: read -ra dirs <<< "$data_dirs"
for d in "${dirs[@]}"; do
    base="$d/applications"
    [[ -d $base ]] || continue
    while IFS= read -r -d '' f; do
        # Desktop id: path below applications/ with / turned into -
        id=${f#"$base"/}; id=${id//\//-}
        # First dir in XDG order wins (a user copy hides the system one).
        [[ -n ${seen[$id]:-} ]] && continue
        seen[$id]=1
        # Only the [Desktop Entry] group (actions have their own Name=).
        name=$(awk -F= '
            /^\[/ { main = ($0 == "[Desktop Entry]"); next }
            !main { next }
            $1 == "Name" && name == "" { name = substr($0, 6) }
            ($1 == "NoDisplay" || $1 == "Hidden") && $2 == "true" { hide = 1 }
            $1 == "Type" && $2 != "Application" { hide = 1 }
            END { if (!hide && name != "") print name }' "$f")
        [[ -n $name ]] || continue
        # Two apps with the same name: tell them apart by id.
        [[ -n ${app[$name]:-} ]] && name="$name (${id%.desktop})"
        app[$name]=$id
        labels+=("$name")
    done < <(find -L "$base" -name '*.desktop' -print0 2>/dev/null)
done

choice=$(
    {
        printf '%s\n' "${labels[@]}" | sort -f
        # Same command list wmenu-run shows.
        IFS=: read -ra bins <<< "$PATH"
        find -L "${bins[@]}" -maxdepth 1 -type f -perm -u+x -printf '%f\n' 2>/dev/null | sort -u
    } | wmenu -i -p run "$@"
) || exit 0
[[ -n $choice ]] || exit 0

if [[ -n ${app[$choice]:-} ]]; then
    exec swaymsg -q exec "env XDG_DATA_DIRS='$data_dirs' gtk-launch ${app[$choice]%.desktop}"
else
    exec swaymsg -q exec -- "$choice"
fi
