use super::*;

impl DaemonState {
    pub(super) async fn handle_agent_event(self: &Arc<Self>, event: AgentEventEnvelope) {
        let local_session_id = self
            .remote_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&event.remote_session_id)
            .cloned();
        let Some(local_session_id) = local_session_id else {
            debug!(remote = %event.remote_session_id, "bilinmeyen oturum olayı yok sayıldı");
            return;
        };
        let context = {
            let sessions = self
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            sessions.get(&local_session_id).map(|runtime| {
                (
                    runtime.summary.conversation_id.clone(),
                    runtime
                        .active_turn
                        .as_ref()
                        .map(|turn| turn.turn_id.clone()),
                )
            })
        };
        let Some((conversation_id, turn_id)) = context else {
            return;
        };
        match event.update {
            AgentUpdate::MessageDelta { text } => {
                let Some(turn_id) = turn_id else { return };
                let prepared = {
                    let mut sessions = self
                        .sessions
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let Some(runtime) = sessions.get_mut(&local_session_id) else {
                        return;
                    };
                    let Some(turn) = runtime.active_turn.as_mut() else {
                        return;
                    };
                    if turn.turn_id != turn_id {
                        return;
                    }
                    turn.accumulated_text.push_str(&text);
                    let sentences = turn.speech.push_delta(&text);
                    Some((turn.message_id.clone(), sentences))
                };
                let Some((message_id, sentences)) = prepared else {
                    return;
                };
                if let Err(error) = self.db.append_agent_delta(&message_id, &text) {
                    warn!(error = %error, "ajan delta veritabanına yazılamadı");
                }
                self.publish_event(
                    EventPayload::AgentDelta {
                        message_id: message_id.clone(),
                        delta: text,
                    },
                    Some(conversation_id.clone()),
                    Some(local_session_id.clone()),
                    Some(turn_id),
                );
                for sentence in sentences {
                    self.enqueue_speech(&conversation_id, &local_session_id, &message_id, sentence);
                }
            }
            AgentUpdate::ThoughtDelta { .. } => {}
            AgentUpdate::ToolCall {
                tool_call_id,
                title,
                tool_kind,
                status,
            } => {
                self.publish_event(
                    EventPayload::ToolCall {
                        tool_call_id,
                        title,
                        tool_kind,
                        status,
                    },
                    Some(conversation_id),
                    Some(local_session_id),
                    turn_id,
                );
            }
            AgentUpdate::ToolUpdate {
                tool_call_id,
                title,
                tool_kind,
                status,
                content_summary,
            } => {
                self.publish_event(
                    EventPayload::ToolUpdate {
                        tool_call_id,
                        title,
                        tool_kind,
                        status,
                        content_summary,
                    },
                    Some(conversation_id),
                    Some(local_session_id),
                    turn_id,
                );
            }
            AgentUpdate::SessionInfo { title: Some(title) } => {
                let summary = {
                    let mut sessions = self
                        .sessions
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    sessions.get_mut(&local_session_id).map(|runtime| {
                        runtime.summary.title = Some(title);
                        runtime.summary.clone()
                    })
                };
                if let Some(summary) = summary {
                    self.publish_event(
                        EventPayload::SessionUpdated { session: summary },
                        Some(conversation_id),
                        Some(local_session_id),
                        None,
                    );
                }
            }
            _ => {}
        }
    }

    pub(super) fn publish_session_updated(&self, local_session_id: &str, conversation_id: &str) {
        let summary = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(local_session_id)
            .map(|runtime| runtime.summary.clone());
        if let Some(summary) = summary {
            self.publish_event(
                EventPayload::SessionUpdated { session: summary },
                Some(conversation_id.to_string()),
                Some(local_session_id.to_string()),
                None,
            );
        }
    }
}
