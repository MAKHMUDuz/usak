//! Uygulama başlatma: QGuiApplication + QQmlApplicationEngine.

use std::env;
use std::path::Path;
use std::process::ExitCode;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl};

const QML_ENTRY: &str = "qrc:/qt/qml/org/usak/desktop/qml/Main.qml";
const DESKTOP_FILE_NAME: &str = "org.usak.desktop";
const KDE_STYLE: &str = "org.kde.desktop";
const FALLBACK_STYLE: &str = "Fusion";

/// Qt Wayland'in cursor-shape-v1 protokolünü devre dışı bırakan ortam değişkeni.
/// Qt bu değişkeni virgülle ayrılmış arayüz adları listesi olarak okur.
const DISABLED_WAYLAND_INTERFACES_ENV: &str = "QT_WAYLAND_DISABLED_INTERFACES";
const CURSOR_SHAPE_INTERFACE: &str = "wp_cursor_shape_manager_v1";

extern "C" {
    /// KGlobalAccel ile `Ctrl+Alt+U` (kullanıcı değiştirebilir) kısayolunu
    /// kaydeder; basıldığında callback Qt ana iş parçacığında çağrılır.
    fn usak_global_shortcut_register(callback: extern "C" fn());
}

extern "C" fn global_shortcut_triggered() {
    std::thread::spawn(|| match crate::control::toggle_listen_from_env() {
        Ok(message) => tracing::info!(%message, "global kısayol: dinleme değiştirildi"),
        Err(error) => tracing::warn!(%error, "global kısayol: dinleme değiştirilemedi"),
    });
}

/// Mevcut `QT_WAYLAND_DISABLED_INTERFACES` değerine cursor-shape arayüzünü ekler.
///
/// KWin 6.8 + Qt 6.12'de `wp_cursor_shape_v1` üzerinden istenen `default` imleç,
/// pencere aktif değilken artı/crosshair olarak çiziliyor. Qt'nin KDE tema
/// imlecini (normal ok) kendi Xcursor bitmap yoluyla çizmesi için bu arayüzü
/// kapatıyoruz; kullanıcının eklediği diğer devre dışı arayüzler korunur.
fn merge_disabled_wayland_interfaces(current: Option<&str>) -> String {
    let current = current.unwrap_or_default();
    if current
        .split(',')
        .any(|interface| interface.trim() == CURSOR_SHAPE_INTERFACE)
    {
        return current.to_string();
    }
    let trimmed = current.trim_end_matches(',');
    if trimmed.trim().is_empty() {
        CURSOR_SHAPE_INTERFACE.to_string()
    } else {
        format!("{trimmed},{CURSOR_SHAPE_INTERFACE}")
    }
}

fn disable_cursor_shape_protocol() {
    let current = std::env::var(DISABLED_WAYLAND_INTERFACES_ENV).ok();
    let updated = merge_disabled_wayland_interfaces(current.as_deref());
    // QGuiApplication oluşturulmadan ve Qt Wayland bağlantısı kurulmadan önce
    // ayarlanmalı; bu noktada süreç tek iş parçacıklıdır.
    std::env::set_var(DISABLED_WAYLAND_INTERFACES_ENV, updated);
}

fn choose_quick_style(
    explicit_style: bool,
    kde_desktop: bool,
    kde_style_available: bool,
) -> Option<&'static str> {
    if explicit_style {
        return None;
    }
    if kde_desktop && kde_style_available {
        Some(KDE_STYLE)
    } else {
        Some(FALLBACK_STYLE)
    }
}

fn desktop_is_kde() -> bool {
    env::var("XDG_CURRENT_DESKTOP")
        .map(|desktop| {
            desktop
                .split(':')
                .any(|part| part.trim().eq_ignore_ascii_case("KDE"))
        })
        .unwrap_or(false)
}

fn kde_quick_style_available() -> bool {
    let mut roots: Vec<String> = env::var("QML_IMPORT_PATH")
        .map(|value| value.split(':').map(str::to_string).collect())
        .unwrap_or_default();
    roots.extend(
        [
            "/usr/lib/qt6/qml",
            "/usr/lib64/qt6/qml",
            "/usr/lib/x86_64-linux-gnu/qt6/qml",
            "/usr/lib/aarch64-linux-gnu/qt6/qml",
            "/usr/share/qt6/qml",
        ]
        .into_iter()
        .map(str::to_string),
    );
    roots
        .iter()
        .any(|root| Path::new(root).join("org/kde/qqc2desktopstyle").is_dir())
}

pub fn run() -> ExitCode {
    disable_cursor_shape_protocol();

    if let Err(error) = usak_logging::init("usak-desktop", "info") {
        eprintln!("usak-desktop: günlük başlatılamadı: {error}");
    }
    tracing::info!("usak-desktop başlatılıyor");

    let mut app = QGuiApplication::new();
    if app.is_null() {
        tracing::error!("QGuiApplication oluşturulamadı");
        return ExitCode::FAILURE;
    }

    QGuiApplication::set_desktop_file_name(&QString::from(DESKTOP_FILE_NAME));
    if app.as_mut().is_some() {
        app.as_mut()
            .unwrap()
            .set_organization_name(&QString::from("USAK"));
        app.as_mut()
            .unwrap()
            .set_organization_domain(&QString::from("usak.local"));
        app.as_mut()
            .unwrap()
            .set_application_name(&QString::from("usak-desktop"));
        app.as_mut()
            .unwrap()
            .set_application_display_name(&QString::from("USAK"));
    }

    if let Some(style) = choose_quick_style(
        env::var_os("QT_QUICK_CONTROLS_STYLE").is_some(),
        desktop_is_kde(),
        kde_quick_style_available(),
    ) {
        QQuickStyle::set_style(&QString::from(style));
    }

    // Sistem geneli kısayol: KGlobalAccel (KDE) — Ctrl+Alt+U varsayılan.
    // QCoreApplication adları yukarıda ayarlandıktan sonra kaydedilir.
    // SAFETY: QGuiApplication yaşıyor ve çağrı Qt ana iş parçacığında yapılıyor.
    unsafe {
        usak_global_shortcut_register(global_shortcut_triggered);
    }

    let mut engine = QQmlApplicationEngine::new();
    if engine.is_null() {
        tracing::error!("QQmlApplicationEngine oluşturulamadı");
        return ExitCode::FAILURE;
    }

    // Yükleme hatasında pencere hiç açılmadan yüksek çıkış koduyla sonlan.
    let _failure_guard = engine.as_mut().map(|engine| {
        engine.on_object_creation_failed(|_, _| {
            tracing::error!("QML kök nesnesi oluşturulamadı");
            std::process::exit(1);
        })
    });

    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(QML_ENTRY));
    }

    match app.as_mut() {
        Some(app) => ExitCode::from(app.exec().clamp(0, 255) as u8),
        None => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disables_cursor_shape_interface_when_env_is_unset() {
        assert_eq!(
            merge_disabled_wayland_interfaces(None),
            "wp_cursor_shape_manager_v1"
        );
        assert_eq!(
            merge_disabled_wayland_interfaces(Some("")),
            "wp_cursor_shape_manager_v1"
        );
        assert_eq!(
            merge_disabled_wayland_interfaces(Some("   ")),
            "wp_cursor_shape_manager_v1"
        );
    }

    #[test]
    fn selects_quick_control_style_by_desktop_without_kde_requirement() {
        assert_eq!(choose_quick_style(false, true, true), Some(KDE_STYLE));
        assert_eq!(choose_quick_style(false, true, false), Some(FALLBACK_STYLE));
        assert_eq!(choose_quick_style(false, false, true), Some(FALLBACK_STYLE));
        assert_eq!(choose_quick_style(true, true, true), None);
    }

    #[test]
    fn preserves_user_disabled_interfaces_and_appends_cursor_shape() {
        assert_eq!(
            merge_disabled_wayland_interfaces(Some("zwp_primary_selection_device_manager_v1")),
            "zwp_primary_selection_device_manager_v1,wp_cursor_shape_manager_v1"
        );
        assert_eq!(
            merge_disabled_wayland_interfaces(Some("zwp_foo,")),
            "zwp_foo,wp_cursor_shape_manager_v1"
        );
    }

    #[test]
    fn does_not_duplicate_cursor_shape_interface() {
        let existing = "zwp_foo, wp_cursor_shape_manager_v1";
        assert_eq!(merge_disabled_wayland_interfaces(Some(existing)), existing);
        assert_eq!(
            merge_disabled_wayland_interfaces(Some("wp_cursor_shape_manager_v1")),
            "wp_cursor_shape_manager_v1"
        );
    }
}
