import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: root

    property QtObject workspace
    property QtObject widgetSettings
    property int artSize: 132
    property bool reduceMotion: false

    property bool pttHeld: false
    property bool menuOpen: false

    signal openSettingsRequested()
    signal openConversationRequested()
    signal quitRequested()

    function parseJson(text, fallback) {
        try {
            return JSON.parse(text)
        } catch (error) {
            return fallback
        }
    }

    function imageUrl(path) {
        if (!path) {
            return ""
        }
        return path.indexOf("://") >= 0 ? path : ("file://" + path)
    }

    function customIsAnimated(path) {
        const lower = (path || "").toLowerCase()
        return lower.endsWith(".gif") || lower.endsWith(".webp") || lower.endsWith(".apng")
    }

    readonly property bool connected: root.workspace ? root.workspace.connected : false
    readonly property var sessions: parseJson(root.workspace ? root.workspace.sessions_json : "", [])
    readonly property string activeSessionId: root.workspace ? root.workspace.active_session_id : ""
    readonly property string activeConversationId: root.workspace ? root.workspace.active_conversation_id : ""
    readonly property string activeState: root.workspace ? root.workspace.active_state : ""
    readonly property string lastError: root.workspace ? root.workspace.last_error : ""
    readonly property string voiceState: root.workspace ? root.workspace.voice_state : "idle"
    readonly property string voicePartial: root.workspace ? root.workspace.voice_partial : ""
    readonly property string voiceError: root.workspace ? root.workspace.voice_error : ""
    readonly property string playbackState: root.workspace ? root.workspace.playback_state : "idle"
    readonly property string speechCaption: root.workspace ? root.workspace.speech_caption : ""

    readonly property string appearance: root.widgetSettings ? root.widgetSettings.appearance : "orb"
    readonly property string customImage: root.widgetSettings ? root.widgetSettings.customImage : ""
    readonly property bool showCaption: root.widgetSettings ? root.widgetSettings.showCaption : true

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
    readonly property bool pttEnabled: root.ready
                              && !root.agentBusy
                              && root.voiceState !== "transcribing"
                              && root.voiceState !== "sending"
    readonly property bool errorActive: root.connected
                                && root.activeConversationId.length > 0
                                && (root.voiceState === "error"
                                    || (root.voiceError.length > 0 && !root.listening
                                        && root.voiceState !== "interrupted"))
    readonly property string errorText: root.voiceError.length > 0 ? root.voiceError : root.lastError
    readonly property bool captionActive: root.listening || root.transcribing || root.agentBusy
                                          || root.speaking || root.errorActive
                                          || !root.connected || !root.ready

    readonly property string captionText: {
        if (!root.connected) {
            return root.lastError.length > 0
                    ? "USAK servisi kapalı — usakd çalışıyor mu?"
                    : "Bağlanıyor…"
        }
        if (root.activeConversationId.length === 0) {
            return root.lastError.length > 0 ? root.lastError : "Oturum hazırlanıyor…"
        }
        if (root.errorActive) {
            return root.errorText
        }
        if (root.voiceState === "listening") {
            return root.voicePartial.length > 0 ? root.voicePartial : "Dinliyorum…"
        }
        if (root.transcribing) {
            return "Yazıya dökülüyor…"
        }
        if (root.speaking) {
            return root.speechCaption.length > 0 ? root.speechCaption : "Ajan konuşuyor…"
        }
        if (root.agentBusy) {
            return "Ajan düşünüyor…"
        }
        if (root.voiceState === "interrupted") {
            return root.voiceError.length > 0 ? root.voiceError : "Durduruldu"
        }
        if (root.needsResume) {
            return "Oturumu sürdürmek için sağ tık → Ayarlar"
        }
        return "Basılı tut → konuş"
    }

    Item {
        id: artStage
        anchors.horizontalCenter: parent.horizontalCenter
        y: 4
        width: root.width
        height: root.artSize + 44

        readonly property real cx: width / 2
        readonly property real cy: height / 2

        // Dinleme halkaları
        Item {
            id: ringHost
            visible: root.listening
            x: artStage.cx
            y: artStage.cy
            width: 1
            height: 1

            Rectangle {
                visible: root.reduceMotion
                width: root.artSize + 14
                height: width
                radius: width / 2
                anchors.centerIn: parent
                color: "transparent"
                border.width: 3
                border.color: "#8f6bff"
            }

            Repeater {
                model: root.reduceMotion ? 0 : 3

                delegate: Rectangle {
                    required property int index
                    width: root.artSize
                    height: width
                    radius: width / 2
                    anchors.centerIn: parent
                    color: "transparent"
                    border.width: 3
                    border.color: index % 2 === 0 ? "#9b7bff" : "#ffd166"

                    SequentialAnimation on scale {
                        running: root.listening && !root.reduceMotion
                        loops: Animation.Infinite
                        PauseAnimation { duration: index * 420 }
                        NumberAnimation {
                            from: 0.96
                            to: 1.62
                            duration: 1400
                            easing.type: Easing.OutCubic
                        }
                        NumberAnimation {
                            from: 1.62
                            to: 0.96
                            duration: 1
                        }
                    }

                    SequentialAnimation on opacity {
                        running: root.listening && !root.reduceMotion
                        loops: Animation.Infinite
                        PauseAnimation { duration: index * 420 }
                        NumberAnimation {
                            from: 0.70
                            to: 0.0
                            duration: 1400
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

        // Konuşma parlaması
        Rectangle {
            id: speakHalo
            visible: root.speaking
            width: root.artSize * 1.28
            height: width
            radius: width / 2
            x: artStage.cx - width / 2
            y: artStage.cy - height / 2
            color: "#ffd166"

            SequentialAnimation on opacity {
                running: root.speaking && !root.reduceMotion
                loops: Animation.Infinite
                NumberAnimation {
                    from: 0.10
                    to: 0.34
                    duration: 820
                    easing.type: Easing.InOutSine
                }
                NumberAnimation {
                    from: 0.34
                    to: 0.10
                    duration: 820
                    easing.type: Easing.InOutSine
                }
            }

            SequentialAnimation on scale {
                running: root.speaking && !root.reduceMotion
                loops: Animation.Infinite
                NumberAnimation {
                    from: 0.94
                    to: 1.07
                    duration: 1050
                    easing.type: Easing.InOutSine
                }
                NumberAnimation {
                    from: 1.07
                    to: 0.94
                    duration: 1050
                    easing.type: Easing.InOutSine
                }
            }
        }

        // Konuşurken dönen kıvılcımlar
        Item {
            id: sparkleField
            visible: root.speaking && !root.reduceMotion
            x: artStage.cx
            y: artStage.cy
            width: 1
            height: 1

            RotationAnimation on rotation {
                running: root.speaking && !root.reduceMotion
                loops: Animation.Infinite
                from: 0
                to: 360
                duration: 17000
            }

            Repeater {
                model: 12

                delegate: Rectangle {
                    required property int index
                    readonly property real angle: index * (Math.PI * 2 / 12)
                    readonly property real orbit: root.artSize * (index % 2 === 0 ? 0.70 : 0.86)
                    width: index % 3 === 0 ? 10 : (index % 2 === 0 ? 6 : 4)
                    height: width
                    radius: index % 2 === 0 ? width / 2 : 1.5
                    rotation: index % 2 === 0 ? 0 : 45
                    x: Math.cos(angle) * orbit - width / 2
                    y: Math.sin(angle) * orbit - height / 2
                    color: index % 2 === 0 ? "#ffd166" : "#d7c6ff"

                    SequentialAnimation on scale {
                        running: root.speaking && !root.reduceMotion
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
                        running: root.speaking && !root.reduceMotion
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

        // Görsel / nesne
        Item {
            id: artHost
            width: root.artSize
            height: root.artSize
            x: artStage.cx - width / 2
            y: artStage.cy - height / 2

            Loader {
                anchors.fill: parent
                sourceComponent: {
                    switch (root.appearance) {
                    case "arch":
                        return archComponent
                    case "skull":
                        return skullComponent
                    case "mic":
                        return micComponent
                    case "custom":
                        if (!root.customImage) {
                            return orbComponent
                        }
                        return root.customIsAnimated(root.customImage) ? customAnimatedComponent : customImageComponent
                    default:
                        return orbComponent
                    }
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton

            onPressed: function (mouse) {
                if (mouse.button === Qt.RightButton) {
                    root.menuOpen = !root.menuOpen
                    return
                }
                if (mouse.button === Qt.LeftButton) {
                    root.menuOpen = false
                    if (root.pttEnabled && !root.pttHeld) {
                        root.pttHeld = true
                        if (root.workspace) {
                            root.workspace.voice_listen_start()
                        }
                    }
                }
            }

            onReleased: function (mouse) {
                if (mouse.button === Qt.LeftButton && root.pttHeld) {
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
    }

    Rectangle {
        id: captionBox
        visible: root.showCaption && root.captionText.length > 0
        anchors.horizontalCenter: parent.horizontalCenter
        y: artStage.y + artStage.height + 2
        width: Math.min(parent.width - 14, Math.max(190, root.artSize + 96))
        height: 68
        radius: 14
        color: "#e612141c"
        border.width: 1
        border.color: root.errorActive ? "#ccff7b7b"
                              : root.captionActive ? "#55ffffff" : "#22ffffff"
        opacity: root.captionActive ? 1.0 : 0.78

        Controls.Label {
            anchors.fill: parent
            anchors.margins: 8
            text: root.captionText
            color: root.errorActive ? "#ff9a9a" : "#f4f6fb"
            font.pixelSize: root.artSize >= 150 ? 13 : 12
            font.bold: root.voiceState === "listening" || root.speaking
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
    }

    // Sağ tık menüsü: layer-shell yüzeyinde ayrı popup açmamak için pencere içinde çizilir.
    MouseArea {
        anchors.fill: parent
        visible: root.menuOpen
        z: 150
        acceptedButtons: Qt.AllButtons
        onPressed: root.menuOpen = false
    }

    Rectangle {
        id: contextMenu
        visible: root.menuOpen
        z: 200
        width: 164
        height: menuColumn.implicitHeight + 12
        radius: 14
        color: "#f0161a24"
        border.width: 1
        border.color: "#55ffffff"
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(8, artStage.y + 24)

        Column {
            id: menuColumn
            x: 6
            y: 6
            width: parent.width - 12
            spacing: 2

            Repeater {
                model: [
                    { label: "Ayarlar", icon: "settings-configure", action: "settings" },
                    { label: "Sohbeti Aç", icon: "view-conversation-balloon", action: "conversation" },
                    { label: "Çıkış", icon: "application-exit", action: "quit" }
                ]

                delegate: Rectangle {
                    id: menuRow
                    required property var modelData
                    width: menuColumn.width
                    height: 36
                    radius: 8
                    color: rowMouse.containsMouse ? "#33415a" : "transparent"

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 8

                        Kirigami.Icon {
                            source: menuRow.modelData.icon
                            color: "#f4f6fb"
                            Layout.preferredWidth: 18
                            Layout.preferredHeight: 18
                        }

                        Controls.Label {
                            text: menuRow.modelData.label
                            color: "#f4f6fb"
                            font.pixelSize: 13
                            Layout.fillWidth: true
                        }
                    }

                    MouseArea {
                        id: rowMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton
                        onClicked: {
                            root.menuOpen = false
                            if (menuRow.modelData.action === "settings") {
                                root.openSettingsRequested()
                            } else if (menuRow.modelData.action === "conversation") {
                                root.openConversationRequested()
                            } else {
                                root.quitRequested()
                            }
                        }
                    }
                }
            }
        }
    }

    Component {
        id: orbComponent

        Rectangle {
            radius: width / 2
            border.width: 2
            border.color: root.listening ? "#ffd166" : "#b9a2ff"
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#8657ff" }
                GradientStop { position: 1.0; color: "#3d1ab3" }
            }

            Kirigami.Icon {
                anchors.centerIn: parent
                width: parent.width * 0.42
                height: width
                source: "audio-input-microphone"
                color: "#ffffff"
            }
        }
    }

    Component {
        id: micComponent

        Rectangle {
            radius: width / 2
            border.width: 2
            border.color: root.listening ? "#ffd166" : "#8fd3ff"
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#2c7fb8" }
                GradientStop { position: 1.0; color: "#123c61" }
            }

            Kirigami.Icon {
                anchors.centerIn: parent
                width: parent.width * 0.46
                height: width
                source: "audio-input-microphone"
                color: "#ffffff"
            }
        }
    }

    Component {
        id: archComponent

        Image {
            source: "assets/arch.svg"
            sourceSize.width: 512
            sourceSize.height: 512
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            smooth: true
            mipmap: true
        }
    }

    Component {
        id: skullComponent

        Image {
            source: "assets/skull.svg"
            sourceSize.width: 512
            sourceSize.height: 512
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            smooth: true
            mipmap: true
        }
    }

    Component {
        id: customImageComponent

        Image {
            source: root.imageUrl(root.customImage)
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            cache: true
            smooth: true
            mipmap: true
        }
    }

    Component {
        id: customAnimatedComponent

        AnimatedImage {
            source: root.imageUrl(root.customImage)
            fillMode: Image.PreserveAspectFit
            playing: !root.reduceMotion
            paused: root.reduceMotion
            cache: true
            smooth: true
        }
    }
}
