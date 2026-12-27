use super::*;

impl DaemonState {
    pub async fn create_session(
        self: &Arc<Self>,
        working_directory: &str,
    ) -> Result<SessionSummaryPayload, IpcError> {
        let canonical = validate_workspace(Path::new(working_directory))
            .map_err(|error| map_agent_error(error, "çalışma klasörü"))?;
        let connection = self.ensure_connected().await.map_err(agent_error_to_ipc)?;
        let created = connection
            .create_session(&canonical)
            .await
            .map_err(agent_error_to_ipc)?;
        let local_session_id = uuid::Uuid::new_v4().to_string();
        let capabilities = connection.capabilities();
        let capabilities_json = connection.raw_capabilities_json();
        let model_state = parse_model_state(&created.config_options);
        let stored = NewAgentSession {
            local_session_id: &local_session_id,
            agent_id: "opencode",
            agent_type: "opencode",
            remote_session_id: &created.remote_session_id,
            working_directory: &canonical.to_string_lossy(),
            protocol_version: 1,
            capabilities_json: &capabilities_json,
            last_known_state: "ready",
        };
        let (session_row, conversation_row) = self
            .db
            .create_session_with_conversation(&stored)
            .map_err(persistence_to_ipc)?;
        let summary = summary_from_rows(
            &session_row,
            &conversation_row,
            &capabilities,
            &capabilities_json,
            model_state,
            "ready",
        );
        {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            sessions.insert(
                local_session_id.clone(),
                SessionRuntime {
                    summary: summary.clone(),
                    active_turn: None,
                },
            );
            self.remote_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(created.remote_session_id.clone(), local_session_id.clone());
            self.conversation_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(conversation_row.id.clone(), local_session_id.clone());
        }
        self.publish_event(
            EventPayload::SessionUpdated {
                session: summary.clone(),
            },
            Some(conversation_row.id),
            Some(local_session_id),
            None,
        );
        Ok(summary)
    }

    pub async fn list_sessions(&self) -> SessionListPayload {
        let agent = self.describe_agent().await;
        let mut sessions = Vec::new();
        let stored = self.db.list_sessions().unwrap_or_else(|error| {
            warn!(error = %error, "oturumlar veritabanından okunamadı");
            Vec::new()
        });
        let runtime = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for row in stored {
            if let Some(rt) = runtime.get(&row.local_session_id) {
                sessions.push(rt.summary.clone());
                continue;
            }
            let conversation = self
                .db
                .get_conversation_for_session(&row.local_session_id)
                .ok()
                .flatten();
            let Some(conversation) = conversation else {
                continue;
            };
            let capabilities: AgentCapabilities = serde_json::from_str(&row.capabilities_json)
                .unwrap_or_else(|_| AgentCapabilities::none());
            // Diskten gelen ve bu süreçte yüklenmemiş oturum "hazır" değildir;
            // kullanıcıya ACP session/resume gerektiği dürüstçe bildirilir.
            let state = if row.last_known_state == "closed" {
                "closed"
            } else {
                "needs_resume"
            };
            sessions.push(summary_from_rows(
                &row,
                &conversation,
                &capabilities,
                &row.capabilities_json,
                ModelStatePayload::default(),
                state,
            ));
        }
        SessionListPayload { sessions, agent }
    }

    pub async fn resume_session(
        self: &Arc<Self>,
        local_session_id: &str,
    ) -> Result<SessionSummaryPayload, IpcError> {
        let stored = self
            .db
            .get_session(local_session_id)
            .map_err(persistence_to_ipc)?
            .ok_or_else(|| IpcError::not_found(format!("oturum bulunamadı: {local_session_id}")))?;
        let conversation = self
            .db
            .get_conversation_for_session(local_session_id)
            .map_err(persistence_to_ipc)?
            .ok_or_else(|| IpcError::not_found("oturumun konuşması bulunamadı".to_string()))?;
        if let Some(existing) = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(local_session_id)
            .filter(|runtime| runtime.summary.state == "ready" || runtime.summary.state == "busy")
            .map(|runtime| runtime.summary.clone())
        {
            return Ok(existing);
        }
        let canonical = validate_workspace(Path::new(&stored.working_directory))
            .map_err(|error| map_agent_error(error, "çalışma klasörü"))?;
        let connection = self.ensure_connected().await.map_err(agent_error_to_ipc)?;
        connection
            .resume_session(&stored.remote_session_id, &canonical)
            .await
            .map_err(agent_error_to_ipc)?;
        let capabilities = connection.capabilities();
        let capabilities_json = connection.raw_capabilities_json();
        let capabilities_payload = capabilities_payload(capabilities);
        let summary = summary_from_rows(
            &stored,
            &conversation,
            &capabilities,
            &capabilities_json,
            ModelStatePayload::default(),
            "ready",
        );
        self.db
            .update_session_state(local_session_id, "ready", Some(&capabilities_json))
            .map_err(persistence_to_ipc)?;
        {
            let mut runtime = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            runtime.insert(
                local_session_id.to_string(),
                SessionRuntime {
                    summary: summary.clone(),
                    active_turn: None,
                },
            );
            self.remote_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(
                    stored.remote_session_id.clone(),
                    local_session_id.to_string(),
                );
            self.conversation_index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(conversation.id.clone(), local_session_id.to_string());
        }
        let _ = capabilities_payload;
        self.publish_event(
            EventPayload::SessionUpdated {
                session: summary.clone(),
            },
            Some(conversation.id),
            Some(local_session_id.to_string()),
            None,
        );
        Ok(summary)
    }

    pub async fn close_session(
        self: &Arc<Self>,
        local_session_id: &str,
    ) -> Result<AckPayload, IpcError> {
        let stored = self
            .db
            .get_session(local_session_id)
            .map_err(persistence_to_ipc)?
            .ok_or_else(|| IpcError::not_found(format!("oturum bulunamadı: {local_session_id}")))?;
        let runtime = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(local_session_id);
        let conversation_id = runtime
            .as_ref()
            .map(|rt| rt.summary.conversation_id.clone())
            .or_else(|| {
                self.db
                    .get_conversation_for_session(local_session_id)
                    .ok()
                    .flatten()
                    .map(|c| c.id)
            });
        self.remote_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&stored.remote_session_id);
        if let Some(connection) = self.connection_snapshot() {
            if matches!(
                connection.state(),
                AgentConnectionState::Ready
                    | AgentConnectionState::Busy
                    | AgentConnectionState::WaitingForPermission
            ) {
                connection
                    .close_session(&stored.remote_session_id)
                    .await
                    .map_err(agent_error_to_ipc)?;
            }
        }
        self.db
            .update_session_state(local_session_id, "closed", None)
            .map_err(persistence_to_ipc)?;
        if let (Some(conversation_id), Some(mut summary)) =
            (conversation_id.clone(), runtime.map(|rt| rt.summary))
        {
            summary.state = "closed".to_string();
            summary.updated_at = Utc::now().to_rfc3339();
            self.publish_event(
                EventPayload::SessionUpdated { session: summary },
                Some(conversation_id),
                Some(local_session_id.to_string()),
                None,
            );
        }
        Ok(AckPayload {
            ok: true,
            message: "Oturum kapatıldı.".to_string(),
        })
    }

    pub fn conversation_history(
        &self,
        conversation_id: &str,
    ) -> Result<ConversationHistoryPayload, IpcError> {
        let conversation = self
            .db
            .get_conversation(conversation_id)
            .map_err(persistence_to_ipc)?
            .ok_or_else(|| IpcError::not_found(format!("konuşma bulunamadı: {conversation_id}")))?;
        let rows = self
            .db
            .list_messages(&conversation.id, 400)
            .map_err(persistence_to_ipc)?;
        Ok(ConversationHistoryPayload {
            conversation_id: conversation.id,
            messages: rows.iter().map(message_payload).collect(),
        })
    }
}
