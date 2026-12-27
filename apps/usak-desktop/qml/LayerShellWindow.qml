import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import org.usak.desktop

// Sağ kenarda, diğer pencerelerin üstünde duran şeffaf layer-shell widget'ı.
// Yalnızca layer-shell destekleyen Wayland kompozitörlerinde yüklenir.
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

    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: LayerShell.Window.AnchorRight
        | (widgetSettings.vertical === "top"
           ? LayerShell.Window.AnchorTop
           : (widgetSettings.vertical === "bottom"
              ? LayerShell.Window.AnchorBottom
              : 0))
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.margins.right: widgetSettings.margin
    LayerShell.Window.margins.top: widgetSettings.vertical === "top" ? widgetSettings.margin : 0
    LayerShell.Window.margins.bottom: widgetSettings.vertical === "bottom" ? widgetSettings.margin : 0
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone
    LayerShell.Window.activateOnShow: false
    LayerShell.Window.wantsToBeOnActiveScreen: widgetSettings.activeScreen
    // KWin Glass efekti (`BlurNonMatching=true`) tüm pencerelere arkaya cam
    // çizer; KWin'in layer-shell scope eşlemesinde "dock" WindowType::Dock
    // olduğu için blur bölgesi hariç tutulur. `layer: Overlay` korunduğundan
    // widget diğer pencerelerin üstünde kalır. Sistem ayarı değiştirilmez.
    LayerShell.Window.scope: "dock"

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
