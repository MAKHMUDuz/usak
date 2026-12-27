//! USAK daemon durumu: ajan bağlantısı, oturumlar, konuşmalar, izinler, olay yayını.

mod agent;
mod audio;
mod chat;
mod events;
mod permissions;
mod sessions;

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use serde_json::Value;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tracing::{debug, warn};
use usak_adapter_opencode::config::validate_workspace;
use usak_adapter_opencode::{OpenCodeAdapter, OpenCodeConfig};
use usak_agent_api::{
    AgentAdapter, AgentApiError, AgentConnection, AgentEventEnvelope, AgentEventSink, AgentUpdate,
    PermissionDecision, PermissionGateway, PermissionRequestInfo, PromptOutcome,
};
use usak_config::UsakPaths;
use usak_domain::{AgentCapabilities, AgentConnectionState};
use usak_ipc::{
    AckPayload, AgentCapabilitiesPayload, AgentStatusPayload, AudioDevicePayload,
    AudioDevicesPayload, ChatSendAck, ConfigOptionPayload, ConfigOptionValuePayload,
    ConversationHistoryPayload, EventPayload, IpcError, MessagePayload, ModelStatePayload,
    PermissionOptionPayload, PermissionRequestPayload, ResponsePayload, ServerEvent,
    SessionListPayload, SessionSummaryPayload, PROTOCOL_VERSION,
};
use usak_persistence::{
    NewAgentSession, Persistence, PersistenceError, StoredAgentSession, StoredConversation,
    StoredMessage,
};
use usak_stt::{SttProvider, WhisperServerStt};
use usak_tts::{PiperTts, SpeechFilter};

use crate::voice::{TtsJob, VoiceRuntime};

const EVENT_CHANNEL_CAPACITY: usize = 1024;
const TTS_QUEUE_CAPACITY: usize = 64;

pub struct SessionRuntime {
    pub summary: SessionSummaryPayload,
    pub active_turn: Option<ActiveTurn>,
}

pub struct ActiveTurn {
    pub turn_id: String,
    pub conversation_id: String,
    pub message_id: String,
    pub accumulated_text: String,
    pub speech: SpeechFilter,
}

struct PendingPermission {
    sender: oneshot::Sender<PermissionDecision>,
    option_ids: Vec<String>,
}

pub struct DaemonState {
    pub paths: UsakPaths,
    pub db: Arc<Persistence>,
    pub adapter: Arc<OpenCodeAdapter>,
    events: broadcast::Sender<ServerEvent>,
    sequence: AtomicU64,
    connect_lock: tokio::sync::Mutex<()>,
    connection: Mutex<Option<Arc<dyn AgentConnection>>>,
    last_connection_result: Mutex<Option<String>>,
    pub(crate) sessions: Mutex<HashMap<String, SessionRuntime>>,
    remote_index: Mutex<HashMap<String, String>>,
    pub(crate) conversation_index: Mutex<HashMap<String, String>>,
    pending_permissions: Mutex<HashMap<String, PendingPermission>>,
    pub stt: Option<Arc<WhisperServerStt>>,
    pub tts: Option<Arc<PiperTts>>,
    pub(crate) tts_tx: mpsc::Sender<TtsJob>,
    pub(crate) stop_tx: watch::Sender<u64>,
    pub(crate) playback_generation: Arc<AtomicU64>,
    pub(crate) voice: Mutex<VoiceRuntime>,
    pub(crate) selected_source: Mutex<Option<String>>,
    pub(crate) selected_sink: Mutex<Option<String>>,
    pub(crate) tts_error_notified: AtomicBool,
}

impl DaemonState {
    /// Daemon durumunu kurar; TTS işçisini başlatır. Tokio runtime içinde çağrılmalıdır.
    pub fn new(paths: UsakPaths, db: Arc<Persistence>) -> Arc<Self> {
        let (events, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        let (tts_tx, tts_rx) = mpsc::channel::<TtsJob>(TTS_QUEUE_CAPACITY);
        let (stop_tx, _) = watch::channel(0u64);
        let tts = match usak_tts::discover_piper() {
            Ok(piper) => Some(Arc::new(piper)),
            Err(error) => {
                warn!(error = %error, "yerel TTS çalışma zamanı bulunamadı");
                None
            }
        };
        let stt = match WhisperServerStt::from_env() {
            Ok(provider) => Some(Arc::new(provider)),
            Err(error) => {
                warn!(error = %error, "yerel STT çalışma zamanı bulunamadı");
                None
            }
        };
        let playback_generation = Arc::new(AtomicU64::new(0));
        let state = Arc::new(Self {
            paths,
            db: Arc::clone(&db),
            adapter: Arc::new(OpenCodeAdapter::new(OpenCodeConfig::default())),
            events,
            sequence: AtomicU64::new(0),
            connect_lock: tokio::sync::Mutex::new(()),
            connection: Mutex::new(None),
            last_connection_result: Mutex::new(None),
            sessions: Mutex::new(HashMap::new()),
            remote_index: Mutex::new(HashMap::new()),
            conversation_index: Mutex::new(HashMap::new()),
            pending_permissions: Mutex::new(HashMap::new()),
            stt,
            tts: tts.clone(),
            tts_tx,
            stop_tx,
            playback_generation,
            voice: Mutex::new(VoiceRuntime::default()),
            selected_source: Mutex::new(None),
            selected_sink: Mutex::new(None),
            tts_error_notified: AtomicBool::new(false),
        });
        // Kalıcı oturumların konuşma indeksini kur.
        if let Ok(stored_sessions) = db.list_sessions() {
            let mut index = state
                .conversation_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            for session in stored_sessions {
                if let Ok(Some(conversation)) =
                    db.get_conversation_for_session(&session.local_session_id)
                {
                    index.insert(conversation.id, session.local_session_id);
                }
            }
        }
        let weak = Arc::downgrade(&state);
        let stop_rx = state.stop_tx.subscribe();
        tokio::spawn(crate::voice::tts_worker(weak, tts_rx, tts, stop_rx));
        state
    }

    pub fn publish_event(
        &self,
        payload: EventPayload,
        conversation_id: Option<String>,
        session_id: Option<String>,
        correlation_id: Option<String>,
    ) -> ServerEvent {
        let sequence = self.sequence.fetch_add(1, Ordering::SeqCst) + 1;
        let event = ServerEvent {
            version: PROTOCOL_VERSION,
            event_id: format!("evt_{sequence}"),
            sequence,
            timestamp: Utc::now(),
            conversation_id,
            session_id,
            correlation_id,
            payload,
        };
        let _ = self.events.send(event.clone());
        event
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<ServerEvent> {
        self.events.subscribe()
    }

    pub fn response_for(&self, body: usak_ipc::RequestBody) -> Result<ResponsePayload, IpcError> {
        // Bu yardımcı yalnızca senkron yanıtları belgelemek içindir; gerçek
        // dağıtım service.rs tarafından yapılır.
        let _ = body;
        Err(IpcError::internal("kullanılmayan dağıtım yolu"))
    }

    pub async fn shutdown(self: &Arc<Self>) {
        self.voice_listen_cancel();
        self.stop_audio(false);
        self.cancel_pending_permissions();
        if let Some(stt) = self.stt.clone() {
            let _ = stt.unload().await;
        }
        if let Some(connection) = self.connection_snapshot() {
            let _ = connection.shutdown().await;
        }
    }
}

struct DaemonEventSink {
    state: Weak<DaemonState>,
}

#[async_trait]
impl AgentEventSink for DaemonEventSink {
    async fn emit(&self, event: AgentEventEnvelope) {
        if let Some(state) = self.state.upgrade() {
            state.handle_agent_event(event).await;
        }
    }

    async fn connection_state_changed(&self, state: AgentConnectionState, detail: Option<String>) {
        if let Some(daemon) = self.state.upgrade() {
            if let Some(detail) = &detail {
                daemon.remember_connection_error(detail.clone());
                warn!(%detail, "OpenCode ACP bağlantısı sonlandı");
            }
            let status = daemon.describe_agent().await;
            daemon.publish_event(
                EventPayload::AgentStatusChanged { status },
                None,
                None,
                None,
            );
            if matches!(state, AgentConnectionState::Failed) {
                daemon.set_voice_state("Idle", Some("Ajan bağlantısı kesildi.".to_string()));
            }
        }
    }
}

struct DaemonPermissionGateway {
    state: Weak<DaemonState>,
}

#[async_trait]
impl PermissionGateway for DaemonPermissionGateway {
    async fn request(&self, request: PermissionRequestInfo) -> PermissionDecision {
        match self.state.upgrade() {
            Some(state) => state.request_permission(request).await,
            None => PermissionDecision::Cancelled,
        }
    }
}

fn state_str(state: AgentConnectionState) -> String {
    serde_json::to_value(state)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| "failed".to_string())
}

fn capabilities_payload(capabilities: AgentCapabilities) -> AgentCapabilitiesPayload {
    AgentCapabilitiesPayload {
        streaming: capabilities.streaming,
        tool_events: capabilities.tool_events,
        permissions: capabilities.permissions,
        terminal: capabilities.terminal,
        session_load: capabilities.session_load,
        session_resume: capabilities.session_resume,
        steering: capabilities.steering,
        cancellation: capabilities.cancellation,
    }
}

fn agent_error_to_ipc(error: AgentApiError) -> IpcError {
    map_agent_error(error, "OpenCode")
}

fn map_agent_error(error: AgentApiError, context: &str) -> IpcError {
    match error {
        AgentApiError::AuthRequired(message) => {
            IpcError::unavailable(format!("{context}: {message}"))
                .with_guidance(Some("opencode auth login".to_string()))
        }
        AgentApiError::InvalidWorkspace(message) => IpcError::invalid_request(message),
        AgentApiError::PromptInFlight => IpcError::conflict(
            "Bu oturumda zaten aktif bir yanıt var; önce durdurun veya bekleyin.".to_string(),
        ),
        AgentApiError::SessionNotFound(message) => IpcError::not_found(message),
        AgentApiError::BinaryNotFound(message) => IpcError::unavailable(message).with_guidance(
            Some("OpenCode kurun veya USAK_OPENCODE_PATH ile mutlak yolu belirtin.".to_string()),
        ),
        AgentApiError::UnsupportedCapability(message) => {
            IpcError::unavailable(format!("{context} bu yeteneği desteklemiyor: {message}"))
        }
        AgentApiError::Timeout(message) => IpcError::unavailable(format!("{context}: {message}")),
        other => IpcError::unavailable(format!("{context}: {other}")),
    }
}

fn persistence_to_ipc(error: PersistenceError) -> IpcError {
    IpcError::internal(format!("kalıcılık hatası: {error}"))
}

fn summary_from_rows(
    session: &StoredAgentSession,
    conversation: &StoredConversation,
    capabilities: &AgentCapabilities,
    capabilities_json: &str,
    model_state: ModelStatePayload,
    state: &str,
) -> SessionSummaryPayload {
    SessionSummaryPayload {
        local_session_id: session.local_session_id.clone(),
        remote_session_id: session.remote_session_id.clone(),
        agent_id: session.agent_id.clone(),
        agent_type: session.agent_type.clone(),
        working_directory: session.working_directory.clone(),
        state: state.to_string(),
        conversation_id: conversation.id.clone(),
        title: conversation.title.clone(),
        created_at: session.created_at.clone(),
        updated_at: Utc::now().to_rfc3339(),
        protocol_version: session.protocol_version,
        capabilities: capabilities_payload(*capabilities),
        capabilities_json: capabilities_json.to_string(),
        model_state,
        replay_on_load: false,
    }
}

fn message_payload(message: &StoredMessage) -> MessagePayload {
    MessagePayload {
        id: message.id.clone(),
        conversation_id: message.conversation_id.clone(),
        session_id: message.session_id.clone(),
        role: message.role.clone(),
        text: message.text.clone(),
        complete: message.complete,
        turn_id: message.turn_id.clone(),
        created_at: message.created_at.clone(),
        updated_at: message.updated_at.clone(),
    }
}

fn parse_model_state(value: &Value) -> ModelStatePayload {
    let arr = value
        .get("config_options")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let config_options = arr
        .iter()
        .filter_map(|item| {
            let object = item.as_object()?;
            let id = object.get("id")?.as_str()?.to_string();
            let name = object
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(id.as_str())
                .to_string();
            let category = object
                .get("category")
                .and_then(Value::as_str)
                .map(str::to_string);
            let current_value = match object.get("currentValue") {
                Some(Value::String(text)) => Some(text.clone()),
                Some(Value::Bool(flag)) => Some(flag.to_string()),
                Some(Value::Number(number)) => Some(number.to_string()),
                _ => None,
            };
            let options = object
                .get("options")
                .and_then(Value::as_array)
                .map(|options| {
                    options
                        .iter()
                        .filter_map(|option| {
                            let value = option.get("value")?.as_str()?.to_string();
                            let name = option
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or(value.as_str())
                                .to_string();
                            Some(ConfigOptionValuePayload { value, name })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Some(ConfigOptionPayload {
                id,
                name,
                category,
                current_value,
                options,
            })
        })
        .collect();
    ModelStatePayload {
        config_options,
        modes: value.get("modes").cloned().unwrap_or(Value::Null),
    }
}

#[allow(dead_code)]
fn _keep_types(_: Option<Duration>) {}
