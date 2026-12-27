# ADR 0015 — Linux masaüstü taşınabilirliği (KDE dışı masaüstleri, X11, portal kısayolu)

**Durum:** Kabul edildi ve uygulandı (gerçek oturum doğrulaması KDE Plasma 6
Wayland ile sınırlı; KDE dışı masaüstleri sahte oturum/sahte portal ile
doğrulandı)
**Tarih:** 2026-12-27
**İlgili:** issue #2, ADR 0009, ADR 0010

## Bağlam
Widget ve global kısayol KDE'ye özel üç bileşene bağlıydı:
`Kirigami` (uygulama penceresi, tema, ikonlar), `org.kde.layershell`
(yalnızca KDE/Wayland) ve KF6 `KGlobalAccel` (yalnızca KDE). GNOME, XFCE,
COSMIC, Cinnamon, Hyprland/wlroots, MATE, Mir veya X11 oturumunda uygulama
ya hiç açılamıyor ya da widget görünmüyor/kısayol çalışmıyordu. KDE Plasma 6
Wayland deneyimi bozulmadan kalmalıydı.

## Karar

### 1. QML'den Kirigami bağımlılığının kaldırılması
- `UsakTheme.qml`: `SystemPalette` tabanlı renkler, `textColor`,
  `smallSpacing=4`, `largeSpacing=8`, `gridUnit`; KDE'de sistem paleti,
  diğer masaüstlerinde Qt'nin varsayılan paleti kullanılır.
- `UsakIcon.qml`: `Kirigami.Icon` yerine unicode glif tabanlı hafif simge.
- 10 sayfa/bileşen `org.kde.kirigami` import ve kullanımlarından arındırıldı.
- `Main.qml` pencere kökü `Kirigami.AbstractApplicationWindow` yerine
  standart `QtQuick.Controls`/`QtQuick.Window` tabanlı penceredir.

### 2. Widget pencere arka ucu seçimi
- `PlatformBridge.widget_backend()` (`bridge/platform_bridge.rs`) kararı
  verir; `USAK_WIDGET_BACKEND=layer-shell|fallback` ile zorlanabilir.
- Wayland + desteklenen masaüstü (KDE dışı, layer-shell eklentisi varsa):
  `LayerShellWindow.qml` (`org.kde.layershell 1.0`, `LayerOverlay`,
  `scope: "dock"`, odak çalmama) yüklenir.
- GNOME, Ubuntu, Unity, Pantheon, KDE Plasma X11 veya X11 oturumu:
  `FallbackWidgetWindow.qml` — `FramelessWindowHint | WindowStaysOnTopHint |
  Tool | WindowDoesNotAcceptFocus`, sağ kenarda dikey konum; X11'de kenar
  konumu için ekran geometrisi kullanılır.
- Layer-shell eklentisi çalışma zamanında yoksa QML `Qt.createComponent`
  hatasını yakalayıp sessizce yedeğe düşer ve `backend="fallback"` loglar.

### 3. Quick Controls stili
- `QT_QUICK_CONTROLS_STYLE` ayarlıysa ona uyulur.
- KDE masaüstü + `org/kde/qqc2desktopstyle` kuruluysa `org.kde.desktop`
  (mevcut KDE görünümü korunur).
- Diğer tüm durumlarda `Fusion` (KDE Frameworks gerektirmez).

### 4. Global kısayol: önce XDG Desktop Portal, sonra KGlobalAccel
- `native/global_shortcut.cpp`: `org.freedesktop.portal.GlobalShortcuts`
  protokolü (Request/Response + `Activated` sinyali):
  `CreateSession` → `Response(session_handle)` → `BindShortcuts`
  (`toggle_listen`, `description: "USAK: Dinlemeyi Başlat/Durdur"`,
  `preferred_trigger: "CTRL+ALT+u"`) → `Response` → `Activated`.
  Çağrılar asenkron D-Bus ile yapılır; UI bloklanmaz.
- Portal yoksa/hata verirse: derleme sırasında KF6 `KGlobalAccel` bulunduysa
  eski davranış (`usak_toggle_listen`, `Ctrl+Alt+U`) korunur.
- İkisi de yoksa uyarı basılır ve kullanıcıya masaüstü ayarlarından
  `usak-desktop --toggle-listen` komutuna kısayol bağlaması önerilir.
- GNOME gibi pozisyonel portalın olmadığı masaüstlerinde bu CLI yolu
  belgelenmiş desteklenen yöntemdir (Custom Shortcut → komut).

### 5. Derleme ve paketleme taşınabilirliği
- `build.rs` Qt6 `moc`'u `MOC` env → `pkg-config --variable=libexecdir Qt6Core`
  → `qmake6 -query` → yaygın dizinler sırasıyla arar ve `moc 6...` sürümünü
  doğrular (Qt5 `moc 5.15` çakışması çözüldü).
- Qt include/lib bayrakları `pkg-config` (`Qt6Core`, `Qt6Gui`, `Qt6DBus`,
  `Qt6Qml` vb.) üzerinden alınır.
- `KF6GlobalAccel` başlık ve kütüphanesi yalnızca varsa derlenir/linklenir;
  yoksa `USAK_HAVE_KGLOBALACCEL=0` ile portal + CLI yolu kalır.
- Kirigami, breeze-icons, qqc2-desktop-style artık zorunlu derleme/çalışma
  bağımlılığı değildir; `layer-shell-qt` isteğe bağlıdır.

## Sonuçlar
- KDE Plasma 6 Wayland davranışı korunur (`org.kde.desktop` stili, layer-shell
  `scope: "dock"`, KWin Glass çerçevesizliği), ancak KDE artık zorunlu değil.
- Doğrulama:
  - `cargo test --workspace`: **98 test**, 0 başarısız (yeni `platform_bridge`
    3 testi + `choose_quick_style` 1 testi); `cargo clippy --workspace
    --all-targets -- -D warnings` ve `cargo fmt --all -- --check` temiz.
  - Sahte D-Bus portalı (`dbus-run-session` + Gio mock): `CreateSession` →
    `Response(session_handle)` → `BindShortcuts` → `Response(0)` →
    `Activated` → Rust callback → `global kısayol: dinleme değiştirilemedi`
    (test socket'i yokken beklenen daemon hatası) zinciri doğrulandı.
  - `KF6GlobalAccel` olmadan (`-DUSAK_HAVE_KGLOBALACCEL=0`) C++ dosyası
    sözdizimi/derleme kontrolünden geçti.
  - Gerçek KDE Wayland oturumunda izole `XDG_CONFIG_HOME` + `dbus-run-session`
    + sahte portal ile `USAK_WIDGET_BACKEND=layer-shell` ve `fallback`:
    ikisi de QML hatası olmadan açıldı (timeout 124), `widget arka ucu
    seçildi` logu ve portal tetikleme callback'i görüldü.
  - Offscreen QML yükleme testi GNOME (`XDG_CURRENT_DESKTOP=GNOME`) ve KDE
    olarak ayrı ayrı hatasız geçti.
- **Doğrulanmadı:** KDE dışı masaüstlerinin gerçek oturumlarında (GNOME,
  XFCE, COSMIC, Cinnamon, Hyprland/wlroots, MATE, Mir) görsel/etkileşim
  testi yapılmadı; sistem tepsisi (tray) entegrasyonu bu dilimde yoktur
  (sağ tık menüsü widget içindedir, `--toggle-listen` CLI yolu vardır).
  PulseAudio-only (PipeWire'sız) sistemlerde ses için `pw-record`/`pw-play`/
  `wpctl` gerekir; ayrı soyutlama ilerideki iştir.
