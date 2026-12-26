//! Sınırlı JSON Lines çerçeveleme (senkron ve isteğe bağlı tokio).

use std::io::{BufRead, Write};

use thiserror::Error;

/// Tek IPC çerçevesinin üst sınırı (bayt, satır sonu dahil).
///
/// Sınırsız `read_line` / `read_to_end` kullanılmaz; yavaş veya kötü niyetli
/// istemci bellek tüketemez.
pub const MAX_FRAME_BYTES: usize = 256 * 1024;

/// Çerçeveleme hatası.
#[derive(Debug, Error)]
pub enum FrameError {
    #[error("G/Ç hatası: {0}")]
    Io(#[from] std::io::Error),
    #[error("bağlantı kapalı (yeni çerçeve yok)")]
    Eof,
    #[error("çerçeve satır sonu olmadan kesildi")]
    Incomplete,
    #[error("çerçeve çok büyük: en fazla {max} bayt")]
    TooLarge { max: usize },
    #[error("çerçeve boş")]
    Empty,
    #[error("çerçeve geçersiz UTF-8: {0}")]
    InvalidUtf8(std::str::Utf8Error),
    #[error("çerçeve gövdesi satır sonu içeremez")]
    EmbeddedNewline,
}

/// `max_bytes` sınırına uyarak tek bir satır sonuyla biten çerçeve okur.
///
/// Dönen vektör satır sonunu içermez. Bellek kullanımı `max_bytes` ile
/// sınırlıdır; satır sonu görülmeden sınır aşılırsa okuma durdurulur.
pub fn read_frame_sync<R: BufRead + ?Sized>(
    reader: &mut R,
    max_bytes: usize,
) -> Result<Vec<u8>, FrameError> {
    let mut line = Vec::new();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return if line.is_empty() {
                Err(FrameError::Eof)
            } else {
                Err(FrameError::Incomplete)
            };
        }

        if let Some(position) = available.iter().position(|&byte| byte == b'\n') {
            if line.len() + position + 1 > max_bytes {
                return Err(FrameError::TooLarge { max: max_bytes });
            }
            line.extend_from_slice(&available[..position]);
            reader.consume(position + 1);
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            if line.is_empty() {
                return Err(FrameError::Empty);
            }
            return Ok(line);
        }

        let available_len = available.len();
        if line.len() + available_len > max_bytes {
            return Err(FrameError::TooLarge { max: max_bytes });
        }
        line.extend_from_slice(available);
        reader.consume(available_len);
    }
}

/// Tek çerçeveyi satır sonuyla yazar ve tamponu boşaltır.
pub fn write_frame_sync<W: Write + ?Sized>(
    writer: &mut W,
    payload: &[u8],
    max_bytes: usize,
) -> Result<(), FrameError> {
    if payload.is_empty() {
        return Err(FrameError::Empty);
    }
    if payload.len() + 1 > max_bytes {
        return Err(FrameError::TooLarge { max: max_bytes });
    }
    if payload.contains(&b'\n') || payload.contains(&b'\r') {
        return Err(FrameError::EmbeddedNewline);
    }
    writer.write_all(payload)?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

/// Çerçeveden UTF-8 JSON metni çıkarır.
pub fn frame_to_str(frame: &[u8]) -> Result<&str, FrameError> {
    std::str::from_utf8(frame).map_err(FrameError::InvalidUtf8)
}

#[cfg(feature = "tokio")]
pub mod tokio_io {
    //! Daemon tarafı için sınırlı async çerçeve okuma/yazma.

    use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

    use super::FrameError;

    /// Async eşdeğeri: en fazla `max_bytes` okuyarak tek çerçeve döndürür.
    pub async fn read_frame_async<R: AsyncBufRead + Unpin + ?Sized>(
        reader: &mut R,
        max_bytes: usize,
    ) -> Result<Vec<u8>, FrameError> {
        let mut line = Vec::new();
        loop {
            let available = reader.fill_buf().await?;
            if available.is_empty() {
                return if line.is_empty() {
                    Err(FrameError::Eof)
                } else {
                    Err(FrameError::Incomplete)
                };
            }

            if let Some(position) = available.iter().position(|&byte| byte == b'\n') {
                if line.len() + position + 1 > max_bytes {
                    return Err(FrameError::TooLarge { max: max_bytes });
                }
                line.extend_from_slice(&available[..position]);
                reader.consume(position + 1);
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                if line.is_empty() {
                    return Err(FrameError::Empty);
                }
                return Ok(line);
            }

            let available_len = available.len();
            if line.len() + available_len > max_bytes {
                return Err(FrameError::TooLarge { max: max_bytes });
            }
            line.extend_from_slice(available);
            reader.consume(available_len);
        }
    }

    /// Async eşdeğeri: tek çerçeveyi yazar ve boşaltır.
    pub async fn write_frame_async<W: AsyncWrite + Unpin + ?Sized>(
        writer: &mut W,
        payload: &[u8],
        max_bytes: usize,
    ) -> Result<(), FrameError> {
        if payload.is_empty() {
            return Err(FrameError::Empty);
        }
        if payload.len() + 1 > max_bytes {
            return Err(FrameError::TooLarge { max: max_bytes });
        }
        if payload.contains(&b'\n') || payload.contains(&b'\r') {
            return Err(FrameError::EmbeddedNewline);
        }
        writer.write_all(payload).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;
        Ok(())
    }
}
