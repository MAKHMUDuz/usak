import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: root

    property QtObject bridge

    readonly property string socketPath: root.bridge && root.bridge.socket.length > 0 ? root.bridge.socket : "-"

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing

        Controls.Label {
            text: "Ayarlar"
            color: Kirigami.Theme.textColor
            font.bold: true
            font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.6
        }

        Controls.Label {
            text: "Bu sürümde değiştirilebilir ayar bulunmuyor. Yapılandırma dosyası henüz kullanılmıyor; çalışma zamanı yolları XDG ortam değişkenlerinden çözülür."
            color: Kirigami.Theme.textColor
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }

        Kirigami.Card {
            Layout.fillWidth: true
            contentItem: ColumnLayout {
                spacing: Kirigami.Units.smallSpacing

                Controls.Label {
                    text: "Salt okunur bağlantı bilgisi"
                    color: Kirigami.Theme.textColor
                    font.bold: true
                }

                Controls.Label {
                    text: "Daemon socket: " + root.socketPath
                    color: Kirigami.Theme.textColor
                    wrapMode: Text.WrapAnywhere
                    Layout.fillWidth: true
                }

                Controls.Label {
                    text: "Socket yolu geliştirme/test amacıyla JARVIS_SOCKET ortam değişkeniyle geçersiz kılınabilir. Kalıcı ayarlar ve gizli bilgi yönetimi ilerleyen fazlarda eklenecektir."
                    color: Kirigami.Theme.textColor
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
