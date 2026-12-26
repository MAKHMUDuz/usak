//! Uygulama başlatma: QGuiApplication + QQmlApplicationEngine.

use std::env;
use std::process::ExitCode;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl};

const QML_ENTRY: &str = "qrc:/qt/qml/org/jarvis/desktop/qml/Main.qml";
const DESKTOP_FILE_NAME: &str = "org.jarvis.desktop";
const KDE_STYLE: &str = "org.kde.desktop";

pub fn run() -> ExitCode {
    if let Err(error) = jarvis_logging::init("jarvis-desktop", "info") {
        eprintln!("jarvis-desktop: günlük başlatılamadı: {error}");
    }
    tracing::info!("jarvis-desktop başlatılıyor");

    let mut app = QGuiApplication::new();
    if app.is_null() {
        tracing::error!("QGuiApplication oluşturulamadı");
        return ExitCode::FAILURE;
    }

    QGuiApplication::set_desktop_file_name(&QString::from(DESKTOP_FILE_NAME));

    if env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        QQuickStyle::set_style(&QString::from(KDE_STYLE));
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
