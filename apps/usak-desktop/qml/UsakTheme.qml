import QtQuick

// KDE Frameworks'e bağlı olmayan tema köprüsü: renkler Qt'nin sistem
// paletinden gelir; açık/koyu tema ve GTK/Qt uyumlu masaüstlerinde çalışır.
SystemPalette {
    id: theme
    colorGroup: SystemPalette.Active

    readonly property bool isDark: (0.299 * window.r + 0.587 * window.g + 0.114 * window.b) < 0.5

    readonly property color textColor: windowText
    readonly property color backgroundColor: window
    readonly property color alternateBackgroundColor: alternateBase
    readonly property color highlightColor: highlight
    readonly property color highlightedTextColor: highlightedText
    readonly property color disabledTextColor: Qt.rgba(windowText.r, windowText.g, windowText.b, 0.45)
    readonly property color negativeTextColor: isDark ? "#ff6b6b" : "#c01c28"
    readonly property color neutralTextColor: isDark ? "#ffbe6b" : "#b85c00"
    readonly property color positiveTextColor: isDark ? "#5fd38d" : "#1b7f3b"
    readonly property color borderColor: Qt.rgba(windowText.r, windowText.g, windowText.b, 0.18)

    readonly property real gridUnit: Math.max(16, Math.round(Qt.application.font.pointSize * 1.8))
    readonly property real smallSpacing: 4
    readonly property real largeSpacing: 8
}
