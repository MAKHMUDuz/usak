//! IPC bağlantılarını kabul eden ve `health.get` isteklerini yanıtlayan servis.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use jarvis_ipc::{
    read_frame_async, write_frame_async, FrameError, HealthPayload, HealthState, IpcError, Request,
    RequestBody, Response, ResponsePayload, MAX_FRAME_BYTES, PROTOCOL_VERSION, SERVICE_NAME,
};
use thiserror::Error;
use tokio::io::BufReader;
use tokio::net::UnixListener;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::{debug, warn};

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
///
/// Her bağlantı en fazla `MAX_CONCURRENT_CONNECTIONS` içinde bir izin alır.
/// Yavaş/yavaş tüketilen bağlantılar diğer istemcileri kilitlemez.
pub async fn serve(
    listener: UnixListener,
    started_at: DateTime<Utc>,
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
                        tokio::spawn(async move {
                            let _permit = permit;
                            if let Err(error) = handle_connection(stream, context).await {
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

async fn handle_connection(
    stream: tokio::net::UnixStream,
    context: Arc<ServiceContext>,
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
                    // Kimlik çıkarılamıyorsa güvenilir yanıt üretilemez; kapat.
                    return Ok(());
                };
                let response =
                    Response::error(request_id, IpcError::invalid_request(error.to_string()));
                let json = response
                    .to_json()
                    .map_err(|e| ConnectionError::Protocol(e.to_string()))?;
                timeout(
                    WRITE_TIMEOUT,
                    write_frame_async(&mut write_half, json.as_bytes(), MAX_FRAME_BYTES),
                )
                .await
                .map_err(|_| ConnectionError::WriteTimeout)??;
                continue;
            }
        };

        let response = dispatch(&request, &context);
        let json = response
            .to_json()
            .map_err(|error| ConnectionError::Protocol(error.to_string()))?;
        timeout(
            WRITE_TIMEOUT,
            write_frame_async(&mut write_half, json.as_bytes(), MAX_FRAME_BYTES),
        )
        .await
        .map_err(|_| ConnectionError::WriteTimeout)??;
    }
}

fn dispatch(request: &Request, context: &ServiceContext) -> Response {
    if request.version != PROTOCOL_VERSION {
        return Response::error(
            request.request_id.clone(),
            IpcError::unsupported_version(PROTOCOL_VERSION),
        );
    }

    match request.body {
        RequestBody::HealthGet => {
            let health = HealthPayload {
                status: HealthState::Ok,
                service: SERVICE_NAME.to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                protocol_version: PROTOCOL_VERSION,
                pid: std::process::id(),
                uptime_ms: context.uptime_ms(),
                started_at: context.started_at,
            };
            Response::success(request.request_id.clone(), ResponsePayload::Health(health))
        }
    }
}
