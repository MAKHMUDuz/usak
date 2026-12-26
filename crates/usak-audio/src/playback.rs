//! PipeWire (`pw-play`) üzerinden ham PCM16 oynatma.

use std::process::Stdio;

use tokio::io::AsyncWriteExt;
use tokio::process::{Child, ChildStdin, Command};

use crate::AudioError;

pub struct PwPlayback {
    child: Child,
    stdin: Option<ChildStdin>,
    sample_rate: u32,
}

impl PwPlayback {
    /// Belirtilen örnekleme hızında mono s16le ham PCM oynatma başlatır.
    pub async fn start(target: Option<&str>, sample_rate: u32) -> Result<Self, AudioError> {
        let mut command = Command::new("pw-play");
        command
            .arg("--rate")
            .arg(sample_rate.to_string())
            .arg("--channels")
            .arg("1")
            .arg("--format")
            .arg("s16")
            .arg("--raw")
            .arg("-");
        if let Some(target) = target.filter(|value| !value.trim().is_empty()) {
            command.arg("--target").arg(target);
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|source| AudioError::Spawn {
            program: "pw-play".to_string(),
            source,
        })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| AudioError::ProcessFailed("pw-play stdin açılamadı".to_string()))?;
        tracing::debug!(pid = child.id(), sample_rate, target = ?target, "pw-play başlatıldı");
        Ok(Self {
            child,
            stdin: Some(stdin),
            sample_rate,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Ham s16le PCM baytlarını tamponlanan kanala yazar (geri basınç uygular).
    pub async fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), AudioError> {
        let stdin = self.stdin.as_mut().ok_or(AudioError::Closed)?;
        stdin.write_all(bytes).await?;
        Ok(())
    }

    /// Oynatmayı tamamlar: stdin kapatılır ve sürecin bitmesi beklenir.
    pub async fn finish(mut self) -> Result<(), AudioError> {
        self.stdin.take();
        let status = self.child.wait().await?;
        if status.success() {
            Ok(())
        } else {
            Err(AudioError::ProcessFailed(format!(
                "pw-play çıkış kodu: {status}"
            )))
        }
    }

    /// Oynatmayı hemen iptal eder.
    pub async fn cancel(mut self) {
        self.stdin.take();
        let _ = self.child.start_kill();
        let _ = self.child.wait().await;
    }
}

impl Drop for PwPlayback {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}
