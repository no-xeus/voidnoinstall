// noxeuxlock login splash: covers the desktop while the session starts, so
// you never see a black screen, the theme's default wallpaper flashing, or
// the bar popping in. Started once per session by scripts/splash.sh (from
// hypr/autostart.lua).
//
// The login screen ends on your sharp wallpaper (blur and dim clear as it
// fades out), so this starts on that same image with a "Welcome" line on the
// main monitor, then fades away once the desktop is ready:
//   - wallpaper.sh apply --login has finished (per-screen wallpapers set), and
//   - the main monitor has its wallpaper and bar layers mapped,
// or after 12 s at the latest. Input passes through; it never takes focus.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Hyprland

ShellRoot {
    id: root

    Settings { id: settings }
    Theme { id: theme }

    readonly property string dir: Quickshell.env("HOME") + "/.config/quickshell/noxeuxlock"
    readonly property string user: Quickshell.env("USER")
    readonly property string mainName: {
        const names = Quickshell.screens.map(s => s.name)
        return names.includes(settings.mainMonitor) ? settings.mainMonitor
            : (Hyprland.focusedMonitor ? Hyprland.focusedMonitor.name : (names[0] || ""))
    }

    property bool wallpaperDone: false
    property bool layersReady: false
    property bool minShown: false
    property bool leaving: false
    readonly property bool ready: wallpaperDone && layersReady && minShown
    onReadyChanged: if (ready) root.leave()

    function leave() {
        if (root.leaving) return
        root.leaving = true
        quitTimer.start()
    }

    // Per-screen wallpapers, replacing Omarchy's theme-default swaybg.
    Process {
        running: true
        command: [root.dir + "/scripts/wallpaper.sh", "apply", "--login"]
        onExited: root.wallpaperDone = true
    }

    // Main monitor has its wallpaper (swaybg: "wallpaper") and bar mapped.
    Timer {
        interval: 250; repeat: true; running: !root.layersReady
        onTriggered: if (!layersProc.running) layersProc.running = true
    }
    Process {
        id: layersProc
        command: ["hyprctl", "layers", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const mon = JSON.parse(text)[root.mainName]
                    if (!mon) return
                    const ns = []
                    for (const lvl in mon.levels) for (const l of mon.levels[lvl]) ns.push(l.namespace)
                    if (ns.includes("wallpaper") && (ns.includes("waybar") || ns.some(n => n.startsWith("panels"))))
                        root.layersReady = true
                } catch (e) {}
            }
        }
    }

    Timer { running: true; interval: 900; onTriggered: root.minShown = true }
    Timer { running: true; interval: 12000; onTriggered: root.leave() }    // never stuck
    Timer { id: quitTimer; interval: 700; onTriggered: Qt.quit() }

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
            WlrLayershell.namespace: "noxeuxlock-splash"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            color: "transparent"

            Item {
                id: body
                anchors.fill: parent
                opacity: root.leaving ? 0 : 1
                Behavior on opacity { NumberAnimation { duration: 600; easing.type: Easing.InOutCubic } }

                Rectangle { anchors.fill: parent; color: theme.darkBackground }
                Image {
                    anchors.fill: parent
                    source: theme.wallpaperFor(win.modelData.name)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: false        // first frame already has it
                    cache: false
                }

                Column {
                    visible: win.isMain
                    anchors.centerIn: parent
                    spacing: 18
                    opacity: 0
                    Component.onCompleted: opacity = 1
                    Behavior on opacity { NumberAnimation { duration: 450; easing.type: Easing.OutCubic } }

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 96; height: 96; radius: 48
                        color: Qt.alpha(theme.darkBackground, 0.72)
                        border.color: Qt.alpha(theme.foreground, 0.18)
                        border.width: 1
                        Text {
                            anchors.centerIn: parent
                            text: root.user.charAt(0).toUpperCase()
                            color: theme.foreground
                            font.pixelSize: 40; font.weight: Font.DemiBold
                        }
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Welcome"
                        color: theme.foreground
                        font.pixelSize: 30; font.weight: Font.Light
                        style: Text.Raised; styleColor: Qt.alpha("black", 0.35)
                    }
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 9
                        Repeater {
                            model: 3
                            Rectangle {
                                required property int index
                                width: 8; height: 8; radius: 4
                                color: theme.foreground
                                opacity: 0.25
                                SequentialAnimation on opacity {
                                    loops: Animation.Infinite
                                    PauseAnimation { duration: index * 180 }
                                    NumberAnimation { to: 0.9; duration: 360; easing.type: Easing.OutQuad }
                                    NumberAnimation { to: 0.25; duration: 360; easing.type: Easing.InQuad }
                                    PauseAnimation { duration: (2 - index) * 180 }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
