import QtQuick
import QtQuick.Window
import QtQuick.Controls as Controls
import QtCore
import org.kde.kirigami as Kirigami
import org.kde.layershell 1.0 as LayerShell
import org.usak.desktop

// Görünmez kök: uygulama açılışta yalnızca sağdaki layer-shell widget'ını
// gösterir. Ayarlar/sohbet penceresi ise gizli başlar ve widget menüsünden
// açılır. Tüm iş mantığı Rust köprülerindedir.
Item {
    id: app
    width: 0
    height: 0

    readonly property int artSize: widgetSettings.size === "small"
                                   ? 104
                                   : (widgetSettings.size === "large" ? 168 : 132)
    readonly property int widgetWidth: Math.max(250, artSize + 120)
    readonly property int widgetHeight: widgetSettings.showCaption
                                        ? artSize + 124
                                        : artSize + 56

    function openWindow(page) {
        if (page && page.length > 0) {
            mainPage.openPage(page)
        }
        mainWindow.show()
        mainWindow.raise()
        mainWindow.requestActivate()
    }

    DaemonBridge {
        id: daemon
    }

    WorkspaceBridge {
        id: workspace
    }

    Settings {
        id: widgetSettings
        category: "widget"

        property string appearance: "characters"
        property string customImage: ""
        property string size: "medium"
        property int margin: 24
        property string vertical: "top"
        property bool activeScreen: true
        property bool showCaption: true
        property bool reduceMotion: false
    }

    // Ayarlar / sohbet penceresi — açılışta gizli, kapatınca yalnızca gizlenir.
    Kirigami.AbstractApplicationWindow {
        id: mainWindow
        title: "USAK"
        visible: false
        width: Kirigami.Units.gridUnit * 64
        height: Kirigami.Units.gridUnit * 42
        minimumWidth: Kirigami.Units.gridUnit * 46
        minimumHeight: Kirigami.Units.gridUnit * 30

        onClosing: function (close) {
            close.accepted = false
            mainWindow.visible = false
        }

        MainPage {
            id: mainPage
            anchors.fill: parent
            bridge: daemon
            workspace: workspace
            widgetSettings: widgetSettings
        }
    }

    // Sağ kenarda, diğer pencerelerin üstünde duran şeffaf layer-shell widget'ı.
    Window {
        id: widgetWindow
        visible: true
        color: "transparent"
        title: "USAK Widget"
        width: app.widgetWidth
        height: app.widgetHeight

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
            id: widgetView
            anchors.fill: parent
            workspace: workspace
            widgetSettings: widgetSettings
            artSize: app.artSize
            reduceMotion: widgetSettings.reduceMotion

            onOpenSettingsRequested: app.openWindow("settings")
            onOpenConversationRequested: app.openWindow("conversation")
            onQuitRequested: Qt.quit()
        }
    }

    Component.onCompleted: {
        daemon.ready()
        daemon.start()
        workspace.start()
        widgetWindow.show()
    }
}
