//! JARVIS yapılandırılmış günlük başlatma.
//!
//! Günlükler stderr'e yazılır. `JARVIS_LOG` ortam değişkeni `EnvFilter`
//! sözdizimiyle (ör. `debug`, `info,jarvis_ipc=trace`) filtreyi belirler.
//! Kimlik bilgileri, token'lar ve ham ses içeriği loglanmamalıdır.

use thiserror::Error;
use tracing_subscriber::EnvFilter;

/// Günlük başlatma hatası.
#[derive(Debug, Error)]
pub enum LoggingError {
    #[error("günlük başlatılamadı: {0}")]
    Init(String),
}

/// `service` adıyla ve `default_filter` varsayılanıyla günlük sistemini başlatır.
///
/// Süreç başına yalnızca bir kez çağrılmalıdır. İkinci çağrı hata döndürür.
pub fn init(service: &'static str, default_filter: &str) -> Result<(), LoggingError> {
    let filter = build_filter(std::env::var("JARVIS_LOG").ok(), default_filter);
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_ansi(false)
        .with_writer(std::io::stderr)
        .finish();

    tracing::subscriber::set_global_default(subscriber)
        .map_err(|error| LoggingError::Init(error.to_string()))?;

    tracing::debug!(service, "günlük başlatıldı");
    Ok(())
}

/// `JARVIS_LOG` geçerliyse onu, değilse `default_filter`'ı kullanır.
fn build_filter(env_filter: Option<String>, default_filter: &str) -> EnvFilter {
    match env_filter {
        Some(value) if !value.trim().is_empty() => {
            EnvFilter::try_new(&value).unwrap_or_else(|_| EnvFilter::new(default_filter))
        }
        _ => EnvFilter::new(default_filter),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_env_filter_is_used() {
        let filter = build_filter(Some("debug".to_string()), "info");
        assert_eq!(filter.to_string(), "debug");
    }

    #[test]
    fn invalid_or_empty_env_filter_falls_back_to_default() {
        assert_eq!(
            build_filter(Some("".to_string()), "info").to_string(),
            "info"
        );
        assert_eq!(build_filter(None, "info").to_string(), "info");
        // Geçersiz yönerge sessizce paniğe dönüşmez; varsayılana düşer.
        let fallback = build_filter(Some("not a filter =".to_string()), "warn");
        assert!(!fallback.to_string().is_empty());
    }
}
