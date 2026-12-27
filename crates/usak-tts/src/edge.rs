//! Opt-in Microsoft Edge neural TTS sağlayıcısı (`edge-tts`).
//!
//! `edge-tts` Python paketi ve `ffmpeg` ile MP3 çıktısını PCM16'e çevirir.
//! Anahtar gerekmez; metin Microsoft'un çevrimiçi TTS servisine gönderilir.
//! Bu nedenle varsayılan değildir: `USAK_TTS_PROVIDER=edge` ile etkinleştirilir.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use tokio::process::Command;

use crate::{SynthesizedAudio, TtsError, TtsProvider};

const DEFAULT_VOICE: &str = "tr-TR-EmelNeural";
const DEFAULT_RATE: &str = "+0%";
const MAX_PCM_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct EdgeTts {
    python: PathBuf,
    python_path: PathBuf,
    voice: String,
    rate: String,
    timeout: Duration,
}

impl EdgeTts {
    /// Test/özel konfigürasyon için açık kurucu.
    pub fn from_parts(python: PathBuf, python_path: PathBuf, voice: String, rate: String) -> Self {
        Self {
            python,
            python_path,
            voice,
            rate,
            timeout: Duration::from_secs(90),
        }
    }
}

/// `USAK_TTS_PROVIDER=edge` için konfigürasyonu çözer.
pub fn discover_edge() -> Result<EdgeTts, TtsError> {
    let python = std::env::var_os("USAK_EDGE_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("python3"));
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| TtsError::RuntimeNotFound("HOME tanımlı değil".to_string()))?;
    let python_path = std::env::var_os("USAK_EDGE_PYTHONPATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share/usak/tts-pydeps"));
    validate_edge_python_path(&python_path)?;
    if find_binary("ffmpeg").is_none() {
        return Err(TtsError::RuntimeNotFound(
            "ffmpeg bulunamadı (MP3→PCM16 dönüşümü için gerekli)".to_string(),
        ));
    }
    let voice = std::env::var("USAK_EDGE_VOICE").unwrap_or_else(|_| DEFAULT_VOICE.to_string());
    let rate = std::env::var("USAK_EDGE_RATE").unwrap_or_else(|_| DEFAULT_RATE.to_string());
    Ok(EdgeTts::from_parts(python, python_path, voice, rate))
}

fn validate_edge_python_path(python_path: &Path) -> Result<(), TtsError> {
    if !python_path.join("edge_tts").is_dir() {
        return Err(TtsError::RuntimeNotFound(format!(
            "edge_tts Python paketi yok: {} (USAK_EDGE_PYTHONPATH)",
            python_path.display()
        )));
    }
    Ok(())
}

fn find_binary(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn pcm16_samples(bytes: &[u8]) -> Result<Vec<i16>, TtsError> {
    if bytes.len() > MAX_PCM_BYTES {
        return Err(TtsError::InvalidData(
            "Edge PCM çıktısı çok büyük".to_string(),
        ));
    }
    if bytes.len() % 2 != 0 {
        return Err(TtsError::InvalidData(
            "Edge PCM16 çıktısı tek bayt içeriyor".to_string(),
        ));
    }
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair))
        .collect())
}

async fn run_command(
    command: &mut Command,
    timeout: Duration,
) -> Result<std::process::Output, TtsError> {
    let child = command
        .spawn()
        .map_err(|error| TtsError::Spawn(format!("komut başlatılamadı: {error}")))?;
    tokio::time::timeout(timeout, child.wait_with_output())
        .await
        .map_err(|_| TtsError::Timeout)?
        .map_err(|error| TtsError::ProcessFailed(error.to_string()))
}

fn check_status(output: &std::process::Output, program: &str) -> Result<(), TtsError> {
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(TtsError::ProcessFailed(format!(
        "{program} çıkış kodu {}: {}",
        output.status,
        stderr.chars().take(500).collect::<String>()
    )))
}

#[async_trait]
impl TtsProvider for EdgeTts {
    fn name(&self) -> &'static str {
        "edge-tts"
    }

    fn sample_rate(&self) -> u32 {
        24_000
    }

    async fn synthesize(&self, text: &str) -> Result<SynthesizedAudio, TtsError> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(SynthesizedAudio {
                sample_rate: self.sample_rate(),
                samples: Vec::new(),
            });
        }
        if text.chars().count() > 2000 {
            return Err(TtsError::InvalidData(
                "tek TTS parçası 2000 karakteri aşamaz".to_string(),
            ));
        }
        let temp = tempfile::Builder::new()
            .prefix("usak-edge-tts-")
            .tempdir()
            .map_err(|error| TtsError::Spawn(error.to_string()))?;
        let media = temp.path().join("speech.mp3");
        let pcm = temp.path().join("speech.pcm");

        let mut edge = Command::new(&self.python);
        edge.arg("-m")
            .arg("edge_tts")
            .arg("-v")
            .arg(&self.voice)
            .arg("--rate")
            .arg(&self.rate)
            .arg("-t")
            .arg(text)
            .arg("--write-media")
            .arg(&media)
            .arg("--no-progress")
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
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let output = run_command(&mut edge, self.timeout).await?;
        check_status(&output, "edge-tts")?;

        let mut ffmpeg = Command::new("ffmpeg");
        ffmpeg
            .arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-y")
            .arg("-i")
            .arg(&media)
            .arg("-acodec")
            .arg("pcm_s16le")
            .arg("-ar")
            .arg(self.sample_rate().to_string())
            .arg("-ac")
            .arg("1")
            .arg("-f")
            .arg("s16le")
            .arg(&pcm)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let output = run_command(&mut ffmpeg, self.timeout).await?;
        check_status(&output, "ffmpeg")?;

        let bytes = std::fs::read(&pcm)
            .map_err(|error| TtsError::ProcessFailed(format!("PCM okunamadı: {error}")))?;
        Ok(SynthesizedAudio {
            sample_rate: self.sample_rate(),
            samples: pcm16_samples(&bytes)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm16_samples_validates_input() {
        assert_eq!(pcm16_samples(&[1, 0, 255, 255]).unwrap(), vec![1, -1]);
        assert!(pcm16_samples(&[1]).is_err());
        assert!(pcm16_samples(&[]).unwrap().is_empty());
    }

    #[test]
    fn missing_edge_package_is_clear_error() {
        let dir = tempfile::tempdir().unwrap();
        let error = validate_edge_python_path(dir.path()).unwrap_err();
        assert!(matches!(error, TtsError::RuntimeNotFound(_)));
        assert!(error.to_string().contains("USAK_EDGE_PYTHONPATH"));
    }

    #[tokio::test]
    async fn ffmpeg_decodes_mp3_to_pcm16() {
        if find_binary("ffmpeg").is_none() {
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.wav");
        let mp3 = temp.path().join("source.mp3");
        let pcm = temp.path().join("source.pcm");
        let samples: Vec<i16> = (0..2400).map(|i| ((i % 200) - 100) * 50).collect();
        std::fs::write(&source, usak_audio::pcm16_to_wav(24_000, 1, &samples)).unwrap();
        let output = Command::new("ffmpeg")
            .arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-y")
            .arg("-i")
            .arg(&source)
            .arg(&mp3)
            .output()
            .await
            .unwrap();
        if !output.status.success() {
            eprintln!(
                "ffmpeg mp3 encode stderr: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        assert!(output.status.success());
        let output = Command::new("ffmpeg")
            .arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-y")
            .arg("-i")
            .arg(&mp3)
            .arg("-acodec")
            .arg("pcm_s16le")
            .arg("-ar")
            .arg("24000")
            .arg("-ac")
            .arg("1")
            .arg("-f")
            .arg("s16le")
            .arg(&pcm)
            .output()
            .await
            .unwrap();
        if !output.status.success() {
            eprintln!(
                "ffmpeg decode stderr: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        assert!(output.status.success());
        let decoded = pcm16_samples(&std::fs::read(&pcm).unwrap()).unwrap();
        assert!(!decoded.is_empty());
        assert!(decoded.len() >= samples.len() / 2);
    }
}
