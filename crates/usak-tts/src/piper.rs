//! Piper (piper1-gpl / piper-tts) ile yerel Türkçe TTS.
//!
//! Çalışma zamanı Python paketi ve Türkçe ses modeli kullanıcı alanında
//! (`~/.local/share/usak/...`) tutulur. Her cümle ayrı süreçte sentezlenir;
//! böylece uzun yanıtların tamamı bellekte tutulmaz.
//!
//! Lisans notu: piper1-gpl GPL-3.0-or-later; `tr_TR-dfki-medium` ses modeli
//! CC BY-NC-SA 4.0 (ticari kullanım için uygun değildir). Ayrıntılar
//! docs/VOICE_ARCHITECTURE.md içindedir.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::{SynthesizedAudio, TtsError, TtsProvider};

#[derive(Debug, Clone)]
pub struct PiperTts {
    python: PathBuf,
    python_path: PathBuf,
    model_path: PathBuf,
    sample_rate: u32,
    length_scale: f32,
    noise_scale: f32,
    noise_w_scale: f32,
    timeout: Duration,
}

/// Ortam değişkeninden sınırlı aralıkta prosodi değeri okur.
///
/// Geçersiz veya aralık dışı değerler sessizce varsayılana düşer; böylece
/// yanlış bir ortam değişkeni TTS'i tamamen bozmaz.
fn env_f32(name: &str, default: f32, min: f32, max: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite() && *value >= min && *value <= max)
        .unwrap_or(default)
}

/// Kullanıcı alanındaki Piper Python paketi ve Türkçe modeli bulur.
pub fn discover_piper() -> Result<PiperTts, TtsError> {
    let python = std::env::var_os("USAK_PIPER_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("python3"));
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| TtsError::RuntimeNotFound("HOME tanımlı değil".to_string()))?;
    let python_path = std::env::var_os("USAK_PIPER_PYTHONPATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share/usak/tts-pydeps"));
    let model_path = std::env::var_os("USAK_PIPER_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share/usak/models/tts/piper/tr_TR-dfki-medium.onnx"));
    if !python_path.join("piper_tts").is_dir() {
        return Err(TtsError::RuntimeNotFound(format!(
            "piper_tts Python paketi yok: {} (USAK_PIPER_PYTHONPATH)",
            python_path.display()
        )));
    }
    if !model_path.is_file() {
        return Err(TtsError::RuntimeNotFound(format!(
            "Piper Türkçe ses modeli yok: {} (USAK_PIPER_MODEL)",
            model_path.display()
        )));
    }
    let sample_rate = read_sample_rate(&model_path).unwrap_or(22_050);
    // Modelin kendi config'i (0.5 / 0.333) düz ve robotik bir ton veriyor;
    // Piper'ın standart aralığına yakın daha canlı varsayılanlar kullanılır.
    // Kullanıcı isterse ortam değişkenleriyle değiştirebilir.
    let length_scale = env_f32("USAK_PIPER_LENGTH_SCALE", 1.0, 0.5, 2.0);
    let noise_scale = env_f32("USAK_PIPER_NOISE_SCALE", 0.667, 0.0, 1.5);
    let noise_w_scale = env_f32("USAK_PIPER_NOISE_W_SCALE", 0.8, 0.0, 1.5);
    Ok(PiperTts {
        python,
        python_path,
        model_path,
        sample_rate,
        length_scale,
        noise_scale,
        noise_w_scale,
        timeout: Duration::from_secs(90),
    })
}

fn read_sample_rate(model_path: &Path) -> Option<u32> {
    let config_path = PathBuf::from(format!("{}.json", model_path.display()));
    let text = std::fs::read_to_string(config_path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value
        .get("audio")?
        .get("sample_rate")?
        .as_u64()
        .and_then(|rate| u32::try_from(rate).ok())
}

impl PiperTts {
    pub fn model_path(&self) -> &Path {
        &self.model_path
    }

    pub fn python_path(&self) -> &Path {
        &self.python_path
    }
}

#[async_trait]
impl TtsProvider for PiperTts {
    fn name(&self) -> &'static str {
        "piper-tts"
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    async fn synthesize(&self, text: &str) -> Result<SynthesizedAudio, TtsError> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(SynthesizedAudio {
                sample_rate: self.sample_rate,
                samples: Vec::new(),
            });
        }
        if text.chars().count() > 2000 {
            return Err(TtsError::InvalidData(
                "tek TTS parçası 2000 karakteri aşamaz".to_string(),
            ));
        }
        let mut command = Command::new(&self.python);
        command
            .arg("-m")
            .arg("piper_tts")
            .arg("--model")
            .arg(&self.model_path)
            .arg("--output-raw")
            .arg("--length-scale")
            .arg(format!("{:.3}", self.length_scale))
            .arg("--noise-scale")
            .arg(format!("{:.3}", self.noise_scale))
            .arg("--noise-w-scale")
            .arg(format!("{:.3}", self.noise_w_scale))
            .env(
                "PYTHONPATH",
                std::env::join_paths(
                    std::iter::once(self.python_path.clone()).chain(
                        std::env::var_os("PYTHONPATH")
                            .map(|existing| std::env::split_paths(&existing).collect::<Vec<_>>())
                            .unwrap_or_default(),
                    ),
                )
                .map_err(|error| TtsError::Spawn(error.to_string()))?,
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|error| {
            TtsError::Spawn(format!("{} başlatılamadı: {error}", self.python.display()))
        })?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(text.as_bytes())
                .await
                .map_err(|error| TtsError::ProcessFailed(format!("piper stdin: {error}")))?;
            stdin
                .write_all(b"\n")
                .await
                .map_err(|error| TtsError::ProcessFailed(format!("piper stdin: {error}")))?;
            // stdin kapanınca piper sentezi bitirir ve çıkar.
        }
        let output = tokio::time::timeout(self.timeout, child.wait_with_output())
            .await
            .map_err(|_| TtsError::Timeout)?
            .map_err(|error| TtsError::ProcessFailed(error.to_string()))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(TtsError::ProcessFailed(format!(
                "piper çıkış kodu {}: {}",
                output.status,
                stderr.chars().take(500).collect::<String>()
            )));
        }
        if output.stdout.is_empty() {
            return Err(TtsError::ProcessFailed(
                "piper boş ses üretmedi".to_string(),
            ));
        }
        if output.stdout.len() > 32 * 1024 * 1024 {
            return Err(TtsError::InvalidData(
                "piper çıktısı beklenmedik biçimde büyük".to_string(),
            ));
        }
        let samples: Vec<i16> = output
            .stdout
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect();
        Ok(SynthesizedAudio {
            sample_rate: self.sample_rate,
            samples,
        })
    }

    async fn unload(&self) -> Result<(), TtsError> {
        // Her sentez ayrı süreçte çalışır; kalıcı model belleği yoktur.
        Ok(())
    }
}
