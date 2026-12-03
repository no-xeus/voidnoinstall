// noxeuxlock: login screen (SPEC.md sections 1 and 5).
//
// Runs as the `_greeter` user under greetd, inside a minimal sway
// (greeter/sway.conf). Installed to /etc/noxeuxlock/greeter/ by
// scripts/greeter-install.sh, together with MainUi.qml, FakeShell.qml,
// Theme.qml and Settings.qml, so it shows the exact same UI as the lock
// screen. It reads only the /etc/noxeuxlock copies of the theme and settings
// (the greeter user can't read your home).
//
// Preview from your desktop, without greetd (no login happens; it quits by
// itself after 30 s, or `pkill -f noxeuxlock/greeter.qml`):
//   qs -p ~/.config/quickshell/noxeuxlock/greeter.qml
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Greetd

ShellRoot {
    id: root

    // Set by greeter/start.sh; unset in preview mode.
    readonly property string etcDir: Quickshell.env("NOXEUXLOCK_ETC") || ""
    readonly property bool preview: !Greetd.available

    Settings {
        id: settings
        path: root.etcDir ? root.etcDir + "/settings.json" : Quickshell.env("HOME") + "/.config/noxeuxlock/settings.json"
        readOnly: true
    }
    Theme {
        id: theme
        jsonPath: root.etcDir ? root.etcDir + "/theme/theme.json"
            : (Quickshell.env("XDG_CACHE_HOME") || Quickshell.env("HOME") + "/.cache") + "/noxeuxlock/theme.json"
        runAdapter: false
    }

    // ---- what MainUi.qml reads from its controller ----
    readonly property bool isGreeter: true
    // Fallback until greeter-info.sh answers (or if it fails): the default user.
    property var users: Quickshell.env("NOXEUXLOCK_DEFAULT_USER") ? [Quickshell.env("NOXEUXLOCK_DEFAULT_USER")] : []
    property int userIndex: 0
    readonly property string user: users.length ? users[userIndex] : ""
    property var sessions: [{ name: "Sway", exec: "sway" }]
    property int sessionIndex: 0
    readonly property var session: sessions[sessionIndex] || null
    readonly property string mainName: {
        const names = Quickshell.screens.map(s => s.name)
        return names.includes(settings.mainMonitor) ? settings.mainMonitor : (names[0] || "")
    }
    property bool checking: false
    property bool unlocking: false
    property bool screenOff: false
    property string authMessage: root.preview ? "Preview: greetd isn't running, nothing will log in" : ""
    property int failCount: 0
    property string kbLayout: ""
    property bool capsLock: false
    readonly property var notif: ({ count: 0, items: [] })
    readonly property var player: null
    signal authFailed()
    function refreshNotifications() {}

    function nextUser() { if (users.length > 1) { userIndex = (userIndex + 1) % users.length; root._reset() } }
    function nextSession() { if (sessions.length > 1) sessionIndex = (sessionIndex + 1) % sessions.length }

    // =====================================================================
    // greetd conversation
    // =====================================================================
    property string _pending: ""
    property bool _awaitingAnswer: false   // greetd asked something, waiting for submit()

    function submit(password) {
        if (root.checking || root.unlocking || root.user === "") return
        if (root.preview) {
            root.authMessage = "Preview: greetd isn't running, nothing will log in"
            root.authFailed()
            return
        }
        root.checking = true
        root.authMessage = ""
        if (root._awaitingAnswer) {          // answer to a follow-up prompt
            root._awaitingAnswer = false
            Greetd.respond(password)
            return
        }
        root._pending = password
        Greetd.createSession(root.user)
    }

    function _reset() {
        if (Greetd.state !== GreetdState.Inactive) Greetd.cancelSession()
        root._pending = ""
        root._awaitingAnswer = false
        root.checking = false
    }

    Connections {
        target: Greetd
        enabled: !root.preview

        function onAuthMessage(message, error, responseRequired, echoResponse) {
            if (!responseRequired) {
                if (message) root.authMessage = message
                return
            }
            if (root._pending !== "") {      // first prompt: the password
                Greetd.respond(root._pending)
                root._pending = ""
                return
            }
            // A second prompt (e.g. expired password -> new password):
            // show it and let the next submit() answer it.
            root.checking = false
            root._awaitingAnswer = true
            root.authMessage = message
            root.authFailed()                // clears + refocuses the field
        }
        function onAuthFailure(message) {
            root._reset()
            root.failCount++
            root.authMessage = "Wrong password"
            root.authFailed()
        }
        function onError(error) {
            console.warn("noxeuxlock-greeter: greetd error:", error)
            root._reset()
            root.authMessage = "Login error, try again"
            root.authFailed()
        }
        function onReadyToLaunch() {
            root.unlocking = true            // MainUi fades out
            launchTimer.restart()
        }
    }
    Timer {
        id: launchTimer
        interval: 380
        onTriggered: {
            const s = root.session || { exec: "sway", name: "Sway" }
            // greetd joins this list with spaces and runs it via `sh -c`, so
            // no quoted arguments here: session.sh (a login bash, so
            // ~/.bash_profile is sourced) just execs the session's words.
            // Quickshell quits after this; run.sh then exits the greeter's
            // sway and greetd starts the session.
            Greetd.launch(["/etc/noxeuxlock/greeter/session.sh"].concat(s.exec.split(/\s+/).filter(w => w)),
                          ["XDG_SESSION_TYPE=wayland", "XDG_SESSION_DESKTOP=" + s.name, "XDG_CURRENT_DESKTOP=" + s.name],
                          true)
        }
    }

    // Users and sessions.
    Process {
        running: true
        command: [Qt.resolvedUrl("scripts/greeter-info.sh").toString().replace(/^file:\/\//, "")]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const d = JSON.parse(text)
                    if (d.users && d.users.length) {
                        root.users = d.users
                        const me = Quickshell.env("NOXEUXLOCK_DEFAULT_USER") || Quickshell.env("USER")
                        root.userIndex = Math.max(0, d.users.indexOf(me))
                    }
                    if (d.sessions && d.sessions.length) root.sessions = d.sessions
                } catch (e) { console.warn("noxeuxlock-greeter: greeter-info.sh:", e) }
            }
        }
    }

    // =====================================================================
    // windows: UI on the main monitor, black elsewhere
    // =====================================================================
    Variants {
        model: Quickshell.screens
        PanelWindow {
            id: win
            required property var modelData
            screen: modelData
            readonly property bool isMain: modelData.name === root.mainName
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "noxeuxlock-greeter"
            WlrLayershell.keyboardFocus: win.isMain
                ? (root.preview ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.Exclusive)
                : WlrKeyboardFocus.None
            color: "black"
            Loader {
                anchors.fill: parent
                active: win.isMain && root.user !== ""
                Component.onCompleted: setSource("MainUi.qml", { ctrl: root, theme: theme, settings: settings })
            }
        }
    }

    Timer { running: root.preview; interval: (parseInt(Quickshell.env("NOXEUXLOCK_PREVIEW_SECONDS")) || 30) * 1000; onTriggered: Qt.quit() }

    // =====================================================================
    // monitors: secondaries off, main off after lockedScreenOffAfter idle
    // =====================================================================
    function _dpms(action, monitor) {
        Quickshell.execDetached(["swaymsg", "output", monitor ? monitor : "*", "power", action])
    }
    Timer {
        running: !root.preview
        interval: 1200
        onTriggered: {
            for (const s of Quickshell.screens)
                if (s.name !== root.mainName && !settings.keepPowered.includes(s.name)) root._dpms("off", s.name)
        }
    }
    IdleMonitor {
        enabled: !root.preview && settings.lockedScreenOffAfter > 0
        timeout: Math.max(settings.lockedScreenOffAfter, 1)
        respectInhibitors: false
        onIsIdleChanged: {
            if (isIdle) { root.screenOff = true; root._dpms("off", root.mainName) }
            else if (root.screenOff) { root.screenOff = false; root._dpms("on", root.mainName) }
        }
    }

    // keyboard layout (sway's active xkb layout, "French" -> "FR") + caps
    // lock (keyboard LEDs: sway's IPC doesn't report it). Same as shell.qml.
    Timer { interval: 1000; repeat: true; running: !root.screenOff; triggeredOnStart: true; onTriggered: kbProc.running = true }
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
}
