# ADR 0003 — Qt 6 / Kirigami için CXX-Qt 0.10 ve statik QML modülü

**Durum:** Kabul edildi (PHASE 1)
**Tarih:** 2026-12-26

## Bağlam
Ürün gereksinimi native KDE arayüzü: Qt 6 + QML + Kirigami; iş mantığı Rust.
Ortamda Qt 6.12.1, Kirigami 6.33.0, qmake6/qml6 ve GCC 16.2.1 vardır;
`extra-cmake-modules` yoktur. KDE'nin Rust rehberi CXX-Qt kullanmaktadır.

## Karar
- CXX-Qt 0.10.0 ile `DaemonBridge` Rust QObject'i QML'e `org.jarvis.desktop`
  statik QML modülü üzerinden açıldı.
- Derleme tamamen Cargo + `cxx-qt-build` (`new_qml_module`,
  `link_qt_object_files`) ile yapılır; CMake/ECM PHASE 1'de gerekmez.
- QML dosyaları qrc'de derlenir, `qmlcachegen` ile ön-derlenir; ana pencere
  `Kirigami.AbstractApplicationWindow`, stil `org.kde.desktop`.
- Arka plan iş parçacığı `CxxQtThread::queue` ile Qt ana iş parçacığına
  güvenli biçimde durum aktarır.

## Sonuçlar
- ECM kurmadan derleme/çalıştırma mümkün; doğrudan `cargo run` ile native
  Wayland uygulaması açılıyor.
- CXX-Qt 0.10 API'si gençtir; sürüm `Cargo.lock` ile sabitlenmiştir.
- Masaüstü dağıtımı/paketlemesi ileride CMake+ECM veya doğrudan Cargo paket
  kurulumu ile ele alınacaktır.
