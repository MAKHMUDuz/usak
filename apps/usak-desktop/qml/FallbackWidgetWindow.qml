import QtQuick
import QtQuick.Window
import org.usak.desktop

// Layer-shell olmayan masaüstleri (X11, GNOME Wayland, ...) için yedek widget
// penceresi: çerçevesiz, şeffaf, her zaman üstte, odak çalmayan normal pencere.
// X11'de kenara yaslanır; Wayland'da kompozitör konumu belirler.
Window {
    id: root

    property QtObject appRoot
    property QtObject workspace
    property QtObject widgetSettings

    signal openSettingsRequested()
    signal openConversationRequested()
    signal quitRequested()

    visible: true
    color: "transparent"
    title: "USAK Widget"
    width: appRoot.widgetWidth
    height: appRoot.widgetHeight
    flags: Qt.Window
           | Qt.WindowStaysOnTopHint
           | Qt.FramelessWindowHint
           | Qt.Tool
           | Qt.WindowDoesNotAcceptFocus

    x: {
        const s = root.screen
        if (!s) {
            return 0
        }
        return s.virtualX + s.width - root.width - widgetSettings.margin
    }
    y: {
        const s = root.screen
        if (!s) {
            return 0
        }
        if (widgetSettings.vertical === "top") {
            return s.virtualY + widgetSettings.margin
        }
        if (widgetSettings.vertical === "bottom") {
            return s.virtualY + s.height - root.height - widgetSettings.margin
        }
        return s.virtualY + Math.round((s.height - root.height) / 2)
    }

    WidgetView {
        anchors.fill: parent
        workspace: root.workspace
        widgetSettings: root.widgetSettings
        artSize: root.appRoot.artSize
        reduceMotion: root.widgetSettings.reduceMotion

        onOpenSettingsRequested: root.openSettingsRequested()
        onOpenConversationRequested: root.openConversationRequested()
        onQuitRequested: root.quitRequested()
    }
}
