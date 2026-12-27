use super::*;

impl DaemonState {
    pub(super) async fn request_permission(
        self: &Arc<Self>,
        info: PermissionRequestInfo,
    ) -> PermissionDecision {
        let request_id = format!("perm_{}", uuid::Uuid::new_v4().simple());
        let (tx, rx) = oneshot::channel();
        let option_ids = info
            .options
            .iter()
            .map(|option| option.option_id.clone())
            .collect();
        self.pending_permissions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(
                request_id.clone(),
                PendingPermission {
                    sender: tx,
                    option_ids,
                },
            );
        let local = self
            .remote_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&info.session_id)
            .cloned();
        let conversation = local.as_ref().and_then(|local| {
            self.sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .get(local)
                .map(|runtime| runtime.summary.conversation_id.clone())
        });
        self.publish_event(
            EventPayload::PermissionRequested {
                request: PermissionRequestPayload {
                    request_id: request_id.clone(),
                    title: info.title.clone(),
                    tool_call_id: info.tool_call_id.clone(),
                    options: info
                        .options
                        .iter()
                        .map(|option| PermissionOptionPayload {
                            option_id: option.option_id.clone(),
                            name: option.name.clone(),
                            kind: option.kind.clone(),
                        })
                        .collect(),
                },
            },
            conversation,
            local,
            Some(request_id.clone()),
        );
        let decision = match tokio::time::timeout(Duration::from_secs(300), rx).await {
            Ok(Ok(decision)) => decision,
            _ => {
                self.pending_permissions
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .remove(&request_id);
                PermissionDecision::Cancelled
            }
        };
        let selected = match &decision {
            PermissionDecision::Selected { option_id } => Some(option_id.clone()),
            PermissionDecision::Cancelled => None,
        };
        self.publish_event(
            EventPayload::PermissionResolved {
                request_id,
                option_id: selected,
            },
            None,
            None,
            None,
        );
        decision
    }

    pub fn permission_respond(
        &self,
        request_id: &str,
        option_id: Option<String>,
    ) -> Result<AckPayload, IpcError> {
        let pending = {
            let mut pending = self
                .pending_permissions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let entry = pending.get(request_id).ok_or_else(|| {
                IpcError::not_found(
                    "İzin isteği bulunamadı veya eski bir isteğe yanıt veriliyor.".to_string(),
                )
            })?;
            if let Some(option_id) = option_id.as_deref() {
                if !entry.option_ids.iter().any(|allowed| allowed == option_id) {
                    return Err(IpcError::invalid_request(
                        "Bu izin isteği için geçersiz seçenek.".to_string(),
                    ));
                }
            }
            pending.remove(request_id).ok_or_else(|| {
                IpcError::not_found("İzin isteği artık beklemede değil.".to_string())
            })?
        };
        let decision = match option_id {
            Some(option_id) => PermissionDecision::Selected { option_id },
            None => PermissionDecision::Cancelled,
        };
        if pending.sender.send(decision).is_err() {
            return Err(IpcError::conflict(
                "İzin isteği zaten sonlanmış.".to_string(),
            ));
        }
        Ok(AckPayload {
            ok: true,
            message: "İzin kararı iletildi.".to_string(),
        })
    }

    pub(super) fn cancel_pending_permissions(&self) {
        let mut pending = self
            .pending_permissions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for (_, pending) in pending.drain() {
            let _ = pending.sender.send(PermissionDecision::Cancelled);
        }
    }
}
