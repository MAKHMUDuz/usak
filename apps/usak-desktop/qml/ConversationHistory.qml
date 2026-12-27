pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts

Item {
    id: root

    UsakTheme { id: theme }

    property var workspace
    property var currentPermission: null
    property var messages: []
    property bool ready: false
    property string statusDetail: ""
    property string activeConversationId: ""

    ColumnLayout {
        anchors.fill: parent
        spacing: theme.smallSpacing

        Rectangle {
            visible: root.currentPermission !== null
            Layout.fillWidth: true
            implicitHeight: permissionColumn.implicitHeight + theme.smallSpacing * 2
            radius: theme.smallSpacing
            color: theme.alternateBackgroundColor
            border.width: 2
            border.color: theme.neutralTextColor

            ColumnLayout {
                id: permissionColumn
                x: theme.smallSpacing
                y: theme.smallSpacing
                width: parent.width - theme.smallSpacing * 2
                spacing: theme.smallSpacing

                Controls.Label {
                    text: "İzin isteği: " + (root.currentPermission ? root.currentPermission.title : "")
                    color: theme.textColor
                    font.bold: true
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: theme.smallSpacing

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
            radius: theme.smallSpacing
            color: theme.alternateBackgroundColor

            ListView {
                id: messageList
                anchors.fill: parent
                anchors.margins: theme.smallSpacing
                clip: true
                spacing: theme.smallSpacing
                model: root.messages

                delegate: Rectangle {
                    id: bubble
                    required property var modelData
                    readonly property bool isUser: modelData.role === "user"
                    width: messageList.width
                    height: bubbleColumn.implicitHeight + theme.smallSpacing * 2
                    radius: theme.smallSpacing
                    color: isUser ? theme.highlightColor : theme.backgroundColor
                    border.width: isUser ? 0 : 1
                    border.color: theme.disabledTextColor

                    ColumnLayout {
                        id: bubbleColumn
                        x: theme.smallSpacing
                        y: theme.smallSpacing
                        width: bubble.width - theme.smallSpacing * 2
                        spacing: 2

                        Controls.Label {
                            text: bubble.isUser ? "Siz" : "OpenCode"
                            color: bubble.isUser ? theme.highlightedTextColor : theme.textColor
                            font.bold: true
                        }

                        Controls.Label {
                            text: bubble.modelData.text.length > 0
                                  ? bubble.modelData.text
                                  : (bubble.modelData.complete ? "(boş yanıt)" : "Yanıt bekleniyor…")
                            color: bubble.isUser ? theme.highlightedTextColor : theme.textColor
                            wrapMode: Text.WrapAnywhere
                            Layout.fillWidth: true
                        }
                    }
                }

                Controls.Label {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - theme.largeSpacing * 2,
                                    theme.gridUnit * 24)
                    visible: root.messages.length === 0
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    color: theme.textColor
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