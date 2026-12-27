use super::{AckPayload, AudioDevicePayload, AudioDevicesPayload, DaemonState};

impl DaemonState {
    pub fn set_audio_devices(
        &self,
        source: Option<String>,
        sink: Option<String>,
    ) -> AudioDevicesPayload {
        *self
            .selected_source
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = source.filter(|s| !s.is_empty());
        *self
            .selected_sink
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = sink.filter(|s| !s.is_empty());
        self.audio_devices()
    }

    pub fn audio_devices(&self) -> AudioDevicesPayload {
        let devices = usak_audio::discover_devices();
        let sources = devices
            .iter()
            .filter(|device| matches!(device.kind, usak_audio::DeviceKind::Source))
            .map(|device| AudioDevicePayload {
                id: device.id.clone(),
                name: device.name.clone(),
                is_default: device.is_default,
            })
            .collect::<Vec<_>>();
        let sinks = devices
            .iter()
            .filter(|device| matches!(device.kind, usak_audio::DeviceKind::Sink))
            .map(|device| AudioDevicePayload {
                id: device.id.clone(),
                name: device.name.clone(),
                is_default: device.is_default,
            })
            .collect::<Vec<_>>();
        AudioDevicesPayload {
            sources,
            sinks,
            selected_source: self
                .selected_source
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
            selected_sink: self
                .selected_sink
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
        }
    }

    pub async fn stop_audio_request(&self) -> AckPayload {
        self.stop_audio(true);
        AckPayload {
            ok: true,
            message: "Seslendirme durduruldu.".to_string(),
        }
    }

    pub fn selected_source(&self) -> Option<String> {
        self.selected_source
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn selected_sink(&self) -> Option<String> {
        self.selected_sink
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}
