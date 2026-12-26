//! ACP `initialize` yanıtından yetenek çıkarımı.

use agent_client_protocol::v1::schema::InitializeResponse;
use serde_json::Value;
use usak_domain::AgentCapabilities;

#[derive(Debug, Clone)]
pub struct MappedCapabilities {
    pub capabilities: AgentCapabilities,
    pub raw_json: String,
    pub protocol_version: u32,
    pub agent_name: String,
    pub agent_version: String,
    pub auth_methods: Vec<String>,
    pub supports_load: bool,
    pub supports_resume: bool,
    pub supports_close: bool,
    pub supports_steering: bool,
}

/// `InitializeResponse` alanlarını olduğu gibi korur ve domain yeteneklerine eşler.
pub fn map_initialize(response: &InitializeResponse) -> MappedCapabilities {
    let value = serde_json::to_value(response).unwrap_or(Value::Null);
    let caps = &response.agent_capabilities;
    let session_caps = &caps.session_capabilities;
    let supports_load = caps.load_session;
    let supports_resume = session_caps.resume.is_some();
    let supports_close = session_caps.close.is_some();
    let supports_steering = value
        .get("_meta")
        .and_then(|meta| meta.get("steering"))
        .and_then(|steering| steering.get("supported"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let auth_methods = response
        .auth_methods
        .iter()
        .map(|method| {
            serde_json::to_value(method)
                .ok()
                .and_then(|v| v.get("id").and_then(Value::as_str).map(str::to_string))
                .unwrap_or_default()
        })
        .filter(|id| !id.is_empty())
        .collect::<Vec<_>>();

    let (agent_name, agent_version) = response
        .agent_info
        .as_ref()
        .map(|info| (info.name.clone(), info.version.clone()))
        .unwrap_or_else(|| ("OpenCode".to_string(), "unknown".to_string()));

    let capabilities = AgentCapabilities {
        // ACP v1 prompt turu `session/update` akışıyla yürür; OpenCode bunu destekler.
        streaming: true,
        // OpenCode araç çağrılarını session/update ile bildirir.
        tool_events: true,
        // OpenCode izinleri session/request_permission ile ister.
        permissions: true,
        // Bu istemci terminal/* yeteneğini ilan etmez; ajan kendi araçlarını kullanır.
        terminal: false,
        session_load: supports_load,
        session_resume: supports_resume,
        steering: supports_steering,
        cancellation: true,
    };

    MappedCapabilities {
        capabilities,
        raw_json: serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string()),
        protocol_version: response.protocol_version.as_u16() as u32,
        agent_name,
        agent_version,
        auth_methods,
        supports_load,
        supports_resume,
        supports_close,
        supports_steering,
    }
}
