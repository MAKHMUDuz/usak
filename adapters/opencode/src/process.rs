//! ACP alt sürecinin oluşturulması (SDK `AcpAgent` + süreç grubu yönetimi).

use agent_client_protocol::{AcpAgent, AcpAgentConfig, LineDirection};
use usak_agent_api::AgentApiError;

use crate::config::OpenCodeConfig;
use crate::discovery::OpenCodeBinary;

/// OpenCode'yu shell kullanmadan, ayrı argümanlarla başlatacak ACP ajanı üretir.
///
/// stderr satırları yalnızca debug seviyesinde ve kısaltılarak loglanır;
/// stdin/stdout ACP protokolüne aittir ve asla loglanmaz.
pub fn build_acp_agent(binary: &OpenCodeBinary, config: &OpenCodeConfig) -> AcpAgent {
    let mut acp_config = AcpAgentConfig::new(&binary.path);
    if config.print_logs {
        acp_config = acp_config.arg("--print-logs");
    }
    acp_config = acp_config.arg("acp");

    AcpAgent::new(acp_config).with_debug(move |line: &str, direction: LineDirection| {
        if matches!(direction, LineDirection::Stderr) {
            let mut preview: String = line.chars().take(600).collect();
            if line.chars().count() > 600 {
                preview.push('…');
            }
            tracing::debug!(target: "opencode_stderr", "{preview}");
        }
    })
}

pub fn process_error(message: impl Into<String>) -> AgentApiError {
    AgentApiError::Process(message.into())
}
