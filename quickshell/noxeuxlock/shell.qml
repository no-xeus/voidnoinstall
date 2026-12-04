// noxeuxlock: lock screen (qs -c noxeuxlock). See SPEC.md next to this file.
//
// Sway port (Void Linux, elogind, no systemd). Runs under scripts/run.sh
// (started from the sway config), separate from any bar/panel process, so a
// crash elsewhere never takes the lock down. If this process dies while
// locked, sway keeps the session locked (red screen) and lets a new client
// take the lock over: run.sh restarts us and we re-lock from
// $XDG_RUNTIME_DIR/noxeuxlock/locked.
//
// There is deliberately no IPC call that unlocks. Only a successful PAM
// check (password now, recovery code in build step 4) calls _unlock().
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pam
import Quickshell.Services.Mpris

ShellRoot {
    id: root

    Settings { id: settings }
    Theme { id: theme }

    readonly property string home: Quickshell.env("HOME")
    readonly property string user: Quickshell.env("USER")
    readonly property string dir: home + "/.config/quickshell/noxeuxlock"
    // Lock state in the runtime dir (tmpfs, wiped at logout/reboot): a crash
    // re-locks, but a shutdown while locked doesn't re-lock after the next
    // login through the login screen.
    readonly property string stateDir: (Quickshell.env("XDG_RUNTIME_DIR") || "/run/user/" + Quickshell.env("UID")) + "/noxeuxlock"

    // ---- lock state ----
    property bool locked: false
    property bool unlocking: false        // fade-out before the surface goes away
    property string mainName: ""          // monitor showing the lock UI
    property string lockReason: ""
    property bool screenOff: false        // main monitor off while locked
    property bool _secondaryOffBroken: false

    // ---- auth ----
    property bool checking: false
    property string authMessage: ""
    property int failCount: 0
    property string _pending: ""
    signal authFailed()
    // Keys typed on another monitor's lock surface (see KeyRelay below).
    signal relayKey(int key, string text, int modifiers)

    // ---- info shown on the lock screen ----
    property string kbLayout: ""
    property bool capsLock: false
    property var notif: ({ count: 0, items: [] })
    readonly property var player: {
        const ps = Mpris.players.values
        return ps.find(p => p.isPlaying) || ps[0] || null
    }
    readonly property bool musicPlaying: Mpris.players.values.some(p => p.isPlaying)

    // =====================================================================
    // lock / unlock
    // =====================================================================
    function lock(reason) {
        if (root.locked) return
        root.lockReason = reason || "manual"
        const names = Quickshell.screens.map(s => s.name)
        // Main monitor unplugged: start on the first screen, then move to the
        // focused one as soon as sway tells us which (focusedProc).
        root.mainName = names.includes(settings.mainMonitor) ? settings.mainMonitor : (names[0] || "")
        if (!names.includes(settings.mainMonitor)) focusedProc.running = true
        theme.refresh()
        root.authMessage = ""
        root.failCount = 0
        root.screenOff = false
        root.unlocking = false
        root.locked = true
        stateFile.setText("1\n")
        Quickshell.execDetached([root.dir + "/scripts/locked-hint.sh", "true"])
        kbProc.running = true
        root.refreshNotifications()
        secondaryOffTimer.restart()
        console.info("noxeuxlock: locked (" + root.lockReason + "), main monitor " + root.mainName)
    }

    function _unlock() {
        root.unlocking = true                 // MainUi fades out, blur clears
        unlockTimer.restart()
    }
    Timer {
        id: unlockTimer
        interval: 380
        onTriggered: {
            root.locked = false
            root.unlocking = false
            root.screenOff = false
            stateFile.setText("0\n")
            Quickshell.execDetached([root.dir + "/scripts/locked-hint.sh", "false"])
            root._wakeOffMonitors()
            console.info("noxeuxlock: unlocked")
        }
    }

    WlSessionLock {
        id: sessionLock
        locked: root.locked

        WlSessionLockSurface {
            id: surf
            color: "black"
            readonly property bool isMain: surf.screen !== null && surf.screen.name === root.mainName
            Loader {
                anchors.fill: parent
                active: surf.isMain
                // Initial properties (not bindings on a sourceComponent), so
                // ctrl/theme/settings exist before MainUi's own bindings run.
                Component.onCompleted: setSource("MainUi.qml", { ctrl: root, theme: theme, settings: settings })
            }
            // Sway gives keyboard focus to whichever lock surface maps first
            // (not the focused output, not the one under the cursor) and
            // never moves it on click, so the keys may well land on a black
            // surface of another monitor. Pass them on to the UI on the main
            // monitor instead of losing them.
            Item {
                id: relay
                anchors.fill: parent
                enabled: !surf.isMain
                focus: !surf.isMain
                Keys.onPressed: event => {
                    root.relayKey(event.key, event.text, event.modifiers)
                    event.accepted = true
                }
                readonly property bool windowActive: Window.active
                onWindowActiveChanged: if (windowActive && !surf.isMain) relay.forceActiveFocus()
                Component.onCompleted: if (!surf.isMain) relay.forceActiveFocus()
            }
        }
    }

    // Crash recovery: re-lock if the previous instance died while locked.
    FileView {
        id: stateFile
        path: "file://" + root.stateDir + "/locked"
        printErrors: false
        property bool _checked: false
        onLoaded: {
            if (_checked) return
            _checked = true
            if (text().trim() === "1") root.lock("restore")
        }
        onLoadFailed: _checked = true
    }

    // =====================================================================
    // password check (PAM, config in ./pam/noxeuxlock)
    // =====================================================================
    function submit(password) {
        if (root.checking || !root.locked || root.unlocking || password === "") return
        root._pending = password
        root.checking = true
        root.authMessage = ""
        pam.start()
    }

    PamContext {
        id: pam
        configDirectory: root.dir + "/pam"
        config: "noxeuxlock"
        user: root.user
        onPamMessage: {
            if (pam.responseRequired) {
                pam.respond(root._pending)
                root._pending = ""
            }
        }
        onCompleted: result => {
            root.checking = false
            root._pending = ""
            if (result === PamResult.Success) {
                root._unlock()
            } else {
                root.failCount++
                root.authMessage = "Wrong password"
                root.authFailed()
            }
        }
        onError: error => {
            root.checking = false
            root._pending = ""
            root.authMessage = "Authentication error, try again"
            console.warn("noxeuxlock: PAM error:", PamError.toString(error))
            root.authFailed()
        }
    }

    // =====================================================================
    // monitors
    // =====================================================================
    // Sway: `output <name> power on|off`. Unlike Hyprland, sway never wakes
    // an output on input by itself, so there's no wake-on-input setting to
    // toggle while locked: we power the main monitor back on ourselves
    // (lockedIdle below), and everything comes back on at unlock.
    function _dpms(action, monitor) {
        Quickshell.execDetached(["swaymsg", "output", monitor ? monitor : "*", "power", action])
    }
    // Power on only the outputs that are actually off, so an output that
    // stayed on is never sent a redundant power command.
    function _wakeOffMonitors() { if (!wakeProc.running) wakeProc.running = true }
    Process {
        id: wakeProc
        command: ["swaymsg", "-r", "-t", "get_outputs"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    for (const m of JSON.parse(text))
                        if (m.active && m.power === false) root._dpms("on", m.name)
                } catch (e) { root._dpms("on", "") }
            }
        }
    }
    // Main monitor not connected: show the lock UI on the focused output.
    Process {
        id: focusedProc
        command: ["swaymsg", "-r", "-t", "get_outputs"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const f = JSON.parse(text).find(m => m.focused)
                    if (f && root.locked && Quickshell.screens.some(s => s.name === f.name)) root.mainName = f.name
                } catch (e) {}
            }
        }
    }
    // Monitors in settings.keepPowered stay on behind the black lock
    // surface: some screens (the BenQ here) drop their hotplug line when
    // woken from power-off, so the compositor sees an unplug + replug on
    // every unlock (workspaces bounce, bars get rebuilt).
    function _secondariesOff() {
        if (!root.locked || root._secondaryOffBroken) return
        let any = false
        for (const s of Quickshell.screens) {
            if (s.name === root.mainName || settings.keepPowered.includes(s.name)) continue
            root._dpms("off", s.name)
            any = true
        }
        if (any) verifyTimer.restart()
    }
    Timer { id: secondaryOffTimer; interval: 1200; onTriggered: root._secondariesOff() }

    // Safety net: if targeting one monitor ever turns off the main one too,
    // stop doing it for this session instead of leaving the user in the dark.
    Timer { id: verifyTimer; interval: 1500; onTriggered: monitorsProc.running = true }
    Process {
        id: monitorsProc
        command: ["swaymsg", "-r", "-t", "get_outputs"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const main = JSON.parse(text).find(m => m.name === root.mainName)
                    if (main && main.power === false && !root.screenOff && root.locked) {
                        console.warn("noxeuxlock: per-monitor DPMS also turned off the main monitor; keeping all monitors on")
                        root._secondaryOffBroken = true
                        root._dpms("on", "")
                    }
                } catch (e) {}
            }
        }
    }

    // =====================================================================
    // idle (SPEC.md section 6)
    // =====================================================================
    property real _quietSince: 0

    // Auto-lock: no input for lockAfter AND nothing active (music, game,
    // call, idle inhibitor). Fullscreen/video Wayland inhibitors keep this
    // monitor from ever going idle in the first place.
    IdleMonitor {
        id: lockIdle
        enabled: !root.locked && settings.lockAfter > 0
        timeout: Math.max(settings.lockAfter, 1)
        respectInhibitors: true
        onIsIdleChanged: {
            if (!isIdle) return
            root._quietSince = Date.now() - settings.lockAfter * 1000
            root.checkActivity()
        }
    }
    Timer {
        interval: 15000
        repeat: true
        running: lockIdle.isIdle && !root.locked
        onTriggered: root.checkActivity()
    }
    function checkActivity() {
        if (root.musicPlaying) { root._decide(true); return }
        if (!activityProc.running) activityProc.running = true
    }
    function _decide(active) {
        if (!lockIdle.isIdle || root.locked) return
        if (active) { root._quietSince = Date.now(); return }
        if (Date.now() - root._quietSince >= settings.lockAfter * 1000) root.lock("idle")
    }
    Process {
        id: activityProc
        command: [root.dir + "/scripts/activity.sh"]
            .concat(settings.callsCountAsActivity ? ["--calls"] : [])
            .concat(settings.gameClasses)
        stdout: StdioCollector {
            onStreamFinished: {
                let active = false
                try { active = JSON.parse(text).active } catch (e) {}
                root._decide(active || root.musicPlaying)
            }
        }
    }

    // Screens off while unlocked. Music doesn't block this (not visual);
    // video and games do, through their inhibitors.
    IdleMonitor {
        id: offIdle
        enabled: !root.locked && settings.screenOffAfter > 0
        timeout: Math.max(settings.screenOffAfter, 1)
        respectInhibitors: true
        onIsIdleChanged: root._dpms(isIdle ? "off" : "on", "")
    }

    // While locked: main monitor off after lockedScreenOffAfter without
    // input, woken by any input. Inhibitors are ignored: a video left
    // playing behind the lock shouldn't keep the screen lit.
    IdleMonitor {
        id: lockedIdle
        enabled: root.locked && settings.lockedScreenOffAfter > 0
        timeout: Math.max(settings.lockedScreenOffAfter, 1)
        respectInhibitors: false
        onIsIdleChanged: {
            if (isIdle) {
                root.screenOff = true
                root._dpms("off", root.mainName)
            } else if (root.screenOff) {
                root.screenOff = false
                root._dpms("on", root.mainName)
            }
        }
    }

    // =====================================================================
    // lock-screen info: keyboard layout / caps lock, notifications
    // =====================================================================
    Timer { interval: 1000; repeat: true; running: root.locked && !root.screenOff; onTriggered: kbProc.running = true }
    // Layout: sway's active xkb layout of the first real keyboard, shown as
    // a short code ("French" -> "FR"). Caps Lock: sway's IPC doesn't report
    // it, so read the keyboard LEDs instead (any capslock LED lit).
    Process {
        id: kbProc
        command: ["swaymsg", "-r", "-t", "get_inputs"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const kbs = JSON.parse(text).filter(x => x.type === "keyboard" && x.xkb_active_layout_name)
                    const k = kbs.find(x => !/power|video|hotkey|button/i.test(x.name)) || kbs[0]
                    root.kbLayout = k ? root._layoutCode(k.xkb_active_layout_name) : ""
                } catch (e) {}
            }
        }
        onExited: capsProc.running = true
    }
    function _layoutCode(name) {
        const known = { "French": "fr", "English (US)": "us", "English (UK)": "gb", "German": "de",
                        "Belgian": "be", "Spanish": "es", "Italian": "it", "Dutch": "nl" }
        return known[name] || name.slice(0, 2)
    }
    Process {
        id: capsProc
        command: ["sh", "-c", "cat /sys/class/leds/*::capslock/brightness 2>/dev/null"]
        stdout: StdioCollector {
            onStreamFinished: root.capsLock = text.split("\n").some(l => l.trim() !== "" && l.trim() !== "0")
        }
    }

    // Notifications come from the panels' own notification server
    // (qs -c panels, IpcHandler "notifications" -> lockSummary). Nothing is
    // written to disk; polled only while locked. Not running under sway yet:
    // the call just fails and the lock screen shows no notifications.
    function refreshNotifications() { if (!notifProc.running) notifProc.running = true }
    Timer { interval: 5000; repeat: true; running: root.locked; onTriggered: root.refreshNotifications() }
    Process {
        id: notifProc
        command: ["qs", "-c", "panels", "ipc", "call", "notifications", "lockSummary"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const d = JSON.parse(text.trim())
                    if (d && Array.isArray(d.items)) root.notif = d
                } catch (e) {
                    // panels not running / older panels without lockSummary
                }
            }
        }
    }

    // =====================================================================
    IpcHandler {
        target: "noxeuxlock"
        function lock(reason: string): void { root.lock(reason || "ipc") }
        function status(): string {
            return JSON.stringify({ locked: root.locked, main: root.mainName, reason: root.lockReason, screenOff: root.screenOff })
        }
    }
}
