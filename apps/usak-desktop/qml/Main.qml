import QtQuick
import QtQuick.Window
import QtQuick.Controls as Controls
import QtCore
import org.usak.desktop

// Görünmez kök: uygulama açılışta yalnızca sağdaki widget'ı gösterir.
// Widget arka ucu masaüstüne göre seçilir:
//   - Wayland + layer-shell (KDE, Hyprland/wlroots, ...): LayerShellWindow
//   - diğerleri (X11, GNOME, layer-shell eklentisi yok): FallbackWidgetWindow
// Ayarlar/sohbet penceresi gizli başlar ve widget menüsünden açılır.
Item {
    id: app
    width: 0
    height: 0

    UsakTheme { id: theme }

    readonly property int artSize: widgetSettings.size === "small"
                                   ? 104
                                   : (widgetSettings.size === "large" ? 168 : 132)
    readonly property int widgetWidth: Math.max(250, artSize + 120)
    readonly property int widgetHeight: widgetSettings.showCaption
                                        ? artSize + 124
                                        : artSize + 56
    property var widgetWindow: null
    property bool layerShellActive: false

    function openWindow(page) {
        if (page && page.length > 0) {
            mainPage.openPage(page)
        }
        mainWindow.show()
        mainWindow.raise()
        mainWindow.requestActivate()
    }

    function createWidgetWindow() {
        if (platform.widget_backend() === "layer-shell") {
            const layerComponent = Qt.createComponent(Qt.resolvedUrl("LayerShellWindow.qml"))
            if (layerComponent.status === Component.Ready) {
                const layerWindow = layerComponent.createObject(app, {
                    appRoot: app,
                    workspace: workspace,
                    widgetSettings: widgetSettings
                })
                if (layerWindow) {
                    app.widgetWindow = layerWindow
                    app.layerShellActive = true
                }
            } else {
                console.warn("layer-shell kullanılamıyor, normal pencereye geçiliyor: "
                             + layerComponent.errorString())
            }
        }
        if (!app.widgetWindow) {
            const fallbackComponent = Qt.createComponent(Qt.resolvedUrl("FallbackWidgetWindow.qml"))
            if (fallbackComponent.status === Component.Ready) {
                app.widgetWindow = fallbackComponent.createObject(app, {
                    appRoot: app,
                    workspace: workspace,
                    widgetSettings: widgetSettings
                })
            } else {
                console.error("widget penceresi oluşturulamadı: "
                              + fallbackComponent.errorString())
            }
        }
        if (app.widgetWindow) {
            app.widgetWindow.openSettingsRequested.connect(function () {
                app.openWindow("settings")
            })
            app.widgetWindow.openConversationRequested.connect(function () {
                app.openWindow("conversation")
            })
            app.widgetWindow.quitRequested.connect(function () {
                Qt.quit()
            })
            app.widgetWindow.show()
        }
    }

    PlatformBridge {
        id: platform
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
    Controls.ApplicationWindow {
        id: mainWindow
        title: "USAK"
        visible: false
        width: Math.max(900, theme.gridUnit * 64)
        height: Math.max(600, theme.gridUnit * 42)
        minimumWidth: theme.gridUnit * 46
        minimumHeight: theme.gridUnit * 30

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

    Component.onCompleted: {
        daemon.ready()
        daemon.start()
        workspace.start()
        createWidgetWindow()
    }
}
