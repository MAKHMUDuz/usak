import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: root

    property QtObject workspace
    property bool showComposer: false
    property bool pttHeld: false

    function parseJson(text, fallback) {
        try {
            return JSON.parse(text)
        } catch (error) {
            return fallback
        }
    }

    function sendTyped() {
        if (!root.workspace || !root.ready) {
            return
        }
        const text = input.text.trim()
        if (text.length === 0) {
            return
        }
        root.workspace.send_chat(text)
        input.text = ""
    }

    readonly property bool connected: root.workspace ? root.workspace.connected : false
    readonly property var messages: parseJson(root.workspace ? root.workspace.messages_json : "", [])
    readonly property var tools: parseJson(root.workspace ? root.workspace.tools_json : "", [])
    readonly property var permissions: parseJson(root.workspace ? root.workspace.permissions_json : "", [])
    readonly property string activeSessionId: root.workspace ? root.workspace.active_session_id : ""
    readonly property string activeConversationId: root.workspace ? root.workspace.active_conversation_id : ""
    readonly property string activeState: root.workspace ? root.workspace.active_state : ""
    readonly property string lastError: root.workspace ? root.workspace.last_error : ""
    readonly property string voiceState: root.workspace ? root.workspace.voice_state : "idle"
    readonly property string voicePartial: root.workspace ? root.workspace.voice_partial : ""
    readonly property string voiceTranscript: root.workspace ? root.workspace.voice_transcript : ""
    readonly property string voiceError: root.workspace ? root.workspace.voice_error : ""
    readonly property string playbackState: root.workspace ? root.workspace.playback_state : "idle"

    readonly property bool listening: root.voiceState === "listening"
    readonly property bool transcribing: root.voiceState === "transcribing" || root.voiceState === "sending"
    readonly property bool needsResume: root.activeState === "needs_resume"
    readonly property bool agentBusy: root.activeState === "busy" || root.voiceState === "agent_thinking"
    readonly property bool speaking: root.voiceState === "agent_speaking"
                             || root.playbackState === "playing"
                             || root.playbackState === "preparing"
    readonly property bool ready: root.connected
                          && root.activeConversationId.length > 0
                          && !root.needsResume
    // ÖNEMLİ: Dinleme sırasında düğme devre dışı BIRAKILMAZ. Qt Quick Controls
    // basılı düğme devre dışı kalınca `canceled` yayar; bu da basılı tutmayı
    // milisaniyeler içinde keserdi. Tekrar başlatma `pttHeld` ile engellenir.
    readonly property bool pttEnabled: root.ready
                              && !root.agentBusy
                              && root.voiceState !== "transcribing"
                              && root.voiceState !== "sending"
    readonly property string errorText: root.voiceError.length > 0 ? root.voiceError : root.lastError
    readonly property var currentPermission: root.permissions.length > 0 ? root.permissions[0] : null

    readonly property string statusTitle: {
        if (!root.connected) {
            return "Bağlantı kuruluyor…"
        }
        if (root.activeConversationId.length === 0) {
            return root.errorText.length > 0 ? "Hazırlanamadı" : "Oturum hazırlanıyor…"
        }
        if (root.needsResume) {
            return "Oturumu sürdürmek gerekiyor"
        }
        if (root.voiceState === "listening") {
            return "Dinliyorum…"
        }
        if (root.voiceState === "transcribing") {
            return "Yazıya dökülüyor…"
        }
        if (root.voiceState === "sending") {
            return "Gönderiliyor…"
        }
        if (root.voiceState === "error") {
            return "Bir sorun oluştu"
        }
        if (root.speaking) {
            return "Ajan konuşuyor…"
        }
        if (root.agentBusy) {
            return "Ajan düşünüyor…"
        }
        if (root.voiceState === "interrupted") {
            return "Durduruldu"
        }
        return "Konuşmak için mikrofona basılı tutun"
    }

    readonly property string statusDetail: {
        if (!root.connected) {
            return "USAK arka plan servisine bağlanılıyor…"
        }
        if (root.activeConversationId.length === 0) {
            return root.errorText.length > 0
                    ? "Sorun giderilince Yeniden Dene'ye basın."
                    : "Oturum otomatik hazırlanıyor; ilk açılış birkaç saniye sürebilir."
        }
        if (root.needsResume) {
            return "Önceki oturum diskte; konuşmaya devam etmek için sürdürün."
        }
        if (root.listening) {
            return "Konuşun, cümleniz bitince parmağınızı kaldırın."
        }
        if (root.transcribing) {
            return "Sesiniz yazıya dökülüp ajana gönderiliyor…"
        }
        if (root.speaking) {
            return "Sesi hemen kesmek için Sesi Durdur'a basın."
        }
        if (root.agentBusy) {
            return "Yanıt hazırlanıyor…"
        }
        if (root.voiceState === "error") {
            return ""
        }
        if (root.voiceState === "interrupted") {
            return "Yeniden konuşmak için mikrofona basılı tutun."
        }
        return "Basılı tut → Türkçe konuş → bırak"
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.smallSpacing

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Controls.Label {
                text: "USAK"
                color: Kirigami.Theme.textColor
                font.bold: true
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.5
            }

            Controls.Label {
                text: "sesli asistan"
                color: Kirigami.Theme.textColor
                opacity: 0.7
                Layout.fillWidth: true
            }

            Rectangle {
                Layout.preferredWidth: 9
                Layout.preferredHeight: 9
                radius: 4.5
                color: root.connected ? Kirigami.Theme.positiveTextColor : Kirigami.Theme.neutralTextColor
            }

            Controls.Label {
                id: statusDot
                text: root.connected ? "Bağlı" : "Bağlanıyor…"
                color: Kirigami.Theme.textColor
                font.bold: true
            }

            Controls.Button {
                visible: root.errorText.length > 0 && (!root.connected || root.activeConversationId.length === 0)
                text: "Yeniden Dene"
                icon.name: "view-refresh"
                onClicked: {
                    if (root.workspace) {
                        root.workspace.refresh()
                    }
                }
            }
        }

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
                          ? "Henüz konuşma yok. Mikrofona basılı tutup Türkçe konuşun."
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

        Item {
            id: orbArea
            Layout.fillWidth: true
            Layout.preferredHeight: 292
            Layout.minimumHeight: 260

            readonly property real orbSize: Math.min(176, Math.max(128, Math.min(width, height) * 0.58))
            readonly property real cx: width / 2
            readonly property real cy: 136

            Item {
                id: ringHost
                visible: root.listening
                x: orbArea.cx
                y: orbArea.cy
                width: 1
                height: 1

                Repeater {
                    model: 3

                    delegate: Rectangle {
                        required property int index
                        width: orbArea.orbSize
                        height: width
                        radius: width / 2
                        anchors.centerIn: parent
                        color: "transparent"
                        border.width: 2
                        border.color: Kirigami.Theme.highlightColor

                        SequentialAnimation on scale {
                            running: root.listening
                            loops: Animation.Infinite
                            PauseAnimation { duration: index * 450 }
                            NumberAnimation {
                                from: 0.85
                                to: 1.85
                                duration: 1500
                                easing.type: Easing.OutCubic
                            }
                            NumberAnimation {
                                from: 1.85
                                to: 0.85
                                duration: 1
                            }
                        }

                        SequentialAnimation on opacity {
                            running: root.listening
                            loops: Animation.Infinite
                            PauseAnimation { duration: index * 450 }
                            NumberAnimation {
                                from: 0.65
                                to: 0.0
                                duration: 1500
                                easing.type: Easing.OutCubic
                            }
                            NumberAnimation {
                                from: 0.0
                                to: 0.0
                                duration: 1
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: speakHalo
                visible: root.speaking
                width: orbArea.orbSize * 1.24
                height: width
                radius: width / 2
                x: orbArea.cx - width / 2
                y: orbArea.cy - height / 2
                color: Kirigami.Theme.highlightColor

                SequentialAnimation on opacity {
                    running: root.speaking
                    loops: Animation.Infinite
                    NumberAnimation {
                        from: 0.10
                        to: 0.30
                        duration: 850
                        easing.type: Easing.InOutSine
                    }
                    NumberAnimation {
                        from: 0.30
                        to: 0.10
                        duration: 850
                        easing.type: Easing.InOutSine
                    }
                }

                SequentialAnimation on scale {
                    running: root.speaking
                    loops: Animation.Infinite
                    NumberAnimation {
                        from: 0.94
                        to: 1.08
                        duration: 1100
                        easing.type: Easing.InOutSine
                    }
                    NumberAnimation {
                        from: 1.08
                        to: 0.94
                        duration: 1100
                        easing.type: Easing.InOutSine
                    }
                }
            }

            Item {
                id: sparkleField
                visible: root.speaking
                x: orbArea.cx
                y: orbArea.cy
                width: 1
                height: 1

                RotationAnimation on rotation {
                    running: root.speaking
                    loops: Animation.Infinite
                    from: 0
                    to: 360
                    duration: 16000
                }

                Repeater {
                    model: 12

                    delegate: Rectangle {
                        required property int index
                        readonly property real angle: index * (Math.PI * 2 / 12)
                        readonly property real orbit: orbArea.orbSize * (index % 2 === 0 ? 0.86 : 1.04)
                        width: index % 3 === 0 ? 11 : (index % 2 === 0 ? 6 : 4)
                        height: width
                        radius: index % 2 === 0 ? width / 2 : 1.5
                        rotation: index % 2 === 0 ? 0 : 45
                        x: Math.cos(angle) * orbit - width / 2
                        y: Math.sin(angle) * orbit - height / 2
                        color: index % 2 === 0 ? "#ffd166" : Kirigami.Theme.highlightColor

                        SequentialAnimation on scale {
                            running: root.speaking
                            loops: Animation.Infinite
                            NumberAnimation {
                                from: 0.3
                                to: 1.5
                                duration: 650 + (index % 4) * 170
                                easing.type: Easing.InOutSine
                            }
                            NumberAnimation {
                                from: 1.5
                                to: 0.3
                                duration: 650 + (index % 4) * 170
                                easing.type: Easing.InOutSine
                            }
                        }

                        SequentialAnimation on opacity {
                            running: root.speaking
                            loops: Animation.Infinite
                            NumberAnimation {
                                from: 0.35
                                to: 1.0
                                duration: 700 + (index % 3) * 180
                                easing.type: Easing.InOutSine
                            }
                            NumberAnimation {
                                from: 1.0
                                to: 0.35
                                duration: 700 + (index % 3) * 180
                                easing.type: Easing.InOutSine
                            }
                        }
                    }
                }
            }

            Controls.Button {
                id: micButton
                width: orbArea.orbSize
                height: width
                x: orbArea.cx - width / 2
                y: orbArea.cy - height / 2
                enabled: root.pttEnabled
                opacity: enabled || root.listening ? 1.0 : 0.45
                padding: 0
                flat: true

                background: Rectangle {
                    radius: width / 2
                    color: root.listening
                           ? Kirigami.Theme.highlightColor
                           : Kirigami.Theme.alternateBackgroundColor
                    border.width: root.listening ? 0 : 2
                    border.color: root.speaking ? "#ffd166" : Kirigami.Theme.highlightColor

                    Behavior on color {
                        ColorAnimation { duration: 180 }
                    }
                }

                contentItem: Item {
                    Kirigami.Icon {
                        anchors.centerIn: parent
                        width: orbArea.orbSize * 0.42
                        height: width
                        source: "audio-input-microphone"
                        color: root.listening
                               ? Kirigami.Theme.highlightedTextColor
                               : Kirigami.Theme.highlightColor
                    }
                }

                onPressed: {
                    if (root.workspace && root.pttEnabled && !root.pttHeld) {
                        root.pttHeld = true
                        root.workspace.voice_listen_start()
                    }
                }

                onReleased: {
                    if (root.pttHeld) {
                        root.pttHeld = false
                        if (root.workspace) {
                            root.workspace.voice_listen_stop()
                        }
                    }
                }

                onCanceled: {
                    if (root.pttHeld) {
                        root.pttHeld = false
                        if (root.workspace) {
                            root.workspace.voice_listen_stop()
                        }
                    }
                }
            }

            Row {
                id: waveRow
                visible: root.listening
                anchors.horizontalCenter: parent.horizontalCenter
                y: orbArea.cy + orbArea.orbSize / 2 + 14
                spacing: 5

                Repeater {
                    model: 7

                    delegate: Item {
                        required property int index
                        width: 6
                        height: 32

                        Rectangle {
                            anchors.centerIn: parent
                            width: 6
                            height: 8
                            radius: 3
                            color: Kirigami.Theme.highlightColor

                            SequentialAnimation on height {
                                running: root.listening
                                loops: Animation.Infinite
                                NumberAnimation {
                                    from: 8
                                    to: index % 2 === 0 ? 32 : 19
                                    duration: 420 + (index % 3) * 110
                                    easing.type: Easing.InOutSine
                                }
                                NumberAnimation {
                                    from: index % 2 === 0 ? 32 : 19
                                    to: 8
                                    duration: 420 + (index % 3) * 110
                                    easing.type: Easing.InOutSine
                                }
                            }
                        }
                    }
                }
            }
        }

        Controls.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: root.statusTitle
            color: Kirigami.Theme.textColor
            font.bold: true
            font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.25
            wrapMode: Text.WordWrap
        }

        Controls.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: root.statusDetail.length > 0
            text: root.statusDetail
            color: Kirigami.Theme.textColor
            opacity: 0.8
            wrapMode: Text.WordWrap
        }

        Controls.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: root.voicePartial.length > 0
            text: "“" + root.voicePartial + "”"
            color: Kirigami.Theme.textColor
            font.italic: true
            wrapMode: Text.WrapAnywhere
        }

        Controls.Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            visible: root.errorText.length > 0 && root.activeConversationId.length > 0
            text: root.errorText
            color: root.voiceState === "interrupted"
                   ? Kirigami.Theme.textColor
                   : Kirigami.Theme.negativeTextColor
            wrapMode: Text.WrapAnywhere
        }

        RowLayout {
            Layout.alignment: Qt.AlignHCenter
            spacing: Kirigami.Units.smallSpacing

            Controls.Button {
                visible: root.listening
                text: "Kaydı İptal Et"
                icon.name: "dialog-cancel"
                onClicked: {
                    if (root.workspace) {
                        root.workspace.voice_listen_cancel()
                    }
                }
            }

            Controls.Button {
                visible: root.speaking
                text: "Sesi Durdur"
                icon.name: "media-playback-stop"
                onClicked: {
                    if (root.workspace) {
                        root.workspace.audio_stop()
                    }
                }
            }

            Controls.Button {
                visible: root.agentBusy
                text: "Ajanı Durdur"
                icon.name: "process-stop"
                onClicked: {
                    if (root.workspace) {
                        root.workspace.cancel_chat()
                    }
                }
            }

            Controls.Button {
                visible: root.needsResume
                text: "Oturumu Sürdür"
                icon.name: "media-playback-start"
                enabled: root.workspace && root.connected
                onClicked: {
                    if (root.workspace && root.activeSessionId.length > 0) {
                        root.workspace.resume_session(root.activeSessionId)
                    }
                }
            }

            Controls.Button {
                text: root.showComposer ? "Klavyeyi Gizle" : "Klavyeyle Yaz"
                icon.name: "input-keyboard"
                onClicked: root.showComposer = !root.showComposer
            }
        }

        RowLayout {
            visible: root.showComposer
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Controls.TextField {
                id: input
                Layout.fillWidth: true
                enabled: root.ready
                placeholderText: "Mesajınızı yazın… (Enter ile gönder)"
                onAccepted: root.sendTyped()
            }

            Controls.Button {
                text: "Gönder"
                icon.name: "document-send"
                highlighted: true
                enabled: root.ready && input.text.trim().length > 0
                onClicked: root.sendTyped()
            }
        }
    }
}
