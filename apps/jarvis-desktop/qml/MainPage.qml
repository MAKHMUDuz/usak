import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

RowLayout {
    id: root

    property QtObject bridge
    property string currentPage: "overview"

    spacing: 0

    Navigation {
        Layout.preferredWidth: Kirigami.Units.gridUnit * 15
        Layout.fillHeight: true
        currentPage: root.currentPage
        onPageRequested: function (page) {
            root.currentPage = page
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.fillHeight: true
        color: Kirigami.Theme.backgroundColor

        OverviewPage {
            anchors.fill: parent
            visible: root.currentPage === "overview"
            bridge: root.bridge
        }

        ConversationPage {
            anchors.fill: parent
            visible: root.currentPage === "conversation"
        }

        AgentPage {
            anchors.fill: parent
            visible: root.currentPage === "agent"
        }

        SettingsPage {
            anchors.fill: parent
            visible: root.currentPage === "settings"
            bridge: root.bridge
        }
    }
}
