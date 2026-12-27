import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts

Item {
    id: root

    UsakTheme { id: theme }

    property string heading: ""
    property string summary: ""
    property string details: ""

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: theme.largeSpacing
        spacing: theme.largeSpacing

        Controls.Label {
            text: root.heading
            color: theme.textColor
            font.bold: true
            font.pointSize: Qt.application.font.pointSize * 1.6
        }

        Controls.Frame {
            Layout.fillWidth: true
            contentItem: ColumnLayout {
                spacing: theme.smallSpacing

                RowLayout {
                    spacing: theme.smallSpacing

                    UsakIcon {
                        source: "dialog-information"
                        implicitWidth: 32
                        implicitHeight: 32
                    }

                    Controls.Label {
                        text: "Henüz etkin değil"
                        color: theme.textColor
                        font.bold: true
                        font.pointSize: Qt.application.font.pointSize * 1.15
                    }
                }

                Controls.Label {
                    text: root.summary
                    color: theme.textColor
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                Controls.Label {
                    text: root.details
                    color: theme.textColor
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
        }

        Item {
            Layout.fillHeight: true
        }
    }
}
