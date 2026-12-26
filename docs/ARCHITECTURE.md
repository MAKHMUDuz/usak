# JARVIS — Mimari (PHASE 1 itibarıyla gerçek durum)

**Son güncelleme:** 2026-12-26
**Kapsam:** Yalnızca PHASE 0 ve PHASE 1'de gerçekten kodlanan bileşenler.
Bu belge kodla uyuşmayan hiçbir bileşeni "var" gibi anlatmaz.

## 1. Genel görünüm

```
┌─────────────────────────────────────────────────────────────┐
│ jarvis-desktop (ayrı süreç)                                 │
│                                                             │
│  Qt 6.12 + QML + Kirigami 6.33 (Wayland / KDE Plasma 6)    │
│  ┌───────────────────────┐   ┌───────────────────────────┐  │
│  │ QML sunum katmanı     │   │ Rust bridge               │  │
│  │ Main / MainPage       │◄──┤ DaemonBridge (CXX-Qt      │  │
│  │ Navigation            │   │ QObject, qproperty,       │  │
│  │ Overview / Sohbet /   │   │ qinvokable)               │  │
│  │ Ajanlar / Ayarlar     │   │ monitor::probe()          │  │
│  └───────────────────────┘   │ arka plan iş parçacığı    │  │
│                              └─────────────┬─────────────┘  │
└────────────────────────────────────────────┼────────────────┘
                                             │ Unix domain socket
                                             │ JSON Lines, protocol v1
                                             │ (senkron istemci, bounded)
┌────────────────────────────────────────────▼────────────────┐
│ jarvisd (ayrı süreç, Tokio async)                           │
│  startup: runtime dizini 0700, socket 0600, stale kontrolü  │
│  service: UnixListener, en fazla 64 eşzamanlı bağlantı,     │
│           bounded çerçeve (64 KiB), okuma/yazma timeout     │
│  shutdown: SIGINT / SIGTERM → temiz kapanış, socket silme   │
│  şimdilik tek istek türü: health.get                        │
└─────────────────────────────────────────────────────────────┘
```

`jarvis-desktop` bir web/Electron uygulaması değildir: QML yalnızca sunum
katmanıdır; iş mantığı Rust tarafındadır. `jarvisd` masaüstünden bağımsız
yaşam döngüsüne sahiptir; pencere kapanınca çalışmaya devam eder.

## 2. Workspace ve crate sınırları

| Yol | Sorumluluk | PHASE 1 durumu |
|---|---|---|
| `crates/jarvis-domain` | Saf domain tipleri: newtype kimlikler, ajan türü/yetenekleri/bağlantı durumu, mesaj/araç/terminal olayları, izin tipleri, ses çerçevesi/transkript, konuşma durum makinesi | Var, gerçek tipler, 10 sözleşme testi. Henüz başka crate tarafından tüketilmiyor (PHASE 2 adaptörleri kullanacak) |
| `crates/jarvis-config` | XDG uyumlu runtime/config yolu ve socket yolu çözümleme; `JARVIS_SOCKET` geçersiz kılması; Unix socket yol uzunluğu denetimi | Var, 7 test |
| `crates/jarvis-logging` | `tracing` + `EnvFilter` ile stderr günlük başlatma (`JARVIS_LOG`) | Var, 2 test |
| `crates/jarvis-ipc` | Protokol v1 tipleri, JSON tel dönüşümü, bounded JSON Lines çerçeveleme (sync + opsiyonel Tokio), senkron `IpcClient`/`health_check` | Var, 9 + 1 (tokio feature) test |
| `apps/jarvisd` | Yerel daemon: socket yaşam döngüsü, IPC servisi, sinyal yönetimi | Var, 4 gerçek süreç entegrasyon testi |
| `apps/jarvis-desktop` | Native Qt 6/Kirigami uygulaması, CXX-Qt köprüsü, daemon sağlık izleme | Var, 7 test; Wayland'da çalışır durumda doğrulandı |

Henüz **oluşturulmayan** crate'ler (bilinçli olarak ilgili fazlara bırakıldı):
`jarvis-core`, `jarvis-event-bus`, `jarvis-agent-api`, `jarvis-session`,
`jarvis-conversation`, `jarvis-terminal`, `jarvis-permissions`,
`jarvis-persistence`, `jarvis-audio`, `jarvis-stt`, `jarvis-tts`, `jarvis-vad`,
`jarvis-telemetry`, `jarvis-plugin-api`, `adapters/*`, `plugins/*`, `models/*`,
`packaging/*`, `tests/*` (kök düzey). Bunlar için boş/placeholder crate
oluşturulmadı.

## 3. Masaüstü istemci akışı

1. `main` → `app::run()`: `jarvis_logging::init`, `QGuiApplication`,
   `QQmlApplicationEngine`. `QT_QUICK_CONTROLS_STYLE` yoksa `org.kde.desktop`.
2. `Main.qml`: `Kirigami.AbstractApplicationWindow` (`visible: true`,
   başlık `JARVIS`), `DaemonBridge {}` örneği, `MainPage`.
3. `Component.onCompleted`: `daemon.ready()` (başlangıç ölçümü için
   `ui.ready` logu) ve `daemon.start()`.
4. `DaemonBridge::start()` (Qt ana iş parçacığı):
   - `JarvisPaths::from_env()` ile socket yolunu çözer; hata olursa arayüzde
     `status = "error"` gösterir.
   - Başlangıç görünümünü `connecting` yapar.
   - `MonitorRuntime` (Mutex + Condvar) oluşturur, `CxxQtThread` klonunu alır
     ve `jarvis-daemon-probe` adlı arka plan iş parçacığını başlatır.
5. Worker döngüsü: `monitor::probe(&socket)` (800 ms timeout) → `StatusView`.
   Sonuç `qt_thread.queue(|bridge| bridge.apply_view(view))` ile Qt ana iş
   parçacığında Q_PROPERTY setter'larına uygulanır. Ardından 2 saniye
   `Condvar::wait_timeout_while` ile bekler; `refresh()` veya `Drop` uyanma
   üretir.
6. QML'de `OverviewPage` yalnızca `bridge.connected`, `bridge.status`,
   `bridge.detail`, `bridge.version`, `bridge.pid`, `bridge.uptime`,
   `bridge.socket`, `bridge.checked` özelliklerini bağlar. Hesaplama/karar
   QML'de yapılmaz; QML sadece hazır görünümü gösterir, buton `refresh()`
   çağırır.
7. `DaemonBridgeRust::drop`: runtime'a stop sinyali verir. Worker, Qt nesnesi
   yok olduktan sonra `queue` hatasıyla veya stop sinyaliyle çıkar.

QML sayfaları: `Main.qml`, `MainPage.qml`, `Navigation.qml`,
`OverviewPage.qml`, `ConversationPage.qml`, `AgentPage.qml`,
`SettingsPage.qml`, `PhaseNotice.qml`. Sohbet/Ajanlar sayfaları gerçek
uygulama gelene kadar açıkça "Henüz etkin değil" der; sahte mesaj, sahte ajan
veya sahte terminal gösterilmez. Ayarlar sayfası yalnızca salt okunur socket
bilgisi gösterir; yapılandırma dosyası henüz yoktur.

## 4. Daemon yaşam döngüsü

### Başlatma (`startup.rs`)
- `JarvisPaths::from_env()` zorunlu `XDG_RUNTIME_DIR` mutlak yol ister;
  paylaşılan `/tmp`'ye sessiz geri dönüş yoktur.
- `$XDG_RUNTIME_DIR/jarvis` yoksa `0700` ile oluşturulur; varsa symlink
  olmadığı, dizin olduğu ve sahipliği doğrulanır, izinler `0700` yapılır.
- Socket üst dizini runtime dizini dışındaysa (yalnızca `JARVIS_SOCKET`
  geçersiz kılmasıyla mümkün) mevcut, symlink olmayan ve kullanıcıya ait
  olmalıdır.
- Mevcut socket yolu:
  - symlink veya socket olmayan dosya ise **dokunulmaz**, hata döner;
  - sahibi başka kullanıcıysa reddedilir;
  - `connect()` başarılıysa ikinci daemon reddedilir (`AlreadyRunning`);
  - yalnızca sahipli socket ve `ConnectionRefused`/`NotFound` durumunda
    stale kabul edilip kaldırılır.
- `tokio::net::UnixListener::bind`; ardından socket izinleri `0600`.
  Bind sonrası herhangi bir hata `SocketCleanup` RAII muhafızıyla socket'i
  (yalnızca hâlâ socket ise) temizler.

### Servis (`service.rs`)
- `serve(listener, started_at, shutdown)` `tokio::select!` ile kapanma
  sinyalini ve `listener.accept()`'i yarıştırır.
- Eşzamanlı bağlantılar `Semaphore(64)` ile sınırlıdır; sınır dolunca yeni
  bağlantı hemen kapatılır. Her bağlantı kendi Tokio görevindedir; yavaş bir
  istemci diğerlerini kilitlemez.
- Bağlantı başına akış: bounded async satır okuma (`MAX_FRAME_BYTES` = 64 KiB,
  okuma sırasında sınır aşılırsa bellek büyümeden kesilir), 5 sn okuma
  timeout'u, 30 sn boşta kalma timeout'u, `Request::from_json`, `dispatch`,
  `Response::to_json`, 5 sn yazma timeout'u.
- İstek sürümü `PROTOCOL_VERSION` (1) değilse `unsupported_version` hatası
  döner. Bilinmeyen istek türünde request_id çıkarılabiliyorsa `invalid_request`
  yanıtı yazılır; çıkarılamıyorsa bağlantı kapatılır. Günlüğe istek gövdesi
  veya kimlik bilgisi yazılmaz.
- `health.get` yanıtı: servis adı, crate sürümü, protokol sürümü, gerçek PID,
  monoton `Instant` tabanlı `uptime_ms`, UTC `started_at`.

### Kapanış (`shutdown.rs`, `main.rs`)
- `SIGINT` (ctrl-c) veya `SIGTERM` `serve` döngüsünü sonlandırır; socket
  muhafızı dosyayı yalnızca socket ise siler; süreç `0` ile çıkar.
- Hata durumunda `tracing::error` loglanır ve süreç `1` ile çıkar.

## 5. IPC kodlama sınırı

- **Protokol tipleri** (`protocol.rs`): `Request`, `RequestBody::HealthGet`,
  `Response`, `ResponseBody`, `ResponsePayload::Health`, `HealthPayload`,
  `IpcError`, `IpcErrorCode`, `RequestId`. Tel formatına dönüşüm elle
  yazılmış `RequestWire`/`ResponseWire` struct'larıyla yapılır; böylece JSON
  şekli sözleşmede açıkça doğrulanır.
- **Çerçeveleme** (`framing.rs`): satır sonuyla ayrılmış JSON; okuma
  `fill_buf` tabanlıdır ve `max_bytes` sınırını aşmadan durur. `write_frame`
  gömülü `\n`/`\r` reddeder.
- **Senkron istemci** (`client.rs`): `UnixStream` + `BufReader`; bağlantıda
  okuma/yazma timeout'u; yanıt `request_id` ve `version` doğrulaması; daemon
  hata yanıtını `ClientError::Daemon`'a, protokol uyuşmazlığını
  `ProtocolError::VersionMismatch`'e çevirir.
- **Async çerçeveleme** yalnızca `tokio` feature'ı ile derlenir
  (`framing::tokio_io`); daemon bu feature'ı kullanır.

## 6. Yapılandırma

`jarvis-config` yalnızca yol çözümleme yapar:
- runtime dizini: `$XDG_RUNTIME_DIR/jarvis`
- config dizini: `$XDG_CONFIG_HOME/jarvis` yoksa `$HOME/.config/jarvis`
- socket: varsayılan `runtime_dir/jarvisd.sock`, `JARVIS_SOCKET` mutlak yolsa
  o değer; tüm yollar mutlak olmalı ve socket yolu ≤ 107 bayt olmalı.

TOML yapılandırma dosyası, kullanıcı tercihleri ve gizli bilgi yönetimi henüz
yoktur (Settings/Security fazları).

## 7. Sonraki fazlarda bu mimariye eklenecekler (henüz yok)

- **PHASE 2:** `jarvis-agent-api`, ACP/JSON-RPC taşıma katmanı, OpenCode
  adaptörü, session/prompt/update akışı, izin olayları, SQLite'a oturum kaydı.
- **PHASE 3:** PipeWire ses yakalama/oynatma, VAD, STT/TTS sağlayıcı katmanı,
  streaming TTS, barge-in.
- **PHASE 4+:** gerçek sesli sohbet durum makinesi (domain'de iskeleti var),
  çoklu ajan adaptörleri, canlı terminal, kalıcılık, güvenlik politikası,
  plugin/MCP, wake word.

Bu bileşenler eklendiğinde her biri kendi crate'ine/sürecine sınırlı
kalacak; QML yalnızca sunum katmanı olmaya devam edecek.
