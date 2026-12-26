import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: root

    property QtObject bridge
    property QtObject workspace

    function parseJson(text, fallback) {
        try {
            return JSON.parse(text)
        } catch (error) {
            return fallback
        }
    }

    readonly property string socketPath: root.bridge && root.bridge.socket.length > 0 ? root.bridge.socket : "-"
    readonly property bool connected: root.workspace ? root.workspace.connected : false
    readonly property var audio: parseJson(root.workspace ? root.workspace.audio_json : "", null)
    readonly property var sourceOptions: {
        const options = [{ id: "", name: "Sistem varsayılanı" }]
        if (root.audio && root.audio.sources) {
            for (let i = 0; i < root.audio.sources.length; i++) {
                options.push(root.audio.sources[i])
            }
        }
        return options
    }
    readonly property var sinkOptions: {
        const options = [{ id: "", name: "Sistem varsayılanı" }]
        if (root.audio && root.audio.sinks) {
            for (let i = 0; i < root.audio.sinks.length; i++) {
                options.push(root.audio.sinks[i])
            }
        }
        return options
    }

    function selectedId(options, selected) {
        const wanted = selected || ""
        for (let i = 0; i < options.length; i++) {
            if ((options[i].id || "") === wanted) {
                return options[i].id || ""
            }
        }
        return ""
    }

    function indexOfId(options, id) {
        for (let i = 0; i < options.length; i++) {
            if ((options[i].id || "") === id) {
                return i
            }
        }
        return 0
    }

    readonly property int sourceIndex: {
        const selected = root.audio ? root.audio.selected_source : null
        return indexOfId(root.sourceOptions, root.selectedId(root.sourceOptions, selected))
    }
    readonly property int sinkIndex: {
        const selected = root.audio ? root.audio.selected_sink : null
        return indexOfId(root.sinkOptions, root.selectedId(root.sinkOptions, selected))
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing

        RowLayout {
            Layout.fillWidth: true

            Controls.Label {
                text: "Ayarlar"
                color: Kirigami.Theme.textColor
                font.bold: true
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.6
                Layout.fillWidth: true
            }

            Controls.Label {
                text: root.connected ? "Daemon bağlı" : "Daemon bağlantısı yok"
                color: root.connected ? Kirigami.Theme.textColor : Kirigami.Theme.negativeTextColor
            }
        }

        Kirigami.Card {
            Layout.fillWidth: true
            contentItem: ColumnLayout {
                spacing: Kirigami.Units.smallSpacing

                Controls.Label {
                    text: "Ses cihazları (PipeWire)"
                    color: Kirigami.Theme.textColor
                    font.bold: true
                    font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.15
                }

                Controls.Label {
                    text: "Mikrofon yakalama `pw-record`, seslendirme `pw-play` ile çalışır. Cihaz seçimi daemon sürecinde tutulur; boş seçim sistem varsayılanını kullanır."
                    color: Kirigami.Theme.textColor
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                GridLayout {
                    columns: 2
                    columnSpacing: Kirigami.Units.largeSpacing
                    rowSpacing: Kirigami.Units.smallSpacing
                    Layout.fillWidth: true

                    Controls.Label {
                        text: "Mikrofon (kaynak)"
                        color: Kirigami.Theme.textColor
                        font.bold: true
                    }

                    Controls.ComboBox {
                        id: sourceCombo
                        Layout.fillWidth: true
                        model: root.sourceOptions
                        textRole: "name"
                        currentIndex: root.sourceIndex
                        enabled: root.connected
                        onActivated: function (index) {
                            const source = root.sourceOptions[index] ? (root.sourceOptions[index].id || "") : ""
                            const sinkOption = root.sinkOptions[sinkCombo.currentIndex]
                            const sink = sinkOption ? (sinkOption.id || "") : ""
                            if (root.workspace) {
                                root.workspace.set_audio_devices(source, sink)
                            }
                        }
                    }

                    Controls.Label {
                        text: "Hoparlör (çıkış)"
                        color: Kirigami.Theme.textColor
                        font.bold: true
                    }

                    Controls.ComboBox {
                        id: sinkCombo
                        Layout.fillWidth: true
                        model: root.sinkOptions
                        textRole: "name"
                        currentIndex: root.sinkIndex
                        enabled: root.connected
                        onActivated: function (index) {
                            const sink = root.sinkOptions[index] ? (root.sinkOptions[index].id || "") : ""
                            const sourceOption = root.sourceOptions[sourceCombo.currentIndex]
                            const source = sourceOption ? (sourceOption.id || "") : ""
                            if (root.workspace) {
                                root.workspace.set_audio_devices(source, sink)
                            }
                        }
                    }
                }

                Controls.Button {
                    text: "Cihazları Yenile"
                    icon.name: "view-refresh"
                    enabled: root.workspace && root.connected
                    onClicked: {
                        if (root.workspace) {
                            root.workspace.refresh()
                        }
                    }
                }
            }
        }

        Kirigami.Card {
            Layout.fillWidth: true
            contentItem: ColumnLayout {
                spacing: Kirigami.Units.smallSpacing

                Controls.Label {
                    text: "Kalıcı ayarlar"
                    color: Kirigami.Theme.textColor
                    font.bold: true
                }

                Controls.Label {
                    text: "Bu sürümde yapılandırma dosyası kullanılmıyor; çalışma zamanı yolları XDG ortam değişkenlerinden çözülür. Ajan modelleri OpenCode ACP oturumunun `configOptions` yanıtından gelir; bu ekrandan değiştirilmez."
                    color: Kirigami.Theme.textColor
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                Controls.Label {
                    text: "Daemon socket: " + root.socketPath
                    color: Kirigami.Theme.textColor
                    wrapMode: Text.WrapAnywhere
                    Layout.fillWidth: true
                }

                Controls.Label {
                    text: "Socket yolu geliştirme/test amacıyla USAK_SOCKET, veritabanı USAK_DB_PATH ortam değişkeniyle geçersiz kılınabilir. Kimlik bilgileri ve ham ses kayıtları veritabanına yazılmaz."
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
