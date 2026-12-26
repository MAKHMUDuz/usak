//! `jarvisd` — JARVIS yerel daemon kütüphanesi.
//!
//! Masaüstü arayüzünden bağımsız süreçtir. PHASE 1'de yalnızca kullanıcıya
//! özel Unix domain socket üzerinden `health.get` sunar; oturum, ajan, ses ve
//! kalıcılık sorumlulukları sonraki fazlarda bu çekirdeğe eklenecektir.

pub mod service;
pub mod shutdown;
pub mod startup;

use thiserror::Error;

/// Daemon başlatma/çalışma hatası.
#[derive(Debug, Error)]
pub enum DaemonError {
    #[error(transparent)]
    Config(#[from] jarvis_config::ConfigError),
    #[error(transparent)]
    Startup(#[from] startup::StartupError),
    #[error(transparent)]
    Service(#[from] service::ServiceError),
}
