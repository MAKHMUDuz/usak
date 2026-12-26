//! `jarvisd` giriş noktası.

use std::process::ExitCode;

use jarvis_config::JarvisPaths;
use jarvisd::startup::{BoundDaemon, Startup};
use jarvisd::{service, shutdown, DaemonError};
use tracing::{error, info};

#[tokio::main]
async fn main() -> ExitCode {
    if let Err(error) = jarvis_logging::init("jarvisd", "info") {
        eprintln!("jarvisd: günlük başlatılamadı: {error}");
        return ExitCode::FAILURE;
    }

    match run().await {
        Ok(()) => {
            info!("jarvisd temiz biçimde kapandı");
            ExitCode::SUCCESS
        }
        Err(error) => {
            error!(error = %error, "jarvisd hata ile sonlandı");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), DaemonError> {
    let paths = JarvisPaths::from_env()?;
    let BoundDaemon {
        listener,
        started_at,
        socket_path,
        cleanup,
    } = Startup::bind(paths).await?;

    info!(
        socket = %socket_path.display(),
        version = env!("CARGO_PKG_VERSION"),
        "jarvisd dinlemeye başladı"
    );

    let shutdown = shutdown::wait_for_shutdown_signal();
    let result = service::serve(listener, started_at, shutdown).await;

    // Kapanma sinyalinden sonra da dinleme yarısı kapatılır; socket dosyası
    // yalnızca bizim oluşturduğumuz durumdaysa kaldırılır.
    drop(cleanup);
    info!(socket = %socket_path.display(), "jarvisd socket temizlendi");
    result.map_err(DaemonError::from)
}
