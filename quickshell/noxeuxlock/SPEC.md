# noxeuxlock — Spec (draft 2, 2026-11-11)

> **Sway / Void Linux port (2026-12-04).** The lock screen now runs under
> sway with elogind and no systemd. What changed from the Hyprland version
> described below:
>
> - `hyprctl` → `swaymsg`: output power (`output <name> power on|off`),
>   output list, keyboard layout (`get_inputs`), game windows (`get_tree`,
>   app_id or X11 class). Sway never wakes outputs on input, so the
>   wake-on-input toggling while locked is gone.
> - Caps Lock comes from the keyboard LEDs (`/sys/class/leds/*::capslock`).
> - Main monitor unplugged → the focused sway output (`get_outputs`).
> - `systemd-inhibit` → `elogind-inhibit`; logind signals and LockedHint
>   work the same through elogind.
> - The two systemd user units (kept in `.hyprland-orig/`) are replaced by
>   `scripts/run.sh`, started with `exec` from the sway config: restarts the
>   locker and watch.sh, replaces a leftover supervisor from the previous
>   session, stops when sway is gone. Log: `~/.cache/noxeuxlock/run.log`.
> - Theme: no Omarchy. Colors from `~/.config/noxeuxlock/colors.toml` if
>   present (same keys), else defaults; optional `~/.config/noxeuxlock/unlock.png`.
>   Wallpaper per output from the sway config's `output … bg` lines
>   (`scripts/wallpaper.sh list`); `wallpaper.sh apply` is a no-op, sway
>   draws the wallpaper itself.
> - Power buttons use `loginctl` instead of `systemctl`.
> - Emergency unlock: pauses run.sh, takes over and releases the lock, powers
>   outputs on, resumes.
>
> - `run.sh` stops everything once sway is gone (watch.sh would otherwise
>   outlive the session on the system bus). Log appended, last 1000 lines.
> - Login screen: greetd runs a minimal **sway** (`greeter/sway.conf`) as
>   Void's `_greeter` user on VT 7, so the agetty consoles stay.
>   `greeter-install.sh` generates `outputs.conf` from the live sway layout
>   and `input.conf` from the sway config's one-line `input` lines, installs
>   with one sudo, and prints the runit commands
>   (`ln -s /etc/sv/greetd /var/service/`). `session.sh` wraps the session
>   in `dbus-run-session` (no systemd user bus). Sway is listed first.
> - Splash: waits for sway's swaybg + swaybar processes (no layer list
>   in sway IPC); started from the sway config
>   (`exec ~/.config/quickshell/noxeuxlock/scripts/splash.sh`).
> - Notifications: mako (started from the sway config).
>   `scripts/notifications.sh` gives the lock screen panels' lockSummary
>   if that runs, else `makoctl list` normalized to the same JSON.
>
> **Tested without Quickshell** (not installed yet): run.sh supervision
> (restart, replace, pause, teardown), the SUPER+L path through elogind,
> the sway config and greeter sway config (`sway -C`), the wallpaper and
> input-line parsers. **Not tested yet:** anything that needs `qs` or `jq`
> (the lock itself, theme.sh, activity.sh, greeter). Notifications: the
> mako fallback parser is tested on both makoctl output formats, not yet
> against a running mako.

Goal: a Windows-like experience. Boot shows a themed login screen; locking
keeps the session and every running app alive; unlock returns to it
seamlessly. One environment (Hyprland) for now. Everything ships as one
tool, **noxeuxlock**: lock UI, login UI, recovery helper, theme adapter and
settings.

Status legend: **[decided]** agreed · **[default]** my proposal, not yet
confirmed · **[open]** needs an answer.

---

## 1. Components

| Piece | What | Runs as | Lives in |
|---|---|---|---|
| Lock screen | Quickshell config `qs -c noxeuxlock`, `WlSessionLock` (ext-session-lock). Separate process from `qs -c panels`. Locker crash ⇒ screen stays locked (`allow_session_lock_restore` already on). | user | `~/.config/quickshell/noxeuxlock/` |
| Login screen | greetd + Quickshell greeter (`Quickshell.Services.Greetd`) in a minimal Hyprland greeter session. Same QML components as the lock screen. | `greeter` | `/etc/greetd/`, `/etc/noxeuxlock/` |
| Idle daemon | hypridle + activity detector (§6). | user | `~/.config/hypr/hypridle.conf` |
| Recovery + auth helper | Root-owned verifier called through PAM. Holds hashed recovery codes, applies the policy (§8), logs use. | root | `/usr/local/lib/noxeuxlock/` |
| Theme adapter | Reads the active theme, writes a normalized `theme.json`, syncs a copy to `/etc/noxeuxlock/` through one NOPASSWD sudoers rule (sync script only, no arguments). | user → root | `~/.config/quickshell/noxeuxlock/theme/` |
| Settings | New **Lock screen** section in the existing settings app (`qs -c settings`), plus a main-monitor picker in the Display section (§3). | user (+ password prompt for policy) | `quickshell/settings/sections/` |

Locking is always triggered by `loginctl lock-session`: SUPER+L, idle, and before sleep. **[decided]**
Switching between desktop environments is out of scope for now. **[decided]**

## 2. Theme **[decided]**

Source = the active theme the user picked:

- colors: `~/.local/state/omarchy/current/theme/colors.toml`
- wallpaper: `~/.local/state/omarchy/current/background`
- optional: `theme/unlock.png`

Only the adapter knows these paths. It re-runs on theme change and pushes the login-screen copy to `/etc/noxeuxlock/theme/`.

## 3. Monitors **[decided]**

- The main monitor comes from the **system settings app**, not hard-coded.
  - The Display section (`DisplaySection.qml`) gets a "Main monitor" picker. Today it has no such concept.
  - The choice is saved to the noxeuxlock settings (§9).
  - Current value: **DP-3**.
  - If the main monitor is unplugged, the focused monitor is used.
- The login screen uses the same monitor layout. The sync copies `~/.config/hypr/monitors.lua` and the main-monitor choice to `/etc/noxeuxlock/`.
- The lock UI shows on the main monitor only.
- Other monitors: black lock surface, then DPMS off. They stay off while locked.
- Main monitor while locked: off after **60 s** without input; input wakes it.
- On unlock, all monitors come back on.

## 4. Lock screen content

**[decided]**

- Media: play/pause and resume of the active MPRIS player. Audio keeps playing on lock.
- Mic: mute/unmute toggle for the default PipeWire source. Nothing auto-mutes.
- Notifications:
  - **Closed state:** shows the notification count, plus only urgent/important notifications (urgency `critical`).
  - **Notification panel:** can be opened from the lock screen to read details.
  - The data comes from the existing Quickshell notification server (`qs -c panels`) through IPC. No second notification daemon.
- Password hint, if one is set (§8).

**[default]**

- Elements: clock and date, avatar and name, password field, Caps Lock warning, keyboard layout indicator.
- Media widget: title + artist, prev/next buttons.
- Background: theme wallpaper, lightly blurred, not a desktop screenshot.
- Single step: password field visible immediately.
- Animations: fade-in/out.
- Settings toggle: "Show notification details while locked". Default **on**, per your choice. Anyone at the locked screen can read them.

**[open]**

- Detailed visual design: mock-up round.

## 5. Login screen **[decided]**

- Same look and components as the lock screen.
- Shows the user picker and session picker in place of the media/notification widgets.
- Has the same hidden recovery button (§7).

## 6. Idle behavior **[decided]**

The session is idle only if nothing is active. Activity means any of:

- user input
- a Wayland idle inhibitor (fullscreen games, video in browsers or mpv)
- a ScreenSaver or systemd idle inhibitor
- a game window (`steam_app_*`, etc.), even when not fullscreen
- an MPRIS player in state `Playing`
- an active voice call (PipeWire capture stream open)

Timeouts, configurable in settings:

| After | Action |
|---|---|
| 5 min | lock |
| 10 min | all monitors off |
| (none) | no auto-suspend |
| before sleep | always lock |

## 7. Emergency recovery **[decided]**

Flow:

1. A hidden 48×48 px area in the bottom-left of the main monitor, opened with a 2 s long-press, opens a fake-shell panel.
2. `unlock --help` lists `--recovery-code <code>`.
3. `unlock --recovery-code XXXX-XXXX-XXXX` unlocks if the code is valid.

It works on both the lock screen and the login screen.

**Recovery codes:**
- Generated with `sudo noxeuxlock recovery generate`, which prints 8 codes of 12 random characters once.
- Only the hashes are stored, in `/etc/noxeuxlock/recovery` (root, 0600).
- Each code works once. `noxeuxlock recovery status` shows how many are left.

**Security rules:**
- The fake shell understands only `help`, `unlock`, `clear` and `exit`. It never executes real programs.
- Verification happens in the root helper via PAM, never in QML.
- Every use is logged to the journal. The next normal unlock shows "unlocked with a recovery code on <date>, N codes left".

**After a recovery-code unlock:**
- The user must set a new password before reaching the desktop, unless that requirement is disabled in settings (`force_password_change`).
- A password-based keyring will not auto-unlock after a recovery login.

## 8. Security policy (configurable) **[decided]**

All values are editable in the settings app's **Lock screen** section. They're stored root-owned in `/etc/noxeuxlock/policy.toml` and enforced by the helper, not by the UI.

Changing the policy asks for your password (polkit), not NOPASSWD. Otherwise any program running as you could silently remove the limits.

| Setting | Shipped default | **This machine** |
|---|---|---|
| Wrong passwords before lockout | 5 | **unlimited** |
| Password lockout duration | 5 min | n/a |
| Wrong recovery codes before lockout | 3 | **unlimited** |
| Recovery lockout duration | 15 min | n/a |
| Delay after a wrong attempt | 2 s | 2 s **[open]** |
| Password hint | off | (your choice) |
| Show hint after N wrong passwords | 3 | 3 |
| Force new password after recovery | on | on |
| Recovery codes generated | 8 | 8 |

**Scope of the limits:** they apply only to noxeuxlock's own PAM services (lock + greetd). This leaves `/etc/security/faillock.conf`, sudo and the text consoles unchanged.

**Hint:** shown on screen to anyone sitting there, so it should not give the password away.

## 9. Settings storage

- User preferences in `~/.config/noxeuxlock/settings.json`:
  - main monitor
  - timeouts
  - notification and media display
  - animations
- Security policy in `/etc/noxeuxlock/policy.toml`: root-owned, changed through `pkexec noxeuxlock policy set ...` (§8).
- The login screen reads the `/etc/noxeuxlock/` copies only.

## 10. Build status (2026-11-11)

**Done (user side, no root needed):**
- theme adapter (`scripts/theme.sh`)
- lock screen (`qs -c noxeuxlock`) with password unlock through user-side PAM (`pam/noxeuxlock`, pam_unix, no try limit)
- SUPER+L → `loginctl lock-session`
- lock before sleep (`scripts/watch.sh`, delay inhibitor)
- main monitor from settings; other monitors turned off while locked, with wake-on-input disabled during the lock
- media and mic controls
- notifications through panels IPC (`lockSummary`)
- idle detection: input + music + games + calls + inhibitors (`scripts/activity.sh`)
- crash re-lock (state file, see below)
- emergency unlock from a TTY/SSH (`scripts/emergency-unlock.sh`)
- login screen, first version (step 6, without recovery): `greeter.qml` reuses `MainUi.qml` in login mode (user + session pickers, power buttons, no media/notifications). Runs in a minimal Hyprland (`greeter/hyprland.lua`) under greetd. Installed/refreshed by `scripts/greeter-install.sh` (stages as the user, one sudo copy to `/etc/noxeuxlock` + `/etc/greetd/config.toml`). Theme sync is manual for now (re-run the script); the NOPASSWD auto-sync comes later.
- lock state moved to `$XDG_RUNTIME_DIR/noxeuxlock/locked` (tmpfs): a crash still re-locks, but a shutdown while locked no longer re-locks right after login
- login splash (`splash.qml`, started once per session by `scripts/splash.sh` from hypr/autostart.lua): starts on the same sharp wallpaper the login screen fades out to, "Welcome" on the main monitor, fades away once wallpapers are set and the bar is mapped (12 s max)
- desktop wallpaper decided in one place, `scripts/wallpaper.sh` (list / apply): Settings > Themes per-screen picks, else the theme background. Applied at login under the splash, replacing Omarchy's theme-default swaybg; used by the lock screen, the settings app and the greeter install

**Placeholders:** the fake shell parses commands, but `--recovery-code` reports "not set up yet" until step 4.

**Next:** steps 2 (Display picker) and 4–7 below.

## 11. Build order

1. Theme adapter + `qs -c noxeuxlock` with password unlock, SUPER+L and lock-before-sleep.
2. Main-monitor picker in Display settings, multi-monitor handling, media/mic controls, notifications.
3. Idle daemon + activity detection.
4. Root helper + PAM + policy file + fake-shell recovery (lock screen first).
5. Lock screen section in the settings app.
6. greetd login screen reusing the components, plus recovery.
7. End-to-end tests: locker crash, unplugged monitor, recovery, forced password change.

Nothing touches `/etc` without the user running the shown `sudo` commands.
