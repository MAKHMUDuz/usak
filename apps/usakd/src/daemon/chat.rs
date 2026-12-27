use super::*;

impl DaemonState {
    pub async fn submit_chat(
        self: &Arc<Self>,
        conversation_id: &str,
        text: String,
        from_voice: bool,
    ) -> Result<ChatSendAck, IpcError> {
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(IpcError::invalid_request("mesaj boş olamaz"));
        }
        if text.chars().count() > 16_000 {
            return Err(IpcError::invalid_request("mesaj çok uzun"));
        }
        let local_session_id = self
            .conversation_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(conversation_id)
            .cloned()
            .ok_or_else(|| {
                IpcError::not_found(
                    "konuşma bulunamadı; önce bir OpenCode oturumu oluşturun".to_string(),
                )
            })?;
        let (summary, remote_session_id, has_active) = {
            let sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let runtime = sessions.get(&local_session_id).ok_or_else(|| {
                IpcError::conflict(
                    "Oturum bellekte değil; Sohbet için önce oturumu Sürdür (Resume) edin."
                        .to_string(),
                )
            })?;
            (
                runtime.summary.clone(),
                runtime.summary.remote_session_id.clone(),
                runtime.active_turn.is_some(),
            )
        };
        if has_active {
            return Err(IpcError::conflict(
                "Bu oturumda önceki yanıt sürüyor; önce 'Ajanı Durdur' ile iptal edin veya bekleyin."
                    .to_string(),
            ));
        }
        // Bağlantı yoksa/çökmüşse yeniden bağlan ve oturumu sürdür.
        let connection = match self.connection_snapshot() {
            Some(connection)
                if matches!(
                    connection.state(),
                    AgentConnectionState::Ready
                        | AgentConnectionState::Busy
                        | AgentConnectionState::WaitingForPermission
                ) =>
            {
                connection
            }
            _ => {
                let connection = self.ensure_connected().await.map_err(agent_error_to_ipc)?;
                let canonical = validate_workspace(Path::new(&summary.working_directory))
                    .map_err(|error| map_agent_error(error, "çalışma klasörü"))?;
                connection
                    .resume_session(&remote_session_id, &canonical)
                    .await
                    .map_err(agent_error_to_ipc)?;
                connection
            }
        };
        // Yeni mesaj eski seslendirme kuyruğunu geçersiz kılar.
        self.stop_audio(false);

        let turn_id = uuid::Uuid::new_v4().to_string();
        let user_row = self
            .db
            .create_user_message(conversation_id, &local_session_id, &text, &turn_id)
            .map_err(persistence_to_ipc)?;
        let agent_row = self
            .db
            .create_agent_message(conversation_id, &local_session_id, &turn_id)
            .map_err(persistence_to_ipc)?;
        {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let runtime = sessions
                .get_mut(&local_session_id)
                .ok_or_else(|| IpcError::conflict("oturum artık etkin değil".to_string()))?;
            runtime.active_turn = Some(ActiveTurn {
                turn_id: turn_id.clone(),
                conversation_id: conversation_id.to_string(),
                message_id: agent_row.id.clone(),
                accumulated_text: String::new(),
                speech: SpeechFilter::default(),
            });
            runtime.summary.state = "busy".to_string();
            runtime.summary.updated_at = Utc::now().to_rfc3339();
        }
        let _ = self
            .db
            .update_session_state(&local_session_id, "busy", None);
        self.publish_event(
            EventPayload::MessageAdded {
                message: message_payload(&user_row),
            },
            Some(conversation_id.to_string()),
            Some(local_session_id.clone()),
            Some(turn_id.clone()),
        );
        self.publish_event(
            EventPayload::MessageAdded {
                message: message_payload(&agent_row),
            },
            Some(conversation_id.to_string()),
            Some(local_session_id.clone()),
            Some(turn_id.clone()),
        );
        self.publish_session_updated(&local_session_id, conversation_id);
        if from_voice {
            self.set_voice_state("agent_thinking", None);
        }

        let state = Arc::clone(self);
        let conv = conversation_id.to_string();
        let local = local_session_id.clone();
        let message_id = agent_row.id.clone();
        let turn_for_task = turn_id.clone();
        tokio::spawn(async move {
            let result = connection.send_prompt(&remote_session_id, text).await;
            state
                .finish_turn(local, conv, message_id, turn_for_task, result)
                .await;
        });
        Ok(ChatSendAck {
            conversation_id: conversation_id.to_string(),
            session_id: local_session_id,
            user_message_id: user_row.id,
            agent_message_id: agent_row.id,
            turn_id,
        })
    }

    pub(super) async fn finish_turn(
        self: &Arc<Self>,
        local_session_id: String,
        conversation_id: String,
        message_id: String,
        turn_id: String,
        result: Result<PromptOutcome, AgentApiError>,
    ) {
        let (final_text, tail_sentences, cancelled) = {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let Some(runtime) = sessions.get_mut(&local_session_id) else {
                return;
            };
            let Some(mut turn) = runtime.active_turn.take() else {
                return;
            };
            if turn.turn_id != turn_id {
                runtime.active_turn = Some(turn);
                return;
            }
            let cancelled = matches!(&result, Ok(outcome) if outcome.stop_reason == "cancelled")
                || matches!(&result, Err(AgentApiError::Agent(message)) if message.contains("iptal"));
            let tail = if cancelled {
                Vec::new()
            } else {
                turn.speech.finish()
            };
            let text = std::mem::take(&mut turn.accumulated_text);
            let state = if result.is_ok() || cancelled {
                "ready"
            } else {
                "error"
            };
            runtime.summary.state = state.to_string();
            runtime.summary.updated_at = Utc::now().to_rfc3339();
            (text, tail, cancelled)
        };

        match result {
            Ok(outcome) => {
                for sentence in tail_sentences {
                    self.enqueue_speech(&conversation_id, &local_session_id, &message_id, sentence);
                }
                let _ = self.db.complete_agent_message(&message_id, None);
                let _ = self
                    .db
                    .update_session_state(&local_session_id, "ready", None);
                self.publish_event(
                    EventPayload::AgentMessageCompleted {
                        message_id: message_id.clone(),
                        text: final_text,
                        stop_reason: outcome.stop_reason,
                    },
                    Some(conversation_id.clone()),
                    Some(local_session_id.clone()),
                    Some(turn_id.clone()),
                );
                self.publish_session_updated(&local_session_id, &conversation_id);
            }
            Err(error) => {
                let _ = self.db.complete_agent_message(&message_id, None);
                let state = if matches!(error, AgentApiError::AuthRequired(_)) {
                    "error"
                } else {
                    "ready"
                };
                let _ = self.db.update_session_state(&local_session_id, state, None);
                let auth_required = error.is_auth_required();
                let guidance = if auth_required {
                    Some("opencode auth login".to_string())
                } else {
                    None
                };
                self.publish_event(
                    EventPayload::TurnFailed {
                        message_id: Some(message_id),
                        message: error.to_string(),
                        auth_required,
                        auth_guidance: guidance,
                    },
                    Some(conversation_id.clone()),
                    Some(local_session_id.clone()),
                    Some(turn_id),
                );
                self.publish_session_updated(&local_session_id, &conversation_id);
                if cancelled {
                    self.set_voice_state("Idle", None);
                }
            }
        }
        if cancelled {
            self.set_voice_state("Idle", None);
        }
    }

    pub async fn cancel_chat(
        self: &Arc<Self>,
        conversation_id: &str,
    ) -> Result<AckPayload, IpcError> {
        let local_session_id = self
            .conversation_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(conversation_id)
            .cloned()
            .ok_or_else(|| IpcError::not_found("konuşma bulunamadı".to_string()))?;
        let remote = {
            let sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            sessions
                .get(&local_session_id)
                .map(|runtime| runtime.summary.remote_session_id.clone())
        };
        let Some(remote) = remote else {
            return Ok(AckPayload {
                ok: true,
                message: "Etkin oturum yok.".to_string(),
            });
        };
        self.cancel_pending_permissions();
        if let Some(connection) = self.connection_snapshot() {
            if matches!(
                connection.state(),
                AgentConnectionState::Ready
                    | AgentConnectionState::Busy
                    | AgentConnectionState::WaitingForPermission
            ) {
                connection
                    .cancel(&remote)
                    .await
                    .map_err(agent_error_to_ipc)?;
                return Ok(AckPayload {
                    ok: true,
                    message: "İptal isteği ajana gönderildi.".to_string(),
                });
            }
        }
        Ok(AckPayload {
            ok: true,
            message: "Bağlı ajan yok; iptal edilecek işlem bulunamadı.".to_string(),
        })
    }
}
