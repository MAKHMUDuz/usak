//! JARVIS yerel IPC protokolü ve istemcisi.
//!
//! Taşıma katmanı: kullanıcıya özel Unix domain socket üzerinde, satır sonuyla
//! ayrılmış JSON (JSON Lines) çerçeveleri. Her çerçeve `MAX_FRAME_BYTES` ile
//! sınırlıdır; sınırsız okuma/yazma yoktur.

pub mod client;
pub mod framing;
pub mod protocol;

pub use client::{health_check, ClientError, IpcClient};
pub use framing::{read_frame_sync, write_frame_sync, FrameError, MAX_FRAME_BYTES};
pub use protocol::{
    HealthPayload, HealthState, IpcError, IpcErrorCode, ProtocolError, Request, RequestBody,
    RequestId, RequestIdError, Response, ResponseBody, ResponsePayload, PROTOCOL_VERSION,
    SERVICE_NAME,
};

#[cfg(feature = "tokio")]
pub use framing::tokio_io::{read_frame_async, write_frame_async};
