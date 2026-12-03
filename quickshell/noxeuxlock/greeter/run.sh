#!/usr/bin/env bash
# Started by the greeter's Hyprland (hyprland.lua). Runs the Quickshell
# greeter; when it quits (login succeeded, or it crashed) exit the
# compositor. greetd then starts the chosen session, or restarts the greeter.
qs -p /etc/noxeuxlock/greeter/greeter.qml
hyprctl dispatch 'hl.dsp.exit()'
