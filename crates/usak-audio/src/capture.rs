//! PipeWire (`pw-record`) üzerinden ham PCM16 yakalama.

use std::process::Stdio;

use tokio::io::AsyncReadExt;
use tokio::process::{Child, ChildStdout, Command};

use crate::{AudioError, CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE};

pub struct PwCapture {
    child: Child,
    stdout: ChildStdout,
    sample_rate: u32,
}

impl PwCapture {
    /// 16 kHz mono s16le ham PCM yakalamayı başlatır.
    pub async fn start(target: Option<&str>) -> Result<Self, AudioError> {
        let mut command = Command::new("pw-record");
        command
            .arg("--rate")
            .arg(CAPTURE_SAMPLE_RATE.to_string())
            .arg("--channels")
            .arg(CAPTURE_CHANNELS.to_string())
            .arg("--format")
            .arg("s16")
            .arg("--raw")
            .arg("-");
        if let Some(target) = target.filter(|value| !value.trim().is_empty()) {
            command.arg("--target").arg(target);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|source| AudioError::Spawn {
            program: "pw-record".to_string(),
            source,
        })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AudioError::ProcessFailed("pw-record stdout açılamadı".to_string()))?;
        tracing::debug!(pid = child.id(), target = ?target, "pw-record başlatıldı");
        Ok(Self {
            child,
            stdout,
            sample_rate: CAPTURE_SAMPLE_RATE,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Ham bayt okur; 0 döndüğünde süreç kapanmıştır.
    pub async fn read_bytes(&mut self, buffer: &mut [u8]) -> Result<usize, AudioError> {
        Ok(self.stdout.read(buffer).await?)
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.id()
    }

    /// `pw-record` sürecini nazikçe (SIGINT, gerekirse SIGKILL) sonlandırır.
    pub async fn shutdown(mut self) {
        self.terminate();
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), self.child.wait()).await;
    }

    fn terminate(&mut self) {
        if let Some(pid) = self.child.id() {
            // SAFETY: yalnızca bu yapının başlattığı alt sürece sinyal gönderiyoruz.
            unsafe {
                libc::kill(pid as i32, libc::SIGINT);
            }
        }
    }
}

impl Drop for PwCapture {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}
