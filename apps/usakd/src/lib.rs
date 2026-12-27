//! `usakd` — USAK yerel daemon kütüphanesi.
//!
//! Masaüstü arayüzünden bağımsız süreçtir. Kullanıcıya özel Unix domain
//! socket üzerinden sağlık, ajan/oturum/sohbet, izin, ses ve olay akışı
//! hizmetlerini sunar.

pub mod daemon;
pub mod doctor;
pub mod service;
pub mod shutdown;
pub mod startup;
pub mod voice;

use thiserror::Error;

/// Daemon başlatma/çalışma hatası.
#[derive(Debug, Error)]
pub enum DaemonError {
    #[error(transparent)]
    Config(#[from] usak_config::ConfigError),
    #[error(transparent)]
    Startup(#[from] startup::StartupError),
    #[error(transparent)]
    Service(#[from] service::ServiceError),
    #[error("kalıcılık hatası: {0}")]
    Persistence(#[from] usak_persistence::PersistenceError),
    #[error("veri dizini hazırlanamadı ({path:?}): {source}")]
    DataDir {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
}
