//! Ses çerçeveleri, transkript ve ses/oynatma durumları.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{ConversationId, SessionId, TurnId};

/// Yerel ses zincirinde taşınan ham PCM çerçevesi.
///
/// Örnekler `f32` normalize aralığındadır ve kanallar arasında geçişli
/// (interleaved) düzenlenir: `samples.len() == frames * channels`.
#[derive(Debug, Clone)]
pub struct AudioFrame {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frames: u32,
    pub samples: Arc<[f32]>,
    pub captured_at: DateTime<Utc>,
}

impl AudioFrame {
    /// Çerçevenin iç tutarlılığını denetler.
    pub fn is_well_formed(&self) -> bool {
        self.sample_rate_hz > 0
            && self.channels > 0
            && self.samples.len() == self.frames as usize * self.channels as usize
    }
}

/// STT'den gelen kısmi veya nihai transkript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub session_id: Option<SessionId>,
    pub conversation_id: Option<ConversationId>,
    pub turn_id: Option<TurnId>,
    pub text: String,
    /// `false` ise yalnızca geçici (partial) transkripttir.
    pub is_final: bool,
    /// 0.0–1.0 arası güven (model sağlıyorsa).
    pub confidence: Option<f32>,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

/// Mikrofon/VAD tarafındaki yakalama durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceState {
    Idle,
    Listening,
    SpeechDetected,
    Finalizing,
}

/// TTS oynatma durumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackState {
    Idle,
    Preparing,
    Playing,
    Interrupted,
    Finished,
    Failed,
}
