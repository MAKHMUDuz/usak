# JARVIS — Dependency Audit

**Tarih:** 2026-12-26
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
| Kirigami | `kirigami` 6.33.0 | Kurulu | `org.kde.kirigami` bileşenleri | 1 |
| QQC2 Desktop Style | `qqc2-desktop-style` 6.33.0 | Kurulu | `org.kde.desktop` QML stili | 1 |
| Breeze Icons | `breeze-icons` 6.33.0 | Kurulu | Navigasyon/durum ikonları | 1 |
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
| `tokio` | 1.x (`rt-multi-thread, macros, net, io-util, signal, time, sync`) | jarvisd (lib), jarvis-ipc (feature `tokio`) | Daemon kabul döngüsü, graceful shutdown, sınırlı async çerçeve okuma |
| `cxx` | 1.0 | jarvis-desktop | CXX-Qt köprü tipleri |
| `cxx-qt` | 0.10 | jarvis-desktop | Rust QObject ve Qt iş parçacığı kuyruğu |
| `cxx-qt-lib` | 0.10 (`qt_full`) | jarvis-desktop | `QGuiApplication`, `QQmlApplicationEngine`, `QString`, `QUrl`, `QQuickStyle` |
| `cxx-qt-build` | 0.10 (`link_qt_object_files`) | jarvis-desktop (build) | Statik QML modülü + Qt bağlama |
| `tempfile` (dev) | 3 | jarvisd testleri | Geçici socket dizinleri |
| `libc` (dev) | 0.2 | jarvisd testleri | Testte SIGTERM gönderme |

## 3. Neden yeni büyük kütüphane yok?

- **GUI çatısı yok (Electron/WebView/iced/egui):** Ürün kararı gereği Qt 6 +
  QML + Kirigami zorunlu; CXX-Qt resmî KDE Rust köprüsüdür.
- **Async runtime UI'da yok:** Masaüstü köprü iş parçacığı senkron `UnixStream`
  istemcisi kullanır; Qt ana iş parçacığı bloklanmaz. Tokio yalnızca daemon
  tarafındadır.
- **Veritabanı yok (henüz):** SQLite PHASE 7 kapsamındadır; PHASE 1'de
  kalıcılık iddiası yoktur.
- **Ses crate'i yok (henüz):** STT/TTS/PipeWire PHASE 3 kapsamındadır.
