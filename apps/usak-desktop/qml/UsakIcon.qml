import QtQuick
import QtQuick.Controls as Controls

// Kirigami.Icon yerine QtQuick yazı tabanlı simge: KDE simge paketi
// olmayan masaüstlerinde de görünür kalır.
Item {
    id: root

    property string source: ""
    property color color: theme.textColor
    implicitWidth: 24
    implicitHeight: 24

    UsakTheme {
        id: theme
    }

    readonly property string glyph: {
        switch (root.source) {
        case "network-connect":
            return "●"
        case "network-disconnect":
            return "○"
        case "dialog-error":
            return "⚠"
        case "dialog-information":
            return "ℹ"
        case "view-refresh":
            return "↻"
        case "audio-input-microphone":
            return "🎙"
        case "settings-configure":
            return "⚙"
        case "preferences-system":
            return "⚙"
        case "go-home":
            return "⌂"
        case "view-conversation-balloon":
            return "💬"
        case "application-exit":
            return "⏻"
        default:
            return "•"
        }
    }

    Controls.Label {
        anchors.centerIn: parent
        text: root.glyph
        color: root.color
        font.pixelSize: Math.max(12, Math.round(Math.min(root.width, root.height) * 0.72))
    }
}
