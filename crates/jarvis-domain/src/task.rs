//! JARVIS görev durumu.

use serde::{Deserialize, Serialize};

/// Kullanıcı isteğinden türetilen görevin yaşam döngüsü.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Pending,
    Running,
    WaitingForPermission,
    Completed,
    Failed,
    Cancelled,
}

impl TaskState {
    /// Görevin artık değişmeyeceği durumlar.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}
