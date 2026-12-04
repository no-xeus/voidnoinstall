// The lock UI shown on the main monitor (layout approved in the
// desktop-preview mock-up, ~/Projects/desktop-preview/public/lockscreen.html).
// Other monitors get a plain black lock surface and are turned off.
import QtQuick
import QtQuick.Effects
import Quickshell
import Quickshell.Services.Pipewire

Item {
    id: ui
    required property var ctrl
    required property var theme
    required property var settings

    // Login screen (greeter.qml) vs lock screen (shell.qml): the greeter's
    // controller sets isGreeter and adds users/sessions; media, mic and
    // notifications are lock-screen only (SPEC.md section 5).
    readonly property bool login: ctrl.isGreeter === true

    property string phase: settings.entry === "curtain" ? "curtain" : "password"
    readonly property bool curtain: phase === "curtain"
    property bool panelOpen: false
    property bool shellOpen: false
    property date now: new Date()

    component Icon: Text {
        font.family: "Font Awesome 7 Free"
        font.weight: Font.Black
        color: ui.theme.foreground
    }
    component Card: Rectangle {
        color: Qt.alpha(ui.theme.darkBackground, 0.72)
        border.color: Qt.alpha(ui.theme.foreground, 0.10)
        border.width: 1
        radius: 18
    }
    component RoundButton: Rectangle {
        id: rb
        property string icon
        property bool big: false
        signal clicked()
        width: big ? 54 : 46; height: width; radius: width / 2
        color: big ? ui.theme.foreground : (rbMouse.containsMouse ? Qt.alpha(ui.theme.foreground, 0.10) : "transparent")
        Icon { anchors.centerIn: parent; text: rb.icon; font.pixelSize: 18; color: rb.big ? ui.theme.darkBackground : ui.theme.foreground }
        MouseArea { id: rbMouse; anchors.fill: parent; hoverEnabled: true; onClicked: rb.clicked() }
    }

    Timer { interval: 1000; running: true; repeat: true; onTriggered: ui.now = new Date() }

    function toPassword() {
        ui.phase = "password"
        Qt.callLater(() => pwField.forceActiveFocus())
    }
    function toCurtain() {
        ui.panelOpen = false
        ui.shellOpen = false
        pwField.text = ""
        if (ui.settings.entry !== "curtain") return
        ui.phase = "curtain"
        ui.forceActiveFocus()
    }

    // Keys typed while sway's keyboard focus is on another monitor's lock
    // surface (shell.qml relays them). Same behavior as typing here.
    function remoteKey(key, text, mods) {
        if (ui.ctrl.unlocking) return
        if (ui.shellOpen) { shell.remoteKey(key, text, mods); return }
        if (ui.curtain) { ui.toPassword(); return }          // like Keys.onPressed below
        if (!pwField.enabled) return
        if (key === Qt.Key_Return || key === Qt.Key_Enter) ui.ctrl.submit(pwField.text)
        else if (key === Qt.Key_Escape) { if (pwField.text === "") ui.toCurtain(); else pwField.text = "" }
        else if (key === Qt.Key_Backspace) pwField.text = (mods & Qt.ControlModifier) ? "" : pwField.text.slice(0, -1)
        else if (key === Qt.Key_U && (mods & Qt.ControlModifier)) pwField.text = ""
        else if (text.length && !(mods & (Qt.ControlModifier | Qt.AltModifier)) && text.charCodeAt(0) >= 32) {
            pwField.text += text
            pwField.cursorPosition = pwField.text.length
        }
    }
    Connections {
        target: ui.ctrl
        ignoreUnknownSignals: true          // the greeter's controller has no relayKey
        function onRelayKey(key, text, modifiers) { ui.remoteKey(key, text, modifiers) }
    }

    Connections {
        target: ui.ctrl
        function onAuthFailed() { shake.restart(); pwField.text = ""; pwField.forceActiveFocus() }
        // Screen went dark: back to the clock, like Windows.
        function onScreenOffChanged() { if (ui.ctrl.screenOff) ui.toCurtain() }
    }

    focus: true
    Keys.onPressed: event => {
        if (ui.curtain) { ui.toPassword(); event.accepted = true }
    }
    Component.onCompleted: ui._refocus()

    // The lock surface can receive keyboard focus from the compositor after this
    // item is created; focusing before that is lost, so typed keys would go
    // nowhere. Re-apply focus whenever the window becomes active.
    readonly property bool windowActive: Window.active
    onWindowActiveChanged: if (windowActive) ui._refocus()
    function _refocus() {
        if (ui.shellOpen) return
        if (ui.curtain) ui.forceActiveFocus()
        else pwField.forceActiveFocus()
    }

    // ------------------------------------------------------------ background
    Rectangle { anchors.fill: parent; color: ui.theme.darkBackground }
    Image {
        id: wall
        anchors.fill: parent
        // The wallpaper the desktop shows on this monitor (swaybg / Settings >
        // Themes per-screen pick), falling back to the theme's default.
        source: ui.settings.background === "solid" ? "" : ui.theme.wallpaperFor(ui.ctrl.mainName)
        fillMode: Image.PreserveAspectCrop
        visible: false
        cache: true
    }
    MultiEffect {
        anchors.fill: parent
        source: wall
        visible: ui.settings.background !== "solid" && wall.status === Image.Ready
        autoPaddingEnabled: false
        blurEnabled: true
        blurMax: 64
        // Unlocking clears the blur/dim so it meets the desktop wallpaper.
        blur: ui.ctrl.unlocking ? 0 : (ui.settings.background === "blur" ? 1.0 : 0)
        Behavior on blur { NumberAnimation { duration: 350; easing.type: Easing.OutCubic } }
    }
    // Dim with a black overlay (multiplies every pixel, like CSS
    // brightness(.5) in the mock-up). MultiEffect.brightness is additive: it
    // subtracts a constant, which crushed the dark parts of the wallpaper to
    // pure black and left only the highlights, so the lock looked contrasty.
    Rectangle {
        anchors.fill: parent
        color: "black"
        visible: ui.settings.background !== "solid"
        opacity: ui.ctrl.unlocking ? 0 : (ui.settings.background === "blur" ? 0.5 : 0.38)
        Behavior on opacity { NumberAnimation { duration: 350; easing.type: Easing.OutCubic } }
    }

    // Click anywhere on the clock screen to continue.
    MouseArea {
        anchors.fill: parent
        enabled: ui.curtain
        onClicked: ui.toPassword()
    }

    // ------------------------------------------------------------ content
    Item {
        id: content
        anchors.fill: parent
        opacity: 0
        Component.onCompleted: opacity = ui.ctrl.unlocking ? 0 : 1
        Connections { target: ui.ctrl; function onUnlockingChanged() { content.opacity = ui.ctrl.unlocking ? 0 : 1 } }
        Behavior on opacity { NumberAnimation { duration: 400; easing.type: Easing.OutCubic } }

        // clock: glides up and shrinks when leaving the clock-first screen
        Item {
            id: clockBox
            width: parent.width
            height: 260
            y: ui.curtain ? parent.height * 0.305 : parent.height * 0.139
            Behavior on y { NumberAnimation { duration: 500; easing.type: Easing.OutCubic } }
            Text {
                id: clock
                anchors.horizontalCenter: parent.horizontalCenter
                text: Qt.formatTime(ui.now, "HH:mm")
                color: ui.theme.foreground
                font.pixelSize: 150
                font.weight: Font.ExtraLight
                scale: ui.curtain ? 1.27 : 1
                Behavior on scale { NumberAnimation { duration: 500; easing.type: Easing.OutCubic } }
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.top: clock.bottom
                anchors.topMargin: ui.curtain ? 44 : 10
                Behavior on anchors.topMargin { NumberAnimation { duration: 500; easing.type: Easing.OutCubic } }
                text: Qt.formatDate(ui.now, "dddd d MMMM")
                font.capitalization: Font.Capitalize
                color: ui.theme.foreground
                opacity: 0.8
                font.pixelSize: 30
            }
        }

        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 140
            visible: ui.curtain
            text: ui.login ? "Press any key or click to sign in" : "Press any key or click to unlock"
            color: ui.theme.foreground
            font.pixelSize: 22
            SequentialAnimation on opacity {
                running: ui.curtain
                loops: Animation.Infinite
                NumberAnimation { from: 0.6; to: 0.25; duration: 1200; easing.type: Easing.InOutSine }
                NumberAnimation { from: 0.25; to: 0.6; duration: 1200; easing.type: Easing.InOutSine }
            }
        }

        // ---------------- avatar, name, password
        Column {
            id: center
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height * 0.435 + (ui.curtain ? 28 : 0)
            opacity: ui.curtain ? 0 : 1
            visible: opacity > 0
            spacing: 14
            width: 520
            Behavior on y { NumberAnimation { duration: 450; easing.type: Easing.OutCubic } }
            Behavior on opacity { NumberAnimation { duration: 450; easing.type: Easing.OutCubic } }

            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 120; height: 120; radius: 60
                color: ui.theme.selection
                border.color: ui.theme.accent
                border.width: 3
                Text {
                    anchors.centerIn: parent
                    text: ui.ctrl.user.charAt(0).toUpperCase()
                    color: ui.theme.foreground
                    font.pixelSize: 54
                }
            }
            Row {
                id: nameRow
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 12
                readonly property bool canSwitch: ui.login && ui.ctrl.users.length > 1
                Text {
                    text: ui.ctrl.user
                    color: ui.theme.foreground
                    font.pixelSize: 32
                    font.weight: Font.Medium
                    MouseArea {
                        anchors.fill: parent
                        enabled: nameRow.canSwitch
                        onClicked: { ui.ctrl.nextUser(); pwField.forceActiveFocus() }
                    }
                }
                Text {   // switch-user hint
                    visible: nameRow.canSwitch
                    anchors.verticalCenter: parent.verticalCenter
                    text: "⇄"
                    color: ui.theme.foreground
                    font.pixelSize: 22
                    opacity: 0.6
                }
            }
            // Login screen: session picker (click to cycle).
            Card {
                visible: ui.login
                anchors.horizontalCenter: parent.horizontalCenter
                width: sessText.implicitWidth + 40; height: 36
                Text {
                    id: sessText
                    anchors.centerIn: parent
                    text: ui.login && ui.ctrl.session
                        ? ui.ctrl.session.name + (ui.ctrl.sessions.length > 1 ? "  ▾" : "") : ""
                    color: ui.theme.foreground
                    font.pixelSize: 16
                }
                MouseArea {
                    anchors.fill: parent
                    enabled: ui.login && ui.ctrl.sessions.length > 1
                    onClicked: { ui.ctrl.nextSession(); pwField.forceActiveFocus() }
                }
            }
            Row {
                visible: !ui.login
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 10
                opacity: 0.6
                Icon { text: ""; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter }
                Text { text: "Locked, your session is still running"; color: ui.theme.foreground; font.pixelSize: 17 }
            }

            Item { width: 1; height: 4 }

            Item {
                id: pwBox
                anchors.horizontalCenter: parent.horizontalCenter
                width: 400; height: 56
                property real shakeX: 0
                transform: Translate { x: pwBox.shakeX }
                SequentialAnimation {
                    id: shake
                    loops: 2
                    NumberAnimation { target: pwBox; property: "shakeX"; to: -12; duration: 50 }
                    NumberAnimation { target: pwBox; property: "shakeX"; to: 12; duration: 100 }
                    NumberAnimation { target: pwBox; property: "shakeX"; to: 0; duration: 50 }
                }
                Rectangle {
                    anchors.fill: parent
                    radius: 28
                    color: Qt.alpha(ui.theme.darkBackground, 0.78)
                    border.width: 2
                    border.color: pwField.activeFocus ? ui.theme.accent : ui.theme.muted
                    opacity: ui.ctrl.checking ? 0.55 : 1
                    Behavior on border.color { ColorAnimation { duration: 200 } }
                }
                TextInput {
                    id: pwField
                    anchors.left: parent.left; anchors.leftMargin: 26
                    anchors.right: submitBtn.left; anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    echoMode: TextInput.Password
                    passwordCharacter: "•"
                    enabled: !ui.ctrl.checking && !ui.curtain
                    color: ui.theme.foreground
                    selectionColor: ui.theme.selection
                    font.pixelSize: 20
                    clip: true
                    onAccepted: ui.ctrl.submit(text)
                    Keys.onEscapePressed: {
                        if (text === "") ui.toCurtain()
                        else text = ""
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: pwField.text === ""
                        text: ui.ctrl.checking ? "Checking…" : "Password"
                        color: ui.theme.foreground
                        opacity: 0.45
                        font.pixelSize: 20
                    }
                }
                Rectangle {
                    id: submitBtn
                    anchors.right: parent.right; anchors.rightMargin: 6
                    anchors.verticalCenter: parent.verticalCenter
                    width: 44; height: 44; radius: 22
                    color: ui.theme.accent
                    Icon { anchors.centerIn: parent; text: ""; font.pixelSize: 18; color: ui.theme.darkBackground }
                    MouseArea { anchors.fill: parent; onClicked: ui.ctrl.submit(pwField.text) }
                }
            }

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                height: 26
                text: ui.ctrl.authMessage
                color: ui.theme.warn
                font.pixelSize: 18
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 8
                visible: ui.ctrl.capsLock
                Icon { text: ""; color: ui.theme.warn; font.pixelSize: 16; anchors.verticalCenter: parent.verticalCenter }
                Text { text: "Caps Lock is on"; color: ui.theme.warn; font.pixelSize: 17 }
            }
        }

        // ---------------- music + microphone (bottom center)
        Row {
            id: mediaRow
            readonly property var source: Pipewire.defaultAudioSource
            PwObjectTracker { objects: mediaRow.source ? [mediaRow.source] : [] }
            readonly property bool micMuted: !!(source && source.audio && source.audio.muted)

            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 70 - (ui.curtain ? 28 : 0)
            spacing: 14
            opacity: ui.curtain ? 0 : 1
            visible: !ui.login && opacity > 0
            Behavior on opacity { SequentialAnimation { PauseAnimation { duration: ui.curtain ? 0 : 80 } NumberAnimation { duration: 450; easing.type: Easing.OutCubic } } }
            Behavior on anchors.bottomMargin { NumberAnimation { duration: 450; easing.type: Easing.OutCubic } }

            Card {
                visible: ui.ctrl.player !== null
                width: 480; height: 84
                Row {
                    anchors.fill: parent
                    anchors.leftMargin: 14; anchors.rightMargin: 14
                    spacing: 14
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 56; height: 56; radius: 10
                        color: ui.theme.selection
                        Icon { anchors.centerIn: parent; text: ""; font.pixelSize: 22; color: ui.theme.accent }
                    }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 480 - 28 - 56 - 14 - (46 + 54 + 46 + 3 * 14)
                        Text {
                            width: parent.width
                            text: ui.ctrl.player ? (ui.ctrl.player.trackTitle || ui.ctrl.player.identity) : ""
                            color: ui.theme.foreground
                            font.pixelSize: 19
                            elide: Text.ElideRight
                        }
                        Text {
                            width: parent.width
                            text: ui.ctrl.player ? [ui.ctrl.player.trackArtist, ui.ctrl.player.identity].filter(x => x).join(" · ") : ""
                            color: ui.theme.foreground
                            opacity: 0.6
                            font.pixelSize: 15
                            elide: Text.ElideRight
                        }
                    }
                    RoundButton {
                        anchors.verticalCenter: parent.verticalCenter
                        icon: ""
                        opacity: ui.ctrl.player && ui.ctrl.player.canGoPrevious ? 1 : 0.35
                        onClicked: if (ui.ctrl.player && ui.ctrl.player.canGoPrevious) ui.ctrl.player.previous()
                    }
                    RoundButton {
                        anchors.verticalCenter: parent.verticalCenter
                        big: true
                        icon: ui.ctrl.player && ui.ctrl.player.isPlaying ? "" : ""
                        onClicked: if (ui.ctrl.player && ui.ctrl.player.canTogglePlaying) ui.ctrl.player.togglePlaying()
                    }
                    RoundButton {
                        anchors.verticalCenter: parent.verticalCenter
                        icon: ""
                        opacity: ui.ctrl.player && ui.ctrl.player.canGoNext ? 1 : 0.35
                        onClicked: if (ui.ctrl.player && ui.ctrl.player.canGoNext) ui.ctrl.player.next()
                    }
                }
            }
            Card {
                visible: mediaRow.source !== null
                width: 84; height: 84
                border.color: mediaRow.micMuted ? ui.theme.warn : Qt.alpha(ui.theme.foreground, 0.10)
                Icon {
                    anchors.centerIn: parent
                    text: mediaRow.micMuted ? "" : ""
                    color: mediaRow.micMuted ? ui.theme.warn : ui.theme.foreground
                    font.pixelSize: 26
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: if (mediaRow.source && mediaRow.source.audio) mediaRow.source.audio.muted = !mediaRow.source.audio.muted
                }
            }
        }

        // ---------------- notifications (top right): count + urgent only
        Column {
            anchors.right: parent.right; anchors.rightMargin: 40
            anchors.top: parent.top; anchors.topMargin: 36
            spacing: 12
            width: 420
            visible: !ui.panelOpen && !ui.login

            Card {
                anchors.right: parent.right
                width: bellRow.implicitWidth + 36; height: 46
                Row {
                    id: bellRow
                    anchors.centerIn: parent
                    spacing: 12
                    Icon { text: ""; font.pixelSize: 18; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "Notifications"; color: ui.theme.foreground; font.pixelSize: 18; anchors.verticalCenter: parent.verticalCenter }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(countText.implicitWidth + 20, 28); height: 24; radius: 12
                        color: ui.theme.accent
                        Text { id: countText; anchors.centerIn: parent; text: ui.ctrl.notif.count; color: ui.theme.darkBackground; font.pixelSize: 16; font.weight: Font.Bold }
                    }
                }
                MouseArea { anchors.fill: parent; onClicked: { ui.panelOpen = true; ui.ctrl.refreshNotifications() } }
            }
            Repeater {
                model: ui.curtain ? [] : ui.ctrl.notif.items.filter(n => n.urgency === 2).slice(0, 3)
                delegate: NotifCard { required property var modelData; entry: modelData; width: 420 }
            }
        }

        // ---------------- keyboard layout + optional power buttons
        Row {
            anchors.right: parent.right; anchors.rightMargin: 40
            anchors.bottom: parent.bottom; anchors.bottomMargin: 40
            spacing: 10
            opacity: ui.curtain ? 0 : 1
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 450 } }
            Card {
                visible: ui.ctrl.kbLayout !== ""
                width: kbRow.implicitWidth + 28; height: 40
                Row {
                    id: kbRow
                    anchors.centerIn: parent
                    spacing: 8
                    Icon { text: ""; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: ui.ctrl.kbLayout.toUpperCase(); color: ui.theme.foreground; font.pixelSize: 16 }
                }
            }
            Repeater {
                model: (ui.settings.powerButtons || ui.login) ?[["", "suspend"], ["", "reboot"], ["", "poweroff"]] : []
                delegate: RoundButton {
                    required property var modelData
                    icon: modelData[0]
                    color: Qt.alpha(ui.theme.darkBackground, 0.72)
                    onClicked: Quickshell.execDetached(["loginctl", modelData[1]])   // elogind
                }
            }
        }
    }

    // ---------------- notification panel (details)
    Rectangle {
        id: panel
        width: 470
        height: parent.height
        x: ui.panelOpen ? parent.width - width : parent.width + 10
        visible: x < parent.width
        Behavior on x { NumberAnimation { duration: 250; easing.type: Easing.OutCubic } }
        color: Qt.alpha(ui.theme.darkBackground, 0.92)
        Rectangle { width: 1; height: parent.height; color: Qt.alpha(ui.theme.foreground, 0.12) }

        Column {
            anchors.fill: parent
            anchors.margins: 30
            anchors.topMargin: 36
            spacing: 12
            Item {
                width: parent.width; height: 46
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 12
                    Icon { text: ""; font.pixelSize: 20; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: "Notifications"; color: ui.theme.foreground; font.pixelSize: 22 }
                }
                RoundButton { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; icon: ""; onClicked: ui.panelOpen = false }
            }
            Text {
                visible: ui.ctrl.notif.items.length === 0
                text: "No unread notifications"
                color: ui.theme.foreground; opacity: 0.6; font.pixelSize: 17
            }
            ListView {
                width: parent.width
                height: parent.height - 46 - 12 - 40
                clip: true
                spacing: 12
                model: ui.ctrl.notif.items
                delegate: NotifCard { required property var modelData; entry: modelData; width: ListView.view.width }
            }
            Text { text: "Read-only while locked. Dismiss after unlocking."; color: ui.theme.foreground; opacity: 0.5; font.pixelSize: 15 }
        }
    }

    component NotifCard: Card {
        id: nc
        property var entry
        readonly property bool urgent: entry.urgency === 2
        readonly property bool details: ui.settings.notificationDetails || urgent
        height: ncCol.implicitHeight + 28
        border.color: urgent ? ui.theme.warn : Qt.alpha(ui.theme.foreground, 0.10)
        Column {
            id: ncCol
            anchors.left: parent.left; anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14; anchors.leftMargin: 18; anchors.rightMargin: 18
            spacing: 2
            Text {
                text: (nc.urgent ? "⚠ " : "") + (nc.entry.app || "") + (nc.urgent ? " · urgent" : "")
                color: nc.urgent ? ui.theme.warn : ui.theme.foreground
                opacity: nc.urgent ? 1 : 0.6
                font.pixelSize: 14
            }
            Text {
                width: parent.width
                visible: nc.details
                text: nc.entry.summary || ""
                color: ui.theme.foreground
                font.pixelSize: 18
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }
            Text {
                width: parent.width
                text: nc.details ? (nc.entry.body || "") : "Unlock to read"
                visible: text !== ""
                color: ui.theme.foreground
                opacity: 0.75
                font.pixelSize: 15
                wrapMode: Text.Wrap
                maximumLineCount: 3
                elide: Text.ElideRight
                textFormat: Text.PlainText
            }
        }
    }

    // ---------------- hidden recovery area (bottom-left, long-press 2 s)
    MouseArea {
        width: 48; height: 48
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        pressAndHoldInterval: 2000
        onPressAndHold: ui.shellOpen = true
    }

    FakeShell {
        id: shell
        visible: ui.shellOpen
        anchors.left: parent.left; anchors.leftMargin: 40
        anchors.bottom: parent.bottom; anchors.bottomMargin: 40
        theme: ui.theme
        user: ui.ctrl.user
        onCloseRequested: { ui.shellOpen = false; if (!ui.curtain) pwField.forceActiveFocus(); else ui.forceActiveFocus() }
    }
}
