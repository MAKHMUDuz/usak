//! USAK çalışma zamanı, yapılandırma ve veri yolları.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use thiserror::Error;

pub const APP_DIR_NAME: &str = "usak";
pub const SOCKET_FILE_NAME: &str = "usakd.sock";
pub const DATABASE_FILE_NAME: &str = "usak.db";
pub const SOCKET_ENV: &str = "USAK_SOCKET";
pub const DATABASE_ENV: &str = "USAK_DB_PATH";
/// Linux `sockaddr_un.sun_path` 108 bayttır ve sonlandırıcı NUL içerir.
pub const MAX_UNIX_SOCKET_PATH_BYTES: usize = 107;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsakPaths {
    runtime_dir: PathBuf,
    config_dir: PathBuf,
    data_dir: PathBuf,
    socket_path: PathBuf,
}

impl UsakPaths {
    /// Süreç ortamından tüm yolları çözer.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::resolve_with_data(
            std::env::var_os("XDG_RUNTIME_DIR"),
            std::env::var_os("XDG_CONFIG_HOME"),
            std::env::var_os("HOME"),
            std::env::var_os("XDG_DATA_HOME"),
            std::env::var_os(SOCKET_ENV),
        )
    }

    /// Test edilebilir çözümleyici (veri dizini HOME üzerinden türetilir).
    pub fn resolve(
        runtime_dir: Option<OsString>,
        config_home: Option<OsString>,
        home: Option<OsString>,
        socket_override: Option<OsString>,
    ) -> Result<Self, ConfigError> {
        Self::resolve_with_data(runtime_dir, config_home, home, None, socket_override)
    }

    /// Veri dizini açıkça verilebilen tam çözümleyici.
    ///
    /// `XDG_RUNTIME_DIR` zorunludur ve mutlak olmalıdır; paylaşılan `/tmp`
    /// gibi dizinlere sessiz geri dönüş yapılmaz.
    pub fn resolve_with_data(
        runtime_dir: Option<OsString>,
        config_home: Option<OsString>,
        home: Option<OsString>,
        data_home: Option<OsString>,
        socket_override: Option<OsString>,
    ) -> Result<Self, ConfigError> {
        let runtime_base = require_absolute(
            require_non_empty(runtime_dir, "XDG_RUNTIME_DIR")?,
            "XDG_RUNTIME_DIR",
        )?;
        let runtime_dir = runtime_base.join(APP_DIR_NAME);

        let home_path = match require_non_empty(home, "HOME") {
            Ok(home) => Some(require_absolute(home, "HOME")?),
            Err(error) => {
                if non_empty(config_home.clone()).is_none() {
                    return Err(error);
                }
                None
            }
        };

        let config_dir = match non_empty(config_home) {
            Some(config_home) => {
                require_absolute(config_home, "XDG_CONFIG_HOME")?.join(APP_DIR_NAME)
            }
            None => home_path
                .as_ref()
                .ok_or(ConfigError::MissingEnv { name: "HOME" })?
                .join(".config")
                .join(APP_DIR_NAME),
        };

        let data_dir = match non_empty(data_home) {
            Some(data_home) => require_absolute(data_home, "XDG_DATA_HOME")?.join(APP_DIR_NAME),
            None => home_path
                .as_ref()
                .ok_or(ConfigError::MissingEnv { name: "HOME" })?
                .join(".local")
                .join("share")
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
            data_dir,
            socket_path,
        })
    }

    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }

    /// Veritabanı yolu: `USAK_DB_PATH` mutlak yolu veya `data_dir/usak.db`.
    pub fn database_path(&self) -> Result<PathBuf, ConfigError> {
        match non_empty(std::env::var_os(DATABASE_ENV)) {
            Some(path) => require_absolute(path, DATABASE_ENV),
            None => Ok(self.data_dir.join(DATABASE_FILE_NAME)),
        }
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
