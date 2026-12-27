import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Item {
    id: root

    property var workspace
    property QtObject widgetSettings
    property int artSize: 132
    property bool reduceMotion: false

    property bool menuOpen: false
    property string reactionFile: ""
    property string lastReactionMessageId: ""
    property bool thinkingLong: false
    property bool wasBusy: false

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
    readonly property string charactersDir: root.workspace ? root.workspace.characters_dir : ""
    readonly property var characterMetrics: parseJson(root.workspace ? root.workspace.character_metrics_json : "", {})
    readonly property var messages: parseJson(root.workspace ? root.workspace.messages_json : "", [])
    readonly property var tools: parseJson(root.workspace ? root.workspace.tools_json : "", [])

    readonly property string appearance: root.widgetSettings ? root.widgetSettings.appearance : "characters"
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
    readonly property string errorText: root.voiceError.length > 0 ? root.voiceError : root.lastError
    readonly property bool errorActive: root.connected
                                && root.activeConversationId.length > 0
                                && root.errorText.length > 0
                                && !root.listening && !root.transcribing && !root.agentBusy
                                && !root.speaking
                                && root.voiceState !== "interrupted"
    readonly property bool usingCharacters: root.appearance === "characters"
                                            && root.charactersDir.length > 0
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
            return root.voicePartial.length > 0
                    ? root.voicePartial
                    : "Dinliyorum… tekrar tıkla → gönder"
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
        return "Konuşmak için tıkla"
    }

    function characterUrl(name) {
        if (!root.charactersDir || !name) {
            return ""
        }
        return "file://" + encodeURI(root.charactersDir + "/" + name)
    }

    function errorCharacterFile() {
        const e = (root.errorText || "").toLowerCase()
        if (e.indexOf("konuşma algılanamadı") >= 0
                || e.indexOf("kayıt çok kısa") >= 0
                || e.indexOf("transkript") >= 0
                || e.indexOf("stt") >= 0) {
            return "bilmiyorum.png"
        }
        return "bu ne laan.png"
    }

    function reactionForReply(text, toolCount) {
        const t = (text || "").toLowerCase()
        if (!t.trim()) {
            return "bilmiyorum.png"
        }
        if (/(yapamam|yapamazsın|mümkün değil|cannot|can't|not possible|erişemiyorum|yetkim yok|izin verilmedi)/.test(t)) {
            return "nah yapamassin.png"
        }
        if (/(çok büyük|çok uzun|limit|zaman aşımı|başarısız|hata|üzgünüm|kapsam dışı|desteklenmiyor)/.test(t)) {
            return "bu beni asar.png"
        }
        if (/(öneri|öneririm|fikir|alternatif|plan|şöyle yapabiliriz|suggest|idea)/.test(t)) {
            return "aslinda guzel fikrim var.png"
        }
        if (/(katılmıyorum|yanlış|eksik|ancak|ne yazık ki|maalesef|kabul ediyorum)/.test(t)) {
            return "fikrina kabullandim ama hic hos olmadi.png"
        }
        if (toolCount >= 3 || t.length > 900) {
            return "cildirdim.png"
        }
        if (/(merhaba|selam|teşekkür|harika|mükemmel|süper|başard|tamamlandı|hoş geldin|kolay gelsin|great|nice|welcome|happy)/.test(t)) {
            return "siritmak.png"
        }
        if (/(tamam|anladım|peki|evet|hayır|tabii|ok|okey)/.test(t) || t.length <= 40) {
            return "ok anlasildi.png"
        }
        return "siritmak.png"
    }

    function latestReplyMessage() {
        if (root.messages.length === 0) {
            return null
        }
        const last = root.messages[root.messages.length - 1]
        if (last.role === "agent" && last.complete && last.text.length > 0) {
            return last
        }
        return null
    }

    function evaluateReaction() {
        if (root.errorActive) {
            root.reactionFile = ""
            return
        }
        const message = root.latestReplyMessage()
        if (!message) {
            root.reactionFile = ""
            return
        }
        root.lastReactionMessageId = message.id
        root.reactionFile = root.reactionForReply(message.text, root.tools.length)
        reactionTimer.restart()
    }

    readonly property string characterFile: {
        if (!root.usingCharacters) {
            return ""
        }
        if (root.errorActive) {
            return root.errorCharacterFile()
        }
        if (root.agentBusy) {
            return root.thinkingLong ? "daha fazla dusunuyorum.png" : "dusunuyorum.png"
        }
        if (root.transcribing) {
            return "dusunuyorum.png"
        }
        if (root.listening) {
            return "normal.png"
        }
        if (root.speaking) {
            return root.reactionFile.length > 0 ? root.reactionFile : "siritmak.png"
        }
        if (root.reactionFile.length > 0) {
            return root.reactionFile
        }
        return "normal.png"
    }

    onAgentBusyChanged: {
        if (root.agentBusy) {
            root.wasBusy = true
            root.thinkingLong = false
            root.reactionFile = ""
            reactionTimer.stop()
            thinkingTimer.restart()
        } else {
            thinkingTimer.stop()
            root.thinkingLong = false
            if (root.wasBusy) {
                root.wasBusy = false
                root.evaluateReaction()
            }
        }
    }

    // Hızlı yanıtlarda ajan "busy" durumu tek karede görülmeyebilir; tepki
    // karakteri mesaj tamamlandığında da kimliğe göre bir kez seçilir.
    onMessagesChanged: {
        if (root.listening || root.transcribing || root.agentBusy || root.errorActive) {
            return
        }
        const message = root.latestReplyMessage()
        if (message && message.id !== root.lastReactionMessageId) {
            root.lastReactionMessageId = message.id
            root.reactionFile = root.reactionForReply(message.text, root.tools.length)
            reactionTimer.restart()
        }
    }

    onListeningChanged: {
        if (root.listening) {
            root.reactionFile = ""
            root.thinkingLong = false
            thinkingTimer.stop()
            reactionTimer.stop()
        }
    }

    onToolsChanged: {
        if (root.agentBusy && root.tools.length > 0) {
            root.thinkingLong = true
        }
    }

    onErrorTextChanged: {
        if (root.errorText.length > 0) {
            root.reactionFile = ""
            reactionTimer.stop()
        }
    }

    Timer {
        id: thinkingTimer
        interval: 3500
        repeat: false
        onTriggered: {
            if (root.agentBusy || root.transcribing) {
                root.thinkingLong = true
            }
        }
    }

    Timer {
        id: reactionTimer
        interval: 18000
        repeat: false
        onTriggered: root.reactionFile = ""
    }

    WidgetScene {
        anchors.fill: parent
        controller: root
    }

}
