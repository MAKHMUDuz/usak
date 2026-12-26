//! `usakd` giriş noktası.

use std::os::unix::fs::DirBuilderExt;
use std::process::ExitCode;
use std::sync::Arc;

use tracing::{error, info};
use usak_config::UsakPaths;
use usak_persistence::Persistence;
use usakd::daemon::DaemonState;
use usakd::startup::{BoundDaemon, Startup};
use usakd::{service, shutdown, DaemonError};

#[tokio::main]
async fn main() -> ExitCode {
    if let Err(error) = usak_logging::init("usakd", "info") {
        eprintln!("usakd: günlük başlatılamadı: {error}");
        return ExitCode::FAILURE;
    }

    match run().await {
        Ok(()) => {
            info!("usakd temiz biçimde kapandı");
            ExitCode::SUCCESS
        }
        Err(error) => {
            error!(error = %error, "usakd hata ile sonlandı");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), DaemonError> {
    let paths = UsakPaths::from_env()?;
    let BoundDaemon {
        listener,
        started_at,
        socket_path,
        cleanup,
    } = Startup::bind(paths.clone()).await?;

    let db_path = paths.database_path()?;
    if let Some(parent) = db_path.parent() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)
            .map_err(|source| DaemonError::DataDir {
                path: parent.to_path_buf(),
                source,
            })?;
    }
    let db = Arc::new(Persistence::open(&db_path)?);
    let state = DaemonState::new(paths, db);

    info!(
        socket = %socket_path.display(),
        database = %db_path.display(),
        version = env!("CARGO_PKG_VERSION"),
        "usakd dinlemeye başladı"
    );

    let shutdown = shutdown::wait_for_shutdown_signal();
    let result = service::serve(listener, started_at, Arc::clone(&state), shutdown).await;
    state.shutdown().await;

    // Kapanma sinyalinden sonra da dinleme yarısı kapatılır; socket dosyası
    // yalnızca bizim oluşturduğumuz durumdaysa kaldırılır.
    drop(cleanup);
    info!(socket = %socket_path.display(), "usakd socket temizlendi");
    result.map_err(DaemonError::from)
}
