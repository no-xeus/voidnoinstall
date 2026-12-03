import QtQuick
import Quickshell
import Quickshell.Io

// User preferences (SPEC.md section 9): ~/.config/noxeuxlock/settings.json.
// Written with defaults on first run; watched, so edits (by hand now, by the
// settings app's "Lock screen" section later) apply without a restart.
// Security policy (tries, recovery) is NOT here: it will live root-owned in
// /etc/noxeuxlock/policy.toml (build step 4).
QtObject {
    id: root

    readonly property var defaults: ({
        v: 1,
        mainMonitor: "DP-3",          // also set from Settings > Display later
        entry: "curtain",             // "curtain" (clock first) | "single"
        background: "blur",           // "blur" | "sharp" | "solid"
        powerButtons: false,
        notificationDetails: true,    // allow reading details while locked
        lockAfter: 300,               // s idle (nothing active) before locking, 0 = never
        screenOffAfter: 600,          // s idle before screens off when unlocked, 0 = never
        lockedScreenOffAfter: 60,     // s without input on the lock screen before main goes off
        keepPowered: [],              // monitors never powered off while locked (black screen
                                      // instead): for screens that hotplug when woken from DPMS
        callsCountAsActivity: true,   // open mic stream blocks auto-lock
        gameClasses: ["^steam_app_", "^gamescope$"]
    })
    property var data: defaults

    function _get(k) { return root.data[k] !== undefined ? root.data[k] : root.defaults[k] }
    readonly property string mainMonitor: _get("mainMonitor")
    readonly property string entry: _get("entry")
    readonly property string background: _get("background")
    readonly property bool powerButtons: _get("powerButtons")
    readonly property bool notificationDetails: _get("notificationDetails")
    readonly property int lockAfter: _get("lockAfter")
    readonly property int screenOffAfter: _get("screenOffAfter")
    readonly property int lockedScreenOffAfter: _get("lockedScreenOffAfter")
    readonly property var keepPowered: _get("keepPowered")
    readonly property bool callsCountAsActivity: _get("callsCountAsActivity")
    readonly property var gameClasses: _get("gameClasses")

    // The login screen points this at the /etc/noxeuxlock copy, read-only.
    property string path: Quickshell.env("HOME") + "/.config/noxeuxlock/settings.json"
    property bool readOnly: false

    property FileView _file: FileView {
        path: "file://" + root.path
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            try {
                root.data = Object.assign({}, root.defaults, JSON.parse(text()))
            } catch (e) {
                console.warn("noxeuxlock: settings.json is not valid JSON, using defaults:", e)
                root.data = root.defaults
            }
        }
        // First run: create the file so it's discoverable and editable.
        onLoadFailed: if (!root.readOnly) setText(JSON.stringify(root.defaults, null, 2) + "\n")
    }
}
