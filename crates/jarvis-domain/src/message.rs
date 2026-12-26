//! Kullanıcı/ajan mesajları ile araç ve terminal olayları.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{
    AgentId, AgentSessionId, ConversationId, MessageId, SessionId, TerminalId, ToolCallId, TurnId,
};

/// Kullanıcının JARVIS'e gönderdiği metin (STT son transkripti veya yazılı girdi).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserMessage {
    pub id: MessageId,
    pub conversation_id: ConversationId,
    pub turn_id: Option<TurnId>,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

/// Ajanın ürettiği gerçek yanıt metni.
///
/// `complete == false` akış (streaming) sırasındaki kısmi metni temsil eder;
/// aynı mesaj kimliği tamamlandığında nihai metinle güncellenir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentMessage {
    pub id: MessageId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    pub agent_session_id: Option<AgentSessionId>,
    pub turn_id: Option<TurnId>,
    pub text: String,
    pub complete: bool,
    pub created_at: DateTime<Utc>,
}

/// Ajanın araç çağrısı olayının durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolEventState {
    Started,
    Completed,
    Failed,
}

/// Ajan protokolünden normalize edilen araç olayı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolEvent {
    pub session_id: SessionId,
    pub agent_id: AgentId,
    pub tool_call_id: ToolCallId,
    pub tool_name: String,
    pub state: ToolEventState,
    pub summary: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

/// Terminal akışı olayının türü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalEventKind {
    Started,
    Output,
    Exited,
}

/// Ajanın başlattığı gerçek terminal sürecine ait olay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalEvent {
    pub session_id: SessionId,
    pub terminal_id: TerminalId,
    pub kind: TerminalEventKind,
    pub data: Option<String>,
    pub exit_code: Option<i32>,
    pub occurred_at: DateTime<Utc>,
}
