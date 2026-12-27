# ADR 0010 — Duruma göre karakterler, çerçevesiz widget ve dikte mantığında global kısayol

**Durum:** Kabul edildi ve uygulandı
**Tarih:** 2026-12-26

## Bağlam
Kullanıcı, `Projeler/usak/karakterler/` klasörüne durum adlarını taşıyan PNG
karakterler koydu (`normal`, `dusunuyorum`, `daha fazla dusunuyorum`,
`bilmiyorum`, `bu ne laan`, `bu beni asar`, `nah yapamassin`, `siritmak`,
`ok anlasildi`, `aslinda guzel fikrim var`, `fikrina kabullandim ama hic hos
olmadi`, `cildirdim`). İstekler:
- Widget aynı boyutta kalsın ama **çerçeve/arka plan kutusu olmasın**; duruma
  göre bu karakterler görünsün.
- İlk açılışta `normal` gelsin; görev verilince önce düşünme karakteri,
  yanıt gelince içeriğe uygun tepki karakteri seçilsin.
- Basılı tut-konuş yerine **dikte mantığı**: bir kez tetikleyince dinleme
  başlasın, ikinci tetikleme kaydı bitirip ajana göndersin; bunun için bir
  kısayol olsun.

## Karar
- **Karakter klasörü keşfi:** `USAK_CHARACTERS_DIR`, `$XDG_DATA_HOME/usak/
  karakterler`, `~/.local/share/usak/karakterler`, `~/.config/usak/karakterler`,
  proje kökü `karakterler/` ve çalışma dizini `karakterler/` sırayla denenir;
  bulunan mutlak yol `WorkspaceBridge.characters_dir` olarak QML'e verilir.
  Klasör kullanıcıya aittir ve depoya eklenmez (`.gitignore`).
- **Varsayılan görünüm `characters`:** `WidgetView.qml` `characters_dir` doluysa
  PNG'yi `artSize` (küçük 104 / orta 132 / büyük 168 px) içinde
  `PreserveAspectFit` ile çizer; hiçbir daire/çerçeve/arka plan çizilmez.
  Klasör yoksa eski `orb` görünümüne düşer. `qrc` ile gömülü Orb/Arch/Kuru
  Kafa/Mikrofon/özel görsel seçenekleri korunur.
- **Çerçevesiz caption:** Eski koyu yuvarlak caption kutusu kaldırıldı; yerine
  kontur gölgeli (`Text.Outline`) düz metin gelir. Hızlı konuşma/karakter
  durumları: dinlemede 3 halka + dalga, konuşmada kıvılcımlar (karakter
  modunda dolu daire parlama gizlenir); `reduceMotion` hepsini kapatır.
- **Karakter durum makinesi (`WidgetView`):**
  1. Hata (`errorText`): STT/kayıt hatalarında `bilmiyorum.png`, diğer
     hatalarda `bu ne laan.png`.
  2. Ajan düşünüyor: ilk 3,5 sn `dusunuyorum.png`; süre aşılırsa veya araç
     çağrısı görülürse `daha fazla dusunuyorum.png`. Transkripsiyon sırasında
     da `dusunuyorum.png`.
  3. Dinleme: `normal.png` + halka/dalga.
  4. Yanıt bittiğinde (`agentBusy` düşüşü) son tamamlanmış ajan mesajı ve araç
     sayısına göre deterministik anahtar kelime sezgisi:
     - yapamam/mümkün değil/izin yok → `nah yapamassin.png`
     - hata/limit/zaman aşımı/başarısız → `bu beni asar.png`
     - öneri/fikir/plan/alternatif → `aslinda guzel fikrim var.png`
     - katılmıyorum/yanlış/ancak/maalesef → `fikrina kabullandim ama hic hos
       olmadi.png`
     - ≥3 araç veya >900 karakter → `cildirdim.png`
     - karşılama/teşekkür/başarı → `siritmak.png`
     - kısa onay (`tamam`, `ok`, ...) veya ≤40 karakter → `ok anlasildi.png`
     - diğer → `siritmak.png`
     Tepki karakteri 18 sn kalır, yeni dinleme/görev veya hata ile temizlenir;
     konuşma sırasında `speech_caption` varsa korunur.
- **Dikte mantığı (toggle):** Widget'a tıklama ve `ConversationPage` mikrofon
  düğmesi artık basılı tutma değil: ilk tıklama `voice.listen.start`, ikinci
  tıklama `voice.listen.stop` (nihai transkript otomatik gönderilir). Yeni
  `RequestBody::VoiceListenToggle { conversation_id }` (`voice.listen.toggle`)
  kayıt yokken başlatır, kayıt varken bitirir; transkripsiyon/gönderim
  sürerken `conflict` döner. Ajan yanıt üretirken de kayıt başlatılabilir
  (barge-in/hızlı komutlar); normal mesajın ajana gönderimi tek-tur
  korumasına takılır.
- **Global kısayol `Ctrl+Alt+U`:** `native/global_shortcut.cpp` KF6
  `KGlobalAccel` + `QAction` (`usak_toggle_listen`) kaydeder; bileşen
  `usak-desktop` olarak görünür, kullanıcı System Settings → Shortcuts
  üzerinden değiştirebilir (Autoloading). `cc` build-dependency'si C++ dosyasını
  Qt6/KF6 başlıklarıyla derler ve `KF6GlobalAccel`, `Qt6DBus` bağlar (yeni
  sistem paketi kurulmadı; `layer-shell-qt` gibi kullanıcının KDE kurulumunda
  mevcut). QAction tetiklenince Rust callback'i bir iş parçacığı açar ve
  `usak-desktop --toggle-listen` ile aynı `control::toggle_listen_from_env()`
  fonksiyonunu çağırır: daemon'a bağlanır, en güncel hazır/busy oturumu seçer,
  `needs_resume` ise sürdürür ve `voice.listen.toggle` gönderir. Böylece hangi
  pencerede olursanız olun kısayol dinlemeyi başlatır/durdurur; GUI açılış
  gerektirmez (daemon çalışıyor olmalıdır).
- **Sessiz kayıt koruması:** `EnergyVad.saw_speech()` false ise (hiç konuşma
  bloğu yok) kayıt STT'ye hiç gönderilmez; "Konuşma algılanamadı; tekrar
  deneyin." hatası yayınlanır. Bu, sessiz kayıtta whisper'ın hayali metin
  üretip ajana göndermesini engeller (canlı testte görülen bir sorun).

## Sonuçlar
- Karakterler klasörü bulunduğunda uygulama çerçevesiz karakter widget'ı
  olarak açılır; `normal → düşünme → tepki` geçişleri gerçek Wayland
  ekran görüntüleriyle doğrulandı (`normal`, `dusunuyorum`, `bilmiyorum`,
  `ok anlasildi`).
- Global kısayol KGlobalAccel bileşeni olarak kaydoldu ve `ydotool` ile
  `Ctrl+Alt+U` gönderilerek dinleme başlatma/durdurma gerçek daemon üzerinde
  doğrulandı.
- Widget dikdörtgeni içi fare girişini yakalar.
- Karakter görselleri kullanıcının `karakterler/` klasöründedir; depoya
  eklenmez. Eksik dosya `normal.png`'ye, o da yoksa `orb` görünümüne düşer.

## Ek (2026-12-27) — Tamamen çerçevesiz widget ve eşit karakter boyutu

- **KWin Glass çerçevesi kaldırıldı (`scope: "dock"`):** KWin'in kurulu
  `kwin-effects-glass-git` (`BlurNonMatching=true`) efekti blur bölgesini
  `updateBlurRegion` içinde `WindowType::Dock` pencereleri için üretmiyor.
  KWin'in layer-shell scope eşlemesi `"dock"` → `WindowType::Dock`
  yaptığından widget scope'u `"usak-widget"` yerine `"dock"` yapıldı;
  `LayerShell.Window.layer: LayerOverlay` korunduğu için widget diğer
  pencerelerin üstünde kalır. Sistem paketi/KWin ayarı değiştirilmedi.
  Gerçek Wayland'da aynı arka plan üzerinde önce/sonra ekran görüntüleri:
  `usak-widget` iken dikdörtgen bulanık cam panel vardı; `dock` ile arka
  plan ham ve widget tamamen şeffaf.
- **Eşit karakter boyutu:** Karakter PNG'leri farklı çözünürlük, en-boy oranı
  ve saydam kenar boşluğuna sahip. `native/character_trim.cpp` (Qt `QImage`,
  alpha > 8 sınır kutusu) her PNG için `character_metrics_json`
  (`{"normal.png":{"x":47,"y":24,"w":640,"h":726}, ...}`) üretir.
  `WidgetView` `Image.sourceClipRect` ile bu kutuya kırpar; tüm karakterler
  `targetHeight = min(artSize, (widgetWidth - 12) / 1.85)` yüksekliğine
  ölçeklenir, genişlik içerik oranından gelir. Ölçüsü olmayan dosyalar
  `PreserveAspectFit` yedeğine düşer. Gerçek ekran görüntüsü ölçümü:
  `normal` 114×130, `bilmiyorum` 195×130, `ok anlasildi` 150×130 — görsel
  yükseklikler tamamen eşit.
- **Bayat hata ayrıntısı düzeltmesi:** `DaemonState::set_voice_state`,
  `agent_speaking`/`idle` gibi hata olmayan durumlara önceki `voice.error`
  metnini `VoiceStateChanged.detail` olarak taşıyordu; bu, yeni yanıtın tepki
  karakterini (`ok anlasildi`) anında siliyordu. Artık `detail` yalnızca
  `error`/`interrupted` durumlarında yayınlanır; `WorkspaceBridge` de diğer
  durumlarda `voice_error` alanını temizler. Ayrıca hızlı yanıtlarda tepki
  seçimi `onMessagesChanged` ile tamamlanan son mesaj kimliğine göre de
  yapılır; `Command::Send` önceki `voice_error`/`speech_caption` alanlarını
  temizler. Canlı testte sessiz kayıt hatası → `bilmiyorum.png` → yeni
  `"tamam"` yanıtı → `ok anlasildi.png` geçişi doğrulandı.
