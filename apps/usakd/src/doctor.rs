//! `usakd doctor` — kurulum, bağımlılık ve çalışma zamanı teşhisi.
//!
//! Her kontrol bağımsızdır ve düz Türkçe bir öneri (`hint`) içerir.
//! `--json` makine okunur çıktı verir; çıkış kodu yalnızca `fail` varsa 1'dir.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use serde::Serialize;
use usak_agent_api::AuthState;
use usak_config::UsakPaths;
use usak_tts::TtsProvider;

const HEALTH_TIMEOUT: Duration = Duration::from_millis(800);

/// Tek bir teşhis kontrolünün sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

/// Tek bir teşhis kontrolü.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub label: &'static str,
    pub status: CheckStatus,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

/// Kontrol özeti.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub ok: usize,
    pub warn: usize,
    pub fail: usize,
}

/// Doctor raporu.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub ok: bool,
    pub summary: Summary,
    pub checks: Vec<Check>,
}

impl Report {
    fn new(checks: Vec<Check>) -> Self {
        let mut summary = Summary::default();
        for check in &checks {
            match check.status {
                CheckStatus::Ok => summary.ok += 1,
                CheckStatus::Warn => summary.warn += 1,
                CheckStatus::Fail => summary.fail += 1,
            }
        }
        Self {
            ok: summary.fail == 0,
            summary,
            checks,
        }
    }

    /// İnsan okunur rapor metni.
    pub fn render_text(&self) -> String {
        let mut out = String::from("USAK doctor\n");
        for check in &self.checks {
            let tag = match check.status {
                CheckStatus::Ok => "[ OK ]",
                CheckStatus::Warn => "[WARN]",
                CheckStatus::Fail => "[FAIL]",
            };
            out.push_str(&format!(
                "{tag} {:<20} {}\n",
                check.label,
                check.detail.trim()
            ));
            if let Some(hint) = &check.hint {
                out.push_str(&format!("                         öneri: {hint}\n"));
            }
        }
        out.push_str(&format!(
            "\nÖzet: {} tamam, {} uyarı, {} hata{}\n",
            self.summary.ok,
            self.summary.warn,
            self.summary.fail,
            if self.ok {
                ""
            } else {
                " — sorunları giderip tekrar deneyin"
            }
        ));
        out
    }

    /// Makine okunur JSON raporu.
    pub fn render_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }
}

fn check(
    id: &'static str,
    label: &'static str,
    status: CheckStatus,
    detail: impl Into<String>,
    hint: Option<&str>,
) -> Check {
    Check {
        id,
        label,
        status,
        detail: detail.into(),
        hint: hint.map(str::to_string),
    }
}

fn find_binary(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn check_config() -> (Check, Option<UsakPaths>) {
    match UsakPaths::from_env() {
        Ok(paths) => match paths.database_path() {
            Ok(database) => {
                let detail = format!(
                    "socket={} | veritabanı={}",
                    paths.socket_path().display(),
                    database.display()
                );
                (
                    check("config", "Yapılandırma", CheckStatus::Ok, detail, None),
                    Some(paths),
                )
            }
            Err(error) => (
                check(
                    "config",
                    "Yapılandırma",
                    CheckStatus::Fail,
                    format!("veritabanı yolu geçersiz: {error}"),
                    Some("USAK_DB_PATH mutlak bir yol olmalı veya tanımsız bırakılmalı"),
                ),
                Some(paths),
            ),
        },
        Err(error) => (
            check(
                "config",
                "Yapılandırma",
                CheckStatus::Fail,
                format!("ortam değişkenleri geçersiz: {error}"),
                Some("XDG_RUNTIME_DIR ve HOME tanımlı, mutlak yollar olmalı"),
            ),
            None,
        ),
    }
}

fn check_daemon(paths: Option<&UsakPaths>) -> Check {
    let Some(paths) = paths else {
        return check(
            "daemon",
            "Daemon",
            CheckStatus::Warn,
            "yol çözülemediği için kontrol edilemedi",
            None,
        );
    };
    match usak_ipc::health_check(paths.socket_path(), HEALTH_TIMEOUT) {
        Ok(health) => check(
            "daemon",
            "Daemon",
            CheckStatus::Ok,
            format!(
                "çalışıyor: pid={} sürüm={} uptime={} sn",
                health.pid,
                health.version,
                health.uptime_ms / 1000
            ),
            None,
        ),
        Err(error) => check(
            "daemon",
            "Daemon",
            CheckStatus::Warn,
            format!("çalışmıyor: {error}"),
            Some("Başlatın: cargo run -p usakd"),
        ),
    }
}

fn check_display() -> Check {
    let wayland = std::env::var("WAYLAND_DISPLAY")
        .ok()
        .filter(|v| !v.is_empty());
    let x11 = std::env::var("DISPLAY").ok().filter(|v| !v.is_empty());
    match (wayland, x11) {
        (Some(display), _) => check(
            "display",
            "Görüntü sunucusu",
            CheckStatus::Ok,
            format!("Wayland ({display})"),
            None,
        ),
        (None, Some(display)) => check(
            "display",
            "Görüntü sunucusu",
            CheckStatus::Warn,
            format!("X11 ({display}) — widget şu an KDE Wayland layer-shell hedefliyor"),
            Some("Wayland oturumu veya KDE Plasma 6 önerilir"),
        ),
        (None, None) => check(
            "display",
            "Görüntü sunucusu",
            CheckStatus::Warn,
            "WAYLAND_DISPLAY ve DISPLAY tanımlı değil (başsız ortam)",
            Some("Masaüstü widget'ı için bir Wayland/X11 oturumunda çalıştırın"),
        ),
    }
}

fn check_desktop() -> Check {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let sessions = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    if desktop.to_ascii_lowercase().contains("kde") {
        check(
            "desktop",
            "Masaüstü oturumu",
            CheckStatus::Ok,
            format!(
                "{}{} — KDE: layer-shell widget ve KGlobalAccel kısayolu destekleniyor",
                if desktop.is_empty() { "KDE" } else { &desktop },
                if sessions.is_empty() {
                    String::new()
                } else {
                    format!(" ({sessions})")
                }
            ),
            None,
        )
    } else {
        check(
            "desktop",
            "Masaüstü oturumu",
            CheckStatus::Warn,
            format!(
                "{} — widget/global kısayol şu an KDE'ye özel (issue #2)",
                if desktop.is_empty() {
                    "bilinmeyen masaüstü"
                } else {
                    &desktop
                }
            ),
            Some("GNOME/XFCE/COSMIC/Cinnamon/Hyprland desteği için issue #2'ye katkı verin"),
        )
    }
}

fn check_opencode() -> Check {
    let report = usak_adapter_opencode::discovery::discover_report(None);
    match report.binary {
        Some(binary) => match report.auth_state {
            AuthState::Authenticated => check(
                "opencode",
                "OpenCode",
                CheckStatus::Ok,
                format!(
                    "{} (v{}, kimlik doğrulama tamam)",
                    binary.path.display(),
                    binary.version.trim_start_matches('v')
                ),
                None,
            ),
            _ => check(
                "opencode",
                "OpenCode",
                CheckStatus::Warn,
                format!(
                    "{} (v{}, kimlik doğrulama gerekli)",
                    binary.path.display(),
                    binary.version.trim_start_matches('v')
                ),
                Some("opencode auth login"),
            ),
        },
        None => check(
            "opencode",
            "OpenCode",
            CheckStatus::Fail,
            report
                .last_error
                .unwrap_or_else(|| "opencode bulunamadı".to_string()),
            Some("OpenCode kurun veya USAK_OPENCODE_PATH ile yol belirtin"),
        ),
    }
}

fn check_stt() -> Check {
    match usak_stt::discover_stt_runtime() {
        Ok(paths) => check(
            "stt",
            "STT (Whisper)",
            CheckStatus::Ok,
            format!(
                "{} | model={}",
                paths.server_binary.display(),
                paths.model_path.display()
            ),
            None,
        ),
        Err(error) => check(
            "stt",
            "STT (Whisper)",
            CheckStatus::Warn,
            error.to_string(),
            Some("USAK_WHISPER_SERVER ve USAK_WHISPER_MODEL ayarlayın veya Dikte kurulumunu kullanın"),
        ),
    }
}

fn check_tts() -> Check {
    let provider_name = std::env::var("USAK_TTS_PROVIDER")
        .unwrap_or_else(|_| "piper".to_string())
        .to_ascii_lowercase();
    if provider_name != "piper" && provider_name != "local" {
        let is_edge = matches!(provider_name.as_str(), "edge" | "edge-tts" | "microsoft");
        let privacy = if is_edge {
            "Yanıt metni Microsoft çevrimiçi servisine gider (anahtarsız); yerel için USAK_TTS_PROVIDER=piper"
        } else {
            "Yanıt metni seçilen TTS sağlayıcısına gider; yerel için USAK_TTS_PROVIDER=piper"
        };
        let suggestion = if is_edge {
            "USAK_EDGE_PYTHONPATH içinde edge_tts paketi ve ffmpeg gerekli"
        } else {
            "OPENAI_API_KEY / USAK_OPENAI_API_KEY ayarlayın veya USAK_TTS_PROVIDER=piper seçin"
        };
        return match usak_tts::discover_tts() {
            Ok(provider) => check(
                "tts",
                "TTS (uzak)",
                CheckStatus::Ok,
                format!(
                    "{} ({} Hz, opt-in)",
                    provider.name(),
                    provider.sample_rate()
                ),
                Some(privacy),
            ),
            Err(error) => check(
                "tts",
                "TTS (uzak)",
                CheckStatus::Warn,
                error.to_string(),
                Some(suggestion),
            ),
        };
    }
    let piper = match usak_tts::discover_piper() {
        Ok(piper) => piper,
        Err(error) => {
            return check(
                "tts",
                "TTS (Piper)",
                CheckStatus::Warn,
                error.to_string(),
                Some("USAK_PIPER_MODEL / USAK_PIPER_PYTHONPATH ayarlayın veya piper_tts kurulumunu yapın"),
            );
        }
    };
    let python = std::env::var_os("USAK_PIPER_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("python3"));
    let python_ok = if python.is_absolute() {
        python.is_file()
    } else {
        find_binary(&python.to_string_lossy()).is_some()
    };
    if !python_ok {
        return check(
            "tts",
            "TTS (Piper)",
            CheckStatus::Warn,
            format!("Python bulunamadı: {}", python.display()),
            Some("python3 kurun veya USAK_PIPER_PYTHON ile yol belirtin"),
        );
    }
    check(
        "tts",
        "TTS (Piper)",
        CheckStatus::Ok,
        format!(
            "model={} ({} Hz)",
            piper.model_path().display(),
            piper.sample_rate()
        ),
        None,
    )
}

fn check_audio_tools() -> Check {
    let required = ["pw-record", "pw-play", "wpctl"];
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|name| find_binary(name).is_none())
        .collect();
    if missing.is_empty() {
        check(
            "audio_tools",
            "Ses araçları",
            CheckStatus::Ok,
            "pw-record, pw-play, wpctl bulundu",
            None,
        )
    } else {
        check(
            "audio_tools",
            "Ses araçları",
            CheckStatus::Warn,
            format!("eksik: {}", missing.join(", ")),
            Some("PipeWire kurun (pipewire, pipewire-pulse, wireplumber)"),
        )
    }
}

fn check_characters() -> Check {
    let dir = usak_config::discover_characters_dir();
    if dir.is_empty() {
        return check(
            "characters",
            "Karakterler",
            CheckStatus::Warn,
            "karakter klasörü bulunamadı (orb görünümü kullanılacak)",
            Some("karakterler/ klasörüne PNG koyun veya USAK_CHARACTERS_DIR ayarlayın"),
        );
    }
    let count = std::fs::read_dir(Path::new(&dir))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    entry
                        .path()
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
                })
                .count()
        })
        .unwrap_or(0);
    if count == 0 {
        check(
            "characters",
            "Karakterler",
            CheckStatus::Warn,
            format!("{dir} içinde PNG yok"),
            Some("normal.png ve diğer durum PNG'lerini bu klasöre ekleyin"),
        )
    } else {
        check(
            "characters",
            "Karakterler",
            CheckStatus::Ok,
            format!("{dir} ({count} PNG)"),
            None,
        )
    }
}

/// Tüm teşhis kontrollerini çalıştırır.
pub fn run_checks() -> Report {
    let (config, paths) = check_config();
    let checks = vec![
        config,
        check_daemon(paths.as_ref()),
        check_display(),
        check_desktop(),
        check_opencode(),
        check_stt(),
        check_tts(),
        check_audio_tools(),
        check_characters(),
    ];
    Report::new(checks)
}

/// `usakd doctor [--json]` komut satırı girişi.
pub fn run_cli(args: &[String]) -> ExitCode {
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            other => {
                eprintln!("usakd doctor: bilinmeyen argüman: {other}");
                eprintln!("Kullanım: usakd doctor [--json]");
                return ExitCode::FAILURE;
            }
        }
    }
    let report = run_checks();
    if json {
        println!("{}", report.render_json());
    } else {
        print!("{}", report.render_text());
    }
    if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_summary_and_exit_status() {
        let report = Report::new(vec![
            check("a", "A", CheckStatus::Ok, "tamam", None),
            check("b", "B", CheckStatus::Warn, "uyarı", Some("öneri")),
        ]);
        assert!(report.ok);
        assert_eq!(report.summary.ok, 1);
        assert_eq!(report.summary.warn, 1);
        assert_eq!(report.summary.fail, 0);
        let text = report.render_text();
        assert!(text.contains("[ OK ]"));
        assert!(text.contains("[WARN]"));
        assert!(text.contains("öneri: öneri"));
    }

    #[test]
    fn fail_marks_report_not_ok_and_serializes_lowercase() {
        let report = Report::new(vec![check("x", "X", CheckStatus::Fail, "bozuk", None)]);
        assert!(!report.ok);
        let json: serde_json::Value = serde_json::from_str(&report.render_json()).unwrap();
        assert_eq!(json["ok"], false);
        assert_eq!(json["checks"][0]["status"], "fail");
        assert_eq!(json["summary"]["fail"], 1);
    }
}
