import QtQuick
import QtQuick.Controls as Controls
import org.kde.kirigami as Kirigami
import org.usak.desktop

Kirigami.AbstractApplicationWindow {
    id: root

    title: "USAK"
    visible: true
    width: Kirigami.Units.gridUnit * 64
    height: Kirigami.Units.gridUnit * 42
    minimumWidth: Kirigami.Units.gridUnit * 46
    minimumHeight: Kirigami.Units.gridUnit * 30

    DaemonBridge {
        id: daemon
    }

    WorkspaceBridge {
        id: workspace
    }

    MainPage {
        anchors.fill: parent
        bridge: daemon
        workspace: workspace
    }

    Component.onCompleted: {
        daemon.ready()
        daemon.start()
        workspace.start()
    }
}
