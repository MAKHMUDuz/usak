import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: root

    property QtObject bridge

    readonly property string connectionStatus: root.bridge ? root.bridge.status : ""
    readonly property bool connected: root.bridge ? root.bridge.connected : false

    readonly property string statusTitle: {
        if (root.connectionStatus === "connected") {
            return "Bağlı"
        }
        if (root.connectionStatus === "disconnected") {
            return "Bağlantı yok"
        }
        if (root.connectionStatus === "error") {
            return "Hata"
        }
        return "Bağlanıyor"
    }

    readonly property string statusIcon: {
        if (root.connectionStatus === "connected") {
            return "network-connect"
        }
        if (root.connectionStatus === "disconnected") {
            return "network-disconnect"
        }
        if (root.connectionStatus === "error") {
            return "dialog-error"
        }
        return "view-refresh"
    }

    readonly property string statusDetail: {
        if (root.bridge && root.bridge.detail.length > 0) {
            return root.bridge.detail
        }
        return "Daemon bağlantısı denetleniyor..."
    }

    readonly property string versionText: root.bridge && root.bridge.version.length > 0 ? root.bridge.version : "-"
    readonly property string pidText: root.bridge && root.bridge.pid > 0 ? String(root.bridge.pid) : "-"
    readonly property string uptimeText: root.bridge && root.bridge.uptime.length > 0 ? root.bridge.uptime : "-"
    readonly property string socketPath: root.bridge && root.bridge.socket.length > 0 ? root.bridge.socket : "-"
    readonly property string checkedText: root.bridge && root.bridge.checked.length > 0 ? root.bridge.checked : "-"

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing

        Controls.Label {
            text: "Genel Bakış"
            color: Kirigami.Theme.textColor
            font.bold: true
            font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.6
        }

        Controls.Label {
            text: "JARVIS daemon bağlantısının gerçek zamanlı durumu."
            color: Kirigami.Theme.textColor
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }

        Kirigami.Card {
            Layout.fillWidth: true
            contentItem: ColumnLayout {
                spacing: Kirigami.Units.smallSpacing

                RowLayout {
                    spacing: Kirigami.Units.smallSpacing

                    Kirigami.Icon {
                        source: root.statusIcon
                        implicitWidth: Kirigami.Units.iconSizes.medium
                        implicitHeight: Kirigami.Units.iconSizes.medium
                    }

                    Controls.Label {
                        text: root.statusTitle
                        color: Kirigami.Theme.textColor
                        font.bold: true
                        font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.25
                    }
                }

                Controls.Label {
                    text: root.statusDetail
                    color: Kirigami.Theme.textColor
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                Kirigami.Separator {
                    Layout.fillWidth: true
                    Layout.topMargin: Kirigami.Units.smallSpacing
                    Layout.bottomMargin: Kirigami.Units.smallSpacing
                }

                GridLayout {
                    columns: 2
                    columnSpacing: Kirigami.Units.largeSpacing
                    rowSpacing: Kirigami.Units.smallSpacing
                    Layout.fillWidth: true

                    Controls.Label {
                        text: "Daemon sürümü"
                        color: Kirigami.Theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.versionText
                        color: Kirigami.Theme.textColor
                        wrapMode: Text.WrapAnywhere
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Süreç PID"
                        color: Kirigami.Theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.pidText
                        color: Kirigami.Theme.textColor
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Çalışma süresi"
                        color: Kirigami.Theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.uptimeText
                        color: Kirigami.Theme.textColor
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Socket"
                        color: Kirigami.Theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.socketPath
                        color: Kirigami.Theme.textColor
                        wrapMode: Text.WrapAnywhere
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Son denetim"
                        color: Kirigami.Theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.checkedText
                        color: Kirigami.Theme.textColor
                        Layout.fillWidth: true
                    }
                }
            }
        }

        RowLayout {
            spacing: Kirigami.Units.smallSpacing
            Layout.fillWidth: true

            Controls.Button {
                text: "Şimdi denetle"
                icon.name: "view-refresh"
                enabled: root.bridge !== null
                onClicked: root.bridge.refresh()
            }

            Controls.Label {
                text: "Bağlantı 2 saniyede bir otomatik denetlenir."
                color: Kirigami.Theme.textColor
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }

        Item {
            Layout.fillHeight: true
        }
    }
}
