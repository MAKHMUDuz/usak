//! IPC bağlantılarını kabul eden, istekleri daemon durumuna yönlendiren ve
//! `events.subscribe` bağlantılarına olayları akıtan servis.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use thiserror::Error;
use tokio::io::BufReader;
use tokio::net::UnixListener;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::{debug, warn};
use usak_ipc::{
    read_frame_async, write_frame_async, EventsSubscribedPayload, FrameError, HealthPayload,
    HealthState, IpcError, Request, RequestBody, Response, ResponsePayload, MAX_FRAME_BYTES,
    PROTOCOL_VERSION, SERVICE_NAME,
};

use crate::daemon::DaemonState;

/// Eşzamanlı IPC bağlantı üst sınırı (bounded concurrency).
pub const MAX_CONCURRENT_CONNECTIONS: usize = 64;
/// Tek çerçeve okumak için üst süre.
pub const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// Boşta bekleyen bağlantının kapatılma süresi.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Yanıt yazımı için üst süre.
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

/// Servis hatası.
#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("dinleme soketi hatası: {0}")]
    Io(#[from] std::io::Error),
}

struct ServiceContext {
    started_at: DateTime<Utc>,
    started: Instant,
}

impl ServiceContext {
    fn new(started_at: DateTime<Utc>) -> Self {
        Self {
            started_at,
            started: Instant::now(),
        }
    }

    fn uptime_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

#[derive(Debug, Error)]
enum ConnectionError {
    #[error(transparent)]
    Frame(#[from] FrameError),
    #[error("yanıt yazımı zaman aşımına uğradı")]
    WriteTimeout,
    #[error("protokol hatası: {0}")]
    Protocol(String),
}

/// Gelen bağlantıları kapanma sinyaline kadar kabul eder.
pub async fn serve(
    listener: UnixListener,
    started_at: DateTime<Utc>,
    state: Arc<DaemonState>,
    shutdown: impl Future<Output = ()>,
) -> Result<(), ServiceError> {
    let context = Arc::new(ServiceContext::new(started_at));
    let permits = Arc::new(Semaphore::new(MAX_CONCURRENT_CONNECTIONS));
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                debug!("kapanma sinyali alındı; yeni bağlantı kabul edilmiyor");
                break;
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _peer)) => {
                        let Ok(permit) = Arc::clone(&permits).try_acquire_owned() else {
                            warn!("eşzamanlı IPC bağlantı sınırı aşıldı; bağlantı kapatıldı");
                            drop(stream);
                            continue;
                        };
                        let context = Arc::clone(&context);
                        let state = Arc::clone(&state);
                        tokio::spawn(async move {
                            let _permit = permit;
                            if let Err(error) = handle_connection(stream, context, state).await {
                                debug!(error = %error, "IPC bağlantısı sonlandı");
                            }
                        });
                    }
                    Err(error) => {
                        warn!(error = %error, "IPC bağlantısı kabul edilemedi");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        }
    }

    Ok(())
}

async fn write_response(
    write_half: &mut tokio::net::unix::OwnedWriteHalf,
    response: &Response,
) -> Result<(), ConnectionError> {
    let json = response
        .to_json()
        .map_err(|error| ConnectionError::Protocol(error.to_string()))?;
    timeout(
        WRITE_TIMEOUT,
        write_frame_async(write_half, json.as_bytes(), MAX_FRAME_BYTES),
    )
    .await
    .map_err(|_| ConnectionError::WriteTimeout)??;
    Ok(())
}

async fn handle_connection(
    stream: tokio::net::UnixStream,
    context: Arc<ServiceContext>,
    state: Arc<DaemonState>,
) -> Result<(), ConnectionError> {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    loop {
        let frame =
            match timeout(IDLE_TIMEOUT, read_frame_async(&mut reader, MAX_FRAME_BYTES)).await {
                Err(_) => {
                    debug!("boşta bekleyen IPC bağlantısı kapatıldı");
                    return Ok(());
                }
                Ok(Err(FrameError::Eof)) => return Ok(()),
                Ok(Err(error)) => return Err(error.into()),
                Ok(Ok(frame)) => frame,
            };

        let text = match std::str::from_utf8(&frame) {
            Ok(text) => text,
            Err(_) => {
                warn!("geçersiz UTF-8 çerçevesi; bağlantı kapatıldı");
                return Err(ConnectionError::Protocol("geçersiz UTF-8".to_string()));
            }
        };

        let request = match Request::from_json(text) {
            Ok(request) => request,
            Err(error) => {
                warn!(error = %error, "geçersiz IPC isteği");
                let Some(request_id) = Request::extract_request_id(text) else {
                    return Ok(());
                };
                let response =
                    Response::error(request_id, IpcError::invalid_request(error.to_string()));
                write_response(&mut write_half, &response).await?;
                continue;
            }
        };

        if request.version != PROTOCOL_VERSION {
            let response = Response::error(
                request.request_id.clone(),
                IpcError::unsupported_version(PROTOCOL_VERSION),
            );
            write_response(&mut write_half, &response).await?;
            continue;
        }

        if matches!(request.body, RequestBody::EventsSubscribe) {
            // Abonelik yanıtı yazılır, ardından bu bağlantı yalnızca olay akışı olur.
            let ack = Response::success(
                request.request_id.clone(),
                ResponsePayload::EventsSubscribed(EventsSubscribedPayload {
                    stream: "events.v1".to_string(),
                }),
            );
            write_response(&mut write_half, &ack).await?;
            stream_events(&mut write_half, state).await?;
            return Ok(());
        }

        let response = dispatch(&request, &context, &state).await;
        write_response(&mut write_half, &response).await?;
    }
}

async fn stream_events(
    write_half: &mut tokio::net::unix::OwnedWriteHalf,
    state: Arc<DaemonState>,
) -> Result<(), ConnectionError> {
    let mut receiver = state.subscribe_events();
    loop {
        match receiver.recv().await {
            Ok(event) => {
                let json = serde_json::to_string(&event)
                    .map_err(|error| ConnectionError::Protocol(error.to_string()))?;
                timeout(
                    WRITE_TIMEOUT,
                    write_frame_async(write_half, json.as_bytes(), MAX_FRAME_BYTES),
                )
                .await
                .map_err(|_| ConnectionError::WriteTimeout)??;
            }
            Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                debug!(skipped, "olay abonesi geride kaldı; atlanan olaylar var");
            }
            Err(tokio::sync::broadcast::error::RecvError::Closed) => return Ok(()),
        }
    }
}

async fn dispatch(
    request: &Request,
    context: &ServiceContext,
    state: &Arc<DaemonState>,
) -> Response {
    let request_id = request.request_id.clone();
    let result = match &request.body {
        RequestBody::HealthGet => Ok(ResponsePayload::Health(HealthPayload {
            status: HealthState::Ok,
            service: SERVICE_NAME.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            protocol_version: PROTOCOL_VERSION,
            pid: std::process::id(),
            uptime_ms: context.uptime_ms(),
            started_at: context.started_at,
        })),
        RequestBody::AgentStatus => Ok(ResponsePayload::AgentStatus(state.agent_status().await)),
        RequestBody::SessionCreate { working_directory } => state
            .create_session(working_directory)
            .await
            .map(ResponsePayload::SessionSummary),
        RequestBody::SessionList => Ok(ResponsePayload::SessionList(state.list_sessions().await)),
        RequestBody::SessionResume { local_session_id } => state
            .resume_session(local_session_id)
            .await
            .map(ResponsePayload::SessionSummary),
        RequestBody::SessionClose { local_session_id } => state
            .close_session(local_session_id)
            .await
            .map(ResponsePayload::Ack),
        RequestBody::ConversationHistory { conversation_id } => state
            .conversation_history(conversation_id)
            .map(ResponsePayload::ConversationHistory),
        RequestBody::ChatSend {
            conversation_id,
            text,
        } => state
            .submit_chat(conversation_id, text.clone(), false)
            .await
            .map(ResponsePayload::ChatSendAck),
        RequestBody::ChatCancel { conversation_id } => state
            .cancel_chat(conversation_id)
            .await
            .map(ResponsePayload::Ack),
        RequestBody::PermissionRespond {
            request_id,
            option_id,
        } => state
            .permission_respond(request_id, option_id.clone())
            .map(ResponsePayload::Ack),
        RequestBody::VoiceListenStart { conversation_id } => state
            .voice_listen_start(conversation_id)
            .await
            .map(ResponsePayload::Ack),
        RequestBody::VoiceListenToggle { conversation_id } => state
            .voice_listen_toggle(conversation_id)
            .await
            .map(ResponsePayload::Ack),
        RequestBody::VoiceListenStop => Ok(ResponsePayload::Ack(state.voice_listen_stop())),
        RequestBody::VoiceListenCancel => Ok(ResponsePayload::Ack(state.voice_listen_cancel())),
        RequestBody::VoiceAudioStop => Ok(ResponsePayload::Ack(state.stop_audio_request_sync())),
        RequestBody::AudioDevices => Ok(ResponsePayload::AudioDevices(state.audio_devices())),
        RequestBody::AudioSetDevices { source, sink } => Ok(ResponsePayload::AudioDevices(
            state.set_audio_devices(source.clone(), sink.clone()),
        )),
        RequestBody::EventsSubscribe => Err(IpcError::invalid_request(
            "events.subscribe akış bağlantısı olarak işlenir",
        )),
    };
    match result {
        Ok(payload) => Response::success(request_id, payload),
        Err(error) => Response::error(request_id, error),
    }
}

/// Sağlık yükü için ortak yardımcı (testler ve ileride istemciler).
#[allow(dead_code)]
pub fn health_payload(context_started_at: DateTime<Utc>, started: Instant) -> HealthPayload {
    HealthPayload {
        status: HealthState::Ok,
        service: SERVICE_NAME.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_version: PROTOCOL_VERSION,
        pid: std::process::id(),
        uptime_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        started_at: context_started_at,
    }
}
