import QtQuick
import Quickshell
import Quickshell.Io

// Reads the normalized theme written by scripts/theme.sh (SPEC.md section 2).
// refresh() re-runs the adapter; it's called at startup and on every lock,
// so a theme switched since the last lock is picked up before the lock shows.
QtObject {
    id: root

    property color background: "#101315"
    property color darkBackground: "#0c0e10"
    property color foreground: "#cacccc"
    property color darkForeground: "#4b4e55"
    property color accent: "#798186"
    property color selection: "#343d41"
    property color muted: "#4b4e55"
    property color warn: "#d9dbdc"
    property string wallpaper: ""         // theme default (file:// URL)
    property var wallpapers: ({})         // {output: file:// URL} from the desktop
    function wallpaperFor(output) { return root.wallpapers[output] || root.wallpaper }

    readonly property string _cache: (Quickshell.env("XDG_CACHE_HOME") || Quickshell.env("HOME") + "/.cache") + "/noxeuxlock"

    // The login screen sets jsonPath to the /etc/noxeuxlock copy and
    // runAdapter to false: it can't read the user's theme files.
    property string jsonPath: root._cache + "/theme.json"
    property bool runAdapter: true

    function refresh() { if (root.runAdapter) root._adapter.running = true; else root._file.reload() }

    property Process _adapter: Process {
        command: [Quickshell.env("HOME") + "/.config/quickshell/noxeuxlock/scripts/theme.sh"]
        running: root.runAdapter
        onExited: root._file.reload()
    }

    property FileView _file: FileView {
        path: "file://" + root.jsonPath
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            try {
                const d = JSON.parse(text())
                for (const k of ["background", "darkBackground", "foreground", "darkForeground", "accent", "selection", "muted", "warn"])
                    if (d[k]) root[k] = d[k]
                root.wallpaper = d.wallpaper ? "file://" + d.wallpaper : ""
                const w = {}
                for (const k in (d.wallpapers || {})) w[k] = "file://" + d.wallpapers[k]
                root.wallpapers = w
            } catch (e) {
                console.warn("noxeuxlock: bad theme.json:", e)
            }
        }
    }
}
