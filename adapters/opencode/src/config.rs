//! OpenCode yapılandırması ve çalışma klasörü doğrulaması.

use std::path::{Path, PathBuf};
use std::time::Duration;

use usak_agent_api::AgentApiError;

pub const OPENCODE_AUTH_HINT: &str = "opencode auth login";

#[derive(Debug, Clone)]
pub struct OpenCodeConfig {
    /// Açıkça verilen OpenCode ikili yolu; yoksa PATH aranır.
    pub binary_override: Option<PathBuf>,
    /// `--print-logs` ile OpenCode'nun stderr günlüklerini açar.
    pub print_logs: bool,
    pub connect_timeout: Duration,
    pub prompt_timeout: Duration,
}

impl Default for OpenCodeConfig {
    fn default() -> Self {
        let binary_override = std::env::var_os("USAK_OPENCODE_PATH")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let print_logs = std::env::var("USAK_OPENCODE_PRINT_LOGS")
            .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        Self {
            binary_override,
            print_logs,
            connect_timeout: Duration::from_secs(20),
            prompt_timeout: Duration::from_secs(600),
        }
    }
}

/// Kullanıcının seçtiği çalışma klasörünü ACP için doğrular.
///
/// Yol mutlak olmalı, var olan bir dizin olmalı, okunabilir olmalı ve UTF-8
/// olarak ifade edilebilmelidir (ACP `cwd` alanı JSON string'dir).
pub fn validate_workspace(path: &Path) -> Result<PathBuf, AgentApiError> {
    if path.as_os_str().is_empty() {
        return Err(AgentApiError::InvalidWorkspace(
            "çalışma klasörü boş olamaz".to_string(),
        ));
    }
    if !path.is_absolute() {
        return Err(AgentApiError::InvalidWorkspace(format!(
            "çalışma klasörü mutlak olmalı: {}",
            path.display()
        )));
    }
    if path.to_str().is_none() {
        return Err(AgentApiError::InvalidWorkspace(
            "çalışma klasörü geçerli UTF-8 değil".to_string(),
        ));
    }
    let metadata = std::fs::metadata(path).map_err(|error| {
        AgentApiError::InvalidWorkspace(format!("{} erişilemiyor: {error}", path.display()))
    })?;
    if !metadata.is_dir() {
        return Err(AgentApiError::InvalidWorkspace(format!(
            "{} bir dizin değil",
            path.display()
        )));
    }
    std::fs::read_dir(path).map_err(|error| {
        AgentApiError::InvalidWorkspace(format!("{} okunamıyor (izin?): {error}", path.display()))
    })?;
    std::fs::canonicalize(path).map_err(|error| {
        AgentApiError::InvalidWorkspace(format!(
            "{} canonicalize edilemedi: {error}",
            path.display()
        ))
    })
}
