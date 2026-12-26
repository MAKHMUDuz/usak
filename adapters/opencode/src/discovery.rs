//! OpenCode ikili keşfi, sürüm ve kimlik doğrulama durumu.

use std::ffi::OsStr;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use usak_agent_api::{AgentApiError, AuthState};

use crate::config::OPENCODE_AUTH_HINT;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenCodeBinary {
    pub path: PathBuf,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryReport {
    pub binary: Option<OpenCodeBinary>,
    pub auth_state: AuthState,
    pub auth_guidance: Option<String>,
    pub last_error: Option<String>,
}

/// PATH veya açık override üzerinden OpenCode ikilisini bulur ve sürümünü doğrular.
pub fn discover_binary(override_path: Option<&Path>) -> Result<OpenCodeBinary, AgentApiError> {
    let candidate = match override_path {
        Some(path) => resolve_candidate(path)?,
        None => find_in_path("opencode").ok_or_else(|| {
            AgentApiError::BinaryNotFound(
                "opencode PATH üzerinde bulunamadı; USAK_OPENCODE_PATH ile yol belirtin"
                    .to_string(),
            )
        })?,
    };
    validate_executable(&candidate)?;
    let version = probe_version(&candidate)?;
    Ok(OpenCodeBinary {
        path: candidate,
        version,
    })
}

/// Keşif yapıp kimlik doğrulama durumunu da (sırları okumadan) raporlar.
pub fn discover_report(override_path: Option<&Path>) -> DiscoveryReport {
    match discover_binary(override_path) {
        Ok(binary) => {
            let auth_state = probe_auth(&binary.path);
            let auth_guidance = match auth_state {
                AuthState::Authenticated => None,
                _ => Some(OPENCODE_AUTH_HINT.to_string()),
            };
            DiscoveryReport {
                binary: Some(binary),
                auth_state,
                auth_guidance,
                last_error: None,
            }
        }
        Err(error) => DiscoveryReport {
            binary: None,
            auth_state: AuthState::Unknown,
            auth_guidance: Some(OPENCODE_AUTH_HINT.to_string()),
            last_error: Some(error.to_string()),
        },
    }
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn resolve_candidate(path: &Path) -> Result<PathBuf, AgentApiError> {
    if path.components().count() == 1 {
        return find_in_path(&path.to_string_lossy()).ok_or_else(|| {
            AgentApiError::BinaryNotFound(format!("{} PATH üzerinde bulunamadı", path.display()))
        });
    }
    if !path.is_absolute() {
        return Err(AgentApiError::BinaryNotFound(format!(
            "OpenCode yolu mutlak olmalı: {}",
            path.display()
        )));
    }
    Ok(path.to_path_buf())
}

fn validate_executable(path: &Path) -> Result<(), AgentApiError> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        AgentApiError::BinaryNotFound(format!("{} erişilemiyor: {error}", path.display()))
    })?;
    if !metadata.is_file() {
        return Err(AgentApiError::BinaryNotFound(format!(
            "{} bir dosya değil",
            path.display()
        )));
    }
    if metadata.permissions().mode() & 0o111 == 0 {
        return Err(AgentApiError::BinaryNotFound(format!(
            "{} çalıştırılabilir değil",
            path.display()
        )));
    }
    Ok(())
}

/// Kısa ömürlü bir komutu sınırlı sürede çalıştırır (çıktı boyutu da sınırlıdır).
fn run_short(
    program: &Path,
    args: &[&str],
    timeout: Duration,
) -> Result<(bool, String), std::io::Error> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait()? {
            Some(status) => {
                let mut stdout = String::new();
                if let Some(mut pipe) = child.stdout.take() {
                    let mut buffer = Vec::new();
                    let _ = pipe.by_ref().take(64 * 1024).read_to_end(&mut buffer);
                    stdout = String::from_utf8_lossy(&buffer).to_string();
                }
                return Ok((status.success(), stdout));
            }
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "komut zaman aşımına uğradı",
                ));
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn probe_version(path: &Path) -> Result<String, AgentApiError> {
    let (success, stdout) =
        run_short(path, &["--version"], Duration::from_secs(4)).map_err(|error| {
            AgentApiError::Process(format!("opencode --version çalıştırılamadı: {error}"))
        })?;
    if !success {
        return Err(AgentApiError::Process(
            "opencode --version başarısız oldu".to_string(),
        ));
    }
    let line = stdout.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        return Err(AgentApiError::Process(
            "opencode --version çıktısı boş".to_string(),
        ));
    }
    let version = line
        .strip_prefix("opencode ")
        .unwrap_or(line)
        .trim()
        .to_string();
    Ok(version)
}

/// `opencode auth list` çıktısını yalnızca durum için inceler; hesap/sır bilgisi saklanmaz.
fn probe_auth(path: &Path) -> AuthState {
    let Ok((success, stdout)) = run_short(path, &["auth", "list"], Duration::from_secs(3)) else {
        return AuthState::Unknown;
    };
    if !success {
        return AuthState::Unknown;
    }
    let lower = stdout.to_ascii_lowercase();
    if stdout.trim().is_empty() {
        return AuthState::Unknown;
    }
    if ["stored", "configured", "logged in", "authenticated"]
        .iter()
        .any(|needle| lower.contains(needle))
    {
        AuthState::Authenticated
    } else {
        AuthState::Unknown
    }
}

#[allow(dead_code)]
fn _assert_os_str(_: &OsStr) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_override_returns_binary_not_found() {
        let error = discover_binary(Some(Path::new("/definitely/not/here/opencode"))).unwrap_err();
        assert!(matches!(error, AgentApiError::BinaryNotFound(_)));
    }

    #[test]
    fn relative_override_with_slash_is_rejected() {
        // Tek bileşenli ad PATH'te aranır; göreli yol içeren override reddedilir.
        let nested = discover_binary(Some(Path::new("./bin/opencode"))).unwrap_err();
        assert!(matches!(nested, AgentApiError::BinaryNotFound(_)));
    }

    #[test]
    fn non_executable_override_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("opencode");
        std::fs::write(&file, b"#!/bin/sh\n").unwrap();
        let error = discover_binary(Some(&file)).unwrap_err();
        assert!(matches!(error, AgentApiError::BinaryNotFound(_)));
    }

    #[test]
    fn validates_workspace_rules() {
        let dir = tempfile::tempdir().unwrap();
        assert!(crate::config::validate_workspace(dir.path()).is_ok());
        assert!(crate::config::validate_workspace(Path::new("relative")).is_err());
        let file = dir.path().join("file.txt");
        std::fs::write(&file, b"x").unwrap();
        assert!(crate::config::validate_workspace(&file).is_err());
        assert!(crate::config::validate_workspace(&dir.path().join("missing")).is_err());
    }
}
