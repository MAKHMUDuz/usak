import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts

Item {
    id: root

    UsakTheme { id: theme }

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
        anchors.margins: theme.largeSpacing
        spacing: theme.largeSpacing

        Controls.Label {
            text: "Genel Bakış"
            color: theme.textColor
            font.bold: true
            font.pointSize: Qt.application.font.pointSize * 1.6
        }

        Controls.Label {
            text: "USAK daemon bağlantısının gerçek zamanlı durumu."
            color: theme.textColor
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }

        Controls.Frame {
            Layout.fillWidth: true
            contentItem: ColumnLayout {
                spacing: theme.smallSpacing

                RowLayout {
                    spacing: theme.smallSpacing

                    UsakIcon {
                        source: root.statusIcon
                        implicitWidth: 32
                        implicitHeight: 32
                    }

                    Controls.Label {
                        text: root.statusTitle
                        color: theme.textColor
                        font.bold: true
                        font.pointSize: Qt.application.font.pointSize * 1.25
                    }
                }

                Controls.Label {
                    text: root.statusDetail
                    color: theme.textColor
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                Rectangle { Layout.preferredHeight: 1; color: theme.borderColor;
                    Layout.fillWidth: true
                    Layout.topMargin: theme.smallSpacing
                    Layout.bottomMargin: theme.smallSpacing
                }

                GridLayout {
                    columns: 2
                    columnSpacing: theme.largeSpacing
                    rowSpacing: theme.smallSpacing
                    Layout.fillWidth: true

                    Controls.Label {
                        text: "Daemon sürümü"
                        color: theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.versionText
                        color: theme.textColor
                        wrapMode: Text.WrapAnywhere
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Süreç PID"
                        color: theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.pidText
                        color: theme.textColor
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Çalışma süresi"
                        color: theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.uptimeText
                        color: theme.textColor
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Socket"
                        color: theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.socketPath
                        color: theme.textColor
                        wrapMode: Text.WrapAnywhere
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Son denetim"
                        color: theme.textColor
                        font.bold: true
                    }
                    Controls.Label {
                        text: root.checkedText
                        color: theme.textColor
                        Layout.fillWidth: true
                    }
                }
            }
        }

        RowLayout {
            spacing: theme.smallSpacing
            Layout.fillWidth: true

            Controls.Button {
                text: "Şimdi denetle"
                icon.name: "view-refresh"
                enabled: root.bridge !== null
                onClicked: root.bridge.refresh()
            }

            Controls.Label {
                text: "Bağlantı 2 saniyede bir otomatik denetlenir."
                color: theme.textColor
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }

        Item {
            Layout.fillHeight: true
        }
    }
}
