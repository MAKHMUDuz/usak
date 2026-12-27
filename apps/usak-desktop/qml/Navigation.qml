import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts

Rectangle {
    id: root

    UsakTheme { id: theme }

    property string currentPage: "overview"
    signal pageRequested(string page)

    readonly property var items: [
        { id: "overview", title: "Genel Bakış", icon: "go-home" },
        { id: "conversation", title: "Sohbet", icon: "view-conversation-balloon" },
        { id: "agent", title: "Ajanlar", icon: "preferences-system" },
        { id: "settings", title: "Ayarlar", icon: "settings-configure" }
    ]

    color: theme.alternateBackgroundColor

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: theme.smallSpacing
        spacing: theme.smallSpacing

        Controls.Label {
            text: "USAK"
            color: theme.textColor
            font.bold: true
            font.pointSize: Qt.application.font.pointSize * 1.7
            Layout.fillWidth: true
            Layout.leftMargin: theme.smallSpacing
            Layout.topMargin: theme.smallSpacing
        }

        Controls.Label {
            text: "Yerel masaüstü ajan istemcisi"
            color: theme.textColor
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            Layout.leftMargin: theme.smallSpacing
            Layout.rightMargin: theme.smallSpacing
        }

        Rectangle { Layout.preferredHeight: 1; color: theme.borderColor;
            Layout.fillWidth: true
        }

        Repeater {
            model: root.items

            delegate: Controls.Button {
                required property var modelData
                readonly property bool selected: root.currentPage === modelData.id

                text: modelData.title
                icon.name: modelData.icon
                flat: true
                highlighted: selected
                font.bold: selected
                Layout.fillWidth: true
                Layout.minimumHeight: theme.gridUnit * 2.4
                onClicked: root.pageRequested(modelData.id)
            }
        }

        Item {
            Layout.fillHeight: true
        }

        Controls.Label {
            text: "Sürüm 0.1.0 · PHASE 2+3"
            color: theme.textColor
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            Layout.leftMargin: theme.smallSpacing
            Layout.rightMargin: theme.smallSpacing
            Layout.bottomMargin: theme.smallSpacing
        }
    }
}
