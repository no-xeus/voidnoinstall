# voidnoinstall: dotfiles

Sway desktop config for **Void Linux** (runit, elogind, no systemd).
Successor of [archnoinstall](https://github.com/no-xeus/archnoinstall)
(Arch + Hyprland + Quickshell).

- `sway/`: sway config, per-monitor desktops (`scripts/desktop.sh`), bar
  status (`scripts/status.sh`); `noxsettings.conf` is written by noxsettings
- `quickshell/noxeuxlock/`: lock screen, ported from Hyprland to sway
  (see the note at the top of its `SPEC.md`), started by `scripts/run.sh`
  from the sway config. Needs `quickshell` and `jq`.
- `noxeuxlock/settings.json`: lock screen preferences
- `nvim/`, `foot/`, `btop/`, `noxfm/`, `xdg-desktop-portal/`,
  `glib-2.0/`, `user-dirs.*`

`void-packages-full.txt`: installed packages (`xbps-query -l`)

`.gitignore` is an allow-list: new folders have to be opted in.
