//! Kapanma sinyali yönetimi (SIGINT / SIGTERM).

use tracing::{info, warn};

/// SIGINT veya SIGTERM gelene kadar bekler.
pub async fn wait_for_shutdown_signal() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            warn!("SIGINT dinlenemedi");
            std::future::pending::<()>().await;
        }
    };

    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(error) => {
                warn!(error = %error, "SIGTERM dinlenemedi");
                std::future::pending::<()>().await;
            }
        }
    };

    tokio::select! {
        _ = ctrl_c => info!("SIGINT alındı"),
        _ = terminate => info!("SIGTERM alındı"),
    }
}
