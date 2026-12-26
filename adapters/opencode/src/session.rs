//! Oturum başına tek aktif prompt koruması.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use usak_agent_api::AgentApiError;

#[derive(Debug, Default)]
struct Inner {
    active: HashSet<String>,
}

/// Aynı ACP oturumunda eşzamanlı ikinci prompt'u reddeder.
#[derive(Debug, Clone, Default)]
pub struct ActiveTurnRegistry {
    inner: Arc<Mutex<Inner>>,
}

impl ActiveTurnRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin(&self, remote_session_id: &str) -> Result<ActiveTurnGuard, AgentApiError> {
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !inner.active.insert(remote_session_id.to_string()) {
            return Err(AgentApiError::PromptInFlight);
        }
        Ok(ActiveTurnGuard {
            registry: self.clone(),
            remote_session_id: remote_session_id.to_string(),
        })
    }

    pub fn is_active(&self, remote_session_id: &str) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .active
            .contains(remote_session_id)
    }
}

/// Prompt tamamlandığında (hata/iptal dahil) oturumu serbest bırakır.
#[derive(Debug)]
pub struct ActiveTurnGuard {
    registry: ActiveTurnRegistry,
    remote_session_id: String,
}

impl Drop for ActiveTurnGuard {
    fn drop(&mut self) {
        self.registry
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .active
            .remove(&self.remote_session_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_prompt_is_rejected_until_guard_drops() {
        let registry = ActiveTurnRegistry::new();
        let guard = registry.begin("ses_1").unwrap();
        let error = registry.begin("ses_1").unwrap_err();
        assert!(matches!(error, AgentApiError::PromptInFlight));
        // Farklı oturum etkilenmez.
        let _other = registry.begin("ses_2").unwrap();
        drop(guard);
        assert!(!registry.is_active("ses_1"));
        assert!(registry.begin("ses_1").is_ok());
    }
}
