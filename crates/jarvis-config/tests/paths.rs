use std::ffi::OsString;
use std::path::PathBuf;

use jarvis_config::{ConfigError, JarvisPaths, MAX_UNIX_SOCKET_PATH_BYTES};

fn os(value: &str) -> OsString {
    OsString::from(value)
}

#[test]
fn resolves_xdg_runtime_and_home_config_defaults() {
    let paths = JarvisPaths::resolve(
        Some(os("/run/user/1000")),
        None,
        Some(os("/home/tester")),
        None,
    )
    .expect("paths");

    assert_eq!(paths.runtime_dir(), PathBuf::from("/run/user/1000/jarvis"));
    assert_eq!(
        paths.config_dir(),
        PathBuf::from("/home/tester/.config/jarvis")
    );
    assert_eq!(
        paths.socket_path(),
        PathBuf::from("/run/user/1000/jarvis/jarvisd.sock")
    );
}

#[test]
fn xdg_config_home_takes_precedence_over_home() {
    let paths = JarvisPaths::resolve(
        Some(os("/run/user/1000")),
        Some(os("/mnt/config")),
        Some(os("/home/tester")),
        None,
    )
    .expect("paths");
    assert_eq!(paths.config_dir(), PathBuf::from("/mnt/config/jarvis"));
}

#[test]
fn empty_config_env_falls_back_to_home() {
    let paths = JarvisPaths::resolve(
        Some(os("/run/user/1000")),
        Some(os("")),
        Some(os("/home/tester")),
        None,
    )
    .expect("paths");
    assert_eq!(
        paths.config_dir(),
        PathBuf::from("/home/tester/.config/jarvis")
    );
}

#[test]
fn socket_override_must_be_absolute() {
    let paths = JarvisPaths::resolve(
        Some(os("/run/user/1000")),
        None,
        Some(os("/home/tester")),
        Some(os("/tmp/jarvis-test.sock")),
    )
    .expect("paths");
    assert_eq!(paths.socket_path(), PathBuf::from("/tmp/jarvis-test.sock"));

    let err = JarvisPaths::resolve(
        Some(os("/run/user/1000")),
        None,
        Some(os("/home/tester")),
        Some(os("relative.sock")),
    )
    .expect_err("relative socket must fail");
    assert!(matches!(
        err,
        ConfigError::NotAbsolute {
            name: "JARVIS_SOCKET",
            ..
        }
    ));
}

#[test]
fn runtime_dir_is_required_absolute_and_non_empty() {
    assert!(matches!(
        JarvisPaths::resolve(None, None, Some(os("/home/tester")), None),
        Err(ConfigError::MissingEnv {
            name: "XDG_RUNTIME_DIR"
        })
    ));
    assert!(matches!(
        JarvisPaths::resolve(Some(os("")), None, Some(os("/home/tester")), None),
        Err(ConfigError::MissingEnv {
            name: "XDG_RUNTIME_DIR"
        })
    ));
    assert!(matches!(
        JarvisPaths::resolve(
            Some(os("run/user/1000")),
            None,
            Some(os("/home/tester")),
            None
        ),
        Err(ConfigError::NotAbsolute {
            name: "XDG_RUNTIME_DIR",
            ..
        })
    ));
}

#[test]
fn missing_home_without_config_home_is_an_error() {
    assert!(matches!(
        JarvisPaths::resolve(Some(os("/run/user/1000")), None, None, None),
        Err(ConfigError::MissingEnv { name: "HOME" })
    ));
}

#[test]
fn rejects_unix_socket_path_longer_than_sun_path_limit() {
    let long_socket = format!("/{}", "a".repeat(MAX_UNIX_SOCKET_PATH_BYTES));
    let err = JarvisPaths::resolve(
        Some(os("/run/user/1000")),
        None,
        Some(os("/home/tester")),
        Some(OsString::from(long_socket)),
    )
    .expect_err("long socket must fail");
    match err {
        ConfigError::SocketPathTooLong { max, actual, .. } => {
            assert_eq!(max, MAX_UNIX_SOCKET_PATH_BYTES);
            assert!(actual > max);
        }
        other => panic!("beklenmeyen hata: {other:?}"),
    }
}
