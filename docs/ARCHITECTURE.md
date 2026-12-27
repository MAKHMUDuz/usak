# USAK — Mimari (PHASE 2+3 sonrası gerçek durum)

**Son güncelleme:** 2026-12-27
**Kapsam:** PHASE 0–3'te gerçekten kodlanan ve test edilen bileşenler.
Ayrıntılı konular: `docs/OPENCODE_INTEGRATION.md`, `docs/VOICE_ARCHITECTURE.md`,
`docs/PROTOCOLS.md`; kararlar: `docs/adr/`.

## 1. Genel görünüm

```
┌──────────────────────────────────────────────────────────────────┐
│ usak-desktop (ayrı süreç, Qt 6.12 + QML, Wayland/X11; Kirigami yok)│
│  Main.qml                                                        │
│   ├─ DaemonBridge   (sağlık probe'u 2 sn; CXX-Qt QObject)        │
│   ├─ WorkspaceBridge (QML ↔ daemon; ayrı olay okuyucu iş parç.)  │
│   └─ PlatformBridge  (widget arka ucu seçimi)                   │
│        OverviewPage · ConversationPage · AgentPage · SettingsPage │
│  QML yalnızca sunum: JSON durumunu bağlar, invokable çağırır     │
└───────────────┬───────────────────────────┬──────────────────────┘
                │ istek/yanıt UDS (JSONL)   │ events.subscribe UDS (ServerEvent akışı)
┌───────────────▼───────────────────────────▼──────────────────────┐
│ usakd (ayrı süreç, Tokio async)                                  │
│  startup: runtime 0700, socket 0600, stale/ikinci örnek koruması │
│  service: 64 eşzamanlı bağlantı, 256 KiB çerçeve, timeout'lar,   │
│           olay yayını (broadcast 1024)                           │
│  DaemonState: ajan keşfi/bağlantısı, oturumlar, aktif tur guard,  │
│           kalıcılık, izin kapısı, ses koordinasyonu              │
│   ├─ usak-persistence (SQLite WAL: agent_sessions, conversations,│
│   │                     messages; user_version=1)                │
│   ├─ usak-agent-api ← usak-adapter-opencode → agent-client-      │
│   │                     protocol 5.10.0 → `opencode acp`         │
│   └─ usak-audio / usak-stt / usak-tts                            │
│         pw-record → VAD → whisper-server (Vulkan, HTTP)          │
│         PiperTts (python piper_tts) → pw-play                    │
└──────────────────────────────────────────────────────────────────┘
```

`usak-desktop` web/Electron değildir; QML iş mantığı içermez. `usakd`
masaüstünden bağımsız yaşar; pencere kapansa da oturum/ses altyapısı sürer.

## 2. Workspace ve crate sınırları

| Yol | Sorumluluk | Durum / test |
|---|---|---|
| `crates/usak-domain` | Saf tipler: newtype kimlikler, ajan yetenekleri/bağlantı durumu, mesaj/araç/izin/ses/konuşma durumları | Var; 10 sözleşme testi |
| `crates/usak-config` | XDG runtime/config/data yolları, socket ve DB override, yol doğrulama, ortak karakter klasörü keşfi | Var; 7 test |
| `apps/usak-mcp` | Yerel stdio MCP sunucusu (`usak_status`, oturum/geçmiş/mesaj/toggle/cancel/stop) | Var; 8 test |
| `crates/usak-logging` | `tracing` + `EnvFilter` ile stderr günlük | Var; 2 test |
| `crates/usak-ipc` | Protokol v1 tipleri (ajan/oturum/sohbet/izin/ses/olay), bounded JSONL çerçeveleme (sync + Tokio), `IpcClient`, `EventStream` | Var; 10 test |
| `crates/usak-persistence` | SQLite WAL şeması/migration, oturum/konuşma/mesaj CRUD | Var; 2 test |
| `crates/usak-agent-api` | `AgentAdapter`, `AgentConnection`, `AgentEventSink`, `PermissionGateway`, `AgentUpdate`, `AgentApiError` | Var |
| `adapters/opencode` | OpenCode keşfi, ACP v1 bağlantısı, oturum/prompt/cancel/resume/close, olay normalizasyonu, izin handler'ı | Var; 8 birim + 2 gerçek OpenCode testi |
| `crates/usak-audio` | `PwCapture`, `PwPlayback`, PCM16↔WAV, `EnergyVad`, `wpctl status` cihaz ayrıştırma | Var; 6 test |
| `crates/usak-stt` | `SttProvider`, `WhisperServerStt` (lazy spawn, `/inference`) | Var; 1 test + gerçek STT doğrulaması |
| `crates/usak-tts` | `TtsProvider`, `PiperTts`, opt-in OpenAI/Edge sağlayıcıları, Türkçe metin normalizasyonu, prosodi, `SpeechFilter`/cümle çıkarma | Var; 14 test + gerçek sentez |
| `apps/usakd` | Daemon: startup/shutdown, IPC servisi, `DaemonState`, ses orkestrasyonu, olay yayını, `doctor` teşhisi | Var; 7 birim + 5 gerçek süreç entegrasyon testi |
| `apps/usak-desktop` | Qt/QML arayüz (Kirigami zorunlu değil), `DaemonBridge`, `WorkspaceBridge`, `PlatformBridge`, gerçek Sohbet/Ajan/Ayarlar sayfaları | Var; 14 test; offscreen/gerçek Wayland QML yükleme + canlı daemon bağlantısı doğrulandı |

Henüz oluşturulmayanlar: `usak-core`, `usak-event-bus`, `usak-session` (ayrı
crate), `usak-conversation`, `usak-terminal`, `usak-permissions` (politika
motoru), `usak-vad` (ayrı crate), `usak-telemetry`, `usak-plugin-api`,
Codex/Claude/Gemini adaptörleri, `plugins/`, `models/`, `packaging/`.
Bunlar için sahte/boş crate yoktur.

## 3. Daemon (`usakd`)

### Başlatma ve kapanış
- `main`: `UsakPaths::from_env()` → `Startup::bind` (runtime dizini `0700`,
  socket `0600`, stale/ikinci örnek koruması) → SQLite açılışı
  (`USAK_DB_PATH` veya `$XDG_DATA_HOME/usak/usak.db`; veri dizini yoksa
  `0700` oluşturulur) → `DaemonState::new` (kalıcı oturumların konuşma
  indeksi, varsa STT/TTS çalışma zamanı keşfi, TTS işçisi) → `service::serve`.
- `SIGINT`/`SIGTERM`: `serve` kabul döngüsü durur, `state.shutdown()` ses
  kaydını iptal eder, sesi durdurur, bekleyen izinleri reddeder, whisper
  sunucusunu kapatır, ACP bağlantısını kapatır; socket muhafızı yalnızca
  socket ise dosyayı siler; süreç `0` ile çıkar.

### Servis (`service.rs`)
- Bağlantı başına görev; `Semaphore(64)`.
- İstek: 256 KiB sınırlı çerçeve okuma, 30 sn boşta timeout'u; geçersiz
  sürüm `unsupported_version`; bilinmeyen/bozuk istekte request_id varsa
  `invalid_request` yanıtı, yoksa bağlantı kapanır.
- `events.subscribe`: ack yazılır, aynı bağlantıda `broadcast::Receiver`
  olayları `ServerEvent` JSON çerçeveleri olarak yazılır; yazma 5 sn timeout.
  Abone yavaş kalırsa `Lagged` atlanır (bellek sınırlı).
- Normal istekler `dispatch` ile `DaemonState`'e yönlenir; ağır işler
  (ACP prompt, STT, TTS) arka plan görevlerindedir.

### Ajan ve oturum yönetimi (`daemon.rs`)
- `OpenCodeAdapter` tek ACP bağlantısı yönetir; `agent.status` keşfi her
  çağrıda tazeler (opencode `--version`, auth durumu), `ensure_connected`
  ilk oturumda `opencode acp` başlatır.
- `SessionRuntime` bellekte aktif oturum + `ActiveTurn` tutar. `active_turn`
  tek eşzamanlı prompt'u garanti eder (`chat.send` ikinci istekte `conflict`).
- Olay yolu: adaptör `AgentEventSink` → `DaemonEventSink` →
  `handle_agent_event` → SQLite delta/complete + `MessageAdded`/`AgentDelta`/
  `ToolCall`/`ToolUpdate`/`AgentMessageCompleted` olayları → TTS cümle
  kuyruğu.
- İzin kapısı: `PermissionGateway::request` UI'ya `PermissionRequested`
  yayınlar, `oneshot` ile `permission.respond` bekler, 300 sn sonra
  `Cancelled`; seçenek kimliği doğrulanır; `PermissionResolved` duyurulur.
- `session.list` diskten gelen yüklü olmayan oturumları `needs_resume`
  olarak dürüstçe gösterir; `session.resume` ACP `session/resume` sonrası
  `ready` yapar ve geçmiş SQLite'tan okunur.
- Kalıcılık ayrıntıları `docs/OPENCODE_INTEGRATION.md` §5.

### Ses (`voice.rs`, `usak-audio`, `usak-stt`, `usak-tts`)
- PTT: `voice.listen.start` → `PwCapture` (`pw-record`, 16 kHz mono s16,
  60 sn sınırlı tampon), `EnergyVad`, ~1,2 sn arayla tek uçuş kısmi STT;
  `voice.listen.stop` → nihai WAV → `WhisperServerStt` → `TranscriptFinal`
  → aynı oturuma `submit_chat` (otomatik). Kısmi metin ajana gönderilmez.
- TTS: ajan metni görünür haliyle kalır; `SpeechFilter` kod bloklarını
  çıkarır, markdown'ı sadeleştirir, cümlelere böler; kapasite 64 kuyruk →
  tek işçi → `PiperTts` → `PwPlayback` (`pw-play`).
- Nesil: `playback_generation: AtomicU64` + watch kanalı. `voice.audio.stop`,
  yeni PTT veya yeni `chat.send` eski cümleleri geçersiz kılar; sentez veya
  oynatma kesilir, `PlaybackStateChanged interrupted` yayılır; **ACP
  `session/cancel` gönderilmez**. Ajanı durdurmak ayrı `chat.cancel`'dır.
- Ayrıntılar ve bilinen sınırlar: `docs/VOICE_ARCHITECTURE.md`.

## 4. Masaüstü istemci (`usak-desktop`)

### `DaemonBridge` (`src/bridge/daemon_bridge.rs`)
- PHASE 1'den devam: `monitor::probe` arka plan iş parçacığında 2 sn'de bir
  `health.get` yapar; sonuç `CxxQtThread::queue` ile Qt ana iş parçacığına
  aktarılır (`connected`, `status`, `detail`, sürüm, PID, uptime, socket,
  son denetim). `OverviewPage` bunları gösterir.

### `WorkspaceBridge` (`src/bridge/workspace_bridge.rs`)
- QML'den `start()` çağrılınca `usak-events` okuyucu ve `usak-workspace`
  çalışan işçi iş parçacığı başlar. İşçi kendi `IpcClient` bağlantısına
  (180 sn timeout; kopunca bir kez taze bağlantıyla yeniden dener) ve
  olay okuyucusuna (800 ms okuma timeout'u, olay yoksa devam; kopunca 500 ms
  arayla yeniden abone) sahiptir. İkisi de tek bir `mpsc` kanaldan işçiye
  beslenir.
- İşçi durumu QML için JSON metinleri olarak tutar. **QML adları cxx-qt'nin
  açtığı `snake_case` adlardır** (cxx-qt 0.10 snake_case'i camelCase'e
  çevirmez): `agent_json`, `sessions_json`, `active_session_id`,
  `active_conversation_id`, `active_state`, `active_title`, `messages_json`,
  `tools_json`, `permissions_json`, `audio_json`, `voice_state`,
  `voice_partial`, `voice_transcript`, `voice_error`, `playback_state`,
  `last_error`, `default_workspace`, `connected`. Yanlış yazım QML'de
  sessizce `undefined` olur; bu yüzden QML testleriyle doğrulanmalıdır.
  Her değişiklikte anlık görüntü `queue` ile Qt ana iş parçacığına uygulanır.
- Invokable komutlar (QML'de aynı snake_case adlarla): `refresh`,
  `select_session`, `create_session`, `resume_session`, `close_session`,
  `send_chat`, `cancel_chat`, `respond_permission`, `voice_listen_start`,
  `voice_listen_stop`, `voice_listen_cancel`, `audio_stop`,
  `set_audio_devices`.
- **Oturum otomatik hazırlama:** `refresh_all` sonrasında
  `auto_prepare_session` çalışır: bellekte `ready/busy` oturum varsa seçer;
  diskte `needs_resume` oturum varsa `session.resume` çağırır; hiç oturum
  yoksa `USAK_DEFAULT_WORKSPACE` veya `HOME` klasörüyle otomatik
  `session.create` yapar. Hata olursa `last_error` arayüzde büyükçe
  gösterilir, "Yeniden Dene" `refresh` ile tekrar dener. Böylece kullanıcı
  önce oturum oluşturmak zorunda kalmaz.
- Olay işleme: `AgentStatusChanged`, `SessionUpdated`, `MessageAdded`,
  `AgentDelta` (metne ekleme), `AgentMessageCompleted` (tamamlama; final
  metni delta'nın üzerine eklemeden yazar), `ToolCall/ToolUpdate` (ayrı
  liste), `PermissionRequested/Resolved`, `TurnFailed` (auth yönlendirmesi
  dahil), ses/transkript/oynatma olayları.
- İşçi yalnızca kendi başlattığı socket bağlantılarını kullanır; yeni
  `AgentManager` yoktur, ajan mantığı daemon'dadır.

### Masaüstü widget'ı (Standart açılış — ADR 0009)
- `Main.qml` artık görünmez bir kök `Item`'dır; ortak `DaemonBridge` ve
  `WorkspaceBridge` burada oluşturulur, `QtCore.Settings` (`category:
  "widget"`) kalıcı widget ayarlarını tutar.
- Tema/simgeler `UsakTheme.qml` (`SystemPalette`, `gridUnit`, `smallSpacing`,
  `largeSpacing`) ve `UsakIcon.qml` (glif) üzerinden gelir; `org.kde.kirigami`
  importu yoktur (ADR 0015).
- Altında bir uygulama penceresi (Ayarlar/Sohbet) ve seçilen widget
  penceresi vardır:
  - Standart `Window` (Ayarlar/Sohbet) — `visible: false` başlar;
    `app.openWindow(page)` `mainPage.openPage(...)`, `show()`, `raise()`,
    `requestActivate()` çağırır. `onClosing` kapatmayı reddedip pencereyi
    gizler; uygulama widget ile yaşamaya devam eder.
  - Widget arka ucu `PlatformBridge.widget_backend()` ile seçilir
    (`USAK_WIDGET_BACKEND=layer-shell|fallback` zorlaması):
    - `LayerShellWindow.qml` — Wayland + desteklenen masaüstü:
      `org.kde.layershell 1.0`, `layer: LayerOverlay`, `anchors: AnchorRight |
      (AnchorTop/Bottom veya orta)`, `exclusionZone: -1`, `margins`,
      `keyboardInteractivity: KeyboardInteractivityNone`,
      `activateOnShow: false`, `color: "transparent"`, `scope: "dock"`
      (KWin'de `WindowType::Dock`; Glass efekti dock pencerelerine blur
      çerçevesi çizmez, `layer: Overlay` sayesinde widget diğer pencerelerin
      üstünde kalır), `wantsToBeOnActiveScreen: widgetSettings.activeScreen`.
      Kök pencere olmadığı için açılışta `widgetWindow.show()` açıkça
      çağrılır.
    - `FallbackWidgetWindow.qml` — X11, GNOME, Ubuntu/Unity, Pantheon veya
      layer-shell eklentisi yoksa: `FramelessWindowHint |
      WindowStaysOnTopHint | Tool | WindowDoesNotAcceptFocus`, sağ kenarda
      dikey konum (X11'de ekran geometrisi hesabı), `color: "transparent"`.
      Eklenti çalışma zamanında yoksa yedeğe sessizce düşülür.
- **TTS hattı:** `crates/usak-tts` (`text.rs` Türkçe konuşma normalizasyonu,
  `piper.rs` prosodi argümanları, `openai.rs` opt-in OpenAI uyumlu sağlayıcı,
  `edge.rs` opt-in Edge neural sağlayıcı + ffmpeg; `discover_tts()` trait
  object fabrikası) + `apps/usakd/src/voice.rs` (`tts_worker` cümle
  ön-sentezleme/prefetch, generation tabanlı barge-in). Ayrıntı: ADR 0012–0014.
- `WidgetView`: büyükçe nesne. Varsayılan `characters` görünümü
  `characters_dir` klasöründeki PNG'leri (`normal.png`, `dusunuyorum.png`,
  `daha fazla dusunuyorum.png`, `bilmiyorum.png`, `bu ne laan.png`,
  `bu beni asar.png`, `nah yapamassin.png`, `siritmak.png`,
  `ok anlasildi.png`, `aslinda guzel fikrim var.png`,
  `fikrina kabullandim ama hic hos olmadi.png`, `cildirdim.png`) durum
  makinesine göre çizer; çerçeve/daire/arka plan yoktur. Klasör yoksa
  `orb`/`arch`/`skull`/`mic`/özel görsel (PNG/SVG/WebP/GIF) kullanılabilir.
  Dinlemede 3 genişleyen halka, konuşmada 12 kıvılcım; caption kutusuz,
  kontur gölgeli düz metindir. Sol tık **dikte mantığıyla** toggle eder
  (`voice_listen_toggle`; ilk tık başlat, ikinci tık bitir/gönder); sağ tık
  menüsü pencere içinde çizilir: Ayarlar / Sohbeti Aç / Çıkış (`Qt.quit()`).
  Karakter seçimi: hata → `bilmiyorum`/`bu ne laan`; ajan düşünüyor →
  `dusunuyorum`, 3,5 sn veya araç çağrısında `daha fazla dusunuyorum`;
  yanıt bitince son mesaj + araç sayısı üzerinden deterministik anahtar
  kelime eşlemesi (öneri/fikir, ret, hata, onay, başarı, uzun/araç yoğun);
  tepki 18 sn kalır. Ayrıntı: ADR 0010.
- `characters_dir` `WorkspaceBridge` tarafından açılışta keşfedilir
  (`USAK_CHARACTERS_DIR`, XDG veri dizini, proje kökü `karakterler/`, cwd).
  Aynı taramada `native/character_trim.cpp` (`QImage`) her PNG'nin saydam
  olmayan içerik sınır kutusunu ölçer ve `character_metrics_json` olarak
  QML'e verilir. `WidgetView` `sourceClipRect` ile bu kutuyu kırpar ve tüm
  karakterleri `targetHeight = min(artSize, (width - 12) / 1.85)` yüksekliğine
  ölçekler; en geniş karakter (`bu beni asar`, 1.83) bile pencereye sığar,
  tüm karakterler aynı görsel boyuttadır. Ölçüsü olmayan yeni dosyalar eski
  `PreserveAspectFit` yedeğine düşer.
- **Global kısayol:** `native/global_shortcut.cpp` önce XDG Desktop Portal
  `org.freedesktop.portal.GlobalShortcuts` kaydını dener (asenkron D-Bus:
  `CreateSession` → `Response(session_handle)` → `BindShortcuts`
  (`toggle_listen`, `CTRL+ALT+u`, `"USAK: Dinlemeyi Başlat/Durdur"`) →
  `Response` → `Activated`). Portal yoksa/başarısızsa derleme sırasında
  bulunduysa KF6 `KGlobalAccel` + `QAction` (`usak_toggle_listen`) yedeği
  kullanılır; o da yoksa uyarı basılır ve `usak-desktop --toggle-listen`
  önerilir. Tetiklenince Rust callback'i bir iş parçacığında
  `control::toggle_listen_from_env()` çalıştırır; bu fonksiyon daemon'a
  bağlanıp etkin oturumu bulur/gerekirse sürdürür ve `voice.listen.toggle`
  gönderir. Aynı fonksiyon `--toggle-listen` CLI moduyla da çalışır.
- Quick Controls stili: `QT_QUICK_CONTROLS_STYLE` → yoksa KDE masaüstü +
  `qqc2-desktop-style` kuruluysa `org.kde.desktop` → aksi halde `Fusion`.
- `ConversationPage` mikrofon düğmesi de basılı tutma yerine tıklama ile
  `voice_listen_toggle` çağırır.
- Caption kaynağı: bağlantı/oturum durumu, `voice_partial` (dinleme),
  `agentBusy` (düşünüyor), yeni `SpeechCaption` olayından gelen
  `speech_caption` (o an okunan cümle), hata. Ayarlar sayfasındaki
  "Masaüstü widget'ı" kartı presetleri, özel dosya seçiciyi, boyutu, sağ
  boşluğu, dikey konumu, etkin ekran takibini, caption ve hareket azaltmayı
  canlı değiştirir.
- KWin 6.8 + kullanıcının Glass efekti (`BlurNonMatching=true`) tüm
  pencerelere blur uygular; `scope: "dock"` bu çerçeveyi kaldırır (bkz. ADR
  0010 ek notu). Pencere dikdörtgeninin şeffaf kısımları fare girişini
  yakalar (input region maskesi yok).

### QML sayfaları (ayarlar/sohbet penceresi)
- Pencere widget menüsünden açıldığında ilk sayfa `ConversationPage`'dir
  (Ctrl+1..4 kısayolları ile diğer sayfalara geçilir).
- `OverviewPage`: daemon sağlığı (PHASE 1 sözleşmesi korunur).
- `ConversationPage` (sade sesli asistan): ortada büyük dairesel mikrofon
  düğmesi; `listening` sırasında 3 genişleyen halka + 7 çubuklu dalga,
  `agent_speaking` sırasında dönen 12 kıvılcım + nabız halkası. Üstte compact
  mesaj balonları (gerçek streaming), izin kartı, hata bandı; altta durum
  başlığı/açıklaması, geçici transkript, bağlamsal düğmeler (Kaydı İptal Et,
  Sesi Durdur, Ajanı Durdur, Oturumu Sürdür, Klavyeyle Yaz) ve isteğe bağlı
  metin girişi. Tek tıklama kısa kayıt hatası göstermez, sessizce `idle`
  döner; tıklama toggle eder (ilk tık başlatır, ikinci tık bitirip gönderir).
- `AgentPage`: OpenCode durumu, yetenek listesi (initialize yanıtından),
  auth yönlendirmesi, çalışma klasörüyle yeni oturum (isteğe bağlı), oturum
  listesi (Sohbette Aç / Sürdür / Kapat) ve resume/load farkı açıklaması.
- `SettingsPage`: PipeWire mikrofon/hoparlör seçimi (sistem varsayılanı
  seçeneğiyle), cihazları yenileme, salt okunur socket bilgisi.
- `Navigation`: "Sürüm 0.1.0 · PHASE 2+3".
- Bilinen QML tuzağı: `ComboBox`'ta `placeholderText` yoktur; bu tür
  olmayan özellik atamaları `object_creation_failed` ile kök nesneyi
  düşürür. QML değişikliklerinden sonra uygulama yüklenerek doğrulanmalıdır.

## 5. Hata, güvenlik ve veri sınırları

- IPC hataları tipli (`invalid_request`, `not_found`, `conflict`,
  `unavailable`, ...); auth gerekliyse `guidance = "opencode auth login"`.
- ACP alt süreci shell'siz başlatılır; stdin/stdout asla loglanmaz, stderr
  600 karakterle kısıtlanıp debug loglanır. `USAK_OPENCODE_PATH` mutlak yol
  doğrulanır.
- SQLite'a kimlik bilgisi, token, ham ses yazılmaz; yalnızca oturum
  eşlemesi, yetenek JSON'u, mesaj metni ve durum. DB dosyası kullanıcı
  veri dizinindedir (varsayılan `~/.local/share/usak/usak.db`); bu sürümde
  ayrıca dosya izni sıkılaştırması yapılmaz (dir `0700` yeterlidir).
- Ağ yalnızca `127.0.0.1` üzerindeki whisper-server HTTP isteği ve OpenCode
  sürecinin kendi ağ erişimidir; USAK dışa açık port dinlemez.
- Mikrofon yalnızca PTT basılıyken açıktır; sürekli dinleme/wake-word yoktur.
- Ayrıntılı güncel değerlendirme: `docs/SECURITY_MODEL.md`.
