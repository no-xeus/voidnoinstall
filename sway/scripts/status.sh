#!/bin/bash
# Status line for swaybar (i3bar JSON protocol, with click events).
#
#   [LAN icon] [Wi-Fi icon] [BT icon] [sound icon 40%]  2026-12-03 22:00:00
#
# Icons only. Left-click an icon to show/hide its details next to it
# (LAN: IP, Wi-Fi: SSID + signal, BT: connected devices).
# Greyed-out icon = off / disconnected.
#
# Sound: left-click opens the sound panel, right-click mutes/unmutes,
# scroll wheel changes the volume by 5%. Grey = muted.

# English output, so rfkill/date are parsed and shown the same way.
export LC_ALL=C

LAN=eno1
WIFI=wlp11s0

ON='#ffffff'
OFF='#5c5c5c'

# Font Awesome 6: ethernet / wifi (Free Solid), bluetooth-b (Brands)
ICON_LAN="<span font_family='Font Awesome 6 Free' weight='900'>&#xf796;</span>"
ICON_WIFI="<span font_family='Font Awesome 6 Free' weight='900'>&#xf1eb;</span>"
ICON_BT="<span font_family='Font Awesome 6 Brands'>&#xf294;</span>"
# volume-high / volume-low / volume-off / volume-xmark (muted)
fa() { printf "<span font_family='Font Awesome 6 Free' weight='900'>&#x%s;</span>" "$1"; }
ICON_VOL_HIGH=$(fa f028); ICON_VOL_LOW=$(fa f027)
ICON_VOL_OFF=$(fa f026);  ICON_VOL_MUTE=$(fa f6a9)

# Settings panel (~/Projects/noxsettings-iced): a left-click on the sound
# icon opens it on the Sound page, a second click closes it.
SETTINGS=$HOME/Projects/noxsettings-iced/target/release/noxsettings

# Which blocks are expanded (toggled by clicks)
declare -A open=([lan]=0 [wifi]=0 [bt]=0)

# Escape text for JSON + pango markup
esc() {
    local s=$1
    s=${s//&/&amp;}; s=${s//</&lt;}; s=${s//>/&gt;}
    s=${s//\\/\\\\}; s=${s//\"/\\\"}
    printf '%s' "$s"
}

ipv4() { ip -4 -o addr show dev "$1" 2>/dev/null | awk '{sub("/.*","",$4); print $4; exit}'; }

# Each probe sets <name>_up (0/1) and <name>_info (details text)
probe_lan() {
    if [[ $(cat /sys/class/net/$LAN/operstate 2>/dev/null) == up ]]; then
        lan_up=1; lan_info="$LAN $(ipv4 $LAN)"
    else
        lan_up=0; lan_info="$LAN disconnected"
    fi
}

probe_wifi() {
    if [[ $(cat /sys/class/net/$WIFI/operstate 2>/dev/null) != up ]]; then
        wifi_up=0; wifi_info="Wi-Fi off"; return
    fi
    local ssid q
    ssid=$(wpa_cli -i "$WIFI" status 2>/dev/null | sed -n 's/^ssid=//p')
    [[ -n $ssid ]] || ssid=$(iw dev "$WIFI" link 2>/dev/null | sed -n 's/^\s*SSID: //p')
    # link quality is out of 70 in /proc/net/wireless
    q=$(awk -v i="$WIFI:" '$1==i {sub("\\.","",$3); print int($3*100/70)}' /proc/net/wireless)
    wifi_up=1; wifi_info="${ssid:-?} ${q:-0}% $(ipv4 $WIFI)"
}

probe_bt() {
    bt_up=0
    if [[ ! -d /sys/class/bluetooth/hci0 ]]; then
        bt_info="no adapter"
    elif command -v bluetoothctl >/dev/null; then
        if bluetoothctl show 2>/dev/null | grep -q 'Powered: yes'; then
            local dev
            dev=$(bluetoothctl devices Connected 2>/dev/null | cut -d' ' -f3- | paste -sd, -)
            bt_up=1; bt_info=${dev:-on, nothing connected}
        else
            bt_info="off"
        fi
    elif rfkill -n -o SOFT list bluetooth 2>/dev/null | grep -q '^unblocked'; then
        bt_up=1; bt_info="on (bluez not installed)"
    else
        bt_info="off"
    fi
}

# Default output volume: sets snd_vol (0-150) and snd_mute (0/1)
probe_sound() {
    local out
    out=$(wpctl get-volume @DEFAULT_AUDIO_SINK@ 2>/dev/null) || { snd_vol=; return; }
    # "Volume: 0.40" or "Volume: 0.40 [MUTED]"
    snd_vol=$(awk '{printf "%d", $2*100 + 0.5}' <<<"$out")
    [[ $out == *MUTED* ]] && snd_mute=1 || snd_mute=0
}

sound_block() {
    local icon color=$ON
    if [[ -z $snd_vol ]]; then
        icon=$ICON_VOL_MUTE; color=$OFF; snd_vol='--'
    elif (( snd_mute )); then
        icon=$ICON_VOL_MUTE; color=$OFF
    elif (( snd_vol == 0 )); then icon=$ICON_VOL_OFF
    elif (( snd_vol < 50 )); then icon=$ICON_VOL_LOW
    else icon=$ICON_VOL_HIGH
    fi
    printf '{"name":"sound","full_text":"%s %s%%","markup":"pango","color":"%s","separator":false,"separator_block_width":14}' \
        "$icon" "$snd_vol" "$color"
}

sound_click() { # swaybar button number
    case $1 in
        1) if pgrep -x -u "$USER" noxsettings >/dev/null; then
               pkill -x -u "$USER" noxsettings
           else
               setsid -f "$SETTINGS" sound >/dev/null 2>&1 </dev/null
           fi ;;
        3) wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle ;;
        4) wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+ ;;
        5) wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%- ;;
    esac
}

# One clickable block: icon, plus details when expanded
block() { # name up info icon
    local text=$4
    (( ${open[$1]} )) && text+=" $(esc "$3")"
    printf '{"name":"%s","full_text":"%s","markup":"pango","color":"%s","separator":false,"separator_block_width":14}' \
        "$1" "$text" "$( (( $2 )) && echo $ON || echo $OFF)"
}

printf '{"version":1,"click_events":true}\n[\n'

tick=0
while :; do
    # Network/BT every 5 s (or right after a click), clock every second
    # Sound every second too, so keyboard volume keys show up quickly
    if (( tick % 5 == 0 )); then probe_lan; probe_wifi; probe_bt; fi
    probe_sound
    printf '[%s,%s,%s,%s,{"name":"date","full_text":"%s"}],\n' \
        "$(block lan "$lan_up" "$lan_info" "$ICON_LAN")" \
        "$(block wifi "$wifi_up" "$wifi_info" "$ICON_WIFI")" \
        "$(block bt "$bt_up" "$bt_info" "$ICON_BT")" \
        "$(sound_block)" \
        "$(date +'%Y-%m-%d %X')"

    # Wait up to 1 s for a click event from swaybar on stdin
    read -r -t 1 ev; rc=$?
    if (( rc == 0 )); then
        if [[ $ev =~ \"name\":\ *\"(lan|wifi|bt)\" ]]; then
            n=${BASH_REMATCH[1]}
            open[$n]=$(( ! ${open[$n]} ))
            tick=0; continue
        elif [[ $ev =~ \"name\":\ *\"sound\" && $ev =~ \"button\":\ *([0-9]+) ]]; then
            # Redraw right away, but keep the 5 s network/BT schedule
            sound_click "${BASH_REMATCH[1]}"; continue
        fi
    elif (( rc <= 128 )); then
        exit 0   # stdin closed: swaybar is gone (>128 is just the timeout)
    fi
    (( tick++ ))
done
