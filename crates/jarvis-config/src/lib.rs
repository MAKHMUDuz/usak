//! JARVIS çalışma zamanı ve yapılandırma yolları.
//!
//! Bu crate yalnızca yol çözümleme sorumluluğuna sahiptir. Yapılandırma
//! dosyası/TOML ayarları ilgili ürün fazında (Settings) eklenecektir.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use thiserror::Error;

/// Uygulama dizini adı (`$XDG_RUNTIME_DIR/jarvis`, `~/.config/jarvis`).
pub const APP_DIR_NAME: &str = "jarvis";
/// Varsayılan daemon socket dosyası adı.
pub const SOCKET_FILE_NAME: &str = "jarvisd.sock";
/// Socket yolunu geçici olarak geçersiz kılan ortam değişkeni (test/geliştirme).
pub const SOCKET_ENV: &str = "JARVIS_SOCKET";
/// Linux `sockaddr_un.sun_path` 108 bayttır ve sonlandırıcı NUL içerir.
pub const MAX_UNIX_SOCKET_PATH_BYTES: usize = 107;

/// Yapılandırma/yol çözümleme hatası.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("{name} ortam değişkeni tanımlı değil veya boş")]
    MissingEnv { name: &'static str },
    #[error("{name} mutlak bir yol olmalı: {value:?}")]
    NotAbsolute { name: &'static str, value: PathBuf },
    #[error("Unix socket yolu çok uzun: {actual} bayt (en fazla {max}): {path:?}")]
    SocketPathTooLong {
        path: PathBuf,
        actual: usize,
        max: usize,
    },
}

/// JARVIS süreçlerinin kullandığı türetilmiş yollar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JarvisPaths {
    runtime_dir: PathBuf,
    config_dir: PathBuf,
    socket_path: PathBuf,
}

impl JarvisPaths {
    /// Süreç ortamından (`XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME`, `HOME`,
    /// `JARVIS_SOCKET`) yolları çözer.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::resolve(
            std::env::var_os("XDG_RUNTIME_DIR"),
            std::env::var_os("XDG_CONFIG_HOME"),
            std::env::var_os("HOME"),
            std::env::var_os(SOCKET_ENV),
        )
    }

    /// Test edilebilir saf çözümleyici.
    ///
    /// `XDG_RUNTIME_DIR` zorunludur ve mutlak olmalıdır; `/tmp` gibi paylaşılan
    /// dizinlere sessiz geri dönüş yapılmaz.
    pub fn resolve(
        runtime_dir: Option<OsString>,
        config_home: Option<OsString>,
        home: Option<OsString>,
        socket_override: Option<OsString>,
    ) -> Result<Self, ConfigError> {
        let runtime_base = require_absolute(
            require_non_empty(runtime_dir, "XDG_RUNTIME_DIR")?,
            "XDG_RUNTIME_DIR",
        )?;
        let runtime_dir = runtime_base.join(APP_DIR_NAME);

        let config_dir = match non_empty(config_home) {
            Some(config_home) => {
                require_absolute(config_home, "XDG_CONFIG_HOME")?.join(APP_DIR_NAME)
            }
            None => require_absolute(require_non_empty(home, "HOME")?, "HOME")?
                .join(".config")
                .join(APP_DIR_NAME),
        };

        let socket_path = match non_empty(socket_override) {
            Some(socket) => require_absolute(socket, SOCKET_ENV)?,
            None => runtime_dir.join(SOCKET_FILE_NAME),
        };

        let socket_len = std::os::unix::ffi::OsStrExt::as_bytes(socket_path.as_os_str()).len();
        if socket_len > MAX_UNIX_SOCKET_PATH_BYTES {
            return Err(ConfigError::SocketPathTooLong {
                path: socket_path,
                actual: socket_len,
                max: MAX_UNIX_SOCKET_PATH_BYTES,
            });
        }

        Ok(Self {
            runtime_dir,
            config_dir,
            socket_path,
        })
    }

    /// Kullanıcıya özel çalışma zamanı dizini (`$XDG_RUNTIME_DIR/jarvis`).
    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }

    /// Kullanıcı yapılandırma dizini (`$XDG_CONFIG_HOME/jarvis`).
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Daemon Unix domain socket yolu.
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }
}

fn non_empty(value: Option<OsString>) -> Option<OsString> {
    value.filter(|v| !v.is_empty())
}

fn require_non_empty(value: Option<OsString>, name: &'static str) -> Result<OsString, ConfigError> {
    non_empty(value).ok_or(ConfigError::MissingEnv { name })
}

fn require_absolute(value: OsString, name: &'static str) -> Result<PathBuf, ConfigError> {
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(ConfigError::NotAbsolute { name, value: path })
    }
}
