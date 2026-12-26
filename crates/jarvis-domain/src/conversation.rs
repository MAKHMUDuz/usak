//! Konuşma durum makinesi (bkz. ürün gereksinimi 10).

use serde::{Deserialize, Serialize};

/// Kullanıcı ile JARVIS arasındaki sesli/metin sohbetin durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationState {
    Idle,
    Listening,
    Transcribing,
    UserSpeaking,
    Submitting,
    AgentThinking,
    AgentStreaming,
    TtsPreparing,
    Speaking,
    Interrupted,
    WaitingForPermission,
    Completed,
    Error,
    Closed,
}

impl ConversationState {
    /// İmkânsız durum geçişlerini reddeder.
    ///
    /// Özellikle:
    /// - `Closed` durumundan hiçbir geçiş yoktur (ör. `Closed -> Speaking` yasak).
    /// - `Interrupted` doğrudan `Speaking`'e dönemez; eski kuyruk tekrar oynatılmaz.
    /// - `WaitingForPermission` kullanıcı/izin kararı olmadan ilerlemez.
    pub const fn can_transition_to(self, next: Self) -> bool {
        use ConversationState::*;
        matches!(
            (self, next),
            (Idle, Listening | Submitting | Closed)
                | (Listening, Transcribing | UserSpeaking | Idle | Closed)
                | (
                    Transcribing,
                    UserSpeaking | Listening | Submitting | Idle | Error | Closed
                )
                | (
                    UserSpeaking,
                    Transcribing | Listening | Interrupted | Closed
                )
                | (
                    Submitting,
                    AgentThinking | WaitingForPermission | Error | Closed
                )
                | (
                    AgentThinking,
                    AgentStreaming
                        | TtsPreparing
                        | WaitingForPermission
                        | Completed
                        | Error
                        | Closed
                )
                | (
                    AgentStreaming,
                    TtsPreparing
                        | Speaking
                        | WaitingForPermission
                        | Completed
                        | Interrupted
                        | Error
                        | Closed
                )
                | (TtsPreparing, Speaking | Interrupted | Error | Closed)
                | (
                    Speaking,
                    Listening | Interrupted | Completed | WaitingForPermission | Error | Closed
                )
                | (Interrupted, Listening | Idle | Closed)
                | (
                    WaitingForPermission,
                    AgentThinking | AgentStreaming | TtsPreparing | Completed | Error | Closed
                )
                | (Completed, Idle | Closed)
                | (Error, Idle | Closed)
        )
    }
}
