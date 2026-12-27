//! İsteğe bağlı OpenAI uyumlu TTS sağlayıcısı (opt-in).
//!
//! Varsayılan değildir: `USAK_TTS_PROVIDER=openai` ile etkinleştirilir.
//! `OPENAI_API_KEY`/`USAK_OPENAI_API_KEY` zorunludur ve hiçbir log/hata
//! metnine yazılmaz. `USAK_OPENAI_TTS_BASE_URL` ile OpenAI uyumlu yerel bir
//! sunucu da kullanılabilir; yanıt PCM16 WAV olarak ayrıştırılır.

use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use usak_audio::parse_wav_pcm16;

use crate::{SynthesizedAudio, TtsError, TtsProvider};

const MAX_RESPONSE_BYTES: usize = 32 * 1024 * 1024;

/// Bulut TTS seçildiğinde daha doğal/duygulu Türkçe konuşma için varsayılan
/// stil yönlendirmesi; `USAK_OPENAI_TTS_INSTRUCTIONS` ile değiştirilebilir.
const DEFAULT_TTS_INSTRUCTIONS: &str = "Türkçe konuşurken doğal, sıcak, samimi ve akıcı bir ton kullan; cümleleri doğal duraklamalarla, acele etmeden ve duyguyla oku.";

#[derive(Debug, Clone)]
pub struct OpenAITts {
    base_url: String,
    api_key: String,
    model: String,
    voice: String,
    instructions: Option<String>,
    agent: ureq::Agent,
}

impl OpenAITts {
    /// Test ve özel konfigürasyon için açık kurucu.
    pub fn from_parts(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
        voice: impl Into<String>,
        instructions: Option<String>,
    ) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
            model: model.into(),
            voice: voice.into(),
            instructions,
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(90))
                .build(),
        }
    }

    fn request_url(&self) -> String {
        format!("{}/audio/speech", self.base_url)
    }
}

/// `USAK_TTS_PROVIDER=openai` için konfigürasyonu çözer.
pub fn discover_openai() -> Result<OpenAITts, TtsError> {
    let api_key = std::env::var("USAK_OPENAI_API_KEY")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var("OPENAI_API_KEY").ok().filter(|value| !value.is_empty()))
        .ok_or_else(|| {
            TtsError::RuntimeNotFound(
                "OpenAI TTS için OPENAI_API_KEY veya USAK_OPENAI_API_KEY gerekli; yerel Piper için USAK_TTS_PROVIDER=piper"
                    .to_string(),
            )
        })?;
    let base_url = std::env::var("USAK_OPENAI_TTS_BASE_URL")
        .unwrap_or_else(|_| "https://api.openai.com/v1".to_string());
    let model =
        std::env::var("USAK_OPENAI_TTS_MODEL").unwrap_or_else(|_| "gpt-4o-mini-tts".to_string());
    let voice = std::env::var("USAK_OPENAI_TTS_VOICE").unwrap_or_else(|_| "nova".to_string());
    let instructions = std::env::var("USAK_OPENAI_TTS_INSTRUCTIONS")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| Some(DEFAULT_TTS_INSTRUCTIONS.to_string()));
    Ok(OpenAITts::from_parts(
        base_url,
        api_key,
        model,
        voice,
        instructions,
    ))
}

fn error_message_from_body(body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(message) = value
            .get("error")
            .and_then(|error| error.get("message"))
            .and_then(|message| message.as_str())
        {
            return message.to_string();
        }
    }
    body.chars().take(400).collect()
}

fn downmix_to_mono(samples: &[i16], channels: u16) -> Vec<i16> {
    if channels <= 1 {
        return samples.to_vec();
    }
    let channels = channels as usize;
    samples
        .chunks_exact(channels)
        .map(|frame| {
            let sum: i64 = frame.iter().map(|sample| i64::from(*sample)).sum();
            (sum / frame.len() as i64) as i16
        })
        .collect()
}

fn parse_audio(bytes: Vec<u8>) -> Result<SynthesizedAudio, TtsError> {
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(TtsError::InvalidData("TTS yanıtı çok büyük".to_string()));
    }
    let (sample_rate, channels, samples) = parse_wav_pcm16(&bytes)
        .map_err(|error| TtsError::InvalidData(format!("WAV yanıtı ayrıştırılamadı: {error}")))?;
    Ok(SynthesizedAudio {
        sample_rate,
        samples: downmix_to_mono(&samples, channels),
    })
}

#[async_trait]
impl TtsProvider for OpenAITts {
    fn name(&self) -> &'static str {
        "openai-tts"
    }

    fn sample_rate(&self) -> u32 {
        // Gerçek örnekleme hızı yanıt WAV'ından okunur; provider değeri
        // yalnızca keşif/bilgi amaçlıdır.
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
        if text.chars().count() > 4096 {
            return Err(TtsError::InvalidData(
                "tek TTS parçası 4096 karakteri aşamaz".to_string(),
            ));
        }
        let mut payload = serde_json::json!({
            "model": self.model,
            "voice": self.voice,
            "input": text,
            "response_format": "wav"
        });
        if let Some(instructions) = &self.instructions {
            payload["instructions"] = serde_json::Value::String(instructions.clone());
        }
        let url = self.request_url();
        let api_key = self.api_key.clone();
        let response = tokio::task::spawn_blocking({
            let agent = self.agent.clone();
            move || {
                let result = agent
                    .post(&url)
                    .set("Authorization", &format!("Bearer {api_key}"))
                    .set("Content-Type", "application/json")
                    .send_string(&payload.to_string());
                match result {
                    Ok(response) => Ok(response),
                    Err(ureq::Error::Status(code, response)) => {
                        let body = response.into_string().unwrap_or_default();
                        Err(format!(
                            "OpenAI TTS HTTP {code}: {}",
                            error_message_from_body(&body)
                        ))
                    }
                    Err(ureq::Error::Transport(error)) => {
                        Err(format!("OpenAI TTS bağlantı hatası: {error}"))
                    }
                }
            }
        })
        .await
        .map_err(|error| TtsError::Spawn(error.to_string()))?;

        match response {
            Ok(response) => {
                let mut bytes = Vec::new();
                response
                    .into_reader()
                    .take((MAX_RESPONSE_BYTES + 1) as u64)
                    .read_to_end(&mut bytes)
                    .map_err(|error| {
                        TtsError::ProcessFailed(format!("TTS yanıtı okunamadı: {error}"))
                    })?;
                parse_audio(bytes)
            }
            Err(message) => Err(TtsError::Http(message)),
        }
    }
}

/// `USAK_TTS_PROVIDER` değerine göre sağlayıcı fabrikası.
pub fn discover_tts() -> Result<Arc<dyn TtsProvider>, TtsError> {
    let provider = std::env::var("USAK_TTS_PROVIDER").unwrap_or_else(|_| "piper".to_string());
    match provider.to_ascii_lowercase().as_str() {
        "piper" | "local" => Ok(Arc::new(super::discover_piper()?)),
        "openai" | "openai-compatible" => Ok(Arc::new(discover_openai()?)),
        "edge" | "edge-tts" | "microsoft" => Ok(Arc::new(super::discover_edge()?)),
        other => Err(TtsError::RuntimeNotFound(format!(
            "bilinmeyen TTS sağlayıcısı: {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    fn serve_once(
        status_line: &'static str,
        body: Vec<u8>,
        content_type: &'static str,
    ) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let request = read_request(&mut stream);
            let response = format!(
                "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            use std::io::Write;
            stream.write_all(response.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
            request
        });
        (format!("http://{addr}/v1"), handle)
    }

    fn read_request(stream: &mut TcpStream) -> String {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut head = String::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" {
                break;
            }
            head.push_str(&line);
        }
        let content_length = head
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .and_then(|value| value.trim().parse::<usize>().ok())
            })
            .unwrap_or(0);
        let mut body = vec![0u8; content_length];
        reader.read_exact(&mut body).unwrap();
        head.push_str(&String::from_utf8_lossy(&body));
        head
    }

    fn provider(base_url: String) -> OpenAITts {
        OpenAITts::from_parts(base_url, "test-key", "gpt-4o-mini-tts", "nova", None)
    }

    #[tokio::test]
    async fn synthesize_parses_wav_and_sends_auth_payload() {
        let expected: Vec<i16> = (-100..100).collect();
        let body = usak_audio::pcm16_to_wav(24_000, 1, &expected);
        let (base_url, server) = serve_once("200 OK", body, "audio/wav");
        let audio = provider(base_url)
            .synthesize("Merhaba")
            .await
            .expect("synth");
        assert_eq!(audio.sample_rate, 24_000);
        assert_eq!(audio.samples, expected);
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /v1/audio/speech"));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer test-key"));
        assert!(request.contains("\"model\":\"gpt-4o-mini-tts\""));
        assert!(request.contains("\"voice\":\"nova\""));
        assert!(request.contains("\"input\":\"Merhaba\""));
        assert!(request.contains("\"response_format\":\"wav\""));
    }

    #[tokio::test]
    async fn http_error_is_mapped_without_leaking_key() {
        let body = "{\"error\":{\"message\":\"yetkisiz\"}}".as_bytes().to_vec();
        let (base_url, server) = serve_once("401 Unauthorized", body, "application/json");
        let error = provider(base_url)
            .synthesize("Merhaba")
            .await
            .expect_err("error");
        let text = error.to_string();
        assert!(matches!(error, TtsError::Http(_)));
        assert!(text.contains("yetkisiz"));
        assert!(!text.contains("test-key"));
        let _ = server.join().unwrap();
    }

    #[tokio::test]
    async fn invalid_audio_response_returns_invalid_data() {
        let (base_url, server) = serve_once("200 OK", b"not a wav".to_vec(), "audio/wav");
        let error = provider(base_url)
            .synthesize("Merhaba")
            .await
            .expect_err("invalid");
        assert!(matches!(error, TtsError::InvalidData(_)));
        let _ = server.join().unwrap();
    }

    #[test]
    fn stereo_samples_are_downmixed_to_mono() {
        let mono = downmix_to_mono(&[100, 200, -50, 50, 10, 30], 2);
        assert_eq!(mono, vec![150, 0, 20]);
    }
}
