// The recovery panel's "shell" (SPEC.md section 7). It is a parser for a
// fixed list of built-in commands and never runs real programs.
// Recovery-code verification arrives in build step 4 (root helper + PAM);
// until then `unlock --recovery-code` says so instead of pretending.
import QtQuick

Rectangle {
    id: sh
    required property var theme
    required property string user
    signal closeRequested()

    width: 860; height: 440
    radius: 10
    color: Qt.alpha("#050607", 0.95)
    border.color: "#2a2d30"
    readonly property string mono: "CaskaydiaCove Nerd Font Mono"
    readonly property string prompt: user + "@noxeuxlock:~$"

    property var lines: []
    function out(text, kind) { sh.lines = sh.lines.concat([{ text: text, kind: kind || "" }]) }

    onVisibleChanged: {
        if (!visible) return
        if (sh.lines.length === 0) out("Type 'help' for available commands.", "dim")
        input.text = ""
        input.forceActiveFocus()
    }

    // Keys relayed from another monitor's lock surface (MainUi.remoteKey).
    function remoteKey(key, text, mods) {
        if (key === Qt.Key_Return || key === Qt.Key_Enter) { sh.run(input.text); input.text = "" }
        else if (key === Qt.Key_Escape) sh.closeRequested()
        else if (key === Qt.Key_Backspace) input.text = input.text.slice(0, -1)
        else if (text.length && !(mods & (Qt.ControlModifier | Qt.AltModifier)) && text.charCodeAt(0) >= 32) input.text += text
    }

    function run(line) {
        out(sh.prompt + " " + line, "cmd")
        const args = line.trim().split(/\s+/).filter(a => a)
        const cmd = args.shift()
        if (!cmd) return
        if (cmd === "help") {
            out("Commands:\n  help     show this list\n  unlock   unlock this session (see 'unlock --help')\n  clear    clear the screen\n  exit     close this panel")
        } else if (cmd === "clear") {
            sh.lines = []
        } else if (cmd === "exit") {
            sh.lines = []
            sh.closeRequested()
        } else if (cmd === "unlock") {
            if (args[0] === "--help" || args[0] === "-h") {
                out("Usage: unlock [OPTION]\nUnlock without the account password.\n\n  --recovery-code <code>   one-time recovery code (XXXX-XXXX-XXXX)\n  -h, --help               show this help\n\nCodes are created with 'sudo noxeuxlock recovery generate'.\nEach code works once. Every use is logged.")
            } else if (args[0] === "--recovery-code") {
                if (!args[1]) out("unlock: --recovery-code needs a value", "bad")
                else out("unlock: recovery codes are not set up on this machine yet", "bad")
            } else {
                out(args[0] ? "unlock: unknown option '" + args[0] + "'" : "unlock: missing option", "bad")
                out("Try 'unlock --help'.")
            }
        } else {
            out(cmd + ": command not found", "bad")
        }
    }

    ListView {
        id: view
        anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
        anchors.bottom: inputRow.top
        anchors.margins: 20; anchors.bottomMargin: 4
        clip: true
        model: sh.lines
        onCountChanged: positionViewAtEnd()
        delegate: Text {
            required property var modelData
            width: ListView.view.width
            text: modelData.text
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            font.family: sh.mono
            font.pixelSize: 19
            color: modelData.kind === "bad" ? "#e0a070" : modelData.kind === "cmd" ? "#c9cbcd" : "#c9cbcd"
            opacity: modelData.kind === "dim" ? 0.55 : 1
        }
    }

    Row {
        id: inputRow
        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
        anchors.margins: 20; anchors.bottomMargin: 16
        spacing: 10
        Text { text: sh.prompt; color: sh.theme.accent; font.family: sh.mono; font.pixelSize: 19 }
        TextInput {
            id: input
            width: parent.width - x
            color: "#c9cbcd"
            font.family: sh.mono
            font.pixelSize: 19
            onAccepted: { sh.run(text); text = "" }
            Keys.onEscapePressed: sh.closeRequested()
        }
    }
}
