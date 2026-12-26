# USAK — PHASE 0 Environment Audit

> Tarihsel PHASE 0 kaydı (2026-12-26 başı). Güncel durum için
> `docs/PROJECT_STATE.md` ve `docs/PHASE2_3_REPORT.md` esas alınır.

**Denetim tarihi:** 2026-12-26 (UTC+kullanıcı oturumu)
**Yöntem:** Salt okunur komutlar; paket kurulumu, servis değişikliği, sudo veya
kullanıcı dosyası silme yapılmadı.
**Proje konumu:** `/home/mahmud/Projects/usak` (yeni oluşturuldu, git deposu
`main` dalı ile başlatıldı). Çalışma dizini `/home/mahmud` bir git deposu
değildi; mevcut `Projects/melyar` ve `Projects/muzenext` projelerine dokunulmadı.

## 1. Donanım ve çekirdek

| Öğe | Değer | Kanıt |
|---|---|---|
| Çekirdek | Linux 7.3.10-zen1-1-zen, x86_64 | `uname -a` |
| CPU | AMD Ryzen 7 7735HS, 16 iş parçacığı | `lscpu` |
| GPU | NVIDIA GeForce RTX 4060 Laptop, 8 GiB VRAM (sürücü 620.85.02, CUDA 13.5) | `nvidia-smi` |
| RAM | 30 GiB toplam, ~21 GiB kullanılabilir, 4 GiB swap | `free -h` |
| Disk | `/` ve `/home` aynı 853 GiB LVM birimi; 509 GiB boş | `df -h` |

## 2. İşletim sistemi ve masaüstü oturumu

| Öğe | Değer | Kanıt |
|---|---|---|
| Dağıtım | Arch Linux (rolling) | `/etc/os-release` |
| Oturum türü | Wayland (`XDG_SESSION_TYPE=wayland`) | ortam |
| Masaüstü | KDE Plasma 6.8.4 (`XDG_CURRENT_DESKTOP=KDE`) | `plasmashell --version` |
| Pencere yöneticisi | KWin 6.8.4, Wayland (`WAYLAND_DISPLAY=wayland-1`) | `kwin_wayland --version` |
| Kullanıcı | `mahmud`, uid 1000, `wheel` grubu | `id` |
| Runtime dizini | `/run/user/1000` (`XDG_RUNTIME_DIR`) | ortam |
| DBus | `unix:path=/run/user/1000/bus` | ortam |

## 3. Rust ve derleme araçları

| Araç | Sürüm | Durum |
|---|---|---|
| rustc | 1.101.0 (4fe83d837 2026-12-22) | kurulu |
| cargo | 1.101.0 (6b5fa4791 2026-12-16) | kurulu |
| rustup | stable-x86_64-unknown-linux-gnu (varsayılan) | kurulu |
| rustfmt | 1.12.0-stable | kurulu |
| clippy | 0.1.101 | kurulu |
| cargo-nextest | — | **eksik** (opsiyonel; testler `cargo test` ile çalışır) |
| gcc / g++ | GCC 16.2.1 | kurulu |
| cmake | 4.5.2 | kurulu |
| ninja | 1.13.2 | kurulu |
| pkg-config | 3.0.11 | kurulu |
| git | 2.98.0 | kurulu |

## 4. Qt / KDE Frameworks

| Bileşen | Sürüm | Durum |
|---|---|---|
| Qt 6 (`qt6-base`, `qt6-declarative`, `qt6-svg`, `qt6-wayland`, `qt6-tools`, `qt6-multimedia`) | 6.12.1 | kurulu |
| `qml6`, `qmake6` | 6.12.1 (`/usr/bin`) | kurulu, PATH'te |
| Kirigami | 6.33.0 (`org.kde.kirigami` QML modülü `/usr/lib/qt6/qml/org/kde/kirigami`) | kurulu |
| Kirigami Addons | 1.16.2 | kurulu |
| QQC2 Desktop Style | 6.33.0 (`org.kde.desktop`) | kurulu |
| Breeze ikonları | 6.33.0 | kurulu |
| KF6 CMake paketleri | 6.33.0 (`/usr/lib/cmake/KF6*`) | kurulu |
| `extra-cmake-modules` (ECM) | — | **eksik** (yalnızca ileride KDE CMake paketlemesi için gerekli; Cargo tabanlı CXX-Qt derlemesi için gerekmez) |
| CXX-Qt (`cxx-qt`, `cxx-qt-lib`, `cxx-qt-build`) | 0.10.0 (crates.io, `cargo info` ile doğrulandı) | Cargo ile indirilebilir |

Kirigami doğrulaması: `qml6` ile `org.kde.kirigami` içe aktaran küçük bir QML
dosyası `QT_QPA_PLATFORM=offscreen` altında hatasız başlatıldı (4 saniyelik
timeout ile beklenen `rc=124`).

## 5. Ses altyapısı

| Öğe | Değer |
|---|---|
| PipeWire | 1.6.12 (kullanıcı servisleri `pipewire`, `pipewire-pulse`, `wireplumber` aktif) |
| WirePlumber | 0.5.21 |
| Varsayılan sink | HyperX Cloud III Analog Stereo (`wpctl status`) |
| Varsayılan source | HyperX Cloud III Mono |
| Ek kaynaklar | Built-in Analog/Digital mikrofon, HD Webcam |
| libpipewire | pkg-config 1.6.12 |
| Echo-cancel filtresi | `wpctl status` çıktısında **yok** (PHASE 3'te ayrıca değerlendirilecek) |

PHASE 1'de ses yakalama/oynatma kodu yoktur; yalnızca ortam envanteri alınmıştır.

## 6. Ajan CLI'ları

| Araç | Yol / sürüm | Durum |
|---|---|---|
| OpenCode | `/usr/bin/opencode`, `opencode v2.6.7` | kurulu |
| Codex | `/home/mahmud/.local/bin/codex`, `codex-cli 0.179.0` | kurulu |
| Claude Code | — | **eksik** |
| Gemini CLI | — | **eksik** |
| `acp` komutu | OpenCode üzerinden `opencode acp` (PHASE 2'de doğrulanacak) | henüz test edilmedi |

Bu ajanlar PHASE 1 kapsamında çalıştırılmadı veya bağlanmadı.

## 7. Ağ ve paket kaynağı

- `cargo search cxx-qt` ve `cargo info` crates.io sparse index üzerinden başarılı
  oldu; `cxx-qt`, `cxx-qt-lib`, `cxx-qt-build`, `cxx-qt-gen` 0.10.0 kaynakları
  Cargo önbelleğine indirildi.
- Doğrudan `curl https://crates.io` HTTP 403 döndürdü (ortam proxy'si);
  Cargo erişimi çalışıyor.
- Sistem paketi kurulmadı; `sudo` kullanılmadı.

## 8. Eksikler ve etkileri

| Eksik | Etki | Gerekli paket / çözüm |
|---|---|---|
| `extra-cmake-modules` | KDE ECM tabanlı CMake kurulumu yapılamaz | `extra-cmake-modules` (paketleme aşamasında; PHASE 1 engeli değil) |
| `cargo-nextest` | Paralel gelişmiş test çalıştırıcısı yok | `cargo-nextest` (opsiyonel) |
| `claude` | Claude Code adaptörü test edilemez | PHASE 5 öncesi kurulmalı |
| `gemini` | Gemini CLI adaptörü test edilemez | PHASE 5 öncesi kurulmalı |
| PipeWire echo-cancel filtresi | AEC desteği yok | PHASE 3'te değerlendirilecek |
| Rust `publish` lisansı | Lisans dosyası yok | Kullanıcı kararı; `Cargo.toml` içinde `publish = false` |

## 9. Güvenlik gözlemleri

- Kullanıcı runtime dizini `/run/user/1000` oturum açıldığında oluşturulmuş ve
  yalnızca kullanıcıya ait (`drwx------`). USAK socket'i
  `$XDG_RUNTIME_DIR/usak/usakd.sock` altında 0700 dizin / 0600 socket ile
  tutulacak; ağ portu açılmayacak.
- Proje dizini altında önceden kullanıcı verisi yoktu.
