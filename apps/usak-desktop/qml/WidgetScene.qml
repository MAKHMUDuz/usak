pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: scene

    property var controller

    Item {
        id: artStage
        anchors.horizontalCenter: parent.horizontalCenter
        y: 4
        width: scene.controller.width
        height: scene.controller.artSize + 44

        readonly property real cx: width / 2
        readonly property real cy: height / 2

        // Dinleme halkaları
        Item {
            id: ringHost
            visible: scene.controller.listening
            x: artStage.cx
            y: artStage.cy
            width: 1
            height: 1

            Rectangle {
                visible: scene.controller.reduceMotion
                width: scene.controller.artSize + 14
                height: width
                radius: width / 2
                anchors.centerIn: parent
                color: "transparent"
                border.width: 3
                border.color: "#8f6bff"
            }

            Repeater {
                model: scene.controller.reduceMotion ? 0 : 3

                delegate: Rectangle {
                    id: pulse
                    required property int index
                    width: scene.controller.artSize
                    height: width
                    radius: width / 2
                    anchors.centerIn: parent
                    color: "transparent"
                    border.width: 3
                    border.color: index % 2 === 0 ? "#9b7bff" : "#ffd166"

                    SequentialAnimation on scale {
                        running: scene.controller.listening && !scene.controller.reduceMotion
                        loops: Animation.Infinite
                        PauseAnimation { duration: pulse.index * 420 }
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
                        running: scene.controller.listening && !scene.controller.reduceMotion
                        loops: Animation.Infinite
                        PauseAnimation { duration: pulse.index * 420 }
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
            visible: scene.controller.speaking && !scene.controller.usingCharacters
            width: scene.controller.artSize * 1.28
            height: width
            radius: width / 2
            x: artStage.cx - width / 2
            y: artStage.cy - height / 2
            color: "#ffd166"

            SequentialAnimation on opacity {
                running: scene.controller.speaking && !scene.controller.reduceMotion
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
                running: scene.controller.speaking && !scene.controller.reduceMotion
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
            visible: scene.controller.speaking && !scene.controller.reduceMotion
            x: artStage.cx
            y: artStage.cy
            width: 1
            height: 1

            RotationAnimation on rotation {
                running: scene.controller.speaking && !scene.controller.reduceMotion
                loops: Animation.Infinite
                from: 0
                to: 360
                duration: 17000
            }

            Repeater {
                model: 12

                delegate: Rectangle {
                    id: sparkle
                    required property int index
                    readonly property real angle: index * (Math.PI * 2 / 12)
                    readonly property real orbit: scene.controller.artSize * (index % 2 === 0 ? 0.70 : 0.86)
                    width: index % 3 === 0 ? 10 : (index % 2 === 0 ? 6 : 4)
                    height: width
                    radius: index % 2 === 0 ? width / 2 : 1.5
                    rotation: index % 2 === 0 ? 0 : 45
                    x: Math.cos(angle) * orbit - width / 2
                    y: Math.sin(angle) * orbit - height / 2
                    color: index % 2 === 0 ? "#ffd166" : "#d7c6ff"

                    SequentialAnimation on scale {
                        running: scene.controller.speaking && !scene.controller.reduceMotion
                        loops: Animation.Infinite
                        NumberAnimation {
                            from: 0.3
                            to: 1.5
                            duration: 650 + (sparkle.index % 4) * 170
                            easing.type: Easing.InOutSine
                        }
                        NumberAnimation {
                            from: 1.5
                            to: 0.3
                            duration: 650 + (sparkle.index % 4) * 170
                            easing.type: Easing.InOutSine
                        }
                    }

                    SequentialAnimation on opacity {
                        running: scene.controller.speaking && !scene.controller.reduceMotion
                        loops: Animation.Infinite
                        NumberAnimation {
                            from: 0.35
                            to: 1.0
                            duration: 700 + (sparkle.index % 3) * 180
                            easing.type: Easing.InOutSine
                        }
                        NumberAnimation {
                            from: 1.0
                            to: 0.35
                            duration: 700 + (sparkle.index % 3) * 180
                            easing.type: Easing.InOutSine
                        }
                    }
                }
            }
        }

        // Görsel / nesne
        Item {
            id: artHost
            width: scene.controller.artSize
            height: scene.controller.artSize
            x: artStage.cx - width / 2
            y: artStage.cy - height / 2

            Item {
                id: characterHost
                anchors.fill: parent
                visible: scene.controller.usingCharacters
                property bool useFallback: false
                readonly property string effectiveFile: useFallback ? "normal.png" : scene.controller.characterFile
                readonly property string desiredSource: scene.controller.characterUrl(scene.controller.characterFile)
                readonly property string effectiveSource: useFallback
                                                    ? scene.controller.characterUrl("normal.png")
                                                    : desiredSource
                property var metrics: scene.controller.characterMetrics[effectiveFile] || null
                // En geniş karakter (bu beni asar, 1.83) pencereye sığarken
                // tüm karakterler aynı görsel yükseklikte çizilir.
                readonly property real maxContentRatio: 1.85
                readonly property real targetHeight: Math.min(scene.controller.artSize,
                        Math.max(48, (scene.controller.width - 12) / maxContentRatio))
                readonly property real contentRatio: {
                    if (metrics && metrics.w > 0 && metrics.h > 0) {
                        return metrics.w / metrics.h
                    }
                    if (fullImage.implicitHeight > 0) {
                        return fullImage.implicitWidth / fullImage.implicitHeight
                    }
                    return 1
                }
                readonly property real contentWidth: Math.min(scene.controller.width - 6, targetHeight * contentRatio)
                onDesiredSourceChanged: useFallback = false

                // Ölçülen (saydam kenarları kırpılmış) PNG'ler: kaynak dikdörtgeni
                // kırpılır ve içerik eşit yüksekliğe ölçeklenir.
                Image {
                    id: clippedImage
                    visible: characterHost.metrics !== null
                    anchors.centerIn: parent
                    width: characterHost.contentWidth
                    height: characterHost.targetHeight
                    source: characterHost.metrics !== null ? characterHost.effectiveSource : ""
                    sourceClipRect: characterHost.metrics !== null
                                    ? Qt.rect(characterHost.metrics.x, characterHost.metrics.y,
                                              characterHost.metrics.w, characterHost.metrics.h)
                                    : Qt.rect(0, 0, 0, 0)
                    fillMode: Image.Stretch
                    asynchronous: true
                    cache: true
                    smooth: true
                    mipmap: true
                    onStatusChanged: {
                        if (status === Image.Error
                                && characterHost.effectiveSource.length > 0
                                && !characterHost.useFallback) {
                            characterHost.useFallback = true
                        }
                    }
                }

                // Ölçüsü bilinmeyen (yeni eklenen/okunamayan) görseller için yedek:
                // kare kutuya sığdırılır.
                Image {
                    id: fullImage
                    visible: characterHost.metrics === null
                    anchors.fill: parent
                    source: characterHost.metrics === null ? characterHost.effectiveSource : ""
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                    cache: true
                    smooth: true
                    mipmap: true
                    onStatusChanged: {
                        if (status === Image.Error
                                && characterHost.effectiveSource.length > 0
                                && !characterHost.useFallback) {
                            characterHost.useFallback = true
                        }
                    }
                }
            }

            Loader {
                anchors.fill: parent
                visible: !scene.controller.usingCharacters
                sourceComponent: {
                    switch (scene.controller.appearance) {
                    case "characters":
                        return orbComponent
                    case "arch":
                        return archComponent
                    case "skull":
                        return skullComponent
                    case "mic":
                        return micComponent
                    case "custom":
                        if (!scene.controller.customImage) {
                            return orbComponent
                        }
                        return scene.controller.customIsAnimated(scene.controller.customImage) ? customAnimatedComponent : customImageComponent
                    default:
                        return orbComponent
                    }
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton

            onClicked: function (mouse) {
                if (mouse.button === Qt.RightButton) {
                    scene.controller.menuOpen = !scene.controller.menuOpen
                    return
                }
                if (mouse.button === Qt.LeftButton) {
                    scene.controller.menuOpen = false
                    if (scene.controller.workspace && scene.controller.pttEnabled) {
                        scene.controller.workspace.voice_listen_toggle()
                    }
                }
            }
        }
    }

    Item {
        id: captionBox
        visible: scene.controller.showCaption && scene.controller.captionText.length > 0
        anchors.horizontalCenter: parent.horizontalCenter
        y: artStage.y + artStage.height + 2
        width: Math.min(parent.width - 14, Math.max(190, scene.controller.artSize + 96))
        height: 68
        opacity: scene.controller.captionActive ? 1.0 : 0.82

        Text {
            anchors.fill: parent
            anchors.margins: 2
            text: scene.controller.captionText
            color: scene.controller.errorActive ? "#ff9a9a" : "#ffffff"
            style: Text.Outline
            styleColor: "#cc000000"
            font.pixelSize: scene.controller.artSize >= 150 ? 13 : 12
            font.bold: scene.controller.voiceState === "listening" || scene.controller.speaking || scene.controller.errorActive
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
        visible: scene.controller.menuOpen
        z: 150
        acceptedButtons: Qt.AllButtons
        onPressed: scene.controller.menuOpen = false
    }

    Rectangle {
        id: contextMenu
        visible: scene.controller.menuOpen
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
                            scene.controller.menuOpen = false
                            if (menuRow.modelData.action === "settings") {
                                scene.controller.openSettingsRequested()
                            } else if (menuRow.modelData.action === "conversation") {
                                scene.controller.openConversationRequested()
                            } else {
                                scene.controller.quitRequested()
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
            border.color: scene.controller.listening ? "#ffd166" : "#b9a2ff"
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
            border.color: scene.controller.listening ? "#ffd166" : "#8fd3ff"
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
            source: scene.controller.imageUrl(scene.controller.customImage)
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
            source: scene.controller.imageUrl(scene.controller.customImage)
            fillMode: Image.PreserveAspectFit
            playing: !scene.controller.reduceMotion
            paused: scene.controller.reduceMotion
            cache: true
            smooth: true
        }
    }
}
