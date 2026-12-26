//! OpenCode adaptör hata yardımcıları ve ACP hata eşleme.

use agent_client_protocol::{Error as AcpError, ErrorCode};
use usak_agent_api::AgentApiError;

/// SDK hatasını kullanıcıya gösterilebilir adaptör hatasına çevirir.
pub fn map_acp_error(context: &str, error: AcpError) -> AgentApiError {
    if error.code == ErrorCode::AUTH_REQUIRED {
        return AgentApiError::AuthRequired(format!(
            "{context}: kimlik doğrulama gerekli; terminalde `opencode auth login` çalıştırın"
        ));
    }
    if error.code == ErrorCode::REQUEST_CANCELLED {
        return AgentApiError::Agent(format!("{context}: istek iptal edildi"));
    }
    if error.code == ErrorCode::INVALID_PARAMS {
        return AgentApiError::InvalidWorkspace(format!(
            "{context}: geçersiz parametre: {}",
            error.message
        ));
    }
    AgentApiError::Agent(format!(
        "{context}: {} (kod {})",
        error.message,
        error.code.value()
    ))
}

/// Alt süreç/taşıma hatalarını sınıflandırır.
pub fn map_transport_error(context: &str, error: AcpError) -> AgentApiError {
    let text = error.message;
    if text.to_ascii_lowercase().contains("auth") {
        AgentApiError::AuthRequired(format!(
            "{context}: {text}; terminalde `opencode auth login` çalıştırın"
        ))
    } else {
        AgentApiError::Process(format!("{context}: {text}"))
    }
}
