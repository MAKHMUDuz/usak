# ADR 0005 — Wayland `wp_cursor_shape_v1` artı imleç hatası için geçici çözüm

**Durum:** Kabul edildi (hata düzeltmesi)
**Tarih:** 2026-12-26

## Bağlam

KDE Plasma 6.8.4 (KWin 6.8.4) + Qt 6.12.1 ortamında USAK açıldığında fare imleci
artı/crosshair (seçim imleci) olarak görünüyordu. `WAYLAND_DEBUG=1` ile yapılan
inceleme:

- USAK uygulaması `wp_cursor_shape_manager_v1` bağlıyor ve pointer enter'da
  `wp_cursor_shape_device_v1.set_shape(..., 1)` gönderiyor; protokolde `1`
  `default` (ok) şeklidir. Uygulama QML'inde hiçbir `cursorShape` ayarı yoktur.
- Aynı pencere **aktifken** KWin normal oku çiziyor; pencere **aktif değilken**
  (başka bir pencere odakta, imleç USAK içeriğinin üzerindeyken) KWin
  `default` şekli artı/crosshair olarak çiziyor.
- Sade bir Qt Quick penceresiyle de aynı davranış yeniden üretildi: pencere
  aktifken ok, aktif değilken artı. `QT_WAYLAND_DISABLED_INTERFACES=wp_cursor_shape_manager_v1`
  ile Qt klasik `wl_pointer.set_cursor` + Xcursor bitmap yoluna dönünce pencere
  aktif olmasa da normal KDE tema oku çizildi.
- Sistemde cursor teması `ModernXP2` (boyut 64) olup `default`/`left_ptr`
  görüntüsü normal oktur; sorun temanın kendisinde değildir.

## Karar

`usak-desktop` başlarken, `QGuiApplication` ve Qt Wayland bağlantısı
kurulmadan önce `QT_WAYLAND_DISABLED_INTERFACES` ortam değişkenine
`wp_cursor_shape_manager_v1` eklenir (`merged` olarak; kullanıcının virgülle
ayırdığı diğer devre dışı arayüzleri korunur). Böylece uygulama KDE cursor
temasından Xcursor bitmap imlecini kullanır ve aktif/aktif olmayan durumda
da normal oku gösterir.

İlgili kod: `apps/usak-desktop/src/app.rs` (`merge_disabled_wayland_interfaces`,
`disable_cursor_shape_protocol`). Birim testleri: aynı dosyanın `tests` modu.

## Sonuçlar

- Artı/crosshair imleç hatası giderildi; imleç uygulama içinde normal oktur.
- Uygulama artık `wp_cursor_shape_v1` kullanmaz; imleç Qt tarafından KDE
  platform temasındaki Xcursor teması/boyutuyla çizilir. Kullanıcı çalışma
  zamanında cursor temasını değiştirirse uygulamanın yeniden başlatılması
  gerekir (KDE'de diğer Xcursor kullanan uygulamalarla aynı davranış).
- KWin/Qt düzeltmesi geldiğinde bu geçici çözüm kaldırılıp tekrar
  `wp_cursor_shape_v1` yoluna dönülmelidir; bunun için yükseltme sonrası
  aktif/aktif olmayan pencere imleç testi tekrarlanmalıdır.
