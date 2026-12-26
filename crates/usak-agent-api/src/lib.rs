//! USAK ajan adaptörleri için ortak sözleşme.
//!
//! Her CLI ajanı (OpenCode, ileride Codex/Claude/Gemini/PTY) bu tipleri
//! kullanarak normalize edilmiş olay ve yetenek bildirir. Desteklenmeyen bir
//! işlem sessizce başarı döndürmez; `UnsupportedCapability` üretir.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use usak_domain::{AgentCapabilities, AgentConnectionState, AgentId, AgentKind};

#[derive(Debug, Error, Clone)]
pub enum AgentApiError {
    #[error("desteklenmeyen yetenek: {0}")]
    UnsupportedCapability(String),
    #[error("ajan bağlantısı yok")]
    Disconnected,
    #[error("bu oturumda zaten aktif bir prompt var")]
    PromptInFlight,
    #[error("oturum bulunamadı: {0}")]
    SessionNotFound(String),
    #[error("çalışma klasörü geçersiz: {0}")]
    InvalidWorkspace(String),
    #[error("ajan ikilisi bulunamadı: {0}")]
    BinaryNotFound(String),
    #[error("kimlik doğrulama gerekli: {0}")]
    AuthRequired(String),
    #[error("zaman aşımı: {0}")]
    Timeout(String),
    #[error("protokol hatası: {0}")]
    Protocol(String),
    #[error("süreç hatası: {0}")]
    Process(String),
    #[error("ajan hatası: {0}")]
    Agent(String),
}

impl AgentApiError {
    pub fn is_auth_required(&self) -> bool {
        matches!(self, Self::AuthRequired(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthState {
    Unknown,
    Authenticated,
    AuthRequired,
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentDescriptor {
    pub id: AgentId,
    pub kind: AgentKind,
    pub display_name: String,
    pub executable_path: Option<String>,
    pub version: Option<String>,
    pub available: bool,
    pub auth_state: AuthState,
    pub auth_guidance: Option<String>,
    pub last_connection_result: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionOptionInfo {
    pub option_id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRequestInfo {
    pub session_id: String,
    pub tool_call_id: Option<String>,
    pub title: String,
    pub options: Vec<PermissionOptionInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionDecision {
    Selected { option_id: String },
    Cancelled,
}

#[async_trait]
pub trait PermissionGateway: Send + Sync {
    /// Kullanıcıya izin isteğini iletir ve kararını bekler.
    async fn request(&self, request: PermissionRequestInfo) -> PermissionDecision;
}

/// Adaptörden gelen normalize edilmiş güncellemeler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentUpdate {
    MessageDelta {
        text: String,
    },
    ThoughtDelta {
        text: String,
    },
    ToolCall {
        tool_call_id: String,
        title: String,
        tool_kind: String,
        status: String,
    },
    ToolUpdate {
        tool_call_id: String,
        title: Option<String>,
        tool_kind: Option<String>,
        status: Option<String>,
        content_summary: Option<String>,
    },
    Plan {
        entries: Vec<String>,
    },
    ModeUpdate {
        current_mode_id: String,
    },
    ConfigOptions {
        config_options: serde_json::Value,
    },
    SessionInfo {
        title: Option<String>,
    },
    Usage {
        used: Option<u64>,
        size: Option<u64>,
        cost_amount: Option<f64>,
        currency: Option<String>,
    },
    Notice {
        message: String,
    },
}

/// Oturum kimliğiyle etiketlenmiş adaptör olayı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentEventEnvelope {
    /// Harici ajanın oturum kimliği (USAK yerel `SessionId`'sinden farklıdır).
    pub remote_session_id: String,
    pub update: AgentUpdate,
}

#[async_trait]
pub trait AgentEventSink: Send + Sync {
    async fn emit(&self, event: AgentEventEnvelope);

    /// Bağlantı/süreç durumu değiştiğinde çağrılır (çökme veya temiz kapanış).
    async fn connection_state_changed(
        &self,
        _state: AgentConnectionState,
        _detail: Option<String>,
    ) {
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreatedSession {
    pub remote_session_id: String,
    pub config_options: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptOutcome {
    pub stop_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentEventStreamEnd {
    pub reason: String,
}

#[async_trait]
pub trait AgentConnection: Send + Sync {
    fn capabilities(&self) -> AgentCapabilities;
    fn state(&self) -> AgentConnectionState;
    fn raw_capabilities_json(&self) -> String;

    async fn create_session(&self, cwd: &Path) -> Result<CreatedSession, AgentApiError>;

    async fn resume_session(
        &self,
        remote_session_id: &str,
        cwd: &Path,
    ) -> Result<(), AgentApiError>;

    async fn send_prompt(
        &self,
        remote_session_id: &str,
        text: String,
    ) -> Result<PromptOutcome, AgentApiError>;

    async fn cancel(&self, remote_session_id: &str) -> Result<(), AgentApiError>;

    async fn close_session(&self, remote_session_id: &str) -> Result<(), AgentApiError>;

    async fn shutdown(&self) -> Result<(), AgentApiError>;
}

#[async_trait]
pub trait AgentAdapter: Send + Sync {
    /// İkili keşfi, sürüm ve (öğrenilebiliyorsa) kimlik doğrulama durumunu tazeler.
    async fn describe(&self) -> AgentDescriptor;

    async fn connect(
        &self,
        events: Arc<dyn AgentEventSink>,
        permissions: Arc<dyn PermissionGateway>,
    ) -> Result<Arc<dyn AgentConnection>, AgentApiError>;
}
