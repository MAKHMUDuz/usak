# ADR 0009 — KDE Wayland masaüstü widget'ı (layer-shell, sağ kenar, tek pencere)

**Durum:** Kabul edildi ve uygulandı
**Tarih:** 2026-12-26

## Bağlam
Kullanıcı USAK'ın normal bir pencere olarak değil, masaüstünün sağ kenarında
duran, diğer pencerelerin üstünde kalan, basılı tutunca konuşulan ve altında
küçük yazılarla ne duyduğunu/ne söylediğini gösteren bir widget olarak
açılmasını istedi. Mevcut ayar/sohbet penceresi ise widget'a sağ tıklanıp
"Ayarlar" seçilince açılmalı. Görünüm (orb, Arch, kuru kafa, mikrofon, özel
görsel) değiştirilebilmeli.

Wayland'da normal istemciler pencere konumunu/katmanını kendileri
belirleyemez. Read-only kontrolde KWin oturumunun `zwlr_layer_shell_v1`
protokolünü **v5** olarak sunduğu ve `layer-shell-qt 6.8.4` QML modülünün
(`org.kde.layershell 1.0`) kurulu olduğu doğrulandı. Yeni sistem paketi
gerekmedi.

## Karar
- **QML kökü pencere değil:** `Main.qml` görünmez bir `Item`'dır; ortak
  `DaemonBridge` ve `WorkspaceBridge` burada yaşar. Altında iki `Window`:
  1. `Kirigami.AbstractApplicationWindow` (ayarlar/sohbet) — `visible: false`
     başlar; `onClosing` kapatmayı reddedip yalnızca gizler; `show()` ile
     açılır.
  2. `Window` (widget) — `org.kde.layershell` eklentili:
     `layer: LayerOverlay`, `anchors: AnchorRight | (üst/alt/orta)`,
     `exclusionZone: -1`, `margins`, `keyboardInteractivity:
     KeyboardInteractivityNone`, `activateOnShow: false`, `scope:
     "dock"` (2026-12-27'de `"usak-widget"` yerine; ADR 0010 ek notu),
     `color: "transparent"`. `wantsToBeOnActiveScreen`
     ayardan gelir. Root pencere olmadığı için `widgetWindow.show()`
     `Component.onCompleted` içinde açıkça çağrılır.
- Widget `WidgetView.qml` bileşenidir: `MouseArea` ile sol tık basılı tut →
  `voice_listen_start`, bırak → `voice_listen_stop` (`Controls.Button`
  kullanılmaz; düğmenin devre dışı kalıp `canceled` üretmesi sorununu
  tekrarlamamak için). Sağ tık menüsü layer-shell yüzeyinde ayrı popup
  açmamak için pencere içinde çizilen özel menüdür: Ayarlar / Sohbeti Aç /
  Çıkış.
- **Görünüm presetleri:** `orb` (QML gradyan küre + mikrofon ikonu), `arch`
  (`qml/assets/arch.svg`), `skull` (`qml/assets/skull.svg`), `mic`, `custom`
  (kullanıcı dosyası; PNG/SVG/Image, GIF/WebP/APNG için `AnimatedImage`).
  `reduceMotion` tüm animasyonları kapatır. Dinlemede 3 genişleyen halka,
  konuşmada 12 kıvılcım + nabız halkası.
- **Caption verisi:** Yeni geriye uyumlu IPC olayı
  `EventPayload::SpeechCaption { text }` TTS her cümleyi oynatmaya
  başlarken yayınlanır; `WorkspaceBridge` bunu `speech_caption` özelliği
  yapar. Widget alt yazısı: bağlantı/oturum durumu, `Dinliyorum…` +
  `voice_partial`, `Ajan düşünüyor…`, `speech_caption`, hata ya da kısa
  `Basılı tut → konuş` ipucu.
- **Ayarlar kalıcılığı:** `QtCore.Settings` (`category: "widget"`), dosya
  `$XDG_CONFIG_HOME/USAK/usak-desktop.conf`; anahtarlar: `appearance`,
  `customImage`, `size` (small/medium/large), `margin` (8–96),
  `vertical` (top/center/bottom), `activeScreen`, `showCaption`,
  `reduceMotion`. `QGuiApplication` organizasyon/uygulama adları
  `USAK` / `usak-desktop` olarak ayarlanır.
- **Ayarlar arayüzü:** `SettingsPage.qml` kaydırılabilir hale getirildi;
  "Masaüstü widget'ı" kartı preset düğmeleri, özel dosya seçici
  (`QtQuick.Dialogs.FileDialog`), boyut/dikey konum ComboBox'ları, margin
  Slider'ı ve onay kutularını içerir; değişiklikler canlı uygulanır.
- **KWin 6.8 gözlemi (güncelleme 2026-12-27):** Layer-shell yüzeyinin
  arkasına KWin Glass efekti buzlu cam uyguluyordu. Bu, `scope:
  "usak-widget"` iken dikdörtgen bir cam panel oluşturuyordu. `scope:
  "dock"` yapılarak widget `WindowType::Dock` olarak sınıflandırılıp Glass
  blur bölgesinden hariç tutuldu; sistem/KWin ayarı değiştirilmeden çerçeve
  tamamen kaldırıldı. Ayrıntı: ADR 0010 ek notu.

## Sonuçlar
- Uygulama yalnızca widget ile açılır; görev çubuğunda pencere yoktur.
  Ayarlar penceresi sağ tık menüsünden açılır, kapatılınca gizlenir.
- Gerçek Wayland doğrulaması: yalnızca widget açılışı; orb/arch/skull/özel SVG
  görünümleri; `center`+`small`+margin; dinleme halkaları ve `Dinliyorum…`;
  konuşma sırasında kıvılcımlar ve o an okunan cümlenin caption'ı; ayarlar
  penceresinin widget kartı (ekran görüntüleri). Sağ tık menüsü `menuOpen`
  test kancasıyla görsel doğrulandı; gerçek fare sağ tıkı ve gerçek basılı
  tutma son kullanıcı testine kaldı.
- Widget dikdörtgeni fare girişini yakalar; şeffaf köşelerden alttaki
  pencereye tıklama geçmez (wayland input region maskesi bu sürümde yok).
- `LayerOverlay` tam ekran pencerelerin ve olası kilit ekranı katmanlarının
  üstünde görünür; güvenlik/oyun etkisi kullanıcı tarafından değerlendirilmeli.
