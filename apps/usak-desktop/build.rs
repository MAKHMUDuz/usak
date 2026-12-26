use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    let qml_files = [
        "qml/Main.qml",
        "qml/MainPage.qml",
        "qml/Navigation.qml",
        "qml/OverviewPage.qml",
        "qml/ConversationPage.qml",
        "qml/WidgetView.qml",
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
