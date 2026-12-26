//! Enerji tabanlı basit VAD.
//!
//! Push-to-talk ilk sürümde yakalamayı kullanıcı düğmesi başlatıp bitirir;
//! VAD konuşma varlığını ve sessizliği ayırt etmek için kullanılır.

/// 16-bit PCM örneklerinin RMS genliği.
pub fn rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum = samples
        .iter()
        .map(|&sample| {
            let value = sample as f64;
            value * value
        })
        .sum::<f64>();
    (sum / samples.len() as f64).sqrt() as f32
}

#[derive(Debug, Clone)]
pub struct EnergyVad {
    threshold_rms: f32,
    release_ratio: f32,
    speech_frames: u32,
    silence_frames: u32,
    voiced: bool,
    saw_speech: bool,
}

impl Default for EnergyVad {
    fn default() -> Self {
        Self::new(250.0)
    }
}

impl EnergyVad {
    pub fn new(threshold_rms: f32) -> Self {
        Self {
            threshold_rms,
            release_ratio: 0.6,
            speech_frames: 0,
            silence_frames: 0,
            voiced: false,
            saw_speech: false,
        }
    }

    /// Bir PCM bloğunu işler; blok sonunda konuşma var mı bildirir.
    pub fn process(&mut self, samples: &[i16]) -> bool {
        let level = rms(samples);
        if level >= self.threshold_rms {
            self.speech_frames = self.speech_frames.saturating_add(1);
            self.silence_frames = 0;
            if self.speech_frames >= 2 {
                self.voiced = true;
                self.saw_speech = true;
            }
        } else {
            self.silence_frames = self.silence_frames.saturating_add(1);
            self.speech_frames = 0;
            if self.voiced
                && self.silence_frames >= 8
                && level < self.threshold_rms * self.release_ratio
            {
                self.voiced = false;
            }
        }
        self.voiced
    }

    pub fn is_voiced(&self) -> bool {
        self.voiced
    }

    /// Kayıt boyunca en az bir konuşma bloğu görüldü mü?
    pub fn saw_speech(&self) -> bool {
        self.saw_speech
    }

    pub fn reset(&mut self) {
        self.speech_frames = 0;
        self.silence_frames = 0;
        self.voiced = false;
        self.saw_speech = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_has_zero_rms_and_does_not_trigger() {
        let silence = vec![0i16; 1024];
        assert_eq!(rms(&silence), 0.0);
        let mut vad = EnergyVad::default();
        assert!(!vad.process(&silence));
        assert!(!vad.saw_speech());
    }

    #[test]
    fn sustained_signal_triggers_speech_with_hysteresis() {
        let loud = vec![1200i16; 1024];
        let quiet = vec![50i16; 1024];
        let mut vad = EnergyVad::new(250.0);
        assert!(!vad.process(&loud));
        assert!(vad.process(&loud));
        assert!(vad.process(&quiet));
        for _ in 0..8 {
            vad.process(&quiet);
        }
        assert!(!vad.is_voiced());
        assert!(vad.saw_speech());
    }
}
