use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn compile_global_shortcut() {
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .file("native/global_shortcut.cpp")
        .file("native/character_trim.cpp")
        .flag_if_supported("-std=c++17")
        .flag("-fPIC")
        .define("QT_GUI_LIB", None)
        .define("QT_CORE_LIB", None)
        .define("QT_DBUS_LIB", None);
    for include in [
        "/usr/include/qt6",
        "/usr/include/qt6/QtCore",
        "/usr/include/qt6/QtGui",
        "/usr/include/qt6/QtDBus",
        "/usr/include/KF6/KGlobalAccel",
    ] {
        build.include(include);
    }
    build.compile("usak_global_shortcut");
    println!("cargo:rustc-link-lib=KF6GlobalAccel");
    println!("cargo:rustc-link-lib=Qt6DBus");
    println!("cargo:rerun-if-changed=native/global_shortcut.cpp");
    println!("cargo:rerun-if-changed=native/character_trim.cpp");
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
        "qml/AgentPage.qml",
        "qml/SettingsPage.qml",
        "qml/PhaseNotice.qml",
    ];

    CxxQtBuilder::new_qml_module(QmlModule::new("org.usak.desktop").qml_files(qml_files))
        .qrc_resources(["qml/assets/arch.svg", "qml/assets/skull.svg"])
        .files([
            "src/bridge/daemon_bridge.rs",
            "src/bridge/workspace_bridge.rs",
        ])
        .build();
}
