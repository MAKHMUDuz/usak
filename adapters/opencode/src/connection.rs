//! ACP v1 istemci bağlantısı ve süreç yaşam döngüsü.
//!
//! SDK'nın `Client.v1()` bağlantısı tek bir `opencode acp` alt sürecini yönetir.
//! Daemon komutları bounded kanaldan gelir; prompt istekleri ana komut
//! döngüsünü bloklamamak için ayrı görevde çalışır.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_client_protocol::v1::schema::{
    CancelNotification, ClientCapabilities, CloseSessionRequest, ContentBlock, Implementation,
    InitializeRequest, NewSessionRequest, PromptRequest, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, ResumeSessionRequest,
    SelectedPermissionOutcome, SessionNotification, TextContent,
};
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::{schema::ProtocolVersion, Agent, Client};
use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot};
use tracing::debug;
use usak_agent_api::{
    AgentApiError, AgentConnection, AgentEventSink, CreatedSession, PermissionDecision,
    PermissionGateway, PermissionOptionInfo, PermissionRequestInfo, PromptOutcome,
};
use usak_domain::{AgentCapabilities, AgentConnectionState as DomainConnectionState};

use crate::capabilities::{map_initialize, MappedCapabilities};
use crate::config::OpenCodeConfig;
use crate::discovery::OpenCodeBinary;
use crate::error::{map_acp_error, map_transport_error};
use crate::events::map_session_notification;
use crate::process::build_acp_agent;
use crate::session::ActiveTurnRegistry;

const COMMAND_QUEUE_CAPACITY: usize = 64;

enum Command {
    CreateSession {
        cwd: PathBuf,
        reply: oneshot::Sender<Result<CreatedSession, AgentApiError>>,
    },
    ResumeSession {
        remote_session_id: String,
        cwd: PathBuf,
        reply: oneshot::Sender<Result<(), AgentApiError>>,
    },
    Prompt {
        remote_session_id: String,
        text: String,
        reply: oneshot::Sender<Result<PromptOutcome, AgentApiError>>,
    },
    Cancel {
        remote_session_id: String,
        reply: oneshot::Sender<Result<(), AgentApiError>>,
    },
    CloseSession {
        remote_session_id: String,
        reply: oneshot::Sender<Result<(), AgentApiError>>,
    },
    Shutdown {
        reply: oneshot::Sender<Result<(), AgentApiError>>,
    },
}

pub struct OpenCodeConnection {
    commands: mpsc::Sender<Command>,
    capabilities: AgentCapabilities,
    raw_capabilities_json: String,
    state: Arc<Mutex<DomainConnectionState>>,
    registry: ActiveTurnRegistry,
    prompt_timeout: Duration,
    connect_timeout: Duration,
    supports_close: bool,
}

struct Handshake {
    mapped: MappedCapabilities,
    supports_close: bool,
}

pub async fn connect(
    binary: &OpenCodeBinary,
    config: &OpenCodeConfig,
    events: Arc<dyn AgentEventSink>,
    permissions: Arc<dyn PermissionGateway>,
) -> Result<Arc<dyn AgentConnection>, AgentApiError> {
    let agent = build_acp_agent(binary, config);
    let (commands_tx, mut commands_rx) = mpsc::channel::<Command>(COMMAND_QUEUE_CAPACITY);
    let (init_tx, init_rx) = oneshot::channel::<Result<Handshake, AgentApiError>>();
    let state = Arc::new(Mutex::new(DomainConnectionState::Starting));
    let registry = ActiveTurnRegistry::new();
    let registry_for_task = registry.clone();
    let state_for_task = Arc::clone(&state);
    let events_for_task = Arc::clone(&events);
    let events_for_notifications = Arc::clone(&events);
    let permissions_for_requests = Arc::clone(&permissions);
    let connect_timeout = config.connect_timeout;
    let prompt_timeout = config.prompt_timeout;

    let connection_future = Client
        .v1()
        .name("usak")
        .on_receive_notification(
            async move |notification: SessionNotification, _cx| {
                if let Some(event) = map_session_notification(notification) {
                    events_for_notifications.emit(event).await;
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                let options = request
                    .options
                    .iter()
                    .map(|option| PermissionOptionInfo {
                        option_id: option.option_id.to_string(),
                        name: option.name.clone(),
                        kind: serde_json::to_value(option.kind)
                            .ok()
                            .and_then(|value| value.as_str().map(str::to_string))
                            .unwrap_or_else(|| "unknown".to_string()),
                    })
                    .collect();
                let info = PermissionRequestInfo {
                    session_id: request.session_id.to_string(),
                    tool_call_id: Some(request.tool_call.tool_call_id.to_string()),
                    title: request
                        .tool_call
                        .fields
                        .title
                        .clone()
                        .unwrap_or_else(|| "Araç izni".to_string()),
                    options,
                };
                let outcome = match permissions_for_requests.request(info).await {
                    PermissionDecision::Selected { option_id } => {
                        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
                            option_id,
                        ))
                    }
                    PermissionDecision::Cancelled => RequestPermissionOutcome::Cancelled,
                };
                if let Err(error) = responder.respond(RequestPermissionResponse::new(outcome)) {
                    tracing::warn!(error = %error, "izin yanıtı gönderilemedi");
                }
                Ok(())
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(agent, async move |cx: ConnectionTo<Agent>| {
            let initialize = InitializeRequest::new(ProtocolVersion::V1)
                .client_capabilities(ClientCapabilities::new().terminal(false))
                .client_info(Implementation::new("usak", env!("CARGO_PKG_VERSION")));
            let init_response = match tokio::time::timeout(
                connect_timeout,
                cx.send_request(initialize).block_task(),
            )
            .await
            {
                Ok(Ok(response)) => response,
                Ok(Err(error)) => {
                    let _ = init_tx.send(Err(map_acp_error("initialize", error)));
                    return Ok(());
                }
                Err(_) => {
                    let _ = init_tx.send(Err(AgentApiError::Timeout(
                        "ACP initialize zaman aşımına uğradı".to_string(),
                    )));
                    return Ok(());
                }
            };
            if init_response.protocol_version != ProtocolVersion::V1 {
                let _ = init_tx.send(Err(AgentApiError::Protocol(format!(
                    "ACP sürüm uyumsuzluğu: {:?}",
                    init_response.protocol_version
                ))));
                return Ok(());
            }
            let mapped = map_initialize(&init_response);
            let handshake = Handshake {
                supports_close: mapped.supports_close,
                mapped,
            };
            if init_tx.send(Ok(handshake)).is_err() {
                return Ok(());
            }

            let registry = registry_for_task;
            while let Some(command) = commands_rx.recv().await {
                match command {
                    Command::CreateSession { cwd, reply } => {
                        let request = NewSessionRequest::new(cwd);
                        match tokio::time::timeout(
                            connect_timeout,
                            cx.send_request(request).block_task(),
                        )
                        .await
                        {
                            Ok(Ok(response)) => {
                                let config_options = serde_json::to_value(&response.config_options)
                                    .unwrap_or(Value::Null);
                                let modes =
                                    serde_json::to_value(&response.modes).unwrap_or(Value::Null);
                                let _ = reply.send(Ok(CreatedSession {
                                    remote_session_id: response.session_id.to_string(),
                                    config_options: json!({
                                        "config_options": config_options,
                                        "modes": modes,
                                    }),
                                }));
                            }
                            Ok(Err(error)) => {
                                let _ = reply.send(Err(map_acp_error("session/new", error)));
                            }
                            Err(_) => {
                                let _ = reply.send(Err(AgentApiError::Timeout(
                                    "session/new zaman aşımına uğradı".to_string(),
                                )));
                            }
                        }
                    }
                    Command::ResumeSession {
                        remote_session_id,
                        cwd,
                        reply,
                    } => {
                        let request = ResumeSessionRequest::new(remote_session_id, cwd);
                        match tokio::time::timeout(
                            connect_timeout,
                            cx.send_request(request).block_task(),
                        )
                        .await
                        {
                            Ok(Ok(_)) => {
                                let _ = reply.send(Ok(()));
                            }
                            Ok(Err(error)) => {
                                let _ = reply.send(Err(map_acp_error("session/resume", error)));
                            }
                            Err(_) => {
                                let _ = reply.send(Err(AgentApiError::Timeout(
                                    "session/resume zaman aşımına uğradı".to_string(),
                                )));
                            }
                        }
                    }
                    Command::Prompt {
                        remote_session_id,
                        text,
                        reply,
                    } => {
                        let cx_for_prompt = cx.clone();
                        let registry_for_prompt = registry.clone();
                        tokio::spawn(async move {
                            let _guard = match registry_for_prompt.begin(&remote_session_id) {
                                Ok(guard) => guard,
                                Err(error) => {
                                    let _ = reply.send(Err(error));
                                    return;
                                }
                            };
                            let request = PromptRequest::new(
                                remote_session_id.clone(),
                                vec![ContentBlock::Text(TextContent::new(text))],
                            );
                            let result = match tokio::time::timeout(
                                prompt_timeout,
                                cx_for_prompt.send_request(request).block_task(),
                            )
                            .await
                            {
                                Ok(Ok(response)) => {
                                    let stop_reason = serde_json::to_value(response.stop_reason)
                                        .ok()
                                        .and_then(|value| value.as_str().map(str::to_string))
                                        .unwrap_or_else(|| "unknown".to_string());
                                    Ok(PromptOutcome { stop_reason })
                                }
                                Ok(Err(error)) => Err(map_acp_error("session/prompt", error)),
                                Err(_) => {
                                    let _ = cx_for_prompt.send_notification(
                                        CancelNotification::new(remote_session_id.clone()),
                                    );
                                    Err(AgentApiError::Timeout(
                                        "session/prompt zaman aşımına uğradı".to_string(),
                                    ))
                                }
                            };
                            let _ = reply.send(result);
                        });
                    }
                    Command::Cancel {
                        remote_session_id,
                        reply,
                    } => {
                        let result = cx
                            .send_notification(CancelNotification::new(remote_session_id))
                            .map_err(|error| map_transport_error("session/cancel", error));
                        let _ = reply.send(result);
                    }
                    Command::CloseSession {
                        remote_session_id,
                        reply,
                    } => {
                        match tokio::time::timeout(
                            connect_timeout,
                            cx.send_request(CloseSessionRequest::new(remote_session_id))
                                .block_task(),
                        )
                        .await
                        {
                            Ok(Ok(_)) => {
                                let _ = reply.send(Ok(()));
                            }
                            Ok(Err(error)) => {
                                let _ = reply.send(Err(map_acp_error("session/close", error)));
                            }
                            Err(_) => {
                                let _ = reply.send(Err(AgentApiError::Timeout(
                                    "session/close zaman aşımına uğradı".to_string(),
                                )));
                            }
                        }
                    }
                    Command::Shutdown { reply } => {
                        let _ = reply.send(Ok(()));
                        return Ok(());
                    }
                }
            }
            Ok(())
        });

    let supervisor = tokio::spawn(async move {
        let result = connection_future.await;
        let (new_state, detail) = match &result {
            Ok(()) => (DomainConnectionState::Closed, None),
            Err(error) => (
                DomainConnectionState::Failed,
                Some(format!("opencode acp bağlantısı sonlandı: {error}")),
            ),
        };
        *state_for_task
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = new_state;
        events_for_task
            .connection_state_changed(new_state, detail)
            .await;
    });

    let handshake = match tokio::time::timeout(connect_timeout, init_rx).await {
        Ok(Ok(Ok(handshake))) => handshake,
        Ok(Ok(Err(error))) => {
            supervisor.abort();
            set_state(&state, DomainConnectionState::Failed);
            return Err(error);
        }
        Ok(Err(_)) | Err(_) => {
            supervisor.abort();
            set_state(&state, DomainConnectionState::Failed);
            return Err(AgentApiError::Timeout(
                "OpenCode ACP başlatma/initialize zaman aşımına uğradı".to_string(),
            ));
        }
    };

    set_state(&state, DomainConnectionState::Ready);
    debug!(
        agent = %handshake.mapped.agent_name,
        version = %handshake.mapped.agent_version,
        capabilities = ?handshake.mapped.capabilities,
        "OpenCode ACP bağlantısı hazır"
    );

    Ok(Arc::new(OpenCodeConnection {
        commands: commands_tx,
        capabilities: handshake.mapped.capabilities,
        raw_capabilities_json: handshake.mapped.raw_json,
        state,
        registry,
        prompt_timeout,
        connect_timeout,
        supports_close: handshake.supports_close,
    }))
}

fn set_state(state: &Arc<Mutex<DomainConnectionState>>, new_state: DomainConnectionState) {
    *state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = new_state;
}

impl OpenCodeConnection {
    fn current_state(&self) -> DomainConnectionState {
        *self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    async fn create_session_inner(&self, cwd: PathBuf) -> Result<CreatedSession, AgentApiError> {
        let (reply, receiver) = oneshot::channel();
        self.commands
            .send(Command::CreateSession { cwd, reply })
            .await
            .map_err(|_| AgentApiError::Disconnected)?;
        tokio::time::timeout(self.connect_timeout + Duration::from_secs(5), receiver)
            .await
            .map_err(|_| AgentApiError::Timeout("session/new yanıtı gelmedi".to_string()))?
            .map_err(|_| AgentApiError::Disconnected)?
    }
}

#[async_trait]
impl AgentConnection for OpenCodeConnection {
    fn capabilities(&self) -> AgentCapabilities {
        self.capabilities
    }

    fn state(&self) -> DomainConnectionState {
        self.current_state()
    }

    fn raw_capabilities_json(&self) -> String {
        self.raw_capabilities_json.clone()
    }

    async fn create_session(&self, cwd: &Path) -> Result<CreatedSession, AgentApiError> {
        self.create_session_inner(cwd.to_path_buf()).await
    }

    async fn resume_session(
        &self,
        remote_session_id: &str,
        cwd: &Path,
    ) -> Result<(), AgentApiError> {
        if !self.capabilities.session_resume {
            return Err(AgentApiError::UnsupportedCapability(
                "OpenCode bu sürümde session/resume bildirmedi".to_string(),
            ));
        }
        let (reply, receiver) = oneshot::channel();
        self.commands
            .send(Command::ResumeSession {
                remote_session_id: remote_session_id.to_string(),
                cwd: cwd.to_path_buf(),
                reply,
            })
            .await
            .map_err(|_| AgentApiError::Disconnected)?;
        tokio::time::timeout(self.connect_timeout + Duration::from_secs(5), receiver)
            .await
            .map_err(|_| AgentApiError::Timeout("session/resume yanıtı gelmedi".to_string()))?
            .map_err(|_| AgentApiError::Disconnected)?
    }

    async fn send_prompt(
        &self,
        remote_session_id: &str,
        text: String,
    ) -> Result<PromptOutcome, AgentApiError> {
        if self.registry.is_active(remote_session_id) {
            return Err(AgentApiError::PromptInFlight);
        }
        let (reply, receiver) = oneshot::channel();
        self.commands
            .send(Command::Prompt {
                remote_session_id: remote_session_id.to_string(),
                text,
                reply,
            })
            .await
            .map_err(|_| AgentApiError::Disconnected)?;
        tokio::time::timeout(self.prompt_timeout + Duration::from_secs(10), receiver)
            .await
            .map_err(|_| AgentApiError::Timeout("session/prompt yanıtı gelmedi".to_string()))?
            .map_err(|_| AgentApiError::Disconnected)?
    }

    async fn cancel(&self, remote_session_id: &str) -> Result<(), AgentApiError> {
        let (reply, receiver) = oneshot::channel();
        self.commands
            .send(Command::Cancel {
                remote_session_id: remote_session_id.to_string(),
                reply,
            })
            .await
            .map_err(|_| AgentApiError::Disconnected)?;
        tokio::time::timeout(Duration::from_secs(5), receiver)
            .await
            .map_err(|_| AgentApiError::Timeout("session/cancel gönderilemedi".to_string()))?
            .map_err(|_| AgentApiError::Disconnected)?
    }

    async fn close_session(&self, remote_session_id: &str) -> Result<(), AgentApiError> {
        if !self.supports_close {
            return Err(AgentApiError::UnsupportedCapability(
                "session/close bu ajan tarafından desteklenmiyor".to_string(),
            ));
        }
        let (reply, receiver) = oneshot::channel();
        self.commands
            .send(Command::CloseSession {
                remote_session_id: remote_session_id.to_string(),
                reply,
            })
            .await
            .map_err(|_| AgentApiError::Disconnected)?;
        tokio::time::timeout(self.connect_timeout + Duration::from_secs(5), receiver)
            .await
            .map_err(|_| AgentApiError::Timeout("session/close yanıtı gelmedi".to_string()))?
            .map_err(|_| AgentApiError::Disconnected)?
    }

    async fn shutdown(&self) -> Result<(), AgentApiError> {
        let (reply, receiver) = oneshot::channel();
        let send_result = self.commands.send(Command::Shutdown { reply }).await;
        if send_result.is_ok() {
            let _ = tokio::time::timeout(Duration::from_secs(5), receiver).await;
        }
        set_state(&self.state, DomainConnectionState::Closed);
        Ok(())
    }
}
