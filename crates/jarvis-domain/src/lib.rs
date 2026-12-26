//! JARVIS ortak domain sözleşmesi.
//!
//! Bu crate hiçbir G/Ç, Qt, ses veya protokol kodu içermez. Yalnızca bütün
//! modüllerin paylaştığı tipli kimlikler, durumlar ve veri yapılarını tanımlar.

pub mod agent;
pub mod audio;
pub mod conversation;
pub mod ids;
pub mod message;
pub mod permission;
pub mod session;
pub mod task;

pub use agent::{AgentCapabilities, AgentConnectionState, AgentKind};
pub use audio::{AudioFrame, PlaybackState, TranscriptSegment, VoiceState};
pub use conversation::ConversationState;
pub use ids::{
    AgentId, AgentSessionId, ConversationId, IdError, MessageId, PermissionRequestId, SessionId,
    TaskId, TerminalId, ToolCallId, TurnId,
};
pub use message::{
    AgentMessage, TerminalEvent, TerminalEventKind, ToolEvent, ToolEventState, UserMessage,
};
pub use permission::{PermissionDecision, PermissionOutcome, PermissionRequest, PermissionRisk};
pub use session::SessionState;
pub use task::TaskState;
