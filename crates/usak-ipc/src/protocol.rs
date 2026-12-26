//! Sürümlenmiş IPC mesaj tipleri (protokol v1, genişletilmiş yüzey).

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Value};
use thiserror::Error;
use uuid::Uuid;

/// Desteklenen IPC protokol sürümü.
pub const PROTOCOL_VERSION: u32 = 1;
pub const SERVICE_NAME: &str = "usakd";
const MAX_REQUEST_ID_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestId(String);

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RequestIdError {
    #[error("istek kimliği boş olamaz")]
    Empty,
    #[error("istek kimliği çok uzun: {actual} bayt (en fazla {max})")]
    TooLong { actual: usize, max: usize },
    #[error("istek kimliği geçersiz karakter içeriyor: {ch:?}")]
    InvalidCharacter { ch: char },
}

impl RequestId {
    pub fn new() -> Self {
        Self(format!("req_{}", Uuid::new_v4().simple()))
    }

    pub fn parse(value: impl Into<String>) -> Result<Self, RequestIdError> {
        let value = value.into();
        if value.is_empty() {
            return Err(RequestIdError::Empty);
        }
        if value.len() > MAX_REQUEST_ID_BYTES {
            return Err(RequestIdError::TooLong {
                actual: value.len(),
                max: MAX_REQUEST_ID_BYTES,
            });
        }
        if let Some(ch) = value
            .chars()
            .find(|ch| !(ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.')))
        {
            return Err(RequestIdError::InvalidCharacter { ch });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for RequestId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for RequestId {
    type Err = RequestIdError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

impl Serialize for RequestId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for RequestId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProtocolError {
    #[error("bilinmeyen istek türü: {0}")]
    UnknownRequestType(String),
    #[error("geçersiz istek yükü: {0}")]
    InvalidPayload(String),
    #[error("geçersiz yanıt durumu: {0}")]
    InvalidResponseStatus(String),
    #[error("protokol sürümü uyuşmuyor: beklenen {expected}, gelen {actual}")]
    VersionMismatch { expected: u32, actual: u32 },
    #[error("JSON hatası: {0}")]
    Json(String),
    #[error("istek kimliği hatası: {0}")]
    RequestId(String),
}

fn json_error(error: serde_json::Error) -> ProtocolError {
    ProtocolError::Json(error.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentCapabilitiesPayload {
    pub streaming: bool,
    pub tool_events: bool,
    pub permissions: bool,
    pub terminal: bool,
    pub session_load: bool,
    pub session_resume: bool,
    pub steering: bool,
    pub cancellation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatusPayload {
    pub available: bool,
    pub display_name: String,
    pub binary_path: Option<String>,
    pub version: Option<String>,
    pub auth_state: String,
    pub auth_guidance: Option<String>,
    pub connection_state: String,
    pub capabilities: AgentCapabilitiesPayload,
    pub last_connection_result: Option<String>,
    pub protocol_version: Option<u32>,
    pub raw_capabilities_json: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigOptionPayload {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    pub current_value: Option<String>,
    pub options: Vec<ConfigOptionValuePayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigOptionValuePayload {
    pub value: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelStatePayload {
    pub config_options: Vec<ConfigOptionPayload>,
    pub modes: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummaryPayload {
    pub local_session_id: String,
    pub remote_session_id: String,
    pub agent_id: String,
    pub agent_type: String,
    pub working_directory: String,
    pub state: String,
    pub conversation_id: String,
    pub title: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub protocol_version: u32,
    pub capabilities: AgentCapabilitiesPayload,
    pub capabilities_json: String,
    pub model_state: ModelStatePayload,
    pub replay_on_load: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessagePayload {
    pub id: String,
    pub conversation_id: String,
    pub session_id: String,
    pub role: String,
    pub text: String,
    pub complete: bool,
    pub turn_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationHistoryPayload {
    pub conversation_id: String,
    pub messages: Vec<MessagePayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionListPayload {
    pub sessions: Vec<SessionSummaryPayload>,
    pub agent: AgentStatusPayload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSendAck {
    pub conversation_id: String,
    pub session_id: String,
    pub user_message_id: String,
    pub agent_message_id: String,
    pub turn_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AckPayload {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDevicePayload {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDevicesPayload {
    pub sources: Vec<AudioDevicePayload>,
    pub sinks: Vec<AudioDevicePayload>,
    pub selected_source: Option<String>,
    pub selected_sink: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventsSubscribedPayload {
    pub stream: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionOptionPayload {
    pub option_id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRequestPayload {
    pub request_id: String,
    pub title: String,
    pub tool_call_id: Option<String>,
    pub options: Vec<PermissionOptionPayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventPayload {
    AgentStatusChanged {
        status: AgentStatusPayload,
    },
    SessionUpdated {
        session: SessionSummaryPayload,
    },
    MessageAdded {
        message: MessagePayload,
    },
    AgentDelta {
        message_id: String,
        delta: String,
    },
    AgentMessageCompleted {
        message_id: String,
        text: String,
        stop_reason: String,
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
    PermissionRequested {
        request: PermissionRequestPayload,
    },
    PermissionResolved {
        request_id: String,
        option_id: Option<String>,
    },
    TurnFailed {
        message_id: Option<String>,
        message: String,
        auth_required: bool,
        auth_guidance: Option<String>,
    },
    VoiceStateChanged {
        state: String,
        detail: Option<String>,
    },
    TranscriptPartial {
        text: String,
    },
    TranscriptFinal {
        text: String,
    },
    TranscriptFailed {
        message: String,
    },
    PlaybackStateChanged {
        state: String,
        message_id: Option<String>,
    },
    /// TTS'in o an seslendirmeye başladığı cümle (widget altı yazısı).
    SpeechCaption {
        text: String,
    },
}

/// Sunucudan `events.subscribe` sonrası akan olay çerçevesi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerEvent {
    pub version: u32,
    pub event_id: String,
    pub sequence: u64,
    pub timestamp: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
    pub payload: EventPayload,
}

/// Tipli istek gövdesi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestBody {
    HealthGet,
    AgentStatus,
    SessionCreate {
        working_directory: String,
    },
    SessionList,
    SessionResume {
        local_session_id: String,
    },
    SessionClose {
        local_session_id: String,
    },
    ConversationHistory {
        conversation_id: String,
    },
    ChatSend {
        conversation_id: String,
        text: String,
    },
    ChatCancel {
        conversation_id: String,
    },
    PermissionRespond {
        request_id: String,
        option_id: Option<String>,
    },
    VoiceListenStart {
        conversation_id: String,
    },
    /// Dinlemeyi başlat/durdur (dikte mantığı): kayıt yokken başlatır,
    /// kayıt varken bitirip nihai transkripti ajana gönderir.
    VoiceListenToggle {
        conversation_id: String,
    },
    VoiceListenStop,
    VoiceListenCancel,
    VoiceAudioStop,
    AudioDevices,
    AudioSetDevices {
        source: Option<String>,
        sink: Option<String>,
    },
    EventsSubscribe,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub version: u32,
    pub request_id: RequestId,
    pub body: RequestBody,
}

#[derive(Serialize, Deserialize)]
struct RequestWire {
    version: u32,
    request_id: RequestId,
    #[serde(rename = "type")]
    method: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    payload: Value,
}

impl Request {
    pub fn with_version_and_id(version: u32, request_id: RequestId, body: RequestBody) -> Self {
        Self {
            version,
            request_id,
            body,
        }
    }

    pub fn new(body: RequestBody) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            request_id: RequestId::new(),
            body,
        }
    }

    pub fn to_json(&self) -> Result<String, ProtocolError> {
        let (method, payload) = match &self.body {
            RequestBody::HealthGet => ("health.get", Value::Null),
            RequestBody::AgentStatus => ("agent.status", Value::Null),
            RequestBody::SessionCreate { working_directory } => (
                "session.create",
                json!({"working_directory": working_directory}),
            ),
            RequestBody::SessionList => ("session.list", Value::Null),
            RequestBody::SessionResume { local_session_id } => (
                "session.resume",
                json!({"local_session_id": local_session_id}),
            ),
            RequestBody::SessionClose { local_session_id } => (
                "session.close",
                json!({"local_session_id": local_session_id}),
            ),
            RequestBody::ConversationHistory { conversation_id } => (
                "conversation.history",
                json!({"conversation_id": conversation_id}),
            ),
            RequestBody::ChatSend {
                conversation_id,
                text,
            } => (
                "chat.send",
                json!({"conversation_id": conversation_id, "text": text}),
            ),
            RequestBody::ChatCancel { conversation_id } => {
                ("chat.cancel", json!({"conversation_id": conversation_id}))
            }
            RequestBody::PermissionRespond {
                request_id,
                option_id,
            } => (
                "permission.respond",
                json!({"request_id": request_id, "option_id": option_id}),
            ),
            RequestBody::VoiceListenStart { conversation_id } => (
                "voice.listen.start",
                json!({"conversation_id": conversation_id}),
            ),
            RequestBody::VoiceListenToggle { conversation_id } => (
                "voice.listen.toggle",
                json!({"conversation_id": conversation_id}),
            ),
            RequestBody::VoiceListenStop => ("voice.listen.stop", Value::Null),
            RequestBody::VoiceListenCancel => ("voice.listen.cancel", Value::Null),
            RequestBody::VoiceAudioStop => ("voice.audio.stop", Value::Null),
            RequestBody::AudioDevices => ("audio.devices", Value::Null),
            RequestBody::AudioSetDevices { source, sink } => {
                ("audio.set_devices", json!({"source": source, "sink": sink}))
            }
            RequestBody::EventsSubscribe => ("events.subscribe", Value::Null),
        };
        let wire = RequestWire {
            version: self.version,
            request_id: self.request_id.clone(),
            method: method.to_string(),
            payload,
        };
        serde_json::to_string(&wire).map_err(json_error)
    }

    pub fn from_json(line: &str) -> Result<Self, ProtocolError> {
        let wire: RequestWire = serde_json::from_str(line).map_err(json_error)?;
        let payload_empty = wire.payload.is_null()
            || wire
                .payload
                .as_object()
                .map(|object| object.is_empty())
                .unwrap_or(false);
        let body = match wire.method.as_str() {
            "health.get"
            | "agent.status"
            | "session.list"
            | "voice.listen.stop"
            | "voice.listen.cancel"
            | "voice.audio.stop"
            | "audio.devices"
            | "events.subscribe" => {
                if !payload_empty {
                    return Err(ProtocolError::InvalidPayload(format!(
                        "{} yükü boş olmalı",
                        wire.method
                    )));
                }
                match wire.method.as_str() {
                    "health.get" => RequestBody::HealthGet,
                    "agent.status" => RequestBody::AgentStatus,
                    "session.list" => RequestBody::SessionList,
                    "voice.listen.stop" => RequestBody::VoiceListenStop,
                    "voice.listen.cancel" => RequestBody::VoiceListenCancel,
                    "voice.audio.stop" => RequestBody::VoiceAudioStop,
                    "audio.devices" => RequestBody::AudioDevices,
                    _ => RequestBody::EventsSubscribe,
                }
            }
            "audio.set_devices" => RequestBody::AudioSetDevices {
                source: optional_string(&wire.payload, "source")?,
                sink: optional_string(&wire.payload, "sink")?,
            },
            "session.create" => RequestBody::SessionCreate {
                working_directory: required_string(&wire.payload, "working_directory")?,
            },
            "session.resume" => RequestBody::SessionResume {
                local_session_id: required_string(&wire.payload, "local_session_id")?,
            },
            "session.close" => RequestBody::SessionClose {
                local_session_id: required_string(&wire.payload, "local_session_id")?,
            },
            "conversation.history" => RequestBody::ConversationHistory {
                conversation_id: required_string(&wire.payload, "conversation_id")?,
            },
            "chat.send" => RequestBody::ChatSend {
                conversation_id: required_string(&wire.payload, "conversation_id")?,
                text: required_string(&wire.payload, "text")?,
            },
            "chat.cancel" => RequestBody::ChatCancel {
                conversation_id: required_string(&wire.payload, "conversation_id")?,
            },
            "permission.respond" => RequestBody::PermissionRespond {
                request_id: required_string(&wire.payload, "request_id")?,
                option_id: optional_string(&wire.payload, "option_id")?,
            },
            "voice.listen.start" => RequestBody::VoiceListenStart {
                conversation_id: required_string(&wire.payload, "conversation_id")?,
            },
            "voice.listen.toggle" => RequestBody::VoiceListenToggle {
                conversation_id: required_string(&wire.payload, "conversation_id")?,
            },
            other => return Err(ProtocolError::UnknownRequestType(other.to_string())),
        };
        Ok(Self {
            version: wire.version,
            request_id: wire.request_id,
            body,
        })
    }

    pub fn extract_request_id(line: &str) -> Option<RequestId> {
        let value: Value = serde_json::from_str(line).ok()?;
        let raw = value.get("request_id")?.as_str()?;
        RequestId::parse(raw).ok()
    }
}

fn required_string(payload: &Value, key: &str) -> Result<String, ProtocolError> {
    let value = payload
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| ProtocolError::InvalidPayload(format!("{key} alanı string olmalı")))?;
    if value.is_empty() {
        return Err(ProtocolError::InvalidPayload(format!("{key} boş olamaz")));
    }
    if value.len() > 24 * 1024 {
        return Err(ProtocolError::InvalidPayload(format!("{key} çok uzun")));
    }
    Ok(value.to_string())
}

fn optional_string(payload: &Value, key: &str) -> Result<Option<String>, ProtocolError> {
    match payload.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if !value.is_empty() && value.len() <= 4096 => {
            Ok(Some(value.clone()))
        }
        Some(_) => Err(ProtocolError::InvalidPayload(format!(
            "{key} string veya null olmalı"
        ))),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpcErrorCode {
    InvalidRequest,
    UnsupportedVersion,
    UnsupportedRequest,
    InternalError,
    NotFound,
    Conflict,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcError {
    pub code: IpcErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supported_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guidance: Option<String>,
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl IpcError {
    pub fn unsupported_version(supported: u32) -> Self {
        Self {
            code: IpcErrorCode::UnsupportedVersion,
            message: format!("protokol sürümü desteklenmiyor; desteklenen sürüm: {supported}"),
            supported_version: Some(supported),
            guidance: None,
        }
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::InvalidRequest,
            message: message.into(),
            supported_version: None,
            guidance: None,
        }
    }

    pub fn unsupported_request(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::UnsupportedRequest,
            message: message.into(),
            supported_version: None,
            guidance: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::InternalError,
            message: message.into(),
            supported_version: None,
            guidance: None,
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::NotFound,
            message: message.into(),
            supported_version: None,
            guidance: None,
        }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::Conflict,
            message: message.into(),
            supported_version: None,
            guidance: None,
        }
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::Unavailable,
            message: message.into(),
            supported_version: None,
            guidance: None,
        }
    }

    pub fn with_guidance(mut self, guidance: Option<String>) -> Self {
        self.guidance = guidance;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthState {
    Ok,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthPayload {
    pub status: HealthState,
    pub service: String,
    pub version: String,
    pub protocol_version: u32,
    pub pid: u32,
    pub uptime_ms: u64,
    pub started_at: DateTime<Utc>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponsePayload {
    Health(HealthPayload),
    AgentStatus(AgentStatusPayload),
    SessionSummary(SessionSummaryPayload),
    SessionList(SessionListPayload),
    ConversationHistory(ConversationHistoryPayload),
    ChatSendAck(ChatSendAck),
    Ack(AckPayload),
    AudioDevices(AudioDevicesPayload),
    EventsSubscribed(EventsSubscribedPayload),
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResponseBody {
    Success(ResponsePayload),
    Error(IpcError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub version: u32,
    pub request_id: RequestId,
    pub body: ResponseBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ResponseStatus {
    Success,
    Error,
}

#[derive(Serialize, Deserialize)]
struct ResponseWire {
    version: u32,
    request_id: RequestId,
    status: ResponseStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payload: Option<ResponsePayload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<IpcError>,
}

impl Response {
    pub fn success(request_id: RequestId, payload: ResponsePayload) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            request_id,
            body: ResponseBody::Success(payload),
        }
    }

    pub fn error(request_id: RequestId, error: IpcError) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            request_id,
            body: ResponseBody::Error(error),
        }
    }

    pub fn to_json(&self) -> Result<String, ProtocolError> {
        let (status, payload, error) = match &self.body {
            ResponseBody::Success(payload) => {
                (ResponseStatus::Success, Some(payload.clone()), None)
            }
            ResponseBody::Error(error) => (ResponseStatus::Error, None, Some(error.clone())),
        };
        let wire = ResponseWire {
            version: self.version,
            request_id: self.request_id.clone(),
            status,
            payload,
            error,
        };
        serde_json::to_string(&wire).map_err(json_error)
    }

    pub fn from_json(line: &str) -> Result<Self, ProtocolError> {
        let wire: ResponseWire = serde_json::from_str(line).map_err(json_error)?;
        let body = match (wire.status, wire.payload, wire.error) {
            (ResponseStatus::Success, Some(payload), None) => ResponseBody::Success(payload),
            (ResponseStatus::Error, None, Some(error)) => ResponseBody::Error(error),
            _ => {
                return Err(ProtocolError::InvalidResponseStatus(
                    "durum ile payload/error alanları tutarsız".to_string(),
                ));
            }
        };
        Ok(Self {
            version: wire.version,
            request_id: wire.request_id,
            body,
        })
    }
}
