//! USAK yerel ses altyapısı: PipeWire PCM yakalama/oynatma, WAV yardımcıları,
//! enerji tabanlı VAD ve cihaz keşfi.

pub mod capture;
pub mod devices;
pub mod playback;
pub mod vad;
pub mod wav;

pub use capture::PwCapture;
pub use devices::{discover_devices, AudioDevice, DeviceKind};
pub use playback::PwPlayback;
pub use vad::{rms, EnergyVad};
pub use wav::{parse_wav_pcm16, pcm16_to_wav, wav_pcm16_samples};

pub const CAPTURE_SAMPLE_RATE: u32 = 16_000;
pub const CAPTURE_CHANNELS: u16 = 1;
/// Yakalama tamponu üst sınırı (60 saniye, 16 kHz mono s16 ≈ 1.9 MB).
pub const MAX_CAPTURE_SECONDS: usize = 60;

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("ses süreci başlatılamadı ({program}): {source}")]
    Spawn {
        program: String,
        #[source]
        source: std::io::Error,
    },
    #[error("ses G/Ç hatası: {0}")]
    Io(#[from] std::io::Error),
    #[error("ses süreci hata ile sonlandı: {0}")]
    ProcessFailed(String),
    #[error("ses verisi geçersiz: {0}")]
    InvalidData(String),
    #[error("ses süreci kapandı")]
    Closed,
}
