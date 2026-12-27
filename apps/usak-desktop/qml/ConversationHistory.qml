pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: root

    property var workspace
    property var currentPermission: null
    property var messages: []
    property bool ready: false
    property string statusDetail: ""
    property string activeConversationId: ""

    ColumnLayout {
        anchors.fill: parent
        spacing: Kirigami.Units.smallSpacing

        Rectangle {
            visible: root.currentPermission !== null
            Layout.fillWidth: true
            implicitHeight: permissionColumn.implicitHeight + Kirigami.Units.smallSpacing * 2
            radius: Kirigami.Units.smallSpacing
            color: Kirigami.Theme.alternateBackgroundColor
            border.width: 2
            border.color: Kirigami.Theme.neutralTextColor

            ColumnLayout {
                id: permissionColumn
                x: Kirigami.Units.smallSpacing
                y: Kirigami.Units.smallSpacing
                width: parent.width - Kirigami.Units.smallSpacing * 2
                spacing: Kirigami.Units.smallSpacing

                Controls.Label {
                    text: "İzin isteği: " + (root.currentPermission ? root.currentPermission.title : "")
                    color: Kirigami.Theme.textColor
                    font.bold: true
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing

                    Repeater {
                        model: root.currentPermission ? root.currentPermission.options : []

                        delegate: Controls.Button {
                            required property var modelData
                            text: modelData.name
                            highlighted: modelData.kind === "allow_once" || modelData.kind === "allow_always"
                            onClicked: {
                                if (root.workspace && root.currentPermission) {
                                    root.workspace.respond_permission(
                                                root.currentPermission.request_id, modelData.option_id)
                                }
                            }
                        }
                    }

                    Controls.Button {
                        text: "Reddet"
                        icon.name: "dialog-cancel"
                        onClicked: {
                            if (root.workspace && root.currentPermission) {
                                root.workspace.respond_permission(root.currentPermission.request_id, "")
                            }
                        }
                    }

                    Item { Layout.fillWidth: true }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 100
            radius: Kirigami.Units.smallSpacing
            color: Kirigami.Theme.alternateBackgroundColor

            ListView {
                id: messageList
                anchors.fill: parent
                anchors.margins: Kirigami.Units.smallSpacing
                clip: true
                spacing: Kirigami.Units.smallSpacing
                model: root.messages

                delegate: Rectangle {
                    id: bubble
                    required property var modelData
                    readonly property bool isUser: modelData.role === "user"
                    width: messageList.width
                    height: bubbleColumn.implicitHeight + Kirigami.Units.smallSpacing * 2
                    radius: Kirigami.Units.smallSpacing
                    color: isUser ? Kirigami.Theme.highlightColor : Kirigami.Theme.backgroundColor
                    border.width: isUser ? 0 : 1
                    border.color: Kirigami.Theme.disabledTextColor

                    ColumnLayout {
                        id: bubbleColumn
                        x: Kirigami.Units.smallSpacing
                        y: Kirigami.Units.smallSpacing
                        width: bubble.width - Kirigami.Units.smallSpacing * 2
                        spacing: 2

                        Controls.Label {
                            text: bubble.isUser ? "Siz" : "OpenCode"
                            color: bubble.isUser ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
                            font.bold: true
                        }

                        Controls.Label {
                            text: bubble.modelData.text.length > 0
                                  ? bubble.modelData.text
                                  : (bubble.modelData.complete ? "(boş yanıt)" : "Yanıt bekleniyor…")
                            color: bubble.isUser ? Kirigami.Theme.highlightedTextColor : Kirigami.Theme.textColor
                            wrapMode: Text.WrapAnywhere
                            Layout.fillWidth: true
                        }
                    }
                }

                Controls.Label {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - Kirigami.Units.largeSpacing * 2,
                                    Kirigami.Units.gridUnit * 24)
                    visible: root.messages.length === 0
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    color: Kirigami.Theme.textColor
                    opacity: 0.75
                    text: root.ready
                          ? "Henüz konuşma yok. Mikrofona tıklayıp Türkçe konuşun."
                          : root.statusDetail
                }
            }

            Connections {
                target: root

                function onMessagesChanged() {
                    if (messageList.atYEnd) {
                        Qt.callLater(messageList.positionViewAtEnd)
                    }
                }

                function onActiveConversationIdChanged() {
                    Qt.callLater(messageList.positionViewAtEnd)
                }
            }
        }
    }
}