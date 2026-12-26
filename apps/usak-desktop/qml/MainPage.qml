import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

RowLayout {
    id: root

    property QtObject bridge
    property QtObject workspace
    property QtObject widgetSettings
    property string currentPage: "conversation"

    function openPage(page) {
        root.currentPage = page
    }

    spacing: 0

    Shortcut {
        sequence: "Ctrl+1"
        onActivated: root.currentPage = "overview"
    }

    Shortcut {
        sequence: "Ctrl+2"
        onActivated: root.currentPage = "conversation"
    }

    Shortcut {
        sequence: "Ctrl+3"
        onActivated: root.currentPage = "agent"
    }

    Shortcut {
        sequence: "Ctrl+4"
        onActivated: root.currentPage = "settings"
    }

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
            workspace: root.workspace
        }

        AgentPage {
            anchors.fill: parent
            visible: root.currentPage === "agent"
            workspace: root.workspace
            bridge: root.bridge
            onOpenConversationRequested: root.currentPage = "conversation"
        }

        SettingsPage {
            anchors.fill: parent
            visible: root.currentPage === "settings"
            bridge: root.bridge
            workspace: root.workspace
            widgetSettings: root.widgetSettings
        }
    }
}
