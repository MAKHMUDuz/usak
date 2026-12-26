//! Sürümlenmiş IPC mesaj tipleri (protokol v1).

use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;
use uuid::Uuid;

/// Desteklenen IPC protokol sürümü. İstemci ve daemon bunu teyit eder.
pub const PROTOCOL_VERSION: u32 = 1;
/// Sağlık yanıtında bildirilen servis adı.
pub const SERVICE_NAME: &str = "jarvisd";

const MAX_REQUEST_ID_BYTES: usize = 64;

/// İstek/yanıt eşleştirme kimliği (`req_<uuid>`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestId(String);

/// `RequestId` doğrulama hatası.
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
    /// Yeni benzersiz istek kimliği üretir.
    pub fn new() -> Self {
        Self(format!("req_{}", Uuid::new_v4().simple()))
    }

    /// Değeri doğrulayarak sarar.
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

/// Protokol seviyesi hata.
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

/// Tipli istek gövdesi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestBody {
    /// Daemon sağlık ve çalışma süresi bilgisini döndürür.
    HealthGet,
}

/// Tipli IPC isteği.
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
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    payload: serde_json::Value,
}

impl Request {
    /// Güncel protokol sürümüyle yeni istek üretir.
    pub fn new(body: RequestBody) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            request_id: RequestId::new(),
            body,
        }
    }

    /// Belirtilen sürüm ve kimlikle istek üretir (sözleşme testleri için).
    pub fn with_version_and_id(version: u32, request_id: RequestId, body: RequestBody) -> Self {
        Self {
            version,
            request_id,
            body,
        }
    }

    /// Tel formatı: `{"version":1,"request_id":"...","type":"health.get"}`.
    pub fn to_json(&self) -> Result<String, ProtocolError> {
        let (method, payload) = match &self.body {
            RequestBody::HealthGet => ("health.get", serde_json::Value::Null),
        };
        let wire = RequestWire {
            version: self.version,
            request_id: self.request_id.clone(),
            method: method.to_string(),
            payload,
        };
        serde_json::to_string(&wire).map_err(json_error)
    }

    /// Tel formatındaki JSON satırını tipli isteğe dönüştürür.
    pub fn from_json(line: &str) -> Result<Self, ProtocolError> {
        let wire: RequestWire = serde_json::from_str(line).map_err(json_error)?;
        let body = match wire.method.as_str() {
            "health.get" => {
                let payload_empty = wire.payload.is_null()
                    || wire
                        .payload
                        .as_object()
                        .map(|object| object.is_empty())
                        .unwrap_or(false);
                if !payload_empty {
                    return Err(ProtocolError::InvalidPayload(
                        "health.get yükü boş olmalı".to_string(),
                    ));
                }
                RequestBody::HealthGet
            }
            other => return Err(ProtocolError::UnknownRequestType(other.to_string())),
        };
        Ok(Self {
            version: wire.version,
            request_id: wire.request_id,
            body,
        })
    }

    /// Hatalı istekte yanıtı eşleştirebilmek için ham JSON'dan kimlik çıkarır.
    pub fn extract_request_id(line: &str) -> Option<RequestId> {
        let value: serde_json::Value = serde_json::from_str(line).ok()?;
        let raw = value.get("request_id")?.as_str()?;
        RequestId::parse(raw).ok()
    }
}

/// Protokol düzeyi hata kodları.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpcErrorCode {
    InvalidRequest,
    UnsupportedVersion,
    UnsupportedRequest,
    InternalError,
}

/// Daemon tarafından döndürülen tipli hata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcError {
    pub code: IpcErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supported_version: Option<u32>,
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
        }
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::InvalidRequest,
            message: message.into(),
            supported_version: None,
        }
    }

    pub fn unsupported_request(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::UnsupportedRequest,
            message: message.into(),
            supported_version: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: IpcErrorCode::InternalError,
            message: message.into(),
            supported_version: None,
        }
    }
}

/// Sağlık durumu değerleri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthState {
    Ok,
}

/// `health.get` yanıtının gerçek süreç bilgisi.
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

/// Tipli başarılı yanıt yükü.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponsePayload {
    Health(HealthPayload),
}

/// Tipli yanıt gövdesi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResponseBody {
    Success(ResponsePayload),
    Error(IpcError),
}

/// Tipli IPC yanıtı.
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
            (status, payload, error) => {
                return Err(ProtocolError::InvalidResponseStatus(format!(
                    "durum {status:?} ile payload/error alanları tutarsız (payload var: {}, error var: {})",
                    payload.is_some(),
                    error.is_some()
                )));
            }
        };
        Ok(Self {
            version: wire.version,
            request_id: wire.request_id,
            body,
        })
    }
}
