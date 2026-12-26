//! `jarvis-desktop` arayüz durumu ve daemon denetim köprüsü.
//!
//! QML yalnızca sunum katmanıdır; daemon bağlantısı Rust arka plan iş
//! parçacığında yapılır ve sonuç Qt ana iş parçacığına kuyruklanır.

use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Local};
use jarvis_ipc::{health_check, ClientError, HealthPayload, HealthState};

/// Tek bir health denetiminin üst süresi.
pub const PROBE_TIMEOUT: Duration = Duration::from_millis(800);

/// Arayüzün göstereceği saf, Qt'den bağımsız bağlantı görünümü.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusView {
    pub connected: bool,
    /// `connecting` | `connected` | `disconnected` | `error`
    pub status: &'static str,
    pub detail: String,
    pub version: String,
    pub socket: String,
    pub pid: i32,
    pub uptime: String,
    pub checked: String,
}

impl StatusView {
    /// Henüz ilk denetim tamamlanmadı.
    pub fn connecting(socket: &Path) -> Self {
        Self {
            connected: false,
            status: "connecting",
            detail: "Daemon aranıyor; sağlık denetimi yapılıyor.".to_string(),
            version: String::new(),
            socket: socket.display().to_string(),
            pid: 0,
            uptime: String::new(),
            checked: "Henüz denetlenmedi".to_string(),
        }
    }

    /// Yerel yapılandırma/başlatma hatası (daemon'a hiç bağlanılamadı).
    pub fn error(socket: &Path, detail: impl Into<String>) -> Self {
        Self {
            connected: false,
            status: "error",
            detail: detail.into(),
            version: String::new(),
            socket: socket.display().to_string(),
            pid: 0,
            uptime: String::new(),
            checked: format_checked(Local::now()),
        }
    }

    /// Daemon'a ulaşılamadı veya bağlantı koptu.
    pub fn disconnected(
        socket: &Path,
        detail: impl Into<String>,
        checked: DateTime<Local>,
    ) -> Self {
        Self {
            connected: false,
            status: "disconnected",
            detail: detail.into(),
            version: String::new(),
            socket: socket.display().to_string(),
            pid: 0,
            uptime: String::new(),
            checked: format_checked(checked),
        }
    }

    /// Daemon'dan doğrulanmış health yanıtı geldi.
    pub fn connected(payload: &HealthPayload, socket: &Path, checked: DateTime<Local>) -> Self {
        let status = match payload.status {
            HealthState::Ok => "connected",
        };
        Self {
            connected: true,
            status,
            detail: "Daemon çalışıyor ve sağlık isteğine yanıt verdi.".to_string(),
            version: format!("{} {}", payload.service, payload.version),
            socket: socket.display().to_string(),
            pid: i32::try_from(payload.pid).unwrap_or(i32::MAX),
            uptime: format_uptime(payload.uptime_ms),
            checked: format_checked(checked),
        }
    }
}

/// Daemon'a tek seferlik sağlık denetimi yapar ve arayüz görünümüne çevirir.
pub fn probe(socket: &Path) -> StatusView {
    let checked = Local::now();
    match health_check(socket, PROBE_TIMEOUT) {
        Ok(payload) => StatusView::connected(&payload, socket, checked),
        Err(ClientError::Daemon(error)) => {
            StatusView::error(socket, format!("Daemon hata yanıtı verdi: {error}"))
        }
        Err(ClientError::Connect { source, .. }) => {
            let detail = match source.kind() {
                std::io::ErrorKind::NotFound => {
                    "Daemon socket'i bulunamadı; jarvisd çalışmıyor olabilir.".to_string()
                }
                std::io::ErrorKind::ConnectionRefused => {
                    "Daemon socket'i mevcut ancak bağlantı reddedildi; jarvisd çalışmıyor olabilir."
                        .to_string()
                }
                _ => format!("Daemon'a bağlanılamadı: {source}"),
            };
            StatusView::disconnected(socket, detail, checked)
        }
        Err(other) => StatusView::disconnected(
            socket,
            format!("Daemon bağlantısı kesildi veya yanıt vermedi: {other}"),
            checked,
        ),
    }
}

/// Milisaniyeyi Türkçe okunabilir çalışma süresine çevirir.
pub fn format_uptime(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let days = total_seconds / 86_400;
    let hours = (total_seconds % 86_400) / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    let seconds = total_seconds % 60;

    if days > 0 {
        format!("{days} gün {hours} sa {minutes} dk {seconds} sn")
    } else if hours > 0 {
        format!("{hours} sa {minutes} dk {seconds} sn")
    } else if minutes > 0 {
        format!("{minutes} dk {seconds} sn")
    } else {
        format!("{seconds} sn")
    }
}

/// Yerel saat diliminde `SS:DD:SS` biçimi.
pub fn format_checked(checked: DateTime<Local>) -> String {
    checked.format("%H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use jarvis_ipc::{PROTOCOL_VERSION, SERVICE_NAME};

    #[test]
    fn uptime_formats_seconds_minutes_hours_and_days() {
        assert_eq!(format_uptime(0), "0 sn");
        assert_eq!(format_uptime(999), "0 sn");
        assert_eq!(format_uptime(1_000), "1 sn");
        assert_eq!(format_uptime(65_000), "1 dk 5 sn");
        assert_eq!(format_uptime(3_661_000), "1 sa 1 dk 1 sn");
        assert_eq!(format_uptime(86_400_000), "1 gün 0 sa 0 dk 0 sn");
    }

    #[test]
    fn connected_view_exposes_real_health_fields() {
        let payload = HealthPayload {
            status: HealthState::Ok,
            service: SERVICE_NAME.to_string(),
            version: "0.1.0".to_string(),
            protocol_version: PROTOCOL_VERSION,
            pid: 1234,
            uptime_ms: 65_000,
            started_at: chrono::Utc::now(),
        };
        let checked = Local
            .with_ymd_and_hms(2026, 12, 26, 14, 30, 5)
            .single()
            .unwrap();
        let view = StatusView::connected(
            &payload,
            Path::new("/run/user/1000/jarvis/jarvisd.sock"),
            checked,
        );

        assert!(view.connected);
        assert_eq!(view.status, "connected");
        assert_eq!(view.version, "jarvisd 0.1.0");
        assert_eq!(view.pid, 1234);
        assert_eq!(view.uptime, "1 dk 5 sn");
        assert_eq!(view.checked, "14:30:05");
        assert!(view.detail.contains("yanıt verdi"));
    }

    #[test]
    fn disconnected_and_error_views_never_claim_connection() {
        let checked = Local
            .with_ymd_and_hms(2026, 12, 26, 14, 30, 5)
            .single()
            .unwrap();
        let disconnected = StatusView::disconnected(
            Path::new("/tmp/x.sock"),
            "Daemon socket'i bulunamadı",
            checked,
        );
        assert!(!disconnected.connected);
        assert_eq!(disconnected.status, "disconnected");
        assert_eq!(disconnected.pid, 0);
        assert!(disconnected.version.is_empty());

        let error = StatusView::error(Path::new(""), "Yapılandırma hatası");
        assert!(!error.connected);
        assert_eq!(error.status, "error");
        assert_eq!(error.pid, 0);
    }

    #[test]
    fn connecting_view_is_honest_about_pending_check() {
        let view = StatusView::connecting(Path::new("/run/user/1000/jarvis/jarvisd.sock"));
        assert!(!view.connected);
        assert_eq!(view.status, "connecting");
        assert!(view.checked.contains("Henüz"));
    }

    fn spawn_mock_daemon(
        dir: &tempfile::TempDir,
        handler: impl FnOnce(jarvis_ipc::Request, &mut std::os::unix::net::UnixStream) + Send + 'static,
    ) -> std::path::PathBuf {
        use std::os::unix::net::UnixListener;

        let socket = dir.path().join("mock.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
            let frame =
                jarvis_ipc::read_frame_sync(&mut reader, jarvis_ipc::MAX_FRAME_BYTES).unwrap();
            let request =
                jarvis_ipc::Request::from_json(std::str::from_utf8(&frame).unwrap()).unwrap();
            let mut writer = stream;
            handler(request, &mut writer);
        });
        socket
    }

    fn write_mock_response(
        stream: &mut std::os::unix::net::UnixStream,
        response: &jarvis_ipc::Response,
    ) {
        let json = response.to_json().unwrap();
        jarvis_ipc::write_frame_sync(stream, json.as_bytes(), jarvis_ipc::MAX_FRAME_BYTES).unwrap();
    }

    #[test]
    fn probe_maps_mock_daemon_health_to_connected_view() {
        use jarvis_ipc::{Response, ResponsePayload};

        let dir = tempfile::tempdir().unwrap();
        let socket = spawn_mock_daemon(&dir, |request, stream| {
            let payload = HealthPayload {
                status: HealthState::Ok,
                service: SERVICE_NAME.to_string(),
                version: "0.1.0".to_string(),
                protocol_version: PROTOCOL_VERSION,
                pid: 4321,
                uptime_ms: 65_000,
                started_at: chrono::Utc::now(),
            };
            write_mock_response(
                stream,
                &Response::success(request.request_id, ResponsePayload::Health(payload)),
            );
        });

        let view = probe(&socket);
        assert!(view.connected);
        assert_eq!(view.status, "connected");
        assert_eq!(view.version, "jarvisd 0.1.0");
        assert_eq!(view.pid, 4321);
        assert_eq!(view.uptime, "1 dk 5 sn");
        assert_eq!(view.socket, socket.display().to_string());
        assert_eq!(view.checked.len(), 8);
    }

    #[test]
    fn probe_maps_daemon_error_response_to_error_view() {
        use jarvis_ipc::{IpcError, Response};

        let dir = tempfile::tempdir().unwrap();
        let socket = spawn_mock_daemon(&dir, |request, stream| {
            write_mock_response(
                stream,
                &Response::error(request.request_id, IpcError::unsupported_version(99)),
            );
        });

        let view = probe(&socket);
        assert!(!view.connected);
        assert_eq!(view.status, "error");
        assert!(view.detail.contains("hata yanıtı"));
        assert_eq!(view.pid, 0);
    }

    #[test]
    fn probe_maps_missing_socket_to_disconnected_view() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.sock");
        let view = probe(&missing);
        assert!(!view.connected);
        assert_eq!(view.status, "disconnected");
        assert!(view.detail.contains("bulunamadı"));
        assert_eq!(view.socket, missing.display().to_string());
    }
}
