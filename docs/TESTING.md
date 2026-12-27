# USAK — Test Kılavuzu (PHASE 2+3)

## 1. Komutlar

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p usakd -p usak-desktop -p usak-mcp
```

`cargo-nextest` kurulu değildir; opsiyoneldir. `cargo test --workspace`
içindeki `adapters/opencode/tests/real_opencode.rs` testleri **gerçek
OpenCode** çalıştırır (`opencode` kurulu ve kimlik doğrulanmış olmalıdır;
model kotası/gecikme oluşabilir). Ortamda `opencode v2.6.7` ve kullanıcı
auth'u mevcut olduğu için bu testler çalıştı ve geçti.

## 2. Test matrisi (`cargo test --workspace`)

| Paket | Dosya | Adet | Tür | Kapsam |
|---|---|---:|---|---|
| `usak-domain` | `tests/domain_contract.rs` | 10 | Birim/sözleşme | ID doğrulama, JSON round-trip, yetenek varsayılanları, durum makinesi yasak geçişleri, izin risk sırası, ses çerçevesi |
| `usak-config` | `tests/paths.rs` | 7 | Birim | XDG runtime/config/data yolları, `USAK_DB_PATH`, socket override, 107 bayt sınırı |
| `usak-logging` | `src/lib.rs` | 2 | Birim | `USAK_LOG` filtresi, geçersiz/boş geri düşüş |
| `usak-ipc` | `tests/protocol_contract.rs` | 12 (workspace birleştirmesiyle; tek başına 11) | Sözleşme + mock sunucu | Tel formatı, 256 KiB çerçeve sınırı, yeni istek/yanıt türleri, `voice.listen.toggle`, `SpeechCaption` olay tel biçimi/round-trip, hata kodları, mock UnixListener ile istemci davranışı |
| `usak-persistence` | `src/lib.rs` | 2 | Birim (geçici SQLite) | Şema/migration, oturum+konuşma oluşturma, mesaj delta/complete, listeleme/geçmiş |
| `usak-adapter-opencode` | `src/` | 8 | Birim | Yetenek eşleme, keşif, yapılandırma doğrulama, olay çevrimi, hata eşleme |
| `usak-adapter-opencode` | `tests/real_opencode.rs` | 2 | **Gerçek OpenCode ACP** | initialize, `session/new`, prompt streaming, ikinci prompt reddi, cancel, shutdown |
| `usak-audio` | `src/` | 6 | Birim | WAV PCM16 encode/parse, RMS/EnergyVad, `wpctl status` ayrıştırma (video kaynaklarını dışlama dahil), hata durumları |
| `usak-stt` | `src/lib.rs` | 1 | Birim | Çok parçalı gövde/yanıt ayrıştırma yardımcıları; gerçek STT ayrı E2E'de |
| `usak-tts` | `src/` | 14 | Birim + mock/ffmpeg | TTS metin/normalizasyon + OpenAI mock HTTP + Edge PCM doğrulama, eksik paket hatası, ffmpeg MP3→PCM roundtrip |
| `usakd` | `src/voice.rs` | 5 | Birim | Deterministik sesli safeword normalizasyonu/eşleşmesi (2 test), hızlı sesli komut eşleşmesi/reddi (2 test), TTS nesil izleme yarışı regresyon testi |
| `usakd` | `src/doctor.rs` | 2 | Birim | Doctor özeti/çıkış kodu, JSON `status` küçük harf ve `fail` davranışı |
| `usak-mcp` | `src/main.rs` | 8 | Birim (fake backend) | `initialize` protokol görüşmesi, `tools/list`, bildirim sessizliği, parse/unknown method hataları, `tools/call` başarı/hata/eksik argüman |
| `usakd` | `tests/daemon_integration.rs` | 5 | **Gerçek `usakd` süreci** | UDS sağlık, izinler, 8 eşzamanlı istemci, sürüm/istek hataları, bozuk JSON sonrası canlılık, stale socket, ikinci örnek reddi, non-socket koruması, SQLite dosyası oluşumu, `agent.status`, `session.list`, `audio.devices`, `conversation.history`/`chat.send`/`permission.respond`/`voice.listen.start` için tipli hatalar, `voice.listen.stop/cancel`, `events.subscribe` |
| `usak-desktop` | `src/` | 14 | Birim + mock probe + test | Cursor arayüz birleştirme (3), daemon health/probe eşleme (7; **mock** socket sunucusu), `PlatformBridge` widget arka uç seçimi (3), Quick Controls stili seçimi (1) |

Toplam: **98 test**, 0 başarısız (son çalıştırma: 2026-12-27; gerçek OpenCode
dahil). `cargo clippy --workspace --all-targets -- -D warnings`: uyarı yok.

### Linux masaüstü taşınabilirliği (2026-12-27, ADR 0015, issue #2)

- **Birim testleri:** `platform_bridge` (3 test: env zorlaması, GNOME/X11 →
  fallback, Wayland + desteklenen masaüstü → layer-shell), `choose_quick_style`
  (1 test: KDE dışı → Fusion). Toplam `cargo test --workspace` **98 test**.
- **Sahte D-Bus portalı (`/tmp/opencode/usak-e2e/portal_mock_gi.py`, depo
  dışı):** `dbus-run-session` içinde Gio tabanlı
  `org.freedesktop.portal.Desktop` servisi `CreateSession` →
  `Response(session_handle)`, `BindShortcuts` →
  `Response(0)` → `Activated(toggle_listen)` üretti. `usak-desktop`
  (`QT_QPA_PLATFORM=offscreen`, `USAK_WIDGET_BACKEND=fallback`,
  `XDG_CURRENT_DESKTOP=GNOME`) zinciri tüketti: mock günlüğünde
  `shortcuts=[('toggle_listen', {'description': 'USAK: Dinlemeyi Başlat/Durdur',
  'preferred_trigger': 'CTRL+ALT+u'})]` görüldü ve uygulama günlüğünde
  `global kısayol: dinleme değiştirilemedi error=daemon bağlantısı
  kurulamadı ...` (test socket'i yokken beklenen) oluştu.
- **Gerçek KDE Wayland oturumu (izole):** `XDG_CONFIG_HOME` geçici,
  `dbus-run-session` + sahte portal, `USAK_SOCKET` geçici, `QT_QPA_PLATFORM=
  wayland`, `WAYLAND_DISPLAY=wayland-1`, `QT_QUICK_CONTROLS_STYLE=
  org.kde.desktop`; `USAK_WIDGET_BACKEND=layer-shell` ve `fallback` ayrı ayrı
  4 sn çalıştı (timeout 124), QML hatası yok, `widget arka ucu seçildi
  backend="layer-shell"` / `"fallback"` loglandı. Kullanıcının ayar dosyasına
  ve çalışan süreçlerine dokunulmadı.
- **KDE'siz derleme:** `c++ -std=c++17 -fPIC -fsyntax-only
  -DUSAK_HAVE_KGLOBALACCEL=0 ... native/global_shortcut.cpp` hata vermeden
  geçti.
- **Doğrulanmayan:** GNOME/XFCE/COSMIC/Cinnamon/Hyprland/wlroots/MATE/Mir
  gerçek oturumlarında görsel ve etkileşim testi; sistem tepsisi entegrasyonu
  yok; PulseAudio-only ses arka ucu yok.

### Opt-in Edge neural TTS (2026-12-27, ADR 0014)

- `edge-tts` izole `/tmp` venv ile kuruldu; `tr-TR-EmelNeural` ve
  `tr-TR-AhmetNeural` mevcut. Örnek sentez 4.128 sn MP3 üretti, ffmpeg ile
  198.144 bayt PCM16'e dönüştürüldü.
- `USAK_TTS_PROVIDER=edge` canlı daemon E2E: `2026`/`%50`/`14:30` caption'ları
  normalize okundu ve iki cümle arası geçiş 0.00 sn kaldı.
- `usak-tts` birim testleri: Edge PCM bayt doğrulama, eksik `edge_tts`
  RuntimeNotFound, ffmpeg MP3→PCM roundtrip (offline).

### Opt-in OpenAI uyumlu TTS (2026-12-27, ADR 0013)

- `usak-tts` artık trait object sağlayıcı fabrikasına sahip: `piper` varsayılan,
  `openai` opt-in. OpenAI istek/auth ve PCM16 WAV ayrıştırma, 401 hatası,
  geçersiz WAV ve stereo→mono yerel mock HTTP sunucusuyla test edildi; gerçek
  bulut çağrısı yapılmadı (anahtar/ağ/ücret yok).
- `usakd doctor`: Piper için model/Hz OK; `USAK_TTS_PROVIDER=openai` anahtar
  yokken `warn` + yönlendirme; `USAK_TTS_PROVIDER=bogus` geçersiz sağlayıcı
  `warn`.
- Varsayılan Piper canlı regresyon: normalizasyon (`2026`, `%50`, `14:30`)
  ve 0.00 sn prefetch geçişi korundu.
- Hugging Face `piper-voices` ağacında Türkçe yalnızca `dfki` bulunduğu
  doğrulandı (`tr/tr_TR`); resmi alternatif Türkçe Piper yok.

### Doğal Türkçe TTS hattı (2026-12-27, ADR 0012)

- Birim testler: `number_to_turkish` (0, 5, 10, 100, 1000, 2026, 1.000.001,
  2.000.000, sınır), metin normalizasyonu (yüzde, ondalık, TL, saat, Dr./kg,
  `₺1.250`, baştaki sıfır, URL, e-posta) ve kod/dosya adı koruması
  (`LoginController.php`, `v2.6.7`).
- Piper komutu yeni prosodi argümanlarıyla doğrudan çalıştırıldı:
  çıkış 0, 155.136 bayt ham PCM16.
- Canlı E2E (izole daemon + `pw-loopback` + gerçek OpenCode yanıtı):
  `"2026 yılında %50 tamamlandı. Toplantı 14:30."` yanıtı için
  `SpeechCaption` sırası: `"iki bin yirmi altı yılında yüzde elli
  tamamlandı."`, `"Toplantı on dört otuz."`; ilk cümlenin `completed`'ı ile
  ikincinin `preparing/playing`'i aynı zaman damgasında (0.00 sn) geldi.
- Daha doğal ses modeli/alternatif sağlayıcı arayışı açık (issue #1).

### Doctor, hızlı sesli komutlar ve MCP (2026-12-27, ADR 0011)

- `usakd doctor` gerçek ortamda çalıştırıldı: 8 `ok` (yapılandırma,
  Wayland, KDE, OpenCode v2.6.7 auth, Whisper, Piper 22050 Hz, PipeWire
  araçları, 12 PNG karakter) + 1 `warn` (daemon kapalı); `--json` çıktısı
  doğrulandı; çıkış kodu 0.
- Hızlı komutlar birim testleriyle doğrulandı: `Sesi durdur!`, `sesi kapat.`,
  `Kaydı iptal et.`, `BUNU GÖNDERME`, `mikrofonu kapat` eşleşiyor;
  `lütfen sesi durdur`, `bu kaydı iptal etmek istemiyorum` gibi cümleler
  eşleşmiyor. Gerçek mikrofonla hızlı komut E2E'si ayrıca test edilmedi.
- `usak-mcp` gerçek izole daemon üzerinde stdio ile test edildi: `initialize`
  (2025-06-18), `tools/list` (8 araç), `usak_status` (health `ok`, 1 oturum),
  `usak_get_history` (0 mesaj), `usak_send_message` (gerçek OpenCode turu,
  ack döndü), `usak_stop_audio` (`ok: true`); çıkış kodu 0, stderr boş.
- `usak-config::discover_characters_dir()` ortak keşif fonksiyonu eklendi;
  doctor ve `WorkspaceBridge` aynı sırayı kullanıyor.

### Karakterler, çerçevesiz widget, toggle ve global kısayol (ADR 0010)

- `karakterler/` klasörü çalışma zamanında keşfedildi
  (`characters_dir=$HOME/Projects/usak/karakterler`, depo dışı yerel klasör); varsayılan görünüm
  `characters` ile widget gerçek Wayland ekran görüntüsünde `normal.png`
  karakterini çerçevesiz, kontur gölgeli "Konuşmak için tıkla" yazısıyla
  gösterdi. Eski orb çemberi/kenarlık ve koyu caption kutusu yok.
- Durum karakterleri gerçek yanıtlarla doğrulandı: düşünme sırasında
  `dusunuyorum.png` + "Ajan düşünüyor…"; sessiz kayıtta VAD reddi sonrası
  `bilmiyorum.png` + "Konuşma algılanamadı; tekrar deneyin."; `"tamam"`
  yanıtında `ok anlasildi.png` (OK balonlu karakter) + caption.
- **Dikte toggle:** `voice.listen.toggle` protokol testi; daemon'da toggle
  başlatma/durdurma gerçek izole süreçte ve widget tıklama/kısayol yoluyla
  kullanıldı. Silent loopback kaydında VAD'ın `saw_speech()` false olması
  whisper'a gitmeyi engelledi ve yanlışlıkla mesaj gönderilmedi (önceki
  denemede hayali "Altyazı M.K." metni gönderilmişti; bu bulgu ve düzeltme
  canlı testte doğrulandı).
- **Global kısayol:** `Ctrl+Alt+U` KGlobalAccel'de `usak-desktop` /
  `usak_toggle_listen` olarak kaydoldı; ydotool ile gönderilen kısayol
  günlükte `global kısayol: dinleme değiştirildi Mikrofon dinleniyor.` ve
  ikinci basışta `Kayıt bitiriliyor ve yazıya dökülüyor.` üretti; widget
  ekran görüntüsü "Dinliyorum… tekrar tıkla → gönder" + halkaları gösterdi.
  `--toggle-listen` CLI yolu aynı `control::toggle_listen_from_env()`
  fonksiyonunu çağırır.
- KWin `glass` efekti (`BlurNonMatching=true`) tüm pencerelere blur uygular;
  **2026-12-27'de `scope: "dock"` ile widget bu çerçeveden çıkarıldı** (bkz.
  aşağıdaki bölüm). Masaüstü efekti ayarı değiştirilmedi.
- **Manuel doğrulanmayan:** gerçek fare tıklamasıyla toggle (QML onClicked ve
  daemon toggle ayrı ayrı test edildi), gerçek sağ tık menüsü tıklaması,
  System Settings'te kısayolu değiştirme, gerçek insan sesiyle Turkish
  komut.

### Masaüstü widget'ı doğrulaması — 2026-12-26

`WAYLAND_DEBUG=1` ve gerçek KWin oturumuyla:

- **Açılış:** Uygulama açılınca normal pencere görünmez; yalnızca layer-shell
  widget'ı sağ kenarda açılır. `zwlr_layer_shell_v1.get_layer_surface(...,
  scope "usak-widget")` çağrısı görüldü. `widgetWindow.show()` çağrısı
  gerekli (kök `Item` altındaki `Window` yalnız `visible: true` ile
  eşlenmedi). Ayarlar penceresi `openWindow("settings")` test kancasıyla
  açıldı ve widget kartı ekran görüntüsünde doğrulandı; pencere kapatma
  davranışı kod incelemesiyle sınırlı (gerçek X tıklaması test edilmedi).
- **Görünümler:** `org.usak.desktop` QML modülüne `qml/assets/arch.svg` ve
  `skull.svg` qrc ile eklendi. `widget.conf` üzerinden `orb`, `arch`, `skull`,
  `custom` (geçici SVG dosyası) gerçek ekran görüntüleriyle doğrulandı;
  `small`+`center`+margin 48 ve `medium`+`top`+margin 24 çalıştı.
- **Dinleme:** İzole daemon'a `voice.listen.start` gönderilip ekran
  görüntüsü alındı: mor küre, genişleyen halkalar, `Dinliyorum…` caption'ı.
  Kayıt `voice.listen.cancel` ile iptal edildi.
- **Konuşma + caption:** Geçici `pw-loopback` sink'e TTS yönlendirilerek
  gerçek yanıt üretildi; ekran görüntüsünde orb çevresinde altın/mor
  kıvılcımlar + parlama ve caption'da o an okunan cümle (`"EFENDIM, hoş
  geldiniz, bugün enerjimiz yerinde!"`) görüldü. Olaylarda iki `SpeechCaption`
  ve `preparing/playing/completed ×2`, ardından `idle` alındı.
- **Sağ tık menüsü:** `menuOpen` test kancasıyla görsel doğrulandı; koyu
  metin sorunu giderilip açık renk özel satırlar kullanıldı (Ayarlar /
  Sohbeti Aç / Çıkış). Gerçek fare sağ tıkı ve gerçek basılı tutma bu
  oturumda otomatik olarak denenmedi (kullanıcı testi gerekli).
- **Ayarlar dosyası:** `XDG_CONFIG_HOME/USAK/usak-desktop.conf` `[widget]`
  bölümüyle oluştu; varsayılanlar ve değişiklikler okundu.
- KWin 6.8 layer-shell yüzeyine buzlu cam (blur) arka planı uyguluyor;
  şeffaf pencere içinde arka plan hafif bulanık görünüyor (tasarım notu;
  2026-12-27'de `scope: "dock"` ile giderildi).

### Çerçevesiz widget ve eşit karakter boyutu — 2026-12-27

- **KWin Glass çerçevesi:** Aynı masaüstü arka planı üzerinde kontrollü
  önce/sonra ekran görüntüleri alındı: `scope: "usak-widget"` iken widget
  dikdörtgeninde bulanık cam panel; `scope: "dock"` + `layer: Overlay` ile
  aynı konumda arka plan tamamen ham/şeffaf, karakter ve kontur gölgeli yazı
  dışında hiçbir çerçeve yok. Sistem/KWin ayarına dokunulmadı.
  `WAYLAND_DEBUG` çıktısında `get_layer_surface(..., 3, "dock")` görüldü.
- **Eşit boyut:** `character_metrics_json` 12 PNG için içerik sınır kutusu
  üretti (`metrics=12`). Arka plan farkı üzerinden piksel ölçümü:
  `normal` 114×130, `bilmiyorum` (geniş 1.5 oran) 195×130, `ok anlasildi`
  (saydam kenarlı) 150×130 — üçünün de görsel yüksekliği **130 px**.
- **Bayat hata düzeltmesi:** Sessiz kayıt → `bilmiyorum.png`; ardından
  `"tamam"` yanıtı → TTS bittiğinde `ok anlasildi.png` doğru seçildi (önce
  `agent_speaking` olayındaki bayat hata metni tepkiyi siliyordu; daemon ve
  köprü düzeltildi, canlı doğrulandı).
- **Manuel doğrulanmayan:** Yeni `scope: "dock"` ile widget'ın normal bir
  pencerenin üzerinde kalması gerçek fareyle ayrıca denenmedi; `layer:
  Overlay` değişmedi (`belongsToLayer` OverlayLayer).

### Arayüz (Milestone 1) doğrulaması — 2026-12-26

- **Kök neden düzeltmesi:** cxx-qt 0.10 özellikleri QML'e `snake_case` açar
  (`agent_json`, `active_conversation_id`, `create_session`, ...); QML
  `camelCase` kullandığı için tüm düğmeler sessizce devre dışı kalıyordu.
  Tüm QML adları düzeltildi; `AgentPage`, `SettingsPage`, `ConversationPage`
  offscreen yüklemede hatasız açıldı.
- **Otomatik oturum:** Yeni `USAK_DB_PATH` ile açılışta `WorkspaceBridge`
  `otomatik OpenCode oturumu oluşturuluyor` logladı;
  mevcut DB ile açılışta `disk oturumu otomatik sürdürülüyor` ve
  `connected=true sessions=1` görüldü. Kullanıcı önce Ajanlar sayfasına
  gitmek zorunda değil.
- **Gerçek Wayland penceresi:** Yeni Sohbet sayfası varsayılan açıldı;
  ekran görüntüsünde büyük yuvarlak mikrofon, "Henüz konuşma yok..." alanı,
  "Bağlı" göstergesi görüldü. `voice_listen_start` QML invokable'ı geçici
  test kancasıyla çağrıldı; `WorkspaceBridge` günlüğü `QML komutu alındı
  command=VoiceStart` yazdı; durum "Dinliyorum…", halka/dalga animasyonu ve
  gerçek kısmi transkript (`"Sesim"`) ekran görüntüsünde doğrulandı.
  Bu, QML ↔ Rust komut yolunun ve ses durumu görünümünün gerçek çalışma
  zamanı kanıtıdır; kayıt geçici test kancasıyla başlatılmıştır.
- Tek tıklama kısa kayıt artık kırmızı hata bırakmaz; `idle` durumuna döner
  (kod + birim testleri; fiziksel tıklama ile ayrıca denenmedi).
- **PTT basılı tutma hatası (tarihsel; ADR 0010 ile akış dikte toggle'ına dönüştürüldü):** `pttEnabled` dinleme başlayınca
  `false` oluyordu; Qt Quick Controls basılı düğme devre dışı kalınca
  `canceled` yayıp `voice_listen_stop` çağırıyor, kayıt milisaniyeler içinde
  kesiliyordu. Artık `listening` sırasında düğme etkin kalır; tekrar başlatma
  `pttHeld` ile engellenir, `onReleased/onCanceled` yalnızca gerçekten basılı
  tutulmuşsa durdurur. Bu düzeltme gerçek fareyle basılı tutularak henüz
  manuel doğrulanmadı (kod incelemesi + QML yükleme ile doğrulandı).
- **TTS ilk cümle atlama hatası (düzeltildi ve doğrulandı):** `stop_rx.changed()`
  iş kuyruğa girmeden önce oluşan nesil artışını hemen tüketiyor, ilk TTS işi
  sessizce atlanıyor ve ses durumu `agent_speaking`/`preparing` takılı
  kalıyordu. `generation_is_current` / `borrow_and_update` eklendi; izole
  daemon'da tek kelimelik yanıt (`"tamam"`) testi artık `preparing → playing →
  completed` ve `VoiceStateChanged idle` üretiyor (`fix-test` E2E, 2026-12-26).
- **Hâlâ manuel doğrulanmadı (güncel akış için ADR 0010 bölümüne bakın):**
  Widget üzerinde gerçek fare tıklaması (toggle), gerçek sağ tık menüsü tıklaması, ayarlar penceresinin gerçek
  kapatma düğmesiyle gizlenmesi, Ctrl+1..4 kısayolları ve kullanıcının kendi
  sesiyle komut cümlesi söylemesi. Kullanıcı kısa bir tıklama yaptıysa
  "Kayıt çok kısa" hatası görmüş olabilir; bu artık sessiz `idle` dönüşüne
  çevrildi.

### Mock / gerçek ayrımı

- `usak-desktop` testlerindeki `probe_*` testleri **mock** daemon kullanır.
- `usak-ipc` istemci testleri **mock** sunucu kullanır.
- `adapters/opencode/tests/real_opencode.rs` ve `usakd` entegrasyon testleri
  **gerçek süreç** (OpenCode / usakd) kullanır.
- `usak-stt`/`usak-tts`/`usak-audio` birim testleri ağ/ses donanımı
  gerektirmez; gerçek STT/TTS doğrulaması §4'tedir.
- Hiçbir testte izin isteği otomatik onaylanmaz.

## 3. QML / arayüz doğrulaması

- `/usr/lib/qt6/bin/qmllint` tip/eksik özellik uyarıları için kullanıldı;
  hata yok. Bilinen çalışma zamanı tuzağı giderildi: `Controls.ComboBox`
  `placeholderText` desteklemez; kaldırıldı.
- Offscreen yükleme testi (gerçek `target/debug/usak-desktop` binary'si):

```bash
env QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  USAK_LOG=debug XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" \
  USAK_SOCKET="$XDG_RUNTIME_DIR/usak/usak-e2e.sock" \
  timeout 5 ./target/debug/usak-desktop
```

  Sonuç: süreç 5 sn yaşadı (timeout 124), `ui.ready` logu var,
  `WorkspaceBridge` işçisi `çalışma alanı durumu yenilendi connected=true
  sessions=1` bildirdi, `QML kök nesnesi oluşturulamadı` yok. Ofscreen
  Qt Quick software arka ucu kullanır; Wayland GPU çizimi bu testte
  değerlendirilmedi.
- **Tıklama/klavye ile manuel arayüz etkileşimi yapılmadı.** Sohbet/Ajan/
  Ayarlar sayfalarının gerçek daemon yanıtlarıyla görsel doğrulaması
  (ekran görüntüsü, PTT düğmesine basma) bu oturumda yapılmadı; arayüz aynı
  daemon isteklerini çağıran `WorkspaceBridge` üzerinden bağlıdır ve uçtan
  uca işlevsellik IPC düzeyinde doğrulanmıştır (aşağıda). Bu, açık bir
  doğrulama eksiğidir.

## 4. Gerçek uçtan uca doğrulamalar (IPC düzeyi, gerçek süreçler)

Bu testler geçici bir dizindeki Python istemcileriyle çalıştırıldı (depoya
eklenmedi); daemon geçici `USAK_DB_PATH` ve socket ile
başlatıldı, mevcut kullanıcı süreçlerine dokunulmadı. Ses testi için
PipeWire ayarları değiştirilmedi; yalnızca test süresince geçici bir
`pw-loopback` sanal cihaz çifti oluşturulup kapatıldı.

### 4.1. Metin + OpenCode ACP akışı (`e2e_text.py`)

Gerçek daemon, gerçek OpenCode, gerçek SQLite, ayrı olay bağlantısı:

- `health.get`: `usakd`; `audio.devices`: cihazlar bulundu (yanlışlıkla
  eklenen webcam kaynağı düzeltildikten sonra 3 kaynak/6 çıkış).
- `agent.status`: `available=true`, `OpenCode`, `v2.6.7`, `authenticated`.
- `session.create`: başarılı, `model_state` gerçek `configOptions`.
- Tur 1: `Merhaba! Tek cümleyle kendini tanıt.` → 5 `AgentDelta`,
  `AgentMessageCompleted stop=end_turn`.
- Çakışma: ilk tur sürerken ikinci `chat.send` → `conflict`; `chat.cancel`
  → `cancelled` terminal olayı.
- Tur 2 aynı oturumda: `Sadece rakamla cevapla: 2+2 kaç?` → `4`.
- `conversation.history`: 6 mesaj (silinmedi).
- `session.close` → `session.resume` → geçmiş korunuyor → yeni tur
  (`tamam`) başarılı.
- Daemon yeniden başlatma (`e2e` ikinci süreç, aynı DB): oturum
  `needs_resume`; `chat.send` `conflict` ("önce Sürdür"); `session.resume`
  2,82 sn'de `ready`; 10 mesajlık geçmiş korunuyor.

### 4.2. Araç olayları ve izin davranışı (`e2e_permission.py`)

Geçici çalışma klasöründe "permission-test.txt oluştur" istendi:

- `ToolCall write/pending`, `ToolUpdate write/in_progress`, `ToolUpdate
  write/completed`, ardından `read` çağrısı aynı şekilde olaylara düştü.
- **`PermissionRequested` gelmedi**: OpenCode bu ortamda yazmayı izin
  sormadan yaptı. Bu nedenle gerçek izin diyaloğu UI/kapı üzerinden
  doğrulanamadı; yalnızca olay/kapı kodu, IPC `not_found` testi ve
  seçenek doğrulama kodu mevcut. Testte otomatik onay yapılmadı.

### 4.3. Gerçek sesli konuşma (`e2e_voice.py`, `e2e_voice_tail.py`)

Ortam: `pw-loopback` sanal sink/source; Piper ile üretilmiş `/tmp/
opencode/piper-tr-16k.wav` (16 kHz mono) enjekte edildi; daemon kaynak/çıkış
olarak bu geçici cihazları seçti (sistem varsayılanı değişmedi).

- Enjekte WAV: "Merhaba, ben USAK. Yerel ses sistemim çalışıyor."
- Tur 1: `voice.listen.start` → 0,9 sn sonra WAV çalındı (4,305 sn) →
  `voice.listen.stop` → **0,333 sn** sonra `TranscriptFinal`:
  "Merhaba ben Usak. Yerel ses sistemi çalışıyor." → otomatik `MessageAdded`
  (user) → ajan yanıtı **2,958 sn** → TTS oynatma tamamlandı → oturum
  `ready`, ses durumu `idle`.
- Tur 2 (aynı oturum, yeni PTT): aynı akış; transkript birebir aynı;
  ajan yanıtı **1,962 sn**; oynatma tamamlandı.
- Kuyruk/durum olayları: `preparing`, `playing`, `completed` cümle başına
  3 kez; ses durumları `listening → transcribing → sending →
  agent_thinking → agent_speaking → idle`.
- Barge-in: ajan yanıtının ilk cümlesi oynarken `voice.audio.stop` → ack
  **0,16 ms**, `interrupted` olayı aynı ms → ajan `AgentMessageCompleted
  stop=end_turn` ile tamamlandı (iptal edilmedi; üretim bu örnekte kesme
  anından 0,38 sn önce bitmişti). Kesme sonrası 2 sn içinde yeniden
  `playing` gelmedi.
- Varsayılan fiziksel mikrofon testi: `audio.set_devices source=null`;
  1,8 sn PTT kaydı; `voice.listen.stop` sonrası **0,628 sn**'de
  `TranscriptFinal: "Buraya bizim de zor bir oyunu getirdik."` (ortamdaki
  konuşma). Bu, varsayılan mikrofon + gerçek whisper STT hattını kanıtlar;
  kontrollü komut değildir; otomatik gönderilen tur test sonunda iptal
  edildi ve ses durduruldu.
- Ayrı TTS ölçümü: tek Türkçe cümle (3,42 sn ses) **0,618 sn** sentez;
  Python süreci tepe RSS **228 MiB**. whisper-server Vulkan: hazır
  **512 ms**, transkripsiyon **407 ms**, süreç RSS **~156 MiB**, GPU
  kullanımı **1605 MiB** (önceki ölçüm).
- Gerçek mikrofonla kullanıcının kendi sesiyle komut cümlesi söylenerek
  yapılmış bir test **yoktur** (ajan fiziksel olarak konuşamaz).

### 4.4. Gerçek OpenCode adaptör testleri

`cargo test -p usak-adapter-opencode --test real_opencode -- --test-threads=1
--nocapture`: 2 test geçti (initialize → `session/new` → prompt akışı →
ikinci prompt reddi → cancel → shutdown). Ayrıntılar:
`docs/OPENCODE_INTEGRATION.md`.

## 5. Yapılmayan / doğrulanmayan testler

- Wayland penceresinde fare/klavye ile Sohbet/Ajan/Ayarlar etkileşimi,
  ekran görüntüsü ve PTT düğmesine fiziksel basma.
- Gerçek OpenCode izin diyaloğu (`PermissionRequested`) uçtan uca akış.
- Ajan hâlâ token üretirken barge-in kesme; "Dur, dosyayı değiştirme"
  senaryosu.
- Echo-cancel (donanım/filtre yok) ve tam duplex.
- Uzun süreli soak (8 saat), release profili performansı, düşük kaynaklı
  makine testi, bellek sızıntısı profili.
- Fiziksel mikrofonla kontrollü Türkçe komut (yukarıda açık).
