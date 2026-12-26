//! Daemon başlangıcı: güvenli runtime dizini, stale socket temizliği, bind.

use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream as StdUnixStream;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use jarvis_config::JarvisPaths;
use thiserror::Error;
use tokio::net::UnixListener;
use tracing::{debug, warn};

/// Başlatma hatası.
#[derive(Debug, Error)]
pub enum StartupError {
    #[error("çalışma dizini oluşturulamadı ({path:?}): {source}")]
    CreateRuntimeDir {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("çalışma dizini güvenli değil ({path:?}): {reason}")]
    UnsafeRuntimeDir { path: PathBuf, reason: String },
    #[error("socket üst dizini güvenli değil ({path:?}): {reason}")]
    UnsafeSocketParent { path: PathBuf, reason: String },
    #[error("socket yolu kullanılamaz ({path:?}): {reason}")]
    UnusableSocketPath { path: PathBuf, reason: String },
    #[error("başka bir jarvisd zaten çalışıyor ({path:?})")]
    AlreadyRunning { path: PathBuf },
    #[error("socket'e bağlanılamadı ({path:?}): {source}")]
    Bind {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("socket izinleri ayarlanamadı ({path:?}): {source}")]
    SetPermissions {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// Başarıyla bind edilmiş daemon ve socket temizleme muhafızı.
pub struct BoundDaemon {
    pub listener: UnixListener,
    pub started_at: DateTime<Utc>,
    pub socket_path: PathBuf,
    pub cleanup: SocketCleanup,
}

/// Kapanışta yalnızca socket ise dosyayı kaldıran RAII muhafızı.
pub struct SocketCleanup {
    path: PathBuf,
}

impl Drop for SocketCleanup {
    fn drop(&mut self) {
        let Ok(metadata) = fs::symlink_metadata(&self.path) else {
            return;
        };
        if metadata.file_type().is_socket() {
            if let Err(error) = fs::remove_file(&self.path) {
                warn!(
                    socket = %self.path.display(),
                    error = %error,
                    "socket dosyası kaldırılamadı"
                );
            } else {
                debug!(socket = %self.path.display(), "socket dosyası kaldırıldı");
            }
        } else {
            warn!(
                socket = %self.path.display(),
                "socket yolu artık bir socket değil; dokunulmadı"
            );
        }
    }
}

/// Çalışma zamanı dizinini hazırlar, stale socket'i güvenle kaldırır ve dinler.
pub struct Startup;

impl Startup {
    pub async fn bind(paths: JarvisPaths) -> Result<BoundDaemon, StartupError> {
        prepare_runtime_dir(paths.runtime_dir())?;
        ensure_socket_parent(&paths)?;
        prepare_socket_path(paths.socket_path())?;

        let socket_path = paths.socket_path().to_path_buf();
        let listener = UnixListener::bind(&socket_path).map_err(|source| match source.kind() {
            io::ErrorKind::AddrInUse => StartupError::AlreadyRunning {
                path: socket_path.clone(),
            },
            _ => StartupError::Bind {
                path: socket_path.clone(),
                source,
            },
        })?;

        // Bind başarılı olduğu andan itibaren hata durumunda socket temizlenir.
        let cleanup = SocketCleanup {
            path: socket_path.clone(),
        };

        fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o600)).map_err(|source| {
            StartupError::SetPermissions {
                path: socket_path.clone(),
                source,
            }
        })?;

        Ok(BoundDaemon {
            listener,
            started_at: Utc::now(),
            socket_path,
            cleanup,
        })
    }
}

fn current_euid() -> u32 {
    // SAFETY: geteuid() yalnızca çağıranın etkin kullanıcı kimliğini okur ve
    // herhangi bir bellek/thread güvenliği önkoşulu yoktur.
    unsafe { libc::geteuid() }
}

fn prepare_runtime_dir(dir: &Path) -> Result<(), StartupError> {
    match fs::symlink_metadata(dir) {
        Ok(metadata) => {
            validate_runtime_dir_metadata(dir, &metadata)?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)
                .map_err(|source| StartupError::CreateRuntimeDir {
                    path: dir.to_path_buf(),
                    source,
                })?;
        }
        Err(source) => {
            return Err(StartupError::UnsafeRuntimeDir {
                path: dir.to_path_buf(),
                reason: format!("durum okunamadı: {source}"),
            });
        }
    }

    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|source| {
        StartupError::UnsafeRuntimeDir {
            path: dir.to_path_buf(),
            reason: format!("0700 izinleri uygulanamadı: {source}"),
        }
    })?;

    debug!(runtime_dir = %dir.display(), "çalışma dizini hazır (0700)");
    Ok(())
}

fn validate_runtime_dir_metadata(dir: &Path, metadata: &fs::Metadata) -> Result<(), StartupError> {
    if metadata.file_type().is_symlink() {
        return Err(StartupError::UnsafeRuntimeDir {
            path: dir.to_path_buf(),
            reason: "symlink kabul edilmez".to_string(),
        });
    }
    if !metadata.is_dir() {
        return Err(StartupError::UnsafeRuntimeDir {
            path: dir.to_path_buf(),
            reason: "bir dizin değil".to_string(),
        });
    }
    if metadata.uid() != current_euid() {
        return Err(StartupError::UnsafeRuntimeDir {
            path: dir.to_path_buf(),
            reason: format!(
                "sahibi uid {}; beklenen uid {}",
                metadata.uid(),
                current_euid()
            ),
        });
    }
    Ok(())
}

fn ensure_socket_parent(paths: &JarvisPaths) -> Result<(), StartupError> {
    let socket_path = paths.socket_path();
    let parent = socket_path
        .parent()
        .ok_or_else(|| StartupError::UnusableSocketPath {
            path: socket_path.to_path_buf(),
            reason: "socket yolunun üst dizini yok".to_string(),
        })?;

    if parent == paths.runtime_dir() {
        return Ok(());
    }

    let metadata =
        fs::symlink_metadata(parent).map_err(|source| StartupError::UnsafeSocketParent {
            path: parent.to_path_buf(),
            reason: format!("üst dizin okunamadı: {source}"),
        })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(StartupError::UnsafeSocketParent {
            path: parent.to_path_buf(),
            reason: "symlink veya dizin değil".to_string(),
        });
    }
    if metadata.uid() != current_euid() {
        return Err(StartupError::UnsafeSocketParent {
            path: parent.to_path_buf(),
            reason: "üst dizin başka bir kullanıcıya ait".to_string(),
        });
    }
    Ok(())
}

fn prepare_socket_path(socket_path: &Path) -> Result<(), StartupError> {
    let metadata = match fs::symlink_metadata(socket_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(StartupError::UnusableSocketPath {
                path: socket_path.to_path_buf(),
                reason: format!("durum okunamadı: {error}"),
            });
        }
    };

    if metadata.file_type().is_symlink() {
        return Err(StartupError::UnusableSocketPath {
            path: socket_path.to_path_buf(),
            reason: "symlink kabul edilmez".to_string(),
        });
    }
    if !metadata.file_type().is_socket() {
        return Err(StartupError::UnusableSocketPath {
            path: socket_path.to_path_buf(),
            reason: "mevcut dosya bir socket değil".to_string(),
        });
    }
    if metadata.uid() != current_euid() {
        return Err(StartupError::UnusableSocketPath {
            path: socket_path.to_path_buf(),
            reason: "socket başka bir kullanıcıya ait".to_string(),
        });
    }

    match StdUnixStream::connect(socket_path) {
        Ok(_stream) => Err(StartupError::AlreadyRunning {
            path: socket_path.to_path_buf(),
        }),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
            ) =>
        {
            warn!(
                socket = %socket_path.display(),
                "eski (stale) socket bulundu; kaldırılıyor"
            );
            fs::remove_file(socket_path).map_err(|source| StartupError::UnusableSocketPath {
                path: socket_path.to_path_buf(),
                reason: format!("stale socket kaldırılamadı: {source}"),
            })
        }
        Err(error) => Err(StartupError::UnusableSocketPath {
            path: socket_path.to_path_buf(),
            reason: format!("socket yanıt vermedi: {error}"),
        }),
    }
}
