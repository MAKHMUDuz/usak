//! Gerçek `opencode acp` süreciyle entegrasyon testleri.
//!
//! Bu testler mock değildir; kurulu OpenCode ikilisini başlatır, gerçek ACP
//! v1 initialize/session/new/session/prompt akışını ve model yanıtını kullanır.
//! İzin istekleri güvenlik gereği otomatik onaylanmaz (reddedilir).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::Mutex;
use usak_adapter_opencode::{OpenCodeAdapter, OpenCodeConfig};
use usak_agent_api::{
    AgentAdapter, AgentApiError, AgentEventEnvelope, AgentEventSink, AgentUpdate, AuthState,
    PermissionDecision, PermissionGateway, PermissionRequestInfo,
};
use usak_domain::AgentConnectionState;

#[derive(Default)]
struct CaptureSink {
    events: Mutex<Vec<AgentEventEnvelope>>,
    states: Mutex<Vec<(AgentConnectionState, Option<String>)>>,
}

#[async_trait]
impl AgentEventSink for CaptureSink {
    async fn emit(&self, event: AgentEventEnvelope) {
        self.events.lock().await.push(event);
    }

    async fn connection_state_changed(&self, state: AgentConnectionState, detail: Option<String>) {
        self.states.lock().await.push((state, detail));
    }
}

#[derive(Default)]
struct DenyPermissions {
    requests: Mutex<Vec<PermissionRequestInfo>>,
}

#[async_trait]
impl PermissionGateway for DenyPermissions {
    async fn request(&self, request: PermissionRequestInfo) -> PermissionDecision {
        self.requests.lock().await.push(request);
        PermissionDecision::Cancelled
    }
}

async fn wait_for_events(sink: &CaptureSink, timeout: Duration) -> Vec<AgentEventEnvelope> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let events = sink.events.lock().await.clone();
        if events
            .iter()
            .any(|event| matches!(event.update, AgentUpdate::MessageDelta { .. }))
            || tokio::time::Instant::now() >= deadline
        {
            return events;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_opencode_acp_initialize_session_prompt_and_shutdown() {
    let config = OpenCodeConfig::default();
    let adapter = OpenCodeAdapter::new(config.clone());
    let descriptor = adapter.describe().await;
    assert!(
        descriptor.available,
        "OpenCode ikilisi bulunamadı: {descriptor:?}"
    );
    assert_eq!(
        descriptor.auth_state,
        AuthState::Authenticated,
        "OpenCode auth gerekli"
    );
    assert!(descriptor.version.as_deref().unwrap_or("").contains("2."));

    let sink = Arc::new(CaptureSink::default());
    let permissions = Arc::new(DenyPermissions::default());
    let connection = adapter
        .connect(sink.clone(), permissions.clone())
        .await
        .expect("gerçek OpenCode ACP bağlantısı kurulmalı");
    assert!(connection.capabilities().streaming);
    assert!(connection.capabilities().session_resume);
    assert_eq!(connection.state(), AgentConnectionState::Ready);

    let workspace = tempfile::tempdir().unwrap();
    let created = connection
        .create_session(workspace.path())
        .await
        .expect("session/new başarılı olmalı");
    assert!(!created.remote_session_id.is_empty());
    assert!(created.config_options.get("config_options").is_some());

    let prompt_result = tokio::time::timeout(
        Duration::from_secs(120),
        connection.send_prompt(
            &created.remote_session_id,
            "Sadece 'merhaba' yaz. Başka açıklama yapma, araç kullanma.".to_string(),
        ),
    )
    .await
    .expect("prompt zaman aşımı");
    let outcome = prompt_result.expect("prompt tamamlanmalı");
    assert!(
        outcome.stop_reason == "end_turn" || outcome.stop_reason == "max_tokens",
        "beklenmeyen stop_reason: {}",
        outcome.stop_reason
    );
    assert!(
        permissions.requests.lock().await.is_empty(),
        "basit selamlaşma izin istememeli"
    );

    let events = wait_for_events(&sink, Duration::from_secs(3)).await;
    let mut text = String::new();
    for event in &events {
        assert_eq!(event.remote_session_id, created.remote_session_id);
        if let AgentUpdate::MessageDelta { text: delta } = &event.update {
            text.push_str(delta);
        }
    }
    assert!(!events.is_empty(), "streaming session/update olayı gelmeli");
    assert!(!text.trim().is_empty(), "ajan yanıtı boş olmamalı");

    connection
        .cancel(&created.remote_session_id)
        .await
        .expect("session/cancel gönderilebilmeli");
    connection.shutdown().await.expect("temiz kapanış");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let states = sink.states.lock().await.clone();
    assert!(
        states.iter().any(|(state, _)| matches!(
            state,
            AgentConnectionState::Closed | AgentConnectionState::Failed
        )),
        "süreç kapanış durumu bildirilmeli: {states:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_opencode_rejects_second_prompt_while_first_is_active() {
    let adapter = OpenCodeAdapter::new(OpenCodeConfig::default());
    let sink = Arc::new(CaptureSink::default());
    let permissions = Arc::new(DenyPermissions::default());
    let connection = adapter.connect(sink, permissions).await.expect("bağlantı");
    let workspace = tempfile::tempdir().unwrap();
    let created = connection
        .create_session(workspace.path())
        .await
        .expect("oturum");
    let connection_clone = Arc::clone(&connection);
    let session_id = created.remote_session_id.clone();
    let first = tokio::spawn(async move {
        connection_clone
            .send_prompt(
                &session_id,
                "Yavaş cevap ver: iki kısa cümleyle açıkla; 1'den 5'e kadar say.".to_string(),
            )
            .await
    });
    tokio::time::sleep(Duration::from_millis(150)).await;
    let second = connection
        .send_prompt(&created.remote_session_id, "ikinci".to_string())
        .await;
    let first_result = tokio::time::timeout(Duration::from_secs(120), first)
        .await
        .expect("ilk prompt zaman aşımı")
        .expect("join");
    let _ = connection.shutdown().await;
    match second {
        Err(AgentApiError::PromptInFlight) => {}
        Err(other) => panic!("ikinci prompt PromptInFlight olmalıydı: {other}"),
        Ok(_) => {
            // İlk prompt 150 ms'den önce bittiyse yarış nedeniyle ikinci kabul edilebilir.
            assert!(first_result.is_ok());
        }
    }
}
