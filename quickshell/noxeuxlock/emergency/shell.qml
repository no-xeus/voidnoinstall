// Emergency unlock (see scripts/emergency-unlock.sh). Takes over the session
// lock (sway lets a new client take over a lock whose client died) and
// releases it at once.
import QtQuick
import Quickshell
import Quickshell.Wayland
ShellRoot {
    WlSessionLock {
        id: l
        locked: true
        WlSessionLockSurface { color: "black" }
    }
    Timer { interval: 700; running: true; onTriggered: l.locked = false }
}
