# USAK — Dependency Audit

**Tarih:** 2026-12-27
**Kural:** Yeni bir bağımlılık eklenmeden önce mevcut crate ve sistem
kütüphaneleri değerlendirilir. Sürümler `Cargo.lock` ile sabitlenir.

## 1. Sistem bağımlılıkları

| Bağımlılık | Gerekli sürüm / paket | Kurulu durum | Kullanım amacı | PHASE |
|---|---|---|---|---|
| Rust toolchain | `rust` / `rustup` 1.101+ | Kurulu (1.101.0) | Tüm crate'ler | 0–10 |
| C/C++ derleyici | `gcc` 16.2.1 | Kurulu | CXX-Qt üretilen C++ kodu | 1 |
| CMake | `cmake` 4.5.2 | Kurulu | CXX-Qt `cxx-qt-build` iç kullanımı | 1 |
| Ninja | `ninja` 1.13.2 | Kurulu | CXX-Qt C++ derleme hızı | 1 |
| pkg-config | `pkgconf` 3.0.11 | Kurulu | Sistem kütüphane keşfi | 1 |
| Qt 6 Base | `qt6-base` 6.12.1 | Kurulu | QGuiApplication, QString, QUrl | 1 |
| Qt 6 Declarative | `qt6-declarative` 6.12.1 | Kurulu | QQmlApplicationEngine, QtQuick | 1 |
| Qt 6 Quick Controls 2 | `qt6-declarative` içinde | Kurulu | QML kontrolleri (`org.kde.desktop` stili ile) | 1 |
| Qt 6 SVG / Wayland | `qt6-svg`, `qt6-wayland` 6.12.1 | Kurulu | KDE tarzı varlıklar, Wayland oturumu | 1 |
| Kirigami | `kirigami` 6.33.0 | Kurulu, **gerekmiyor** (ADR 0015) | QML'den çıkarıldı; `UsakTheme.qml`/`UsakIcon.qml` kullanılır | 1 |
| QQC2 Desktop Style | `qqc2-desktop-style` 6.33.0 | Kurulu, **isteğe bağlı** | Yalnız KDE masaüstünde `org.kde.desktop` stili; yoksa `Fusion` | 1 |
| Breeze Icons | `breeze-icons` 6.33.0 | Kurulu, **gerekmiyor** | Widget simgeleri `UsakIcon.qml` glifleri; standart Qt denetim ikonları için isteğe bağlı | 1 |
| `extra-cmake-modules` | `extra-cmake-modules` 6.x | **Kurulu değil** | KDE CMake kurulumu (ECM) | Paketleme (opsiyonel, PHASE 1 engeli değil) |
| PipeWire | `pipewire` 1.6.12, `pipewire-pulse`, `wireplumber` | Kurulu | Ses yakalama/oynatma | 3 |
| `libpipewire-0.3` geliştirme | PipeWire API başlıkları (`pkg-config` 1.6.12 görüyor) | Kurulu | Rust ses backend'i | 3 |
| Qt 6 Multimedia | `qt6-multimedia` 6.12.1 | Kurulu | Gelecek ses arka ucu alternatifi | 3 |
| OpenCode | `opencode` v2.6.7 | Kurulu | İlk ACP ajanı | 2 |
| Codex CLI | `codex-cli` 0.179.0 | Kurulu | App Server adaptörü | 5 |
| Claude Code | — | **Kurulu değil** | Claude adaptörü | 5 |
| Gemini CLI | — | **Kurulu değil** | Gemini adaptörü | 5 |
| `cargo-nextest` | — | **Kurulu değil** | Hızlı test çalıştırıcı | Opsiyonel |

Kurulum gereken sistem paketleri (yalnızca gerektiğinde, kullanıcı onayıyla):

```bash
# Paketleme aşamasında isteğe bağlı
sudo pacman -S extra-cmake-modules
# PHASE 5 öncesi (kullanıcı tercihine göre)
sudo pacman -S --needed claude-code gemini-cli   # paket adları doğrulanmalı
# Opsiyonel test aracı
cargo install cargo-nextest --locked
```

## 2. Rust crate bağımlılıkları

Kesin sürümler `Cargo.lock` dosyasındadır. Bildirim aralıkları:

| Crate | Aralık | Kullanıldığı yer | Gerekçe |
|---|---|---|---|
| `serde` + `serde_json` | 1.0 | domain, ipc | Tipli veri modeli ve JSON Lines IPC |
| `chrono` | 0.4 (`serde, clock, std`) | domain, ipc, desktop | UTC zaman damgaları (RFC 3339) |
| `uuid` | 1.0 (`v4, serde`) | domain, ipc | Çakışmasız iç kimlikler |
| `thiserror` | 2.0 | tüm crate'ler | Açık, tipli hata türleri |
| `tracing` / `tracing-subscriber` | 0.1 / 0.3 (`env-filter, fmt`) | logging, daemon, desktop | Yapılandırılmış günlük, gizli bilgi loglamama |
| `tokio` | 1.x (`rt-multi-thread, macros, net, io-util, signal, time, sync`) | usakd (lib), usak-ipc (feature `tokio`) | Daemon kabul döngüsü, graceful shutdown, sınırlı async çerçeve okuma |
| `cxx` | 1.0 | usak-desktop | CXX-Qt köprü tipleri |
| `cxx-qt` | 0.10 | usak-desktop | Rust QObject ve Qt iş parçacığı kuyruğu |
| `cxx-qt-lib` | 0.10 (`qt_full`) | usak-desktop | `QGuiApplication`, `QQmlApplicationEngine`, `QString`, `QUrl`, `QQuickStyle` |
| `cxx-qt-build` | 0.10 (`link_qt_object_files`) | usak-desktop (build) | Statik QML modülü + Qt bağlama |
| `tempfile` (dev) | 3 | usakd testleri | Geçici socket dizinleri |
| `libc` (dev) | 0.2 | usakd testleri | Testte SIGTERM gönderme |

## 3. Neden yeni büyük kütüphane yok?

- **GUI çatısı yok (Electron/WebView/iced/egui):** Qt 6 + QML (CXX-Qt resmî
  Rust köprüsü); Kirigami artık zorunlu değil (ADR 0015).
- **Async runtime UI'da yok:** Masaüstü köprü iş parçacığı senkron `UnixStream`
  istemcisi kullanır; Qt ana iş parçacığı bloklanmaz. Tokio yalnızca daemon
  tarafındadır.
- **Veritabanı yok (henüz):** SQLite PHASE 7 kapsamındadır; PHASE 1'de
  kalıcılık iddiası yoktur.
- **Ses crate'i yok (henüz):** STT/TTS/PipeWire PHASE 3 kapsamındadır.

## 4. PHASE 2+3 ile eklenen bağımlılıklar

### Rust crate'leri (Cargo.lock ile sabit)
| Crate | Sürüm | Lisans | Kullanım |
|---|---|---|---|
| `agent-client-protocol` | 5.10.0 (`process` feature) | Apache-2.0 | Resmî ACP v1 istemcisi ve `opencode acp` süreç yönetimi |
| `rusqlite` | 0.32 (`bundled`) | MIT | SQLite kalıcılık; sistem sqlite kütüphanesine bağlı değil |
| `ureq` | 2.x (`default-features=false`) | MIT/Apache-2.0 | Yerel whisper-server `/inference` HTTP (127.0.0.1) |
| `async-trait` | 0.1 | MIT/Apache-2.0 | `usak-agent-api`, STT/TTS trait'leri |
| `tokio` ek özellikleri | `process`, `sync` | MIT | Alt süreçler (`pw-record`, `pw-play`, Piper), `mpsc`/`watch`/`oneshot`/`broadcast` |

### Kullanıcı alanı ses çalışma zamanları (sistem paketi değil)
| Bileşen | Yol / sürüm | Kaynak | Lisans / not |
|---|---|---|---|
| Piper Python paketi | `$HOME/.local/share/usak/tts-pydeps` (`piper_tts 1.9.2`, `onnxruntime 1.32.0 cp314`, `numpy 2.5.5`, `pathvalidate 3.3.1`) | PyPI wheel'leri geçici bir indirme dizininden alındı | `piper-tts` **GPL-3.0-or-later**; ayrı süreçte çağrılır, USAK'a bağlanmaz/dağıtılmaz (ADR 0008) |
| Türkçe Piper modeli | `~/.local/share/usak/models/tts/piper/tr_TR-dfki-medium.onnx` (+`.json`, ~61 MB) | Kullanıcı alanı indirmesi | **CC BY-NC-SA 4.0** — ticari kullanıma uygun değil |
| whisper-server (Vulkan) | `$HOME/.local/share/dikte/bin/whisper/<sürüm>/whisper-server` | Dikte kullanıcı kurulumu | whisper.cpp ekosistemi; USAK deposuna dahil değil |
| Whisper modeli | `$HOME/.local/share/dikte/models/whisper/ggml-large-v3-q5_0.bin` (~1,08 GB) | Dikte kullanıcı kurulumu | Model lisansı/kaynağı Dikte kurulumuna tabidir; USAK deposuna dahil değil |
| PipeWire CLI | `pw-record`, `pw-play`, `wpctl`, `pw-loopback` (PipeWire 1.6.12) | Sistemde kurulu `pipewire` paketi | Test sırasında `pw-loopback` geçici süreç olarak kullanıldı |
| Python 3 + modül | `python3 -m piper_tts` | Sistem Python 3 | Piper süreç başlatıcı |

Kurulan sistem paketi yoktur; `sudo` kullanılmadı; PipeWire/KDE ayarları
değiştirilmedi. Geçici test verileri (DB, loglar, test WAV'ı, Python
scriptleri) depo dışındadır. Eski `piper1.2` ikilisi
`~/.local/share/usak/models/tts/piper/piper` modelle uyumsuz olduğu için
kullanılmaz.

### Eksik / dışsal bağımlılık sınırı
- Başka bir makinede ses için Dikte whisper-server/modeli ve Piper
  pydeps/modeli yoksa `voice.listen.start` veya TTS açık hata verir; otomatik
  kurulum/indirme kodu yoktur. Yollar `USAK_WHISPER_*` ve `USAK_PIPER_*`
  ortam değişkenleriyle geçersiz kılınabilir.
- `piper_tts` tekerlekleri hash doğrulamalı bir kurulum betiğiyle
  kurulmadı; gelecekte checksum sabitlemesi önerilir.


## 5. Masaüstü widget'ı için eklenen sistem bileşeni (PHASE 3+ / ADR 0009)

| Bileşen | Sürüm / durum | Kullanım |
|---|---|---|
| `layer-shell-qt` | 6.8.4, **kurulu** (yeni paket kurulmadı) | QML `org.kde.layershell 1.0`: `Window` layer-shell (`LayerOverlay`, `AnchorRight`, `exclusionZone`, `margins`, `keyboardInteractivity`, `scope`); ayrıca `libLayerShellQtInterface.so` ve Qt Wayland `liblayer-shell.so` eklentisi |
| KWin `zwlr_layer_shell_v1` | v5, oturumda etkin | Widget'ın sağ kenarda, diğer pencerelerin üstünde konumlanması |
| Qt `QtCore.Settings` / `QtQuick.Dialogs` | Qt 6.12.1 ile birlikte | `USAK/usak-desktop.conf` widget ayarları ve özel görsel dosya seçici |

Yeni Rust crate'i eklenmedi. Widget görselleri (`qml/assets/arch.svg`,
`skull.svg`) USAK kaynağıdır; kullanıcı tarafından sağlanan özel görseller
lisansına tabidir.


## 6. Karakterler, KGlobalAccel ve toggle (ADR 0010)

| Bileşen | Durum | Kullanım |
|---|---|---|
| `cc` (Cargo build-dependency) | Cargo ile çözülür (mevcut C++ derleme zinciri) | `native/global_shortcut.cpp` C++17 derlemesi |
| KF6 `KGlobalAccel` (`libKF6GlobalAccel.so`, `/usr/include/KF6/KGlobalAccel`) | KDE Framework 6.33 kurulu; yeni paket kurulmadı | `usak_toggle_listen` global kısayolu (`Ctrl+Alt+U`) |
| Qt6DBus (`libQt6DBus`) + Qt6Gui/Core başlıkları | Qt 6.12.1 ile kurulu | KGlobalAccel bağımlılığı/linki; `native/character_trim.cpp` için `QImage` (QtGui) |
| `karakterler/*.png` | Kullanıcı klasörü (depo dışında, `.gitignore`) | Durum karakterleri: normal, dusunuyorum, daha fazla dusunuyorum, bilmiyorum, bu ne laan, bu beni asar, nah yapamassin, siritmak, ok anlasildi, aslinda guzel fikrim var, fikrina kabullandim ama hic hos olmadi, cildirdim |


## 7. Opt-in OpenAI uyumlu TTS (ADR 0013)

| Bileşen | Durum | Kullanım |
|---|---|---|
| `ureq` (mevcut workspace bağımlılığı) | Mevcut; yeni paket yok | `crates/usak-tts/src/openai.rs` içinde opt-in `POST /audio/speech` HTTP isteği |
| `usak-audio` (workspace crate) | Mevcut; yeni paket yok | OpenAI WAV yanıtını PCM16 olarak ayrıştırma (`parse_wav_pcm16`) ve mono dönüşümü |
| `OPENAI_API_KEY` / `USAK_OPENAI_API_KEY` | Kullanıcı sırrı; loglanmaz | Yalnızca opt-in OpenAI sağlayıcısı seçildiğinde Authorization header'ına eklenir; hiçbir log/hata metnine yazılmaz |


## 8. Opt-in Edge neural TTS (ADR 0014)

| Bileşen | Durum | Kullanım |
|---|---|---|
| `edge-tts` (Python paketi) | Kullanıcı alanına kurulur (`venv`/`pip`); sistem paketi yok | `python3 -m edge_tts` ile Türkçe neural ses (`tr-TR-EmelNeural`, `tr-TR-AhmetNeural`); metin Microsoft çevrimiçi servisine gider, anahtar gerekmez |
| `ffmpeg` | Sistemde mevcut (`/usr/bin/ffmpeg`) | Edge MP3 çıktısını 24 kHz mono PCM16'e dönüştürme; yeni Rust bağımlılığı yok |
| `tempfile` (workspace crate) | Mevcut; yeni paket yok | Edge sentez/PCM geçici dosyaları için benzersiz tempdir |


## 9. Linux masaüstü taşınabilirliği (ADR 0015, issue #2)

| Bileşen | Durum | Kullanım |
|---|---|---|
| `Qt6DBus` | Qt 6.12.1 ile kurulu (`pkg-config Qt6DBus`) | XDG Desktop Portal `GlobalShortcuts` istemcisi (`native/global_shortcut.cpp`) |
| Qt6 `moc` | `/usr/lib/qt6/moc` 6.12.1 (`pkg-config --variable=libexecdir Qt6Core` / `qmake6 -query`) | `build.rs` sürüm doğrulamalı keşif; `/usr/bin/moc` Qt5 5.15 ile karışmaz |
| `KF6GlobalAccel` | Kurulu, **isteğe bağlı** | Yalnız portal yoksa kullanılan KDE kısayol yedeği; başlık/kütüphane yoksa `USAK_HAVE_KGLOBALACCEL=0` ile derlenir |
| `layer-shell-qt` | Kurulu, **isteğe bağlı** | KDE/Wayland layer-shell widget penceresi; yoksa `FallbackWidgetWindow.qml` |
| `qmake6` | `qt6-base` içinde kurulu | `moc` konumu için son çare sorgu |
| Yeni Rust crate'i | **Yok** | `PlatformBridge` cxx-qt mevcut bağımlılıklarla; `global_shortcut.cpp` yalnız `cc` + Qt6DBus |

KDE masaüstünde ek paket kurulmadı; sistem ayarı değiştirilmedi.
