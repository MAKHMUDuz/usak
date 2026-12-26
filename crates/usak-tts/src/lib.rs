//! Yerel TTS sağlayıcı katmanı (Piper) ve TTS metin filtresi.

pub mod piper;
pub mod text;

pub use piper::{discover_piper, PiperTts};
pub use text::{extract_sentences, SpeechFilter};

use async_trait::async_trait;

#[derive(Debug, thiserror::Error)]
pub enum TtsError {
    #[error("TTS çalışma zamanı/modeli bulunamadı: {0}")]
    RuntimeNotFound(String),
    #[error("TTS süreci başlatılamadı: {0}")]
    Spawn(String),
    #[error("TTS süreci hata ile sonlandı: {0}")]
    ProcessFailed(String),
    #[error("TTS zaman aşımına uğradı")]
    Timeout,
    #[error("TTS ses verisi geçersiz: {0}")]
    InvalidData(String),
}

#[derive(Debug, Clone)]
pub struct SynthesizedAudio {
    pub sample_rate: u32,
    pub samples: Vec<i16>,
}

/// TTS sağlayıcı sözleşmesi. Streaming yeteneği olmayan sağlayıcı bunu
/// `supports_streaming() == false` ile dürüstçe bildirir.
#[async_trait]
pub trait TtsProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn sample_rate(&self) -> u32;

    /// Cümle/parça bazında konuşma sesi üretir.
    async fn synthesize(&self, text: &str) -> Result<SynthesizedAudio, TtsError>;

    async fn unload(&self) -> Result<(), TtsError> {
        Ok(())
    }

    fn supports_streaming(&self) -> bool {
        false
    }
}
