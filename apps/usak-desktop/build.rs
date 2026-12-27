use std::path::{Path, PathBuf};
use std::process::Command;

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn run_pkg_config(args: &[&str]) -> Option<String> {
    let output = Command::new("pkg-config").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn command_stdout(command: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(command).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn is_qt6_moc(path: &Path) -> bool {
    match Command::new(path).arg("--version").output() {
        Ok(output) if output.status.success() => {
            let mut version = String::from_utf8_lossy(&output.stdout).into_owned();
            version.push_str(&String::from_utf8_lossy(&output.stderr));
            version.trim_start().starts_with("moc 6")
        }
        _ => false,
    }
}

fn find_qt6_moc() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(moc) = std::env::var_os("MOC") {
        candidates.push(PathBuf::from(moc));
    }
    for var in ["libexecdir", "host_bins"] {
        if let Some(dir) = run_pkg_config(&[&format!("--variable={var}"), "Qt6Core"]) {
            if !dir.is_empty() {
                candidates.push(Path::new(&dir).join("moc"));
            }
        }
    }
    for qmake in ["qmake6", "qmake"] {
        for var in ["QT_HOST_LIBEXECS", "QT_HOST_BINS"] {
            if let Some(dir) = command_stdout(qmake, &["-query", var]) {
                if !dir.is_empty() {
                    candidates.push(Path::new(&dir).join("moc"));
                }
            }
        }
    }
    for dir in [
        "/usr/lib/qt6",
        "/usr/lib/qt6/libexec",
        "/usr/lib64/qt6",
        "/usr/lib64/qt6/libexec",
        "/usr/lib/x86_64-linux-gnu/qt6/libexec",
        "/usr/lib/aarch64-linux-gnu/qt6/libexec",
    ] {
        candidates.push(Path::new(dir).join("moc"));
    }
    for name in ["moc-qt6", "moc"] {
        candidates.push(PathBuf::from(name));
    }
    for candidate in &candidates {
        if is_qt6_moc(candidate) {
            return candidate.clone();
        }
    }
    panic!(
        "Qt6 moc bulunamadı (moc --version 'moc 6...' olmalı). MOC ortam değişkeniyle yol verin."
    );
}

fn parse_flag_values(flags: &str, prefix: &str) -> Vec<String> {
    flags
        .split_whitespace()
        .filter_map(|token| token.strip_prefix(prefix).map(str::to_string))
        .collect()
}

fn kf6_globalaccel_setup() -> (bool, Vec<String>, Vec<String>) {
    let cflags = run_pkg_config(&["--cflags", "KF6GlobalAccel"]).unwrap_or_default();
    let libs = run_pkg_config(&["--libs", "KF6GlobalAccel"]).unwrap_or_default();
    let mut includes = parse_flag_values(&cflags, "-I");
    if Path::new("/usr/include/KF6/KGlobalAccel/KGlobalAccel").exists() {
        includes.push("/usr/include/KF6/KGlobalAccel".to_string());
    }
    let mut libraries = parse_flag_values(&libs, "-l");
    if libraries.is_empty() && Path::new("/usr/lib/libKF6GlobalAccel.so").exists() {
        libraries.push("KF6GlobalAccel".to_string());
    }
    let have_header = includes
        .iter()
        .any(|dir| Path::new(dir).join("KGlobalAccel").exists());
    let have_library = libraries.iter().any(|lib| lib == "KF6GlobalAccel");
    (have_header && have_library, includes, libraries)
}

fn compile_global_shortcut() {
    let (have_kglobalaccel, kf6_includes, kf6_libraries) = kf6_globalaccel_setup();
    let cflags = run_pkg_config(&["--cflags", "Qt6Gui", "Qt6Core", "Qt6DBus"]);
    let libs = run_pkg_config(&["--libs", "Qt6DBus"]);

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .file("native/global_shortcut.cpp")
        .file("native/character_trim.cpp")
        .flag_if_supported("-std=c++17")
        .flag("-fPIC")
        .define("QT_GUI_LIB", None)
        .define("QT_CORE_LIB", None)
        .define("QT_DBUS_LIB", None)
        .define(
            "USAK_HAVE_KGLOBALACCEL",
            if have_kglobalaccel { "1" } else { "0" },
        );

    let mut includes = cflags
        .as_deref()
        .map(|flags| parse_flag_values(flags, "-I"))
        .unwrap_or_default();
    if includes.is_empty() {
        // pkg-config yoksa yaygın Qt6 kurulum dizinleri.
        includes.extend(
            [
                "/usr/include/qt6",
                "/usr/include/qt6/QtCore",
                "/usr/include/qt6/QtGui",
                "/usr/include/qt6/QtDBus",
            ]
            .into_iter()
            .map(str::to_string),
        );
    }
    if have_kglobalaccel {
        includes.extend(kf6_includes);
    }
    for include in includes {
        build.include(include);
    }

    // `Q_OBJECT` içeren global_shortcut.h için Qt6 moc çıktısını OUT_DIR'e üret.
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let moc_output = out_dir.join("global_shortcut_moc.cpp");
    let moc = find_qt6_moc();
    let status = Command::new(&moc)
        .arg("native/global_shortcut.h")
        .arg("-o")
        .arg(&moc_output)
        .status()
        .unwrap_or_else(|error| panic!("Qt6 moc çalıştırılamadı ({}): {error}", moc.display()));
    assert!(
        status.success(),
        "moc global_shortcut.h başarısız ({})",
        moc.display()
    );
    build.file(moc_output);
    build.compile("usak_global_shortcut");

    let mut linked_qt_dbus = false;
    for lib in libs
        .as_deref()
        .map(|flags| parse_flag_values(flags, "-l"))
        .unwrap_or_default()
    {
        println!("cargo:rustc-link-lib={lib}");
        if lib == "Qt6DBus" {
            linked_qt_dbus = true;
        }
    }
    if !linked_qt_dbus {
        println!("cargo:rustc-link-lib=Qt6DBus");
    }
    if have_kglobalaccel {
        for lib in kf6_libraries {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
    println!("cargo:rerun-if-changed=native/global_shortcut.cpp");
    println!("cargo:rerun-if-changed=native/global_shortcut.h");
    println!("cargo:rerun-if-changed=native/character_trim.cpp");
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
    println!("cargo:rerun-if-env-changed=MOC");
}

fn main() {
    compile_global_shortcut();
    let qml_files = [
        "qml/Main.qml",
        "qml/MainPage.qml",
        "qml/Navigation.qml",
        "qml/OverviewPage.qml",
        "qml/ConversationPage.qml",
        "qml/ConversationHistory.qml",
        "qml/WidgetView.qml",
        "qml/WidgetScene.qml",
        "qml/LayerShellWindow.qml",
        "qml/FallbackWidgetWindow.qml",
        "qml/UsakTheme.qml",
        "qml/UsakIcon.qml",
        "qml/AgentPage.qml",
        "qml/SettingsPage.qml",
        "qml/PhaseNotice.qml",
    ];

    CxxQtBuilder::new_qml_module(QmlModule::new("org.usak.desktop").qml_files(qml_files))
        .qrc_resources(["qml/assets/arch.svg", "qml/assets/skull.svg"])
        .files([
            "src/bridge/daemon_bridge.rs",
            "src/bridge/platform_bridge.rs",
            "src/bridge/workspace_bridge.rs",
        ])
        .build();
}
