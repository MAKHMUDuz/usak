//! `OpenCodeAdapter`: ortak `AgentAdapter` sözleşmesinin OpenCode uygulaması.

use std::sync::Arc;

use async_trait::async_trait;
use usak_agent_api::{
    AgentAdapter, AgentApiError, AgentConnection, AgentDescriptor, AgentEventSink, AuthState,
    PermissionGateway,
};
use usak_domain::{AgentConnectionState, AgentId, AgentKind};

use crate::config::OpenCodeConfig;
use crate::discovery::discover_binary;
use crate::discovery::discover_report;

#[derive(Debug, Clone, Default)]
pub struct OpenCodeAdapter {
    config: OpenCodeConfig,
}

impl OpenCodeAdapter {
    pub fn new(config: OpenCodeConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &OpenCodeConfig {
        &self.config
    }
}

fn agent_id() -> AgentId {
    AgentId::parse("opencode").expect("sabit OpenCode AgentId geçerlidir")
}

#[async_trait]
impl AgentAdapter for OpenCodeAdapter {
    async fn describe(&self) -> AgentDescriptor {
        let override_path = self.config.binary_override.clone();
        let report = tokio::task::spawn_blocking(move || discover_report(override_path.as_deref()))
            .await
            .unwrap_or_else(|_| crate::discovery::DiscoveryReport {
                binary: None,
                auth_state: AuthState::Unknown,
                auth_guidance: Some(crate::config::OPENCODE_AUTH_HINT.to_string()),
                last_error: Some("keşif görevi başarısız".to_string()),
            });
        let (executable_path, version, available) = match report.binary {
            Some(binary) => (
                Some(binary.path.to_string_lossy().to_string()),
                Some(binary.version),
                true,
            ),
            None => (None, None, false),
        };
        AgentDescriptor {
            id: agent_id(),
            kind: AgentKind::OpenCode,
            display_name: "OpenCode".to_string(),
            executable_path,
            version,
            available,
            auth_state: report.auth_state,
            auth_guidance: report.auth_guidance,
            last_connection_result: report.last_error,
        }
    }

    async fn connect(
        &self,
        events: Arc<dyn AgentEventSink>,
        permissions: Arc<dyn PermissionGateway>,
    ) -> Result<Arc<dyn AgentConnection>, AgentApiError> {
        let override_path = self.config.binary_override.clone();
        let binary = tokio::task::spawn_blocking(move || discover_binary(override_path.as_deref()))
            .await
            .map_err(|error| {
                AgentApiError::Process(format!("keşif görevi başarısız: {error}"))
            })??;
        let connection =
            crate::connection::connect(&binary, &self.config, events, permissions).await?;
        let _ = AgentConnectionState::Ready;
        Ok(connection)
    }
}
