//! Senkron Unix domain socket IPC istemcisi.
//!
//! Masaüstü uygulaması bu istemciyi Qt ana iş parçacığı dışında kullanır.

use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use thiserror::Error;

use crate::framing::{
    frame_to_str, read_frame_sync, write_frame_sync, FrameError, MAX_FRAME_BYTES,
};
use crate::protocol::{
    HealthPayload, IpcError, ProtocolError, Request, RequestBody, RequestId, Response,
    ResponseBody, ResponsePayload, PROTOCOL_VERSION,
};

/// IPC istemci hatası.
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
}

impl From<std::str::Utf8Error> for ClientError {
    fn from(error: std::str::Utf8Error) -> Self {
        Self::Frame(FrameError::InvalidUtf8(error))
    }
}

/// Tek bir Unix domain socket bağlantısı üzerinden istek/yanıt yapan istemci.
pub struct IpcClient {
    reader: BufReader<UnixStream>,
}

impl IpcClient {
    /// Socket'e bağlanır ve okuma/yazma zaman aşımlarını uygular.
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

    /// İsteği gönderir, tek yanıtı okur ve kimlik/sürüm doğrulaması yapar.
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
            ResponseBody::Error(error) => Err(ClientError::Daemon(error)),
            ResponseBody::Success(_) => Ok(response),
        }
    }

    /// `health.get` isteği gönderir ve doğrulanmış sağlık yükünü döndürür.
    pub fn health(&mut self) -> Result<HealthPayload, ClientError> {
        let request = Request::new(RequestBody::HealthGet);
        let response = self.send(&request)?;
        match response.body {
            ResponseBody::Success(ResponsePayload::Health(payload)) => {
                if payload.protocol_version != PROTOCOL_VERSION {
                    return Err(ProtocolError::VersionMismatch {
                        expected: PROTOCOL_VERSION,
                        actual: payload.protocol_version,
                    }
                    .into());
                }
                Ok(payload)
            }
            ResponseBody::Error(error) => Err(ClientError::Daemon(error)),
        }
    }
}

/// Tek seferlik bağlantıyla `health.get` isteği çalıştırır.
pub fn health_check(socket_path: &Path, timeout: Duration) -> Result<HealthPayload, ClientError> {
    let mut client = IpcClient::connect(socket_path, timeout)?;
    client.health()
}
