//! Senkron Unix domain socket IPC istemcisi ve olay akışı okuyucusu.

use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use thiserror::Error;

use crate::framing::{
    frame_to_str, read_frame_sync, write_frame_sync, FrameError, MAX_FRAME_BYTES,
};
use crate::protocol::{
    AckPayload, HealthPayload, IpcError, ProtocolError, Request, RequestBody, RequestId, Response,
    ResponseBody, ResponsePayload, ServerEvent, PROTOCOL_VERSION,
};

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("daemon soketine bağlanılamadı ({path:?}): {source}")]
    Connect {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("IPC G/Ç hatası: {0}")]
    Io(#[from] std::io::Error),
    #[error("çerçeve hatası: {0}")]
    Frame(#[from] FrameError),
    #[error("protokol hatası: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("daemon hatası: {0}")]
    Daemon(IpcError),
    #[error("yanıt istek kimliği uyuşmuyor: beklenen {expected}, gelen {actual}")]
    RequestIdMismatch {
        expected: RequestId,
        actual: RequestId,
    },
    #[error("beklenmeyen yanıt yükü: {expected}")]
    UnexpectedPayload { expected: &'static str },
}

impl From<std::str::Utf8Error> for ClientError {
    fn from(error: std::str::Utf8Error) -> Self {
        Self::Frame(FrameError::InvalidUtf8(error))
    }
}

pub struct IpcClient {
    reader: BufReader<UnixStream>,
}

impl IpcClient {
    pub fn connect(socket_path: &Path, timeout: Duration) -> Result<Self, ClientError> {
        let stream = UnixStream::connect(socket_path).map_err(|source| ClientError::Connect {
            path: socket_path.to_path_buf(),
            source,
        })?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        Ok(Self {
            reader: BufReader::new(stream),
        })
    }

    pub fn send(&mut self, request: &Request) -> Result<Response, ClientError> {
        let json = request.to_json()?;
        write_frame_sync(self.reader.get_mut(), json.as_bytes(), MAX_FRAME_BYTES)?;

        let frame = read_frame_sync(&mut self.reader, MAX_FRAME_BYTES)?;
        let text = frame_to_str(&frame)?;
        let response = Response::from_json(text)?;

        if response.request_id != request.request_id {
            return Err(ClientError::RequestIdMismatch {
                expected: request.request_id.clone(),
                actual: response.request_id,
            });
        }
        if response.version != PROTOCOL_VERSION {
            return Err(ProtocolError::VersionMismatch {
                expected: PROTOCOL_VERSION,
                actual: response.version,
            }
            .into());
        }

        match response.body {
            ResponseBody::Success(_) => Ok(response),
            ResponseBody::Error(error) => Err(ClientError::Daemon(error)),
        }
    }

    pub fn request(&mut self, body: RequestBody) -> Result<ResponsePayload, ClientError> {
        let request = Request::new(body);
        let response = self.send(&request)?;
        match response.body {
            ResponseBody::Success(payload) => Ok(payload),
            ResponseBody::Error(error) => Err(ClientError::Daemon(error)),
        }
    }

    pub fn health(&mut self) -> Result<HealthPayload, ClientError> {
        match self.request(RequestBody::HealthGet)? {
            ResponsePayload::Health(payload) => {
                if payload.protocol_version != PROTOCOL_VERSION {
                    return Err(ProtocolError::VersionMismatch {
                        expected: PROTOCOL_VERSION,
                        actual: payload.protocol_version,
                    }
                    .into());
                }
                Ok(payload)
            }
            _ => Err(ClientError::UnexpectedPayload { expected: "health" }),
        }
    }

    pub fn ack(&mut self, body: RequestBody) -> Result<AckPayload, ClientError> {
        match self.request(body)? {
            ResponsePayload::Ack(payload) => Ok(payload),
            _ => Err(ClientError::UnexpectedPayload { expected: "ack" }),
        }
    }
}

/// Uzun ömürlü olay abonelik bağlantısı.
pub struct EventStream {
    reader: BufReader<UnixStream>,
}

impl EventStream {
    /// Yeni bir bağlantı açar, `events.subscribe` yanıtını doğrular ve olay
    /// akışını döndürür.
    pub fn subscribe(socket_path: &Path, timeout: Duration) -> Result<Self, ClientError> {
        let mut client = IpcClient::connect(socket_path, timeout)?;
        match client.request(RequestBody::EventsSubscribe)? {
            ResponsePayload::EventsSubscribed(_) => Ok(Self {
                reader: client.reader,
            }),
            _ => Err(ClientError::UnexpectedPayload {
                expected: "events_subscribed",
            }),
        }
    }

    /// Bir sonraki sunucu olayını okur. Akış kapanırsa `ClientError::Frame(Eof)`.
    pub fn next_event(&mut self) -> Result<ServerEvent, ClientError> {
        let frame = read_frame_sync(&mut self.reader, MAX_FRAME_BYTES)?;
        let text = frame_to_str(&frame)?;
        let event: ServerEvent =
            serde_json::from_str(text).map_err(|error| ProtocolError::Json(error.to_string()))?;
        Ok(event)
    }
}

pub fn health_check(socket_path: &Path, timeout: Duration) -> Result<HealthPayload, ClientError> {
    let mut client = IpcClient::connect(socket_path, timeout)?;
    client.health()
}
