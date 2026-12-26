import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Rectangle {
    id: root

    property string currentPage: "overview"
    signal pageRequested(string page)

    readonly property var items: [
        { id: "overview", title: "Genel Bakış", icon: "go-home" },
        { id: "conversation", title: "Sohbet", icon: "view-conversation-balloon" },
        { id: "agent", title: "Ajanlar", icon: "preferences-system" },
        { id: "settings", title: "Ayarlar", icon: "settings-configure" }
    ]

    color: Kirigami.Theme.alternateBackgroundColor

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.smallSpacing
        spacing: Kirigami.Units.smallSpacing

        Controls.Label {
            text: "JARVIS"
            color: Kirigami.Theme.textColor
            font.bold: true
            font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.7
            Layout.fillWidth: true
            Layout.leftMargin: Kirigami.Units.smallSpacing
            Layout.topMargin: Kirigami.Units.smallSpacing
        }

        Controls.Label {
            text: "Yerel masaüstü ajan istemcisi"
            color: Kirigami.Theme.textColor
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            Layout.leftMargin: Kirigami.Units.smallSpacing
            Layout.rightMargin: Kirigami.Units.smallSpacing
        }

        Kirigami.Separator {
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
                Layout.minimumHeight: Kirigami.Units.gridUnit * 2.4
                onClicked: root.pageRequested(modelData.id)
            }
        }

        Item {
            Layout.fillHeight: true
        }

        Controls.Label {
            text: "Sürüm 0.1.0 · PHASE 1"
            color: Kirigami.Theme.textColor
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            Layout.leftMargin: Kirigami.Units.smallSpacing
            Layout.rightMargin: Kirigami.Units.smallSpacing
            Layout.bottomMargin: Kirigami.Units.smallSpacing
        }
    }
}
