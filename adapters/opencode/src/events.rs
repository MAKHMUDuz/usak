//! ACP `session/update` bildirimlerini normalize edilmiş adaptör güncellemelerine çevirir.

use agent_client_protocol::v1::schema::{ContentBlock, SessionNotification, SessionUpdate};
use serde_json::Value;
use usak_agent_api::{AgentEventEnvelope, AgentUpdate};

/// Tek bir `SessionNotification` üretir; kullanıcıya gösterilmeyen teknik
/// güncellemeler (ör. kendi kullanıcı mesajımızın yankısı) `None` döner.
pub fn map_session_notification(notification: SessionNotification) -> Option<AgentEventEnvelope> {
    let remote_session_id = notification.session_id.to_string();
    let update = map_session_update(notification.update)?;
    Some(AgentEventEnvelope {
        remote_session_id,
        update,
    })
}

pub fn map_session_update(update: SessionUpdate) -> Option<AgentUpdate> {
    match update {
        SessionUpdate::AgentMessageChunk(chunk) => {
            let text = content_text(&chunk.content)?;
            if text.is_empty() {
                None
            } else {
                Some(AgentUpdate::MessageDelta { text })
            }
        }
        SessionUpdate::AgentThoughtChunk(chunk) => {
            let text = content_text(&chunk.content)?;
            if text.is_empty() {
                None
            } else {
                Some(AgentUpdate::ThoughtDelta { text })
            }
        }
        SessionUpdate::UserMessageChunk(_) => None,
        SessionUpdate::ToolCall(tool) => Some(AgentUpdate::ToolCall {
            tool_call_id: tool.tool_call_id.to_string(),
            title: tool.title.clone(),
            tool_kind: enum_text(&tool.kind),
            status: enum_text(&tool.status),
        }),
        SessionUpdate::ToolCallUpdate(update) => {
            let content_summary = update.fields.content.as_ref().and_then(|content| {
                let value = serde_json::to_value(content).ok()?;
                Some(truncate(&value.to_string(), 400))
            });
            Some(AgentUpdate::ToolUpdate {
                tool_call_id: update.tool_call_id.to_string(),
                title: update.fields.title.clone(),
                tool_kind: update.fields.kind.map(|kind| enum_text(&kind)),
                status: update.fields.status.map(|status| enum_text(&status)),
                content_summary,
            })
        }
        SessionUpdate::Plan(plan) => {
            let value = serde_json::to_value(&plan).unwrap_or(Value::Null);
            let entries = value
                .get("entries")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            item.get("content")
                                .and_then(Value::as_str)
                                .or_else(|| item.as_str())
                                .map(str::to_string)
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Some(AgentUpdate::Plan { entries })
        }
        SessionUpdate::CurrentModeUpdate(mode) => Some(AgentUpdate::ModeUpdate {
            current_mode_id: mode.current_mode_id.to_string(),
        }),
        SessionUpdate::ConfigOptionUpdate(options) => {
            let config_options = serde_json::to_value(&options.config_options)
                .unwrap_or_else(|_| Value::Array(Vec::new()));
            Some(AgentUpdate::ConfigOptions { config_options })
        }
        SessionUpdate::SessionInfoUpdate(info) => {
            let title = serde_json::to_value(&info).ok().and_then(|value| {
                value
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
            Some(AgentUpdate::SessionInfo { title })
        }
        SessionUpdate::UsageUpdate(usage) => {
            let value = serde_json::to_value(&usage).unwrap_or(Value::Null);
            let cost_amount = value
                .get("cost")
                .and_then(|cost| cost.get("amount"))
                .and_then(Value::as_f64);
            let currency = value
                .get("cost")
                .and_then(|cost| cost.get("currency"))
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(AgentUpdate::Usage {
                used: Some(usage.used),
                size: Some(usage.size),
                cost_amount,
                currency,
            })
        }
        SessionUpdate::Notice(notice) => {
            let message = serde_json::to_value(&notice)
                .ok()
                .and_then(|value| {
                    value
                        .get("message")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or_default();
            if message.is_empty() {
                None
            } else {
                Some(AgentUpdate::Notice { message })
            }
        }
        // AvailableCommandsUpdate, PlanUpdate, Compact vb. ilk sürümde UI/TTS'e taşınmaz.
        _ => None,
    }
}

fn content_text(block: &ContentBlock) -> Option<String> {
    match block {
        ContentBlock::Text(text) => Some(text.text.clone()),
        ContentBlock::Resource(resource) => serde_json::to_value(resource).ok().and_then(|value| {
            value
                .get("resource")
                .and_then(|resource| resource.get("text"))
                .and_then(Value::as_str)
                .map(str::to_string)
        }),
        _ => None,
    }
}

fn enum_text<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max_chars).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol::v1::schema::{
        ContentChunk, SessionId, TextContent, ToolCall, ToolCallStatus, ToolCallUpdate,
        ToolCallUpdateFields, ToolKind,
    };

    #[test]
    fn agent_message_chunk_maps_to_delta_and_keeps_original_text() {
        let notification = SessionNotification::new(
            SessionId::new("ses_1"),
            SessionUpdate::AgentMessageChunk(ContentChunk::new(ContentBlock::Text(
                TextContent::new("Merhaba **dünya**"),
            ))),
        );
        let mapped = map_session_notification(notification).unwrap();
        assert_eq!(mapped.remote_session_id, "ses_1");
        assert_eq!(
            mapped.update,
            AgentUpdate::MessageDelta {
                text: "Merhaba **dünya**".to_string()
            }
        );
    }

    #[test]
    fn user_chunk_is_not_echoed_as_agent_text() {
        let notification = SessionNotification::new(
            SessionId::new("ses_1"),
            SessionUpdate::UserMessageChunk(ContentChunk::new(ContentBlock::Text(
                TextContent::new("kullanıcı"),
            ))),
        );
        assert!(map_session_notification(notification).is_none());
    }

    #[test]
    fn tool_call_and_update_are_separate_updates() {
        let call = ToolCall::new("call_1", "Dosya oku")
            .kind(ToolKind::Read)
            .status(ToolCallStatus::InProgress);
        let mapped = map_session_update(SessionUpdate::ToolCall(call)).unwrap();
        assert_eq!(
            mapped,
            AgentUpdate::ToolCall {
                tool_call_id: "call_1".to_string(),
                title: "Dosya oku".to_string(),
                tool_kind: "read".to_string(),
                status: "in_progress".to_string(),
            }
        );
        let update = ToolCallUpdate::new(
            "call_1",
            ToolCallUpdateFields::new()
                .title("Dosya okundu")
                .status(ToolCallStatus::Completed),
        );
        let mapped = map_session_update(SessionUpdate::ToolCallUpdate(update)).unwrap();
        match mapped {
            AgentUpdate::ToolUpdate {
                tool_call_id,
                title,
                status,
                ..
            } => {
                assert_eq!(tool_call_id, "call_1");
                assert_eq!(title.as_deref(), Some("Dosya okundu"));
                assert_eq!(status.as_deref(), Some("completed"));
            }
            other => panic!("beklenmeyen: {other:?}"),
        }
    }
}
