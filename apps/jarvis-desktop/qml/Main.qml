import QtQuick
import QtQuick.Controls as Controls
import org.kde.kirigami as Kirigami
import org.jarvis.desktop

Kirigami.AbstractApplicationWindow {
    id: root

    title: "JARVIS"
    visible: true
    width: Kirigami.Units.gridUnit * 64
    height: Kirigami.Units.gridUnit * 42
    minimumWidth: Kirigami.Units.gridUnit * 46
    minimumHeight: Kirigami.Units.gridUnit * 30

    DaemonBridge {
        id: daemon
    }

    MainPage {
        anchors.fill: parent
        bridge: daemon
    }

    Component.onCompleted: {
        daemon.ready()
        daemon.start()
    }
}
