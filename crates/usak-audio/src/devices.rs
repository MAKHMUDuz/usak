//! `wpctl status` çıktısından mikrofon/hoparlör cihaz keşfi.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Source,
    Sink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub is_default: bool,
}

/// `wpctl status` çıktısını çağırıp ses kaynak/çıkışlarını listeler.
pub fn discover_devices() -> Vec<AudioDevice> {
    let Ok(output) = std::process::Command::new("wpctl").arg("status").output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_wpctl_status(&text)
}

pub fn parse_wpctl_status(text: &str) -> Vec<AudioDevice> {
    let mut devices = Vec::new();
    let mut current: Option<DeviceKind> = None;
    let mut in_video = false;
    for raw_line in text.lines() {
        let line = raw_line.trim_end();
        let trimmed = line.trim();
        let content = trimmed.trim_start_matches(['│', '├', '└', '─', ' ']);
        if content.starts_with("Video") {
            // Video kaynakları (kamera) ses cihazı değildir.
            in_video = true;
            current = None;
            continue;
        }
        if in_video {
            continue;
        }
        if content.starts_with("Sources:") {
            current = Some(DeviceKind::Source);
            continue;
        }
        if content.starts_with("Sinks:") {
            current = Some(DeviceKind::Sink);
            continue;
        }
        if content.starts_with("Filters:")
            || content.starts_with("Streams:")
            || content.starts_with("Devices:")
            || content.starts_with("Settings")
        {
            current = None;
            continue;
        }
        let Some(kind) = current else { continue };
        if !(line.starts_with(" │") || line.starts_with(" ├") || line.starts_with(" └")) {
            continue;
        }
        let is_default = content.starts_with('*');
        let content = content.trim_start_matches('*').trim();
        // "123. Device adı ..." ; açıklama sonundaki [vol: ...] kısmını korumuyoruz.
        let Some((id_part, rest)) = content.split_once('.') else {
            continue;
        };
        let id = id_part.trim();
        if id.is_empty() || !id.chars().all(|ch| ch.is_ascii_digit()) {
            continue;
        }
        let name = rest
            .split(" [vol:")
            .next()
            .unwrap_or(rest)
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        devices.push(AudioDevice {
            id: id.to_string(),
            name,
            kind,
            is_default,
        });
    }
    devices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wpctl_sources_and_sinks_with_default_flag() {
        let sample = r#"
Audio
 ├─ Sinks:
 │  *   45. HyperX Cloud III Analog Stereo      [vol: 0.89]
 │      74. HDMI Output (Stereo) [vol: 0.40]
 ├─ Sources:
 │  *   62. HyperX Cloud III Mono               [vol: 0.82]
 │      64. Built-in Audio Stereo Microphone    [vol: 1.00]
 ├─ Filters:
"#;
        let devices = parse_wpctl_status(sample);
        assert_eq!(devices.len(), 4);
        assert_eq!(devices[0].id, "45");
        assert_eq!(devices[0].name, "HyperX Cloud III Analog Stereo");
        assert_eq!(devices[0].kind, DeviceKind::Sink);
        assert!(devices[0].is_default);
        assert_eq!(devices[2].id, "62");
        assert_eq!(devices[2].name, "HyperX Cloud III Mono");
        assert_eq!(devices[2].kind, DeviceKind::Source);
        assert!(devices[2].is_default);
    }

    #[test]
    fn ignores_video_sources_and_sinks() {
        let sample = r#"
Audio
 ├─ Sinks:
 │  *   45. HyperX Cloud III Analog Stereo      [vol: 0.89]
 ├─ Sources:
 │  *   62. HyperX Cloud III Mono               [vol: 0.82]
Video
 ├─ Devices:
 │      53. HD Webcam                           [v4l2]
 ├─ Sinks:
 │  *   77. Video Sink
 ├─ Sources:
 │  *   99. HD Webcam (V4L2)
Settings
 └─ Default Configured Devices:
"#;
        let devices = parse_wpctl_status(sample);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].id, "45");
        assert_eq!(devices[1].id, "62");
        assert!(devices.iter().all(|device| !device.name.contains("Webcam")));
    }
}
