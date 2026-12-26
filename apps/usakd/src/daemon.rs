//! USAK daemon durumu: ajan bağlantısı, oturumlar, konuşmalar, izinler, olay yayını.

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

    pub async fn describe_agent(&self) -> AgentStatusPayload {
        let descriptor = self.adapter.describe().await;
        let connection = self.connection_snapshot();
        let (state_text, capabilities, protocol_version, raw) = match connection {
            Some(connection) => (
                state_str(connection.state()),
                capabilities_payload(connection.capabilities()),
                Some(1),
                Some(connection.raw_capabilities_json()),
            ),
            None => (
                "disconnected".to_string(),
                capabilities_payload(AgentCapabilities::none()),
                None,
                None,
            ),
        };
        let last_connection_result = self
            .last_connection_result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .or(descriptor.last_connection_result);
        AgentStatusPayload {
            available: descriptor.available,
            display_name: descriptor.display_name,
            binary_path: descriptor.executable_path,
            version: descriptor.version,
            auth_state: match descriptor.auth_state {
                usak_agent_api::AuthState::Unknown => "unknown",
                usak_agent_api::AuthState::Authenticated => "authenticated",
                usak_agent_api::AuthState::AuthRequired => "auth_required",
                usak_agent_api::AuthState::NotApplicable => "not_applicable",
            }
            .to_string(),
            auth_guidance: descriptor.auth_guidance,
            connection_state: state_text,
            capabilities,
            last_connection_result,
            protocol_version,
            raw_capabilities_json: raw,
        }
    }

    fn connection_snapshot(&self) -> Option<Arc<dyn AgentConnection>> {
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn remember_connection_error(&self, message: String) {
        *self
            .last_connection_result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(message);
    }

    pub async fn ensure_connected(
        self: &Arc<Self>,
    ) -> Result<Arc<dyn AgentConnection>, AgentApiError> {
        let _guard = self.connect_lock.lock().await;
        if let Some(connection) = self.connection_snapshot() {
            if !matches!(
                connection.state(),
                AgentConnectionState::Closed
                    | AgentConnectionState::Failed
                    | AgentConnectionState::Disconnected
            ) {
                return Ok(connection);
            }
        }
        let sink: Arc<dyn AgentEventSink> = Arc::new(DaemonEventSink {
            state: Arc::downgrade(self),
        });
        let permissions: Arc<dyn PermissionGateway> = Arc::new(DaemonPermissionGateway {
            state: Arc::downgrade(self),
        });
        match self.adapter.connect(sink, permissions).await {
            Ok(connection) => {
                *self
                    .connection
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                    Some(Arc::clone(&connection));
                *self
                    .last_connection_result
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
                let status = self.describe_agent().await;
                self.publish_event(
                    EventPayload::AgentStatusChanged { status },
                    None,
                    None,
                    None,
                );
                Ok(connection)
            }
            Err(error) => {
                self.remember_connection_error(error.to_string());
                let status = self.describe_agent().await;
                self.publish_event(
                    EventPayload::AgentStatusChanged { status },
                    None,
                    None,
                    None,
                );
                Err(error)
            }
        }
    }

    pub async fn agent_status(&self) -> AgentStatusPayload {
        self.describe_agent().await
    }

    pub async fn create_session(
        self: &Arc<Self>,
        working_directory: &str,
    ) -> Result<SessionSummaryPayload, IpcError> {
        let canonical = validate_workspace(Path::new(working_directory))
            .map_err(|error| map_agent_error(error, "çalışma klasörü"))?;
        let connection = self.ensure_connected().await.map_err(agent_error_to_ipc)?;
        let created = connection
            .create_session(&canonical)
            .await
            .map_err(agent_error_to_ipc)?;
        let local_session_id = uuid::Uuid::new_v4().to_string();
        let capabilities = connection.capabilities();
        let capabilities_json = connection.raw_capabilities_json();
        let model_state = parse_model_state(&created.config_options);
        let stored = NewAgentSession {
            local_session_id: &local_session_id,
            agent_id: "opencode",
            agent_type: "opencode",
            remote_session_id: &created.remote_session_id,
            working_directory: &canonical.to_string_lossy(),
            protocol_version: 1,
            capabilities_json: &capabilities_json,
            last_known_state: "ready",
        };
        let (session_row, conversation_row) = self
            .db
            .create_session_with_conversation(&stored)
            .map_err(persistence_to_ipc)?;
        let summary = summary_from_rows(
            &session_row,
            &conversation_row,
            &capabilities,
            &capabilities_json,
            model_state,
            "ready",
        );
        {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            sessions.insert(
                local_session_id.clone(),
                SessionRuntime {
                    summary: summary.clone(),
                    active_turn: None,
                },
            );
            self.remote_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(created.remote_session_id.clone(), local_session_id.clone());
            self.conversation_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(conversation_row.id.clone(), local_session_id.clone());
        }
        self.publish_event(
            EventPayload::SessionUpdated {
                session: summary.clone(),
            },
            Some(conversation_row.id),
            Some(local_session_id),
            None,
        );
        Ok(summary)
    }

    pub async fn list_sessions(&self) -> SessionListPayload {
        let agent = self.describe_agent().await;
        let mut sessions = Vec::new();
        let stored = self.db.list_sessions().unwrap_or_else(|error| {
            warn!(error = %error, "oturumlar veritabanından okunamadı");
            Vec::new()
        });
        let runtime = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for row in stored {
            if let Some(rt) = runtime.get(&row.local_session_id) {
                sessions.push(rt.summary.clone());
                continue;
            }
            let conversation = self
                .db
                .get_conversation_for_session(&row.local_session_id)
                .ok()
                .flatten();
            let Some(conversation) = conversation else {
                continue;
            };
            let capabilities: AgentCapabilities = serde_json::from_str(&row.capabilities_json)
                .unwrap_or_else(|_| AgentCapabilities::none());
            // Diskten gelen ve bu süreçte yüklenmemiş oturum "hazır" değildir;
            // kullanıcıya ACP session/resume gerektiği dürüstçe bildirilir.
            let state = if row.last_known_state == "closed" {
                "closed"
            } else {
                "needs_resume"
            };
            sessions.push(summary_from_rows(
                &row,
                &conversation,
                &capabilities,
                &row.capabilities_json,
                ModelStatePayload::default(),
                state,
            ));
        }
        SessionListPayload { sessions, agent }
    }

    pub async fn resume_session(
        self: &Arc<Self>,
        local_session_id: &str,
    ) -> Result<SessionSummaryPayload, IpcError> {
        let stored = self
            .db
            .get_session(local_session_id)
            .map_err(persistence_to_ipc)?
            .ok_or_else(|| IpcError::not_found(format!("oturum bulunamadı: {local_session_id}")))?;
        let conversation = self
            .db
            .get_conversation_for_session(local_session_id)
            .map_err(persistence_to_ipc)?
            .ok_or_else(|| IpcError::not_found("oturumun konuşması bulunamadı".to_string()))?;
        if let Some(existing) = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(local_session_id)
            .filter(|runtime| runtime.summary.state == "ready" || runtime.summary.state == "busy")
            .map(|runtime| runtime.summary.clone())
        {
            return Ok(existing);
        }
        let canonical = validate_workspace(Path::new(&stored.working_directory))
            .map_err(|error| map_agent_error(error, "çalışma klasörü"))?;
        let connection = self.ensure_connected().await.map_err(agent_error_to_ipc)?;
        connection
            .resume_session(&stored.remote_session_id, &canonical)
            .await
            .map_err(agent_error_to_ipc)?;
        let capabilities = connection.capabilities();
        let capabilities_json = connection.raw_capabilities_json();
        let capabilities_payload = capabilities_payload(capabilities);
        let summary = summary_from_rows(
            &stored,
            &conversation,
            &capabilities,
            &capabilities_json,
            ModelStatePayload::default(),
            "ready",
        );
        self.db
            .update_session_state(local_session_id, "ready", Some(&capabilities_json))
            .map_err(persistence_to_ipc)?;
        {
            let mut runtime = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            runtime.insert(
                local_session_id.to_string(),
                SessionRuntime {
                    summary: summary.clone(),
                    active_turn: None,
                },
            );
            self.remote_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(
                    stored.remote_session_id.clone(),
                    local_session_id.to_string(),
                );
            self.conversation_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(conversation.id.clone(), local_session_id.to_string());
        }
        let _ = capabilities_payload;
        self.publish_event(
            EventPayload::SessionUpdated {
                session: summary.clone(),
            },
            Some(conversation.id),
            Some(local_session_id.to_string()),
            None,
        );
        Ok(summary)
    }

    pub async fn close_session(
        self: &Arc<Self>,
        local_session_id: &str,
    ) -> Result<AckPayload, IpcError> {
        let stored = self
            .db
            .get_session(local_session_id)
            .map_err(persistence_to_ipc)?
            .ok_or_else(|| IpcError::not_found(format!("oturum bulunamadı: {local_session_id}")))?;
        let runtime = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(local_session_id);
        let conversation_id = runtime
            .as_ref()
            .map(|rt| rt.summary.conversation_id.clone())
            .or_else(|| {
                self.db
                    .get_conversation_for_session(local_session_id)
                    .ok()
                    .flatten()
                    .map(|c| c.id)
            });
        self.remote_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&stored.remote_session_id);
        if let Some(connection) = self.connection_snapshot() {
            if matches!(
                connection.state(),
                AgentConnectionState::Ready
                    | AgentConnectionState::Busy
                    | AgentConnectionState::WaitingForPermission
            ) {
                connection
                    .close_session(&stored.remote_session_id)
                    .await
                    .map_err(agent_error_to_ipc)?;
            }
        }
        self.db
            .update_session_state(local_session_id, "closed", None)
            .map_err(persistence_to_ipc)?;
        if let (Some(conversation_id), Some(mut summary)) =
            (conversation_id.clone(), runtime.map(|rt| rt.summary))
        {
            summary.state = "closed".to_string();
            summary.updated_at = Utc::now().to_rfc3339();
            self.publish_event(
                EventPayload::SessionUpdated { session: summary },
                Some(conversation_id),
                Some(local_session_id.to_string()),
                None,
            );
        }
        Ok(AckPayload {
            ok: true,
            message: "Oturum kapatıldı.".to_string(),
        })
    }

    pub fn conversation_history(
        &self,
        conversation_id: &str,
    ) -> Result<ConversationHistoryPayload, IpcError> {
        let conversation = self
            .db
            .get_conversation(conversation_id)
            .map_err(persistence_to_ipc)?
            .ok_or_else(|| IpcError::not_found(format!("konuşma bulunamadı: {conversation_id}")))?;
        let rows = self
            .db
            .list_messages(&conversation.id, 400)
            .map_err(persistence_to_ipc)?;
        Ok(ConversationHistoryPayload {
            conversation_id: conversation.id,
            messages: rows.iter().map(message_payload).collect(),
        })
    }

    pub async fn submit_chat(
        self: &Arc<Self>,
        conversation_id: &str,
        text: String,
        from_voice: bool,
    ) -> Result<ChatSendAck, IpcError> {
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(IpcError::invalid_request("mesaj boş olamaz"));
        }
        if text.chars().count() > 16_000 {
            return Err(IpcError::invalid_request("mesaj çok uzun"));
        }
        let local_session_id = self
            .conversation_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(conversation_id)
            .cloned()
            .ok_or_else(|| {
                IpcError::not_found(
                    "konuşma bulunamadı; önce bir OpenCode oturumu oluşturun".to_string(),
                )
            })?;
        let (summary, remote_session_id, has_active) = {
            let sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let runtime = sessions.get(&local_session_id).ok_or_else(|| {
                IpcError::conflict(
                    "Oturum bellekte değil; Sohbet için önce oturumu Sürdür (Resume) edin."
                        .to_string(),
                )
            })?;
            (
                runtime.summary.clone(),
                runtime.summary.remote_session_id.clone(),
                runtime.active_turn.is_some(),
            )
        };
        if has_active {
            return Err(IpcError::conflict(
                "Bu oturumda önceki yanıt sürüyor; önce 'Ajanı Durdur' ile iptal edin veya bekleyin."
                    .to_string(),
            ));
        }
        // Bağlantı yoksa/çökmüşse yeniden bağlan ve oturumu sürdür.
        let connection = match self.connection_snapshot() {
            Some(connection)
                if matches!(
                    connection.state(),
                    AgentConnectionState::Ready
                        | AgentConnectionState::Busy
                        | AgentConnectionState::WaitingForPermission
                ) =>
            {
                connection
            }
            _ => {
                let connection = self.ensure_connected().await.map_err(agent_error_to_ipc)?;
                let canonical = validate_workspace(Path::new(&summary.working_directory))
                    .map_err(|error| map_agent_error(error, "çalışma klasörü"))?;
                connection
                    .resume_session(&remote_session_id, &canonical)
                    .await
                    .map_err(agent_error_to_ipc)?;
                connection
            }
        };
        // Yeni mesaj eski seslendirme kuyruğunu geçersiz kılar.
        self.stop_audio(false);

        let turn_id = uuid::Uuid::new_v4().to_string();
        let user_row = self
            .db
            .create_user_message(conversation_id, &local_session_id, &text, &turn_id)
            .map_err(persistence_to_ipc)?;
        let agent_row = self
            .db
            .create_agent_message(conversation_id, &local_session_id, &turn_id)
            .map_err(persistence_to_ipc)?;
        {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let runtime = sessions
                .get_mut(&local_session_id)
                .ok_or_else(|| IpcError::conflict("oturum artık etkin değil".to_string()))?;
            runtime.active_turn = Some(ActiveTurn {
                turn_id: turn_id.clone(),
                conversation_id: conversation_id.to_string(),
                message_id: agent_row.id.clone(),
                accumulated_text: String::new(),
                speech: SpeechFilter::default(),
            });
            runtime.summary.state = "busy".to_string();
            runtime.summary.updated_at = Utc::now().to_rfc3339();
        }
        let _ = self
            .db
            .update_session_state(&local_session_id, "busy", None);
        self.publish_event(
            EventPayload::MessageAdded {
                message: message_payload(&user_row),
            },
            Some(conversation_id.to_string()),
            Some(local_session_id.clone()),
            Some(turn_id.clone()),
        );
        self.publish_event(
            EventPayload::MessageAdded {
                message: message_payload(&agent_row),
            },
            Some(conversation_id.to_string()),
            Some(local_session_id.clone()),
            Some(turn_id.clone()),
        );
        self.publish_session_updated(&local_session_id, conversation_id);
        if from_voice {
            self.set_voice_state("agent_thinking", None);
        }

        let state = Arc::clone(self);
        let conv = conversation_id.to_string();
        let local = local_session_id.clone();
        let message_id = agent_row.id.clone();
        let turn_for_task = turn_id.clone();
        tokio::spawn(async move {
            let result = connection.send_prompt(&remote_session_id, text).await;
            state
                .finish_turn(local, conv, message_id, turn_for_task, result)
                .await;
        });
        Ok(ChatSendAck {
            conversation_id: conversation_id.to_string(),
            session_id: local_session_id,
            user_message_id: user_row.id,
            agent_message_id: agent_row.id,
            turn_id,
        })
    }

    async fn finish_turn(
        self: &Arc<Self>,
        local_session_id: String,
        conversation_id: String,
        message_id: String,
        turn_id: String,
        result: Result<PromptOutcome, AgentApiError>,
    ) {
        let (final_text, tail_sentences, cancelled) = {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let Some(runtime) = sessions.get_mut(&local_session_id) else {
                return;
            };
            let Some(mut turn) = runtime.active_turn.take() else {
                return;
            };
            if turn.turn_id != turn_id {
                runtime.active_turn = Some(turn);
                return;
            }
            let cancelled = matches!(&result, Ok(outcome) if outcome.stop_reason == "cancelled")
                || matches!(&result, Err(AgentApiError::Agent(message)) if message.contains("iptal"));
            let tail = if cancelled {
                Vec::new()
            } else {
                turn.speech.finish()
            };
            let text = std::mem::take(&mut turn.accumulated_text);
            let state = if result.is_ok() || cancelled {
                "ready"
            } else {
                "error"
            };
            runtime.summary.state = state.to_string();
            runtime.summary.updated_at = Utc::now().to_rfc3339();
            (text, tail, cancelled)
        };

        match result {
            Ok(outcome) => {
                for sentence in tail_sentences {
                    self.enqueue_speech(&conversation_id, &local_session_id, &message_id, sentence);
                }
                let _ = self.db.complete_agent_message(&message_id, None);
                let _ = self
                    .db
                    .update_session_state(&local_session_id, "ready", None);
                self.publish_event(
                    EventPayload::AgentMessageCompleted {
                        message_id: message_id.clone(),
                        text: final_text,
                        stop_reason: outcome.stop_reason,
                    },
                    Some(conversation_id.clone()),
                    Some(local_session_id.clone()),
                    Some(turn_id.clone()),
                );
                self.publish_session_updated(&local_session_id, &conversation_id);
            }
            Err(error) => {
                let _ = self.db.complete_agent_message(&message_id, None);
                let state = if matches!(error, AgentApiError::AuthRequired(_)) {
                    "error"
                } else {
                    "ready"
                };
                let _ = self.db.update_session_state(&local_session_id, state, None);
                let auth_required = error.is_auth_required();
                let guidance = if auth_required {
                    Some("opencode auth login".to_string())
                } else {
                    None
                };
                self.publish_event(
                    EventPayload::TurnFailed {
                        message_id: Some(message_id),
                        message: error.to_string(),
                        auth_required,
                        auth_guidance: guidance,
                    },
                    Some(conversation_id.clone()),
                    Some(local_session_id.clone()),
                    Some(turn_id),
                );
                self.publish_session_updated(&local_session_id, &conversation_id);
                if cancelled {
                    self.set_voice_state("Idle", None);
                }
            }
        }
        if cancelled {
            self.set_voice_state("Idle", None);
        }
    }

    pub async fn cancel_chat(
        self: &Arc<Self>,
        conversation_id: &str,
    ) -> Result<AckPayload, IpcError> {
        let local_session_id = self
            .conversation_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(conversation_id)
            .cloned()
            .ok_or_else(|| IpcError::not_found("konuşma bulunamadı".to_string()))?;
        let remote = {
            let sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            sessions
                .get(&local_session_id)
                .map(|runtime| runtime.summary.remote_session_id.clone())
        };
        let Some(remote) = remote else {
            return Ok(AckPayload {
                ok: true,
                message: "Etkin oturum yok.".to_string(),
            });
        };
        self.cancel_pending_permissions();
        if let Some(connection) = self.connection_snapshot() {
            if matches!(
                connection.state(),
                AgentConnectionState::Ready
                    | AgentConnectionState::Busy
                    | AgentConnectionState::WaitingForPermission
            ) {
                connection
                    .cancel(&remote)
                    .await
                    .map_err(agent_error_to_ipc)?;
                return Ok(AckPayload {
                    ok: true,
                    message: "İptal isteği ajana gönderildi.".to_string(),
                });
            }
        }
        Ok(AckPayload {
            ok: true,
            message: "Bağlı ajan yok; iptal edilecek işlem bulunamadı.".to_string(),
        })
    }

    pub fn set_audio_devices(
        &self,
        source: Option<String>,
        sink: Option<String>,
    ) -> AudioDevicesPayload {
        *self
            .selected_source
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = source.filter(|s| !s.is_empty());
        *self
            .selected_sink
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = sink.filter(|s| !s.is_empty());
        self.audio_devices()
    }

    pub fn audio_devices(&self) -> AudioDevicesPayload {
        let devices = usak_audio::discover_devices();
        let sources = devices
            .iter()
            .filter(|device| matches!(device.kind, usak_audio::DeviceKind::Source))
            .map(|device| AudioDevicePayload {
                id: device.id.clone(),
                name: device.name.clone(),
                is_default: device.is_default,
            })
            .collect::<Vec<_>>();
        let sinks = devices
            .iter()
            .filter(|device| matches!(device.kind, usak_audio::DeviceKind::Sink))
            .map(|device| AudioDevicePayload {
                id: device.id.clone(),
                name: device.name.clone(),
                is_default: device.is_default,
            })
            .collect::<Vec<_>>();
        AudioDevicesPayload {
            sources,
            sinks,
            selected_source: self
                .selected_source
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
            selected_sink: self
                .selected_sink
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
        }
    }

    pub async fn stop_audio_request(&self) -> AckPayload {
        self.stop_audio(true);
        AckPayload {
            ok: true,
            message: "Seslendirme durduruldu.".to_string(),
        }
    }

    pub fn selected_source(&self) -> Option<String> {
        self.selected_source
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn selected_sink(&self) -> Option<String> {
        self.selected_sink
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    async fn request_permission(
        self: &Arc<Self>,
        info: PermissionRequestInfo,
    ) -> PermissionDecision {
        let request_id = format!("perm_{}", uuid::Uuid::new_v4().simple());
        let (tx, rx) = oneshot::channel();
        let option_ids = info
            .options
            .iter()
            .map(|option| option.option_id.clone())
            .collect();
        self.pending_permissions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(
                request_id.clone(),
                PendingPermission {
                    sender: tx,
                    option_ids,
                },
            );
        let local = self
            .remote_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&info.session_id)
            .cloned();
        let conversation = local.as_ref().and_then(|local| {
            self.sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .get(local)
                .map(|runtime| runtime.summary.conversation_id.clone())
        });
        self.publish_event(
            EventPayload::PermissionRequested {
                request: PermissionRequestPayload {
                    request_id: request_id.clone(),
                    title: info.title.clone(),
                    tool_call_id: info.tool_call_id.clone(),
                    options: info
                        .options
                        .iter()
                        .map(|option| PermissionOptionPayload {
                            option_id: option.option_id.clone(),
                            name: option.name.clone(),
                            kind: option.kind.clone(),
                        })
                        .collect(),
                },
            },
            conversation,
            local,
            Some(request_id.clone()),
        );
        let decision = match tokio::time::timeout(Duration::from_secs(300), rx).await {
            Ok(Ok(decision)) => decision,
            _ => {
                self.pending_permissions
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .remove(&request_id);
                PermissionDecision::Cancelled
            }
        };
        let selected = match &decision {
            PermissionDecision::Selected { option_id } => Some(option_id.clone()),
            PermissionDecision::Cancelled => None,
        };
        self.publish_event(
            EventPayload::PermissionResolved {
                request_id,
                option_id: selected,
            },
            None,
            None,
            None,
        );
        decision
    }

    pub fn permission_respond(
        &self,
        request_id: &str,
        option_id: Option<String>,
    ) -> Result<AckPayload, IpcError> {
        let pending = {
            let mut pending = self
                .pending_permissions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let entry = pending.get(request_id).ok_or_else(|| {
                IpcError::not_found(
                    "İzin isteği bulunamadı veya eski bir isteğe yanıt veriliyor.".to_string(),
                )
            })?;
            if let Some(option_id) = option_id.as_deref() {
                if !entry.option_ids.iter().any(|allowed| allowed == option_id) {
                    return Err(IpcError::invalid_request(
                        "Bu izin isteği için geçersiz seçenek.".to_string(),
                    ));
                }
            }
            pending.remove(request_id).ok_or_else(|| {
                IpcError::not_found("İzin isteği artık beklemede değil.".to_string())
            })?
        };
        let decision = match option_id {
            Some(option_id) => PermissionDecision::Selected { option_id },
            None => PermissionDecision::Cancelled,
        };
        if pending.sender.send(decision).is_err() {
            return Err(IpcError::conflict(
                "İzin isteği zaten sonlanmış.".to_string(),
            ));
        }
        Ok(AckPayload {
            ok: true,
            message: "İzin kararı iletildi.".to_string(),
        })
    }

    fn cancel_pending_permissions(&self) {
        let mut pending = self
            .pending_permissions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for (_, pending) in pending.drain() {
            let _ = pending.sender.send(PermissionDecision::Cancelled);
        }
    }

    async fn handle_agent_event(self: &Arc<Self>, event: AgentEventEnvelope) {
        let local_session_id = self
            .remote_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&event.remote_session_id)
            .cloned();
        let Some(local_session_id) = local_session_id else {
            debug!(remote = %event.remote_session_id, "bilinmeyen oturum olayı yok sayıldı");
            return;
        };
        let context = {
            let sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            sessions.get(&local_session_id).map(|runtime| {
                (
                    runtime.summary.conversation_id.clone(),
                    runtime
                        .active_turn
                        .as_ref()
                        .map(|turn| turn.turn_id.clone()),
                )
            })
        };
        let Some((conversation_id, turn_id)) = context else {
            return;
        };
        match event.update {
            AgentUpdate::MessageDelta { text } => {
                let Some(turn_id) = turn_id else { return };
                let prepared = {
                    let mut sessions = self
                        .sessions
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let Some(runtime) = sessions.get_mut(&local_session_id) else {
                        return;
                    };
                    let Some(turn) = runtime.active_turn.as_mut() else {
                        return;
                    };
                    if turn.turn_id != turn_id {
                        return;
                    }
                    turn.accumulated_text.push_str(&text);
                    let sentences = turn.speech.push_delta(&text);
                    Some((turn.message_id.clone(), sentences))
                };
                let Some((message_id, sentences)) = prepared else {
                    return;
                };
                if let Err(error) = self.db.append_agent_delta(&message_id, &text) {
                    warn!(error = %error, "ajan delta veritabanına yazılamadı");
                }
                self.publish_event(
                    EventPayload::AgentDelta {
                        message_id: message_id.clone(),
                        delta: text,
                    },
                    Some(conversation_id.clone()),
                    Some(local_session_id.clone()),
                    Some(turn_id),
                );
                for sentence in sentences {
                    self.enqueue_speech(&conversation_id, &local_session_id, &message_id, sentence);
                }
            }
            AgentUpdate::ThoughtDelta { .. } => {}
            AgentUpdate::ToolCall {
                tool_call_id,
                title,
                tool_kind,
                status,
            } => {
                self.publish_event(
                    EventPayload::ToolCall {
                        tool_call_id,
                        title,
                        tool_kind,
                        status,
                    },
                    Some(conversation_id),
                    Some(local_session_id),
                    turn_id,
                );
            }
            AgentUpdate::ToolUpdate {
                tool_call_id,
                title,
                tool_kind,
                status,
                content_summary,
            } => {
                self.publish_event(
                    EventPayload::ToolUpdate {
                        tool_call_id,
                        title,
                        tool_kind,
                        status,
                        content_summary,
                    },
                    Some(conversation_id),
                    Some(local_session_id),
                    turn_id,
                );
            }
            AgentUpdate::SessionInfo { title: Some(title) } => {
                let summary = {
                    let mut sessions = self
                        .sessions
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    sessions.get_mut(&local_session_id).map(|runtime| {
                        runtime.summary.title = Some(title);
                        runtime.summary.clone()
                    })
                };
                if let Some(summary) = summary {
                    self.publish_event(
                        EventPayload::SessionUpdated { session: summary },
                        Some(conversation_id),
                        Some(local_session_id),
                        None,
                    );
                }
            }
            _ => {}
        }
    }

    fn publish_session_updated(&self, local_session_id: &str, conversation_id: &str) {
        let summary = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(local_session_id)
            .map(|runtime| runtime.summary.clone());
        if let Some(summary) = summary {
            self.publish_event(
                EventPayload::SessionUpdated { session: summary },
                Some(conversation_id.to_string()),
                Some(local_session_id.to_string()),
                None,
            );
        }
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
