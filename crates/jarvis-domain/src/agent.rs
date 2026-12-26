//! Ajan tanımı, yetenekleri ve bağlantı durumu.

use serde::{Deserialize, Serialize};

/// JARVIS'in desteklediği/planladığı ajan türleri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    OpenCode,
    ClaudeCode,
    Codex,
    GeminiCli,
    GenericPty,
}

impl AgentKind {
    /// Kararlı, protokolde kullanılan küçük harfli ad.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenCode => "opencode",
            Self::ClaudeCode => "claude_code",
            Self::Codex => "codex",
            Self::GeminiCli => "gemini_cli",
            Self::GenericPty => "generic_pty",
        }
    }
}

/// Ajan bağlantısında runtime'da keşfedilen yetenekler.
///
/// Varsayılan olarak hiçbir yetenek iddia edilmez; adaptör yalnızca protokol
/// görüşmesiyle doğruladığı yetenekleri `true` yapar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentCapabilities {
    pub streaming: bool,
    pub tool_events: bool,
    pub terminal: bool,
    pub permissions: bool,
    pub session_load: bool,
    pub session_resume: bool,
    pub steering: bool,
    pub cancellation: bool,
}

impl AgentCapabilities {
    /// Henüz yetenek keşfi yapılmamış ajan.
    pub const fn none() -> Self {
        Self {
            streaming: false,
            tool_events: false,
            terminal: false,
            permissions: false,
            session_load: false,
            session_resume: false,
            steering: false,
            cancellation: false,
        }
    }
}

/// Ajan oturumunun bağlantı/yaşam döngüsü durumu (bkz. Session Manager 7.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentConnectionState {
    Disconnected,
    Starting,
    Initializing,
    Ready,
    Busy,
    WaitingForPermission,
    Cancelling,
    Reconnecting,
    Failed,
    Closed,
}

impl AgentConnectionState {
    /// Oturumun artık yeni mesaj kabul etmediği kesin terminal durumlar.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Closed)
    }
}
