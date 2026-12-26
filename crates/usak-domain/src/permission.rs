//! İzin istekleri ve kararları.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{AgentId, PermissionRequestId, SessionId};

/// Bir ajan işleminin risk sınıfı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionRisk {
    ReadOnly,
    LowRisk,
    ModerateRisk,
    HighRisk,
    Destructive,
}

/// Kullanıcıya/izin motoruna sunulan somut işlem isteği.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub id: PermissionRequestId,
    pub session_id: SessionId,
    pub agent_id: AgentId,
    /// Kullanıcıya gösterilecek işlem adı (ör. "Dosya silme").
    pub action: String,
    /// Çalıştırılacak komut (varsa) veya araç çağrısı özeti.
    pub command: Option<String>,
    /// İşlemin çalışacağı dizin.
    pub working_directory: String,
    pub risk: PermissionRisk,
    pub requested_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// İzin isteğinin sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionOutcome {
    Approved,
    Rejected,
    TimedOut,
    PolicyDenied,
}

/// Belirli bir izin isteğine verilen karar. Eski bir karar yeni bir isteğe
/// uygulanmamalıdır; bu nedenle istek kimliği taşınır.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionDecision {
    pub request_id: PermissionRequestId,
    pub outcome: PermissionOutcome,
    pub reason: Option<String>,
    pub decided_at: DateTime<Utc>,
}
