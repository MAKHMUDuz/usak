//! WAV (PCM16) kodlama/çözme yardımcıları.

use crate::AudioError;

/// `i16` PCM örneklerini 16-bit little-endian WAV konteynerine sarar.
pub fn pcm16_to_wav(sample_rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * channels as u32 * 2;
    out.extend_from_slice(&byte_rate.to_le_bytes());
    let block_align = channels * 2;
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// Basit PCM16 WAV ayrıştırıcısı; örnek rate, kanal ve örnekleri döndürür.
pub fn parse_wav_pcm16(bytes: &[u8]) -> Result<(u32, u16, Vec<i16>), AudioError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(AudioError::InvalidData("RIFF/WAVE başlığı yok".to_string()));
    }
    let mut offset = 12usize;
    let mut sample_rate = None;
    let mut channels = None;
    let mut format = None;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(
            bytes[offset + 4..offset + 8]
                .try_into()
                .map_err(|_| AudioError::InvalidData("chunk boyutu okunamadı".to_string()))?,
        ) as usize;
        let body_start = offset + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        match id {
            b"fmt " if body_end >= body_start + 16 => {
                let body = &bytes[body_start..body_end];
                format = Some(u16::from_le_bytes([body[0], body[1]]));
                channels = Some(u16::from_le_bytes([body[2], body[3]]));
                sample_rate = Some(u32::from_le_bytes([body[4], body[5], body[6], body[7]]));
            }
            b"data" => {
                if format != Some(1) {
                    return Err(AudioError::InvalidData(
                        "yalnızca PCM16 WAV desteklenir".to_string(),
                    ));
                }
                let sample_rate = sample_rate
                    .ok_or_else(|| AudioError::InvalidData("fmt chunk yok".to_string()))?;
                let channels = channels
                    .ok_or_else(|| AudioError::InvalidData("kanal sayısı yok".to_string()))?;
                let mut samples = Vec::with_capacity((body_end - body_start) / 2);
                for pair in bytes[body_start..body_end].as_chunks::<2>().0 {
                    samples.push(i16::from_le_bytes(*pair));
                }
                return Ok((sample_rate, channels, samples));
            }
            _ => {}
        }
        offset = body_start + size + (size & 1);
    }
    Err(AudioError::InvalidData("data chunk bulunamadı".to_string()))
}

/// WAV verisinden yalnızca PCM16 örneklerini döndürür.
pub fn wav_pcm16_samples(bytes: &[u8]) -> Result<Vec<i16>, AudioError> {
    Ok(parse_wav_pcm16(bytes)?.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip_preserves_samples_and_format() {
        let samples: Vec<i16> = (-1000..1000).step_by(7).collect();
        let bytes = pcm16_to_wav(16_000, 1, &samples);
        let (rate, channels, decoded) = parse_wav_pcm16(&bytes).unwrap();
        assert_eq!(rate, 16_000);
        assert_eq!(channels, 1);
        assert_eq!(decoded, samples);
    }

    #[test]
    fn rejects_non_wav_input() {
        assert!(parse_wav_pcm16(b"not a wav").is_err());
    }
}
