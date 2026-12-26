//! Yerel STT sağlayıcı katmanı.
//!
//! İlk sağlayıcı `WhisperServerStt`: kullanıcı alanında bulunan whisper.cpp
//! `whisper-server` ikilisini yerel HTTP (127.0.0.1) üzerinden kullanır.
//! Model/ikili yolları `USAK_WHISPER_SERVER`, `USAK_WHISPER_MODEL` veya
//! bilinen kullanıcı dizinleriyle bulunur. İngilizce/başka dil davranışı
//! varsayılmaz; dil `tr` olarak ayarlanır.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tracing::{debug, warn};

pub const DEFAULT_LANGUAGE: &str = "tr";

#[derive(Debug, thiserror::Error)]
pub enum SttError {
    #[error("STT çalışma zamanı bulunamadı: {0}")]
    RuntimeNotFound(String),
    #[error("STT süreci başlatılamadı: {0}")]
    Spawn(String),
    #[error("STT süreci hazır olmadı: {0}")]
    NotReady(String),
    #[error("STT HTTP hatası: {0}")]
    Http(String),
    #[error("STT yanıtı geçersiz: {0}")]
    InvalidResponse(String),
    #[error("STT zaman aşımına uğradı")]
    Timeout,
    #[error("STT sağlayıcı kullanılamıyor: {0}")]
    Unavailable(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptResult {
    pub text: String,
    pub language: Option<String>,
    pub elapsed_ms: u64,
}

/// STT sağlayıcı sözleşmesi. Streaming yeteneği olmayan sağlayıcı bunu
/// `supports_streaming() == false` ile dürüstçe bildirir.
#[async_trait]
pub trait SttProvider: Send + Sync {
    fn name(&self) -> &'static str;

    /// Sağlayıcıyı/modeli kullanıma hazırlar (gerekirse süreci başlatır).
    async fn initialize(&self) -> Result<(), SttError>;

    /// 16-bit PCM WAV verisini metne çevirir.
    async fn transcribe(&self, wav_bytes: &[u8]) -> Result<TranscriptResult, SttError>;

    async fn health_check(&self) -> bool;

    /// Modeli/süreci boşaltır; sonraki çağrıda yeniden başlatılabilir.
    async fn unload(&self) -> Result<(), SttError>;

    fn supports_streaming(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SttRuntimePaths {
    pub server_binary: PathBuf,
    pub model_path: PathBuf,
}

/// Kullanıcı ortamından whisper-server + Türkçe model bulur.
pub fn discover_stt_runtime() -> Result<SttRuntimePaths, SttError> {
    if let (Some(server), Some(model)) = (
        std::env::var_os("USAK_WHISPER_SERVER"),
        std::env::var_os("USAK_WHISPER_MODEL"),
    ) {
        let server_binary = PathBuf::from(server);
        let model_path = PathBuf::from(model);
        validate_paths(&server_binary, &model_path)?;
        return Ok(SttRuntimePaths {
            server_binary,
            model_path,
        });
    }

    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut server_candidates = vec![
        PathBuf::from("whisper-server"),
        PathBuf::from("/usr/bin/whisper-server"),
    ];
    let mut model_candidates = Vec::new();
    if let Some(home) = home.as_ref() {
        server_candidates.push(home.join(".local/share/usak/models/stt/whisper-server"));
        // Bu makinede kullanıcı alanında kurulu Dikte whisper.cpp paketi varsa
        // onun read-only çalıştırılabilirini kullan (sistem paketi kurulmaz).
        if let Ok(entries) = std::fs::read_dir(home.join(".local/share/dikte/bin/whisper")) {
            for entry in entries.flatten() {
                let version_dir = entry.path();
                if let Ok(bins) = std::fs::read_dir(&version_dir) {
                    for bin in bins.flatten() {
                        let candidate = bin.path().join("whisper-server");
                        if candidate.is_file() {
                            server_candidates.push(candidate);
                        }
                    }
                }
            }
        }
        model_candidates.push(home.join(".local/share/usak/models/stt/ggml-large-v3-q5_0.bin"));
        model_candidates.push(home.join(".local/share/usak/models/stt/ggml-small.bin"));
        if let Ok(entries) = std::fs::read_dir(home.join(".local/share/dikte/models/whisper")) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("bin") {
                    model_candidates.push(path);
                }
            }
        }
    }

    let server_binary = server_candidates
        .into_iter()
        .find(|candidate| {
            candidate.is_file()
                || (candidate.components().count() == 1
                    && find_in_path(&candidate.to_string_lossy()).is_some())
        })
        .and_then(|candidate| {
            if candidate.components().count() == 1 {
                find_in_path(&candidate.to_string_lossy())
            } else {
                Some(candidate)
            }
        })
        .ok_or_else(|| {
            SttError::RuntimeNotFound(
                "whisper-server bulunamadı; USAK_WHISPER_SERVER veya ~/.local/share/usak/models/stt/whisper-server gerekli".to_string(),
            )
        })?;
    let model_path = model_candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            SttError::RuntimeNotFound(
                "Türkçe whisper modeli bulunamadı; USAK_WHISPER_MODEL veya ~/.local/share/usak/models/stt/ggml-small.bin gerekli".to_string(),
            )
        })?;
    validate_paths(&server_binary, &model_path)?;
    Ok(SttRuntimePaths {
        server_binary,
        model_path,
    })
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn validate_paths(server: &Path, model: &Path) -> Result<(), SttError> {
    if !server.is_file() {
        return Err(SttError::RuntimeNotFound(format!(
            "whisper-server yok: {}",
            server.display()
        )));
    }
    if !model.is_file() {
        return Err(SttError::RuntimeNotFound(format!(
            "STT modeli yok: {}",
            model.display()
        )));
    }
    Ok(())
}

struct ServerProcess {
    child: Child,
    port: u16,
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}

pub struct WhisperServerStt {
    paths: SttRuntimePaths,
    language: String,
    threads: u32,
    process: Mutex<Option<ServerProcess>>,
    agent: ureq::Agent,
}

impl WhisperServerStt {
    pub fn new(paths: SttRuntimePaths) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(2))
            .timeout(Duration::from_secs(180))
            .build();
        Self {
            paths,
            language: std::env::var("USAK_STT_LANGUAGE")
                .unwrap_or_else(|_| DEFAULT_LANGUAGE.to_string()),
            threads: 4,
            process: Mutex::new(None),
            agent,
        }
    }

    pub fn from_env() -> Result<Self, SttError> {
        Ok(Self::new(discover_stt_runtime()?))
    }

    async fn ensure_started(&self) -> Result<u16, SttError> {
        let mut guard = self.process.lock().await;
        if let Some(process) = guard.as_mut() {
            match process.child.try_wait() {
                Ok(None) => return Ok(process.port),
                Ok(Some(status)) => {
                    warn!(%status, "whisper-server daha önce sonlandı; yeniden başlatılıyor");
                    *guard = None;
                }
                Err(error) => {
                    warn!(error = %error, "whisper-server durumu okunamadı");
                    *guard = None;
                }
            }
        }
        let port = free_local_port()?;
        let mut command = Command::new(&self.paths.server_binary);
        command
            .arg("--model")
            .arg(&self.paths.model_path)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("--language")
            .arg(&self.language)
            .arg("--threads")
            .arg(self.threads.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|error| {
            SttError::Spawn(format!(
                "{} başlatılamadı: {error}",
                self.paths.server_binary.display()
            ))
        })?;
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    debug!(target: "whisper_stderr", "{}", line.chars().take(400).collect::<String>());
                }
            });
        }
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                return Err(SttError::NotReady(format!(
                    "whisper-server erken kapandı: {status}"
                )));
            }
            if tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .is_ok()
            {
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.start_kill();
                return Err(SttError::Timeout);
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        debug!(port, model = %self.paths.model_path.display(), "whisper-server hazır");
        *guard = Some(ServerProcess { child, port });
        Ok(port)
    }
}

#[async_trait]
impl SttProvider for WhisperServerStt {
    fn name(&self) -> &'static str {
        "whisper.cpp-server"
    }

    async fn initialize(&self) -> Result<(), SttError> {
        let _ = self.ensure_started().await?;
        Ok(())
    }

    async fn transcribe(&self, wav_bytes: &[u8]) -> Result<TranscriptResult, SttError> {
        let started = Instant::now();
        if wav_bytes.is_empty() {
            return Err(SttError::InvalidResponse("boş ses verisi".to_string()));
        }
        let port = self.ensure_started().await?;
        let url = format!("http://127.0.0.1:{port}/inference");
        let body = build_multipart_body(wav_bytes, &self.language);
        let content_type = format!("multipart/form-data; boundary={}", MULTIPART_BOUNDARY);
        let agent = self.agent.clone();
        let text = tokio::task::spawn_blocking(move || -> Result<String, SttError> {
            let response = agent
                .post(&url)
                .set("Content-Type", &content_type)
                .send_bytes(&body)
                .map_err(|error| match error {
                    ureq::Error::Status(code, response) => {
                        let text = response.into_string().unwrap_or_default();
                        SttError::Http(format!(
                            "HTTP {code}: {}",
                            text.chars().take(300).collect::<String>()
                        ))
                    }
                    ureq::Error::Transport(transport) => SttError::Http(transport.to_string()),
                })?;
            response
                .into_string()
                .map_err(|error| SttError::Http(error.to_string()))
        })
        .await
        .map_err(|error| SttError::Http(format!("STT görevi başarısız: {error}")))??;
        let parsed: serde_json::Value = serde_json::from_str(&text).map_err(|error| {
            SttError::InvalidResponse(format!(
                "{error}: {}",
                text.chars().take(200).collect::<String>()
            ))
        })?;
        let transcript = parsed
            .get("text")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let language = parsed
            .get("language")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        Ok(TranscriptResult {
            text: transcript,
            language,
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }

    async fn health_check(&self) -> bool {
        let mut guard = self.process.lock().await;
        match guard.as_mut() {
            Some(process) => matches!(process.child.try_wait(), Ok(None)),
            None => self.paths.server_binary.is_file() && self.paths.model_path.is_file(),
        }
    }

    async fn unload(&self) -> Result<(), SttError> {
        let mut guard = self.process.lock().await;
        if let Some(mut process) = guard.take() {
            let _ = process.child.start_kill();
            let _ = process.child.wait().await;
        }
        Ok(())
    }

    fn supports_streaming(&self) -> bool {
        // Whisper-server toplu (utterance sonu) transkripsiyon yapar; kısmi
        // transkript yakalama sırasında büyüyen tampon üzerinden ayrıca çağrılır.
        false
    }
}

const MULTIPART_BOUNDARY: &str = "----usak-stt-boundary-7f3a";

fn build_multipart_body(wav_bytes: &[u8], language: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav_bytes.len() + 512);
    body.extend_from_slice(format!("--{MULTIPART_BOUNDARY}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n",
    );
    body.extend_from_slice(wav_bytes);
    body.extend_from_slice(b"\r\n");
    append_form_field(&mut body, "response_format", "json");
    append_form_field(&mut body, "language", language);
    append_form_field(&mut body, "temperature", "0.0");
    body.extend_from_slice(format!("--{MULTIPART_BOUNDARY}--\r\n").as_bytes());
    body
}

fn append_form_field(body: &mut Vec<u8>, name: &str, value: &str) {
    body.extend_from_slice(format!("--{MULTIPART_BOUNDARY}\r\n").as_bytes());
    body.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(value.as_bytes());
    body.extend_from_slice(b"\r\n");
}

fn free_local_port() -> Result<u16, SttError> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")
        .map_err(|error| SttError::Spawn(format!("boş port bulunamadı: {error}")))?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|error| SttError::Spawn(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_contains_wav_and_language_fields() {
        let body = build_multipart_body(b"RIFF-data", "tr");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"file\""));
        assert!(text.contains("RIFF-data"));
        assert!(text.contains("name=\"language\"\r\n\r\ntr"));
        assert!(text.contains("name=\"response_format\"\r\n\r\njson"));
    }
}
