import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Dialogs
import QtQuick.Layouts

Item {
    id: root

    UsakTheme { id: theme }

    property QtObject bridge
    property QtObject workspace
    property QtObject widgetSettings

    function parseJson(text, fallback) {
        try {
            return JSON.parse(text)
        } catch (error) {
            return fallback
        }
    }

    function sizeIndex(value) {
        return value === "small" ? 0 : (value === "large" ? 2 : 1)
    }

    function sizeValue(index) {
        return index === 0 ? "small" : (index === 2 ? "large" : "medium")
    }

    function verticalIndex(value) {
        return value === "bottom" ? 2 : (value === "center" ? 1 : 0)
    }

    function verticalValue(index) {
        return index === 0 ? "top" : (index === 2 ? "bottom" : "center")
    }

    function setAppearance(value) {
        if (root.widgetSettings) {
            root.widgetSettings.appearance = value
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

    FileDialog {
        id: imageDialog
        title: "Widget görseli seç"
        nameFilters: ["Görseller (*.png *.svg *.jpg *.jpeg *.webp *.gif *.apng)"]
        onAccepted: {
            if (root.widgetSettings) {
                root.widgetSettings.customImage = selectedFile
                root.widgetSettings.appearance = "custom"
            }
            customImageField.text = String(selectedFile)
        }
    }

    Controls.ScrollView {
        id: scroll
        anchors.fill: parent
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: theme.largeSpacing

            Item { height: theme.largeSpacing }

            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: theme.largeSpacing
                Layout.rightMargin: theme.largeSpacing

                Controls.Label {
                    text: "Ayarlar"
                    color: theme.textColor
                    font.bold: true
                    font.pointSize: Qt.application.font.pointSize * 1.6
                    Layout.fillWidth: true
                }

                Controls.Label {
                    text: root.connected ? "Daemon bağlı" : "Daemon bağlantısı yok"
                    color: root.connected ? theme.textColor : theme.negativeTextColor
                }
            }

            Controls.Frame {
                Layout.fillWidth: true
                Layout.leftMargin: theme.largeSpacing
                Layout.rightMargin: theme.largeSpacing

                contentItem: ColumnLayout {
                    spacing: theme.smallSpacing

                    Controls.Label {
                        text: "Masaüstü widget'ı"
                        color: theme.textColor
                        font.bold: true
                        font.pointSize: Qt.application.font.pointSize * 1.15
                    }

                    Controls.Label {
                        text: "Uygulama açılışta yalnızca sağ kenardaki widget ile başlar. Widget'a sağ tıklayıp Ayarlar'ı seçerek bu pencereyi açabilirsiniz. Değişiklikler anında uygulanır ve otomatik kaydedilir."
                        color: theme.textColor
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Görünüm"
                        color: theme.textColor
                        font.bold: true
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: theme.smallSpacing

                        Controls.Button {
                            text: "Karakterler"
                            highlighted: root.widgetSettings && root.widgetSettings.appearance === "characters"
                            onClicked: root.setAppearance("characters")
                        }
                        Controls.Button {
                            text: "Orb"
                            highlighted: root.widgetSettings && root.widgetSettings.appearance === "orb"
                            onClicked: root.setAppearance("orb")
                        }
                        Controls.Button {
                            text: "Arch"
                            highlighted: root.widgetSettings && root.widgetSettings.appearance === "arch"
                            onClicked: root.setAppearance("arch")
                        }
                        Controls.Button {
                            text: "Kuru Kafa"
                            highlighted: root.widgetSettings && root.widgetSettings.appearance === "skull"
                            onClicked: root.setAppearance("skull")
                        }
                        Controls.Button {
                            text: "Mikrofon"
                            highlighted: root.widgetSettings && root.widgetSettings.appearance === "mic"
                            onClicked: root.setAppearance("mic")
                        }
                        Controls.Button {
                            text: "Özel Görsel"
                            highlighted: root.widgetSettings && root.widgetSettings.appearance === "custom"
                            onClicked: root.setAppearance("custom")
                        }
                        Item { Layout.fillWidth: true }
                    }

                    Controls.Label {
                        visible: root.widgetSettings && root.widgetSettings.appearance === "characters"
                        text: root.workspace && root.workspace.characters_dir.length > 0
                              ? "Karakter klasörü: " + root.workspace.characters_dir
                              : "Karakter klasörü bulunamadı. Proje kökündeki karakterler/ klasörünü veya USAK_CHARACTERS_DIR ortam değişkenini kullanın."
                        color: theme.textColor
                        opacity: 0.8
                        wrapMode: Text.WrapAnywhere
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        visible: root.widgetSettings && root.widgetSettings.appearance === "characters"
                        text: "Karakterler duruma göre otomatik seçilir: normal → düşünüyorum / daha fazla düşünüyorum → yanıtın içeriğine göre uygun tepki (ok anlaşıldı, sırıtma, güzel fikir, bilmiyorum vb.)."
                        color: theme.textColor
                        opacity: 0.8
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: theme.smallSpacing
                        visible: root.widgetSettings && root.widgetSettings.appearance === "custom"

                        Controls.TextField {
                            id: customImageField
                            Layout.fillWidth: true
                            placeholderText: "PNG / SVG / WebP / GIF dosya yolu veya file:// adresi"
                            text: root.widgetSettings ? root.widgetSettings.customImage : ""
                            onEditingFinished: {
                                if (root.widgetSettings) {
                                    root.widgetSettings.customImage = text
                                }
                            }
                        }

                        Controls.Button {
                            text: "Gözat…"
                            icon.name: "document-open"
                            onClicked: imageDialog.open()
                        }
                    }

                    GridLayout {
                        columns: 2
                        columnSpacing: theme.largeSpacing
                        rowSpacing: theme.smallSpacing
                        Layout.fillWidth: true

                        Controls.Label {
                            text: "Boyut"
                            color: theme.textColor
                            font.bold: true
                        }
                        Controls.ComboBox {
                            Layout.fillWidth: true
                            model: ["Küçük", "Orta", "Büyük"]
                            currentIndex: root.widgetSettings ? root.sizeIndex(root.widgetSettings.size) : 1
                            onActivated: function (index) {
                                if (root.widgetSettings) {
                                    root.widgetSettings.size = root.sizeValue(index)
                                }
                            }
                        }

                        Controls.Label {
                            text: "Dikey konum"
                            color: theme.textColor
                            font.bold: true
                        }
                        Controls.ComboBox {
                            Layout.fillWidth: true
                            model: ["Üst", "Orta", "Alt"]
                            currentIndex: root.widgetSettings ? root.verticalIndex(root.widgetSettings.vertical) : 0
                            onActivated: function (index) {
                                if (root.widgetSettings) {
                                    root.widgetSettings.vertical = root.verticalValue(index)
                                }
                            }
                        }

                        Controls.Label {
                            text: "Sağ kenar boşluğu"
                            color: theme.textColor
                            font.bold: true
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: theme.smallSpacing

                            Controls.Slider {
                                Layout.fillWidth: true
                                from: 8
                                to: 96
                                stepSize: 8
                                snapMode: Controls.Slider.SnapAlways
                                value: root.widgetSettings ? root.widgetSettings.margin : 24
                                onMoved: {
                                    if (root.widgetSettings) {
                                        root.widgetSettings.margin = Math.round(value)
                                    }
                                }
                            }
                            Controls.Label {
                                text: (root.widgetSettings ? root.widgetSettings.margin : 24) + " px"
                                color: theme.textColor
                                Layout.preferredWidth: theme.gridUnit * 3
                            }
                        }
                    }

                    Controls.CheckBox {
                        text: "Widget altındaki küçük yazıları göster"
                        checked: root.widgetSettings ? root.widgetSettings.showCaption : true
                        onToggled: {
                            if (root.widgetSettings) {
                                root.widgetSettings.showCaption = checked
                            }
                        }
                    }

                    Controls.CheckBox {
                        text: "Etkin ekranı takip et"
                        checked: root.widgetSettings ? root.widgetSettings.activeScreen : true
                        onToggled: {
                            if (root.widgetSettings) {
                                root.widgetSettings.activeScreen = checked
                            }
                        }
                    }

                    Controls.CheckBox {
                        text: "Hareketi azalt"
                        checked: root.widgetSettings ? root.widgetSettings.reduceMotion : false
                        onToggled: {
                            if (root.widgetSettings) {
                                root.widgetSettings.reduceMotion = checked
                            }
                        }
                    }

                    Controls.Label {
                        text: "Widget menüsü: sağ tık → Ayarlar / Sohbeti Aç / Çıkış. Pencereyi kapatmak uygulamayı durdurmaz; yalnızca gizler."
                        color: theme.textColor
                        opacity: 0.8
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
            }

            Controls.Frame {
                Layout.fillWidth: true
                Layout.leftMargin: theme.largeSpacing
                Layout.rightMargin: theme.largeSpacing

                contentItem: ColumnLayout {
                    spacing: theme.smallSpacing

                    Controls.Label {
                        text: "Ses cihazları (PipeWire)"
                        color: theme.textColor
                        font.bold: true
                        font.pointSize: Qt.application.font.pointSize * 1.15
                    }

                    Controls.Label {
                        text: "Mikrofon yakalama `pw-record`, seslendirme `pw-play` ile çalışır. Cihaz seçimi daemon sürecinde tutulur; boş seçim sistem varsayılanını kullanır."
                        color: theme.textColor
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }

                    GridLayout {
                        columns: 2
                        columnSpacing: theme.largeSpacing
                        rowSpacing: theme.smallSpacing
                        Layout.fillWidth: true

                        Controls.Label {
                            text: "Mikrofon (kaynak)"
                            color: theme.textColor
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
                            color: theme.textColor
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

            Controls.Frame {
                Layout.fillWidth: true
                Layout.leftMargin: theme.largeSpacing
                Layout.rightMargin: theme.largeSpacing
                Layout.bottomMargin: theme.largeSpacing

                contentItem: ColumnLayout {
                    spacing: theme.smallSpacing

                    Controls.Label {
                        text: "Bağlantı bilgisi"
                        color: theme.textColor
                        font.bold: true
                    }

                    Controls.Label {
                        text: "Ajan modelleri OpenCode ACP oturumunun `configOptions` yanıtından gelir; bu ekrandan değiştirilmez."
                        color: theme.textColor
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Daemon socket: " + root.socketPath
                        color: theme.textColor
                        wrapMode: Text.WrapAnywhere
                        Layout.fillWidth: true
                    }

                    Controls.Label {
                        text: "Socket yolu geliştirme/test amacıyla USAK_SOCKET, veritabanı USAK_DB_PATH ortam değişkeniyle geçersiz kılınabilir. Kimlik bilgileri ve ham ses kayıtları veritabanına yazılmaz."
                        color: theme.textColor
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }
}
