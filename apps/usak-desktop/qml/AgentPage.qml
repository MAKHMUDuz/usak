import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: root

    property QtObject workspace
    property QtObject bridge
    signal openConversationRequested()

    function parseJson(text, fallback) {
        try {
            return JSON.parse(text)
        } catch (error) {
            return fallback
        }
    }

    function authLabel(state) {
        if (state === "authenticated") {
            return "Kimlik doğrulandı"
        }
        if (state === "auth_required") {
            return "Kimlik doğrulama gerekli"
        }
        if (state === "not_applicable") {
            return "Gerekli değil"
        }
        return "Bilinmiyor"
    }

    function sessionStateLabel(state) {
        if (state === "ready") {
            return "Hazır"
        }
        if (state === "busy") {
            return "Yanıt veriyor"
        }
        if (state === "closed") {
            return "Kapalı"
        }
        if (state === "error") {
            return "Hata"
        }
        if (state === "needs_resume") {
            return "Sürdürülmeli"
        }
        return state || "-"
    }

    readonly property bool connected: root.workspace ? root.workspace.connected : false
    readonly property var agent: parseJson(root.workspace ? root.workspace.agent_json : "", null)
    readonly property var sessions: parseJson(root.workspace ? root.workspace.sessions_json : "", [])
    readonly property string lastError: root.workspace ? root.workspace.last_error : ""
    readonly property var capabilityRows: root.agent ? [
        { label: "Akış (streaming)", value: root.agent.capabilities.streaming },
        { label: "Araç olayları", value: root.agent.capabilities.tool_events },
        { label: "İzin istekleri", value: root.agent.capabilities.permissions },
        { label: "Terminal", value: root.agent.capabilities.terminal },
        { label: "Oturum yükleme", value: root.agent.capabilities.session_load },
        { label: "Oturum sürdürme", value: root.agent.capabilities.session_resume },
        { label: "Yönlendirme (steering)", value: root.agent.capabilities.steering },
        { label: "İptal", value: root.agent.capabilities.cancellation }
    ] : []

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing

        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            Controls.Label {
                text: "OpenCode Ajanı"
                color: Kirigami.Theme.textColor
                font.bold: true
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.6
            }

            Item { Layout.fillWidth: true }

            Controls.Label {
                text: root.connected ? "Daemon bağlı" : "Daemon bağlantısı yok"
                color: root.connected ? Kirigami.Theme.textColor : Kirigami.Theme.negativeTextColor
            }

            Controls.Button {
                text: "Yenile"
                icon.name: "view-refresh"
                onClicked: {
                    if (root.workspace) {
                        root.workspace.refresh()
                    }
                }
            }
        }

        Rectangle {
            visible: root.lastError.length > 0
            Layout.fillWidth: true
            implicitHeight: errorLabel.implicitHeight + Kirigami.Units.largeSpacing * 2
            radius: Kirigami.Units.smallSpacing
            color: Kirigami.Theme.backgroundColor
            border.width: 1
            border.color: Kirigami.Theme.negativeTextColor

            Controls.Label {
                id: errorLabel
                anchors.fill: parent
                anchors.margins: Kirigami.Units.largeSpacing
                text: root.lastError
                color: Kirigami.Theme.negativeTextColor
                wrapMode: Text.WordWrap
            }
        }

        Controls.ScrollView {
            id: scroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            ColumnLayout {
                width: scroll.availableWidth
                spacing: Kirigami.Units.largeSpacing

                Kirigami.Card {
                    Layout.fillWidth: true
                    contentItem: ColumnLayout {
                        spacing: Kirigami.Units.smallSpacing

                        Controls.Label {
                            text: "Ajan durumu"
                            color: Kirigami.Theme.textColor
                            font.bold: true
                            font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.2
                        }

                        GridLayout {
                            columns: 2
                            columnSpacing: Kirigami.Units.largeSpacing
                            rowSpacing: Kirigami.Units.smallSpacing
                            Layout.fillWidth: true

                            Controls.Label { text: "Görünen ad"; color: Kirigami.Theme.textColor; font.bold: true }
                            Controls.Label {
                                text: root.agent ? (root.agent.display_name || "-") : "-"
                                color: Kirigami.Theme.textColor
                                wrapMode: Text.WrapAnywhere
                                Layout.fillWidth: true
                            }

                            Controls.Label { text: "Kullanılabilir"; color: Kirigami.Theme.textColor; font.bold: true }
                            Controls.Label {
                                text: root.agent ? (root.agent.available ? "Evet" : "Hayır") : "-"
                                color: Kirigami.Theme.textColor
                                Layout.fillWidth: true
                            }

                            Controls.Label { text: "Sürüm"; color: Kirigami.Theme.textColor; font.bold: true }
                            Controls.Label {
                                text: root.agent && root.agent.version ? root.agent.version : "-"
                                color: Kirigami.Theme.textColor
                                Layout.fillWidth: true
                            }

                            Controls.Label { text: "İkili yolu"; color: Kirigami.Theme.textColor; font.bold: true }
                            Controls.Label {
                                text: root.agent && root.agent.binary_path ? root.agent.binary_path : "-"
                                color: Kirigami.Theme.textColor
                                wrapMode: Text.WrapAnywhere
                                Layout.fillWidth: true
                            }

                            Controls.Label { text: "Kimlik doğrulama"; color: Kirigami.Theme.textColor; font.bold: true }
                            Controls.Label {
                                text: root.agent ? root.authLabel(root.agent.auth_state) : "-"
                                color: Kirigami.Theme.textColor
                                Layout.fillWidth: true
                            }

                            Controls.Label { text: "Bağlantı"; color: Kirigami.Theme.textColor; font.bold: true }
                            Controls.Label {
                                text: root.agent ? (root.agent.connection_state || "-") : "-"
                                color: Kirigami.Theme.textColor
                                Layout.fillWidth: true
                            }

                            Controls.Label { text: "ACP sürümü"; color: Kirigami.Theme.textColor; font.bold: true }
                            Controls.Label {
                                text: root.agent && root.agent.protocol_version ? String(root.agent.protocol_version) : "-"
                                color: Kirigami.Theme.textColor
                                Layout.fillWidth: true
                            }
                        }

                        Controls.Label {
                            visible: root.agent && root.agent.auth_guidance
                            text: root.agent && root.agent.auth_guidance
                                  ? ("Kimlik doğrulama yönlendirmesi: " + root.agent.auth_guidance)
                                  : ""
                            color: Kirigami.Theme.textColor
                            wrapMode: Text.WrapAnywhere
                            Layout.fillWidth: true
                        }

                        Controls.Label {
                            visible: root.agent && root.agent.last_connection_result
                            text: root.agent && root.agent.last_connection_result
                                  ? ("Son bağlantı sonucu: " + root.agent.last_connection_result)
                                  : ""
                            color: Kirigami.Theme.negativeTextColor
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }

                        Kirigami.Separator { Layout.fillWidth: true }

                        Controls.Label {
                            text: "Bildirilen yetenekler (ACP initialize yanıtından)"
                            color: Kirigami.Theme.textColor
                            font.bold: true
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }

                        GridLayout {
                            columns: 2
                            columnSpacing: Kirigami.Units.largeSpacing
                            rowSpacing: Kirigami.Units.smallSpacing
                            Layout.fillWidth: true

                            Repeater {
                                model: root.capabilityRows

                                delegate: Controls.Label {
                                    required property var modelData
                                    text: modelData.label + ": " + (modelData.value ? "var" : "yok")
                                    color: modelData.value ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
                                    Layout.fillWidth: true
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
                            text: "Yeni oturum (isteğe bağlı)"
                            color: Kirigami.Theme.textColor
                            font.bold: true
                            font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.2
                        }

                        Controls.Label {
                            text: "Çalışma klasörünüzü yazıp yeni oturum açabilirsiniz. Uygulama açılışta sizin için otomatik olarak bir oturum hazırlar; ekstra işlem gerekmez."
                            color: Kirigami.Theme.textColor
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Kirigami.Units.smallSpacing

                            Controls.TextField {
                                id: cwdField
                                Layout.fillWidth: true
                                placeholderText: "/home/kullanici/proje"
                                text: root.workspace ? root.workspace.default_workspace : ""
                            }

                            Controls.Button {
                                text: "Oturum Oluştur"
                                icon.name: "list-add"
                                enabled: root.workspace && root.connected && cwdField.text.trim().length > 0
                                onClicked: {
                                    root.workspace.create_session(cwdField.text)
                                }
                            }
                        }
                    }
                }

                Controls.Label {
                    text: "Oturumlar (" + root.sessions.length + ")"
                    color: Kirigami.Theme.textColor
                    font.bold: true
                    font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.2
                }

                Controls.Label {
                    visible: root.sessions.length === 0
                    text: "Kayıtlı OpenCode oturumu yok. Bir çalışma klasörüyle yeni oturum oluşturun."
                    color: Kirigami.Theme.textColor
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                Repeater {
                    model: root.sessions

                    delegate: Rectangle {
                        id: sessionCard
                        required property var modelData
                        readonly property bool active: root.workspace
                                                      && root.workspace.active_session_id === modelData.local_session_id
                        readonly property string titleText: modelData.title && modelData.title.length > 0
                                                             ? modelData.title
                                                             : "Başlıksız oturum"

                        Layout.fillWidth: true
                        implicitHeight: sessionContent.implicitHeight + Kirigami.Units.largeSpacing
                        radius: Kirigami.Units.smallSpacing
                        color: Kirigami.Theme.alternateBackgroundColor
                        border.width: active ? 2 : 1
                        border.color: active ? Kirigami.Theme.highlightColor : Kirigami.Theme.disabledTextColor

                        ColumnLayout {
                            id: sessionContent
                            anchors.fill: parent
                            anchors.margins: Kirigami.Units.smallSpacing
                            spacing: Kirigami.Units.smallSpacing

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: Kirigami.Units.smallSpacing

                                Controls.Label {
                                    text: sessionCard.titleText
                                    color: Kirigami.Theme.textColor
                                    font.bold: true
                                    wrapMode: Text.WrapAnywhere
                                    Layout.fillWidth: true
                                }

                                Controls.Label {
                                    text: root.sessionStateLabel(sessionCard.modelData.state)
                                    color: sessionCard.modelData.state === "error"
                                           ? Kirigami.Theme.negativeTextColor
                                           : Kirigami.Theme.textColor
                                    font.bold: true
                                }
                            }

                            Controls.Label {
                                text: "Çalışma klasörü: " + sessionCard.modelData.working_directory
                                color: Kirigami.Theme.textColor
                                wrapMode: Text.WrapAnywhere
                                Layout.fillWidth: true
                            }

                            Controls.Label {
                                text: "Yerel oturum: " + sessionCard.modelData.local_session_id
                                      + " · Uzak oturum: " + sessionCard.modelData.remote_session_id
                                color: Kirigami.Theme.textColor
                                wrapMode: Text.WrapAnywhere
                                Layout.fillWidth: true
                            }

                            Controls.Label {
                                text: "Ajan: " + sessionCard.modelData.agent_type
                                      + " · ACP v" + sessionCard.modelData.protocol_version
                                      + " · Güncelleme: " + sessionCard.modelData.updated_at
                                color: Kirigami.Theme.textColor
                                wrapMode: Text.WrapAnywhere
                                Layout.fillWidth: true
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: Kirigami.Units.smallSpacing

                                Controls.Button {
                                    text: sessionCard.active ? "Aktif Sohbet" : "Sohbette Aç"
                                    icon.name: "view-conversation-balloon"
                                    enabled: root.workspace
                                             && sessionCard.modelData.state !== "closed"
                                             && sessionCard.modelData.state !== "needs_resume"
                                    onClicked: {
                                        root.workspace.select_session(sessionCard.modelData.local_session_id,
                                                                     sessionCard.modelData.conversation_id)
                                        root.openConversationRequested()
                                    }
                                }

                                Controls.Button {
                                    text: "Sürdür (Resume)"
                                    icon.name: "media-playback-start"
                                    enabled: root.workspace && root.connected
                                             && sessionCard.modelData.state !== "closed"
                                             && sessionCard.modelData.state !== "busy"
                                    highlighted: sessionCard.modelData.state === "needs_resume"
                                    onClicked: {
                                        root.workspace.resume_session(sessionCard.modelData.local_session_id)
                                        root.openConversationRequested()
                                    }
                                }

                                Controls.Button {
                                    text: "Kapat"
                                    icon.name: "window-close"
                                    enabled: root.workspace && root.connected
                                             && sessionCard.modelData.state !== "closed"
                                    onClicked: {
                                        root.workspace.close_session(sessionCard.modelData.local_session_id)
                                    }
                                }

                                Item { Layout.fillWidth: true }
                            }
                        }
                    }
                }

                Controls.Label {
                    text: "Not: Sürdürme (resume) ACP `session/resume` kullanır; OpenCode eski konuşma geçmişini yeniden oynatmaz, geçmiş USAK'ın yerel SQLite veritabanından yüklenir. `session/load` ile yeniden oynatma bu arayüzde kullanılmaz."
                    color: Kirigami.Theme.textColor
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
        }
    }
}
