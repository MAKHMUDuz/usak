use super::*;

impl DaemonState {
    pub async fn describe_agent(&self) -> AgentStatusPayload {
        let descriptor = self.adapter.describe().await;
        let connection = self.connection_snapshot();
        let (state_text, capabilities, protocol_version, raw) = match connection {
            Some(connection) => (
                state_str(connection.state()),
                capabilities_payload(connection.capabilities()),
                Some(1),
                Some(connection.raw_capabilities_json()),
            ),
            None => (
                "disconnected".to_string(),
                capabilities_payload(AgentCapabilities::none()),
                None,
                None,
            ),
        };
        let last_connection_result = self
            .last_connection_result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .or(descriptor.last_connection_result);
        AgentStatusPayload {
            available: descriptor.available,
            display_name: descriptor.display_name,
            binary_path: descriptor.executable_path,
            version: descriptor.version,
            auth_state: match descriptor.auth_state {
                usak_agent_api::AuthState::Unknown => "unknown",
                usak_agent_api::AuthState::Authenticated => "authenticated",
                usak_agent_api::AuthState::AuthRequired => "auth_required",
                usak_agent_api::AuthState::NotApplicable => "not_applicable",
            }
            .to_string(),
            auth_guidance: descriptor.auth_guidance,
            connection_state: state_text,
            capabilities,
            last_connection_result,
            protocol_version,
            raw_capabilities_json: raw,
        }
    }

    pub(super) fn connection_snapshot(&self) -> Option<Arc<dyn AgentConnection>> {
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub(super) fn remember_connection_error(&self, message: String) {
        *self
            .last_connection_result
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(message);
    }

    pub async fn ensure_connected(
        self: &Arc<Self>,
    ) -> Result<Arc<dyn AgentConnection>, AgentApiError> {
        let _guard = self.connect_lock.lock().await;
        if let Some(connection) = self.connection_snapshot() {
            if !matches!(
                connection.state(),
                AgentConnectionState::Closed
                    | AgentConnectionState::Failed
                    | AgentConnectionState::Disconnected
            ) {
                return Ok(connection);
            }
        }
        let sink: Arc<dyn AgentEventSink> = Arc::new(DaemonEventSink {
            state: Arc::downgrade(self),
        });
        let permissions: Arc<dyn PermissionGateway> = Arc::new(DaemonPermissionGateway {
            state: Arc::downgrade(self),
        });
        match self.adapter.connect(sink, permissions).await {
            Ok(connection) => {
                *self
                    .connection
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                    Some(Arc::clone(&connection));
                *self
                    .last_connection_result
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
                let status = self.describe_agent().await;
                self.publish_event(
                    EventPayload::AgentStatusChanged { status },
                    None,
                    None,
                    None,
                );
                Ok(connection)
            }
            Err(error) => {
                self.remember_connection_error(error.to_string());
                let status = self.describe_agent().await;
                self.publish_event(
                    EventPayload::AgentStatusChanged { status },
                    None,
                    None,
                    None,
                );
                Err(error)
            }
        }
    }

    pub async fn agent_status(&self) -> AgentStatusPayload {
        self.describe_agent().await
    }
}
