# JARVIS

**Native Linux AI Agent Desktop · Rust · KDE Plasma 6 · Qt 6 + Kirigami**

JARVIS, kullanıcının seçtiği CLI yapay zekâ ajanıyla (ileride OpenCode, Codex,
Claude Code, Gemini CLI ve generic PTY) yerel sesli doğal dil üzerinden iletişim
kurmasını sağlayan native bir masaüstü istemcisidir. JARVIS'in kendisi ikinci bir
LLM değildir; ajanın gerçek oturumunu, gerçek yanıtını ve gerçek araç olaylarını
koruyan bir aktarım ve masaüstü katmanıdır.

## Mevcut durum: PHASE 1 (Project Foundation)

Bu depo şu anda yalnızca **PHASE 0 (Environment Audit)** ve
**PHASE 1 (Project Foundation)** kapsamını içerir.

Çalışan:

- `jarvisd`: kullanıcıya özel Unix domain socket üzerinden versioned IPC sunan
  yerel daemon. `health.get` isteğine gerçek süreç/çalışma süresi bilgisiyle
  yanıt verir. SIGINT/SIGTERM ile temiz kapanır, socket dosyasını temizler.
- `jarvis-desktop`: Qt 6 + QML + Kirigami (CXX-Qt köprüsü) native KDE
  uygulaması. Rust arka plan iş parçacığı daemon'a health isteği gönderir;
  gerçek bağlantı durumu, sürüm, PID, çalışma süresi, socket yolu ve son
  denetim zamanı arayüzde gösterilir.
- `jarvis-domain`: ID newtype'ları, ajan yetenekleri, oturum/görev/konuşma
  durumları, izin ve ses veri tipleri (kullanılmayanlar için sahte davranış yok).
- `jarvis-config`: XDG uyumlu çalışma/config dizinleri ve socket yolu çözümleme.
- `jarvis-logging`: yapılandırılmış `tracing` başlatma.
- `jarvis-ipc`: versioned, bounded, JSON Lines IPC protokolü ve senkron istemci.

Henüz **yok** (sonraki fazlar): ajan adaptörleri (PHASE 2), STT/TTS/VAD (PHASE 3),
sesli sohbet (PHASE 4), çoklu ajan (PHASE 5), terminal (PHASE 6), SQLite
kalıcılık (PHASE 7), güvenlik politikası motoru (PHASE 8), eklentiler (PHASE 9).
Arayüz bu özellikleri çalışıyormuş gibi göstermez.

## Gereksinimler (Arch Linux)

Kurulu olması gerekenler:

- Rust toolchain 1.101+ (`rustup`, `rustfmt`, `clippy`)
- `qt6-base`, `qt6-declarative`, `qt6-svg`, `qt6-wayland`
- `kirigami`, `qqc2-desktop-style`, `breeze-icons`
- `gcc` / `g++`, `cmake`, `ninja`, `pkg-config`
- `pipewire` (ileri fazlar; PHASE 1 çalışma zamanı için zorunlu değil)

Not: KDE CMake paketlemesi ileride eklenirse `extra-cmake-modules` gerekir.
PHASE 1 Cargo tabanlı CXX-Qt derlemesi kullandığı için bu paket gerekmez.

## Derleme ve test

```bash
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

## Çalıştırma

1. Terminal 1 — daemon:

```bash
cargo run -p jarvisd
```

Varsayılan socket: `$XDG_RUNTIME_DIR/jarvis/jarvisd.sock`
(`JARVIS_SOCKET` ile geçersiz kılınabilir). Günlük seviyesi `JARVIS_LOG`
ortam değişkeni ile ayarlanır (varsayılan `info`).

2. Terminal 2 — native masaüstü arayüzü:

```bash
cargo run -p jarvis-desktop
```

Wayland oturumunda `QT_QUICK_CONTROLS_STYLE` ayarlı değilse
`org.kde.desktop` stili seçilir.

## Belgeler

- [`docs/PROJECT_STATE.md`](docs/PROJECT_STATE.md) — güncel durum, testler, sonraki adım
- [`docs/ENVIRONMENT_AUDIT.md`](docs/ENVIRONMENT_AUDIT.md) — PHASE 0 ortam denetimi
- [`docs/DEPENDENCY_AUDIT.md`](docs/DEPENDENCY_AUDIT.md) — bağımlılık tablosu
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — gerçek mimari
- [`docs/ROADMAP.md`](docs/ROADMAP.md) — faz durumu
- [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) — IPC protokolü v1
- [`docs/SECURITY_MODEL.md`](docs/SECURITY_MODEL.md) — güvenlik kararları
- [`docs/TESTING.md`](docs/TESTING.md) — test kılavuzu
- [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) — ölçüm yöntemi ve baseline
- [`docs/QUALITY_STANDARD.md`](docs/QUALITY_STANDARD.md) — JQS 1000 değerlendirmesi
- [`docs/adr/`](docs/adr/) — mimari karar kayıtları

## Lisans

Lisans seçimi kullanıcıya aittir; bu nedenle henüz bir lisans dosyası
eklenmemiştir (`publish = false`). Fono (GPL-3.0-only) gibi referans
projelerden kod kopyalanmamıştır; yalnızca davranış/mimari incelemesi yapılır.
