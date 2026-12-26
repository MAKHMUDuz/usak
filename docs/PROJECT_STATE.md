# JARVIS — PROJECT STATE

**Son tamamlanan faz:** PHASE 1 — Project Foundation (PHASE 0 dahil)
**Tarih:** 2026-12-26
**Proje dizini:** `/home/mahmud/Projects/jarvis` (git deposu, `main` dalı)
**Genel durum:** PHASE 1 kabul kriterleri karşılandı. PHASE 2 başlatılmadı.

## 1. Çalışan özellikler (kanıtlı)

| Özellik | Kanıt |
|---|---|
| Ayrı süreç `jarvisd` daemon | Gerçek binary entegrasyon testleri; çalışma zamanında süreç PID'i |
| Kullanıcıya özel Unix socket (`$XDG_RUNTIME_DIR/jarvis/jarvisd.sock`) | `stat`: dizin `700`, socket `600` |
| Runtime dizini güvenliği, symlink/başka dosya reddi | `jarvisd` testleri (`non_socket_file_at_socket_path_is_never_removed`, stale test) |
| Protokol v1 `health.get` | Python bağımsız istemci + `jarvis-ipc` istemcisi + testler |
| Gerçek süreç bilgisi (sürüm, PID, uptime, UTC başlangıç) | Health JSON ve arayüzde `jarvisd 0.1.0`, PID, süre |
| Desteklenmeyen protokol sürümü için tipli hata | `daemon_serves_health_over_unix_socket_and_shuts_down_cleanly` |
| Bounded IPC (64 KiB çerçeve, 64 eşzamanlı bağlantı, timeout'lar) | Çerçeve testleri, 8 eşzamanlı istemci testi, kaynak kodu |
| SIGINT/SIGTERM ile temiz kapanış, socket silme | Test + çalışma zamanı logu, çıkış kodu 0 |
| Stale socket kurtarma, ikinci daemon reddi | Entegrasyon testleri |
| Native Qt 6 + QML + Kirigami pencere (Wayland/KDE Plasma 6) | KWin `queryWindowInfo`: `caption: JARVIS`, `desktopFile: org.jarvis.desktop`, `width/height` |
| CXX-Qt Rust–QML köprüsü + Rust arka plan izleme | Kaynak kodu; `DaemonBridge`; Qt ana iş parçacığı bloklanmaz; `ui.ready` logu |
| Sol navigasyon: Genel Bakış, Sohbet, Ajanlar, Ayarlar | Wayland ekran görüntüleri |
| Gerçek bağlantı durumu: "Bağlı" / "Bağlantı yok" | Aynı pencerede ardışık ekran görüntüleri: daemon yokken "Bağlantı yok", daemon başlatılınca "Bağlı" |
| Bağlantı kopması/yeniden bağlanma tespiti | Debug log: `connected → disconnected → connected` (2 sn döngü); testler |
| Desktop kapatılınca daemon çalışmaya devam eder | Kapatma sonrası bağımsız `health.get` başarılı |
| Sahte durum yok | Sohbet/Ajanlar sayfaları açıkça "Henüz etkin değil"; Ayarlar salt okunur |
| Domain sözleşmesi | `jarvis-domain` 10 test |

## 2. Çalışmayan / henüz olmayan özellikler

- Ajan adaptörleri, ACP/Codex/Claude/Gemini, PTY: **yok** (PHASE 2/5/6)
- Gerçek ajan oturumu, mesaj gönderme, streaming yanıt, izin talepleri: **yok**
- SQLite kalıcılık, oturum kurtarma: **yok** (PHASE 2/7)
- Mikrofon, STT, TTS, VAD, barge-in, ses oynatma: **yok** (PHASE 3/4)
- Terminal sayfası / canlı terminal: **yok** (PHASE 6)
- Sistem tepsisi, global kısayol, bildirim, DBus servisi, autostart,
  KWallet/Secret Service: **yok**
- Yapılandırma dosyası (TOML) ve UI'dan ayar değiştirme: **yok**
- Eklenti sistemi / MCP: **yok** (PHASE 9)
- Lisans dosyası: **yok** (kullanıcı kararı; `publish = false`)
- CMake/ECM paketleme: **yok** (`extra-cmake-modules` kurulu değil)

## 3. Derleme, lint ve test sonuçları

| Komut | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | Başarılı |
| `cargo check --workspace` | Başarılı |
| `cargo test --workspace` | **40 test, 0 başarısız** (domain 10, config 7, logging 2, ipc 10 [workspace feature birleştirmesiyle tokio dahil], jarvisd 4, desktop 7) |
| `cargo test -p jarvis-ipc --features tokio` | **10 test** (async çerçeveleme dahil), 0 başarısız (varsayılan feature ile 9) |
| `cargo clippy --workspace --all-targets -- -D warnings` | Başarılı, uyarı yok |
| `cargo build -p jarvisd -p jarvis-desktop` | Başarılı |

Test türleri: birim, sözleşme, gerçek süreç entegrasyonu (real daemon),
mock sunucu testleri (açıkça mock etiketli). Gerçek ajan testi yok.

## 4. Çalışma zamanı doğrulaması

- Ortam: KDE Plasma 6.8.4, Wayland (`wayland-1`), Qt 6.12.1, Kirigami 6.33.0.
- Pencere: `caption: JARVIS`, `desktopFile: org.jarvis.desktop`,
  `resourceClass: org.jarvis.desktop`.
- Bağlantı akışı gerçek süreçlerle doğrulandı:
  - Desktop daemon yokken başlatıldı → `Bağlantı yok`, "Daemon socket'i
    bulunamadı; jarvisd çalışmıyor olabilir.", sürüm/PID/süre `-`.
  - Aynı pencere açıkken `jarvisd` başlatıldı → 2 sn içinde `Bağlı`,
    `jarvisd 0.1.0`, gerçek PID, çalışma süresi, socket yolu, son denetim.
  - Daemon SIGTERM ile durduruldu → `disconnected` (log), socket silindi,
    desktop yaşamaya devam etti.
  - Daemon yeniden başlatıldı → tekrar `connected`.
  - Desktop kapatıldı → daemon ayakta; bağımsız `health.get` başarılı;
    ardından SIGTERM ile çıkış kodu 0 ve socket silinmiş.
- Uygulama logunda QML hatası/uyarısı yok.

## 5. Performans (debug profil)

| Metrik | Değer |
|---|---|
| Desktop RSS / VmHWM | 217.848 kB ≈ 212,7 MiB (stabil) |
| Daemon RSS | 6.484 kB ≈ 6,3 MiB |
| Toplam boşta RSS | ≈ 219 MiB (hedef ≤ 250 MB, karşılandı) |
| Desktop idle CPU (15 sn ort.) | %0,067 (hedef ≤ %1, karşılandı) |
| Daemon idle CPU (15 sn ort.) | %0,000 |
| Başlangıç (süreç → `ui.ready`) | 163–287 ms gözlem; temiz son çalıştırma 163 ms (hedef ≤ 2 sn) |

Ölçülmeyenler: ses/STT/TTS gecikmeleri, 8 saat soak, release profili.
Ayrıntı: `docs/PERFORMANCE.md`.

## 6. Kritik hatalar

- Bilinen kritik hata veya veri kaybı açığı **yok** (PHASE 1 kapsamında).
- Bilinen sınırlar: socket erişimi yalnızca dosya izinleriyle korunuyor
  (`SO_PEERCRED` yok); yapılandırma dosyası yok; QML erişilebilirlik ekran
  okuyucu testi yapılmadı; release performansı ölçülmedi.

## 7. Eksik bağımlılıklar

| Eksik | Etki | Zamanlama |
|---|---|---|
| `claude` | Claude Code adaptörü test edilemez | PHASE 5 öncesi |
| `gemini` | Gemini CLI adaptörü test edilemez | PHASE 5 öncesi |
| `extra-cmake-modules` | KDE CMake paketlemesi yapılamaz | Paketleme (opsiyonel) |
| `cargo-nextest` | Alternatif test çalıştırıcısı | Opsiyonel |
| Lisans kararı | Hukuki netlik | Kullanıcı kararı |

## 8. PHASE 2 için kesin görev listesi

1. `crates/jarvis-agent-api` oluştur: adaptör trait'i, normalize edilmiş ajan
   olayları (delta, mesaj tamamlandı, araç başladı/bitti, izin isteği,
   terminal olayı), `UnsupportedCapability`, yetenek keşfi sözleşmesi.
2. Güncel ACP belirtimi + resmî ACP Rust SDK sürüm/lisans/API incelemesini
   belgele (ADR). OpenCode ACP (`opencode acp`) JSON-RPC yöntemlerini gerçek
   binary üzerinden doğrula; sürüm sabitle.
3. `crates/jarvis-adapters-acp` ve `crates/jarvis-adapter-opencode` (veya
   workspace uyumlu adaptör crate'leri) oluştur:
   - `opencode` binary keşfi ve sürüm denetimi
   - Child process spawn, stdin/stdout/stderr ayrımı, stdout'a log karışmaması
   - JSON-RPC `initialize`, capability negotiation
   - `session/new` (mutlak cwd), `session/prompt`, `session/update` dinleme
   - Mesaj parçalarını delta'dan birleştirme; final snapshot'ı tekrar
     göstermeme/okumama
   - `session/cancel`, hata/çökme durumunda süreç temizliği, sınırlı backoff
   - İzin isteklerini domain `PermissionRequest`/`PermissionDecision`'a çevirme
4. `jarvis-persistence` (SQLite, migration, WAL değerlendirmesi) ekle; ajan
   tanımları ve oturum kimliklerini kalıcı sakla (`SessionId` ↔
   `AgentSessionId`, cwd, protokol, yetenekler, son durum).
5. `jarvis-ipc` protokolüne ajan istekleri ve bounded olay akışı ekle;
   sürüm uyumluluğu ve testleri güncelle.
6. `jarvisd` servisine ajan oturum yöneticisi ve olay yayınını bağla;
   bir ajan çökünce diğer oturumlar etkilenmesin.
7. `jarvis-desktop`:
   - Sohbet sayfası: gerçek oturum seçimi/oluşturma, mesaj gönderme, streaming
     yanıt, araç olayları, izin onay/red kartı
   - Ajanlar sayfası: OpenCode durumu, yetenekler (yalnızca keşfedilenler)
   - QML yalnızca sunum; tüm mantık Rust köprüsünde
8. Testler:
   - Sözleşme: JSON-RPC mesaj dizileri, delta/final tekilleştirme
   - Mock adaptör testleri (mock etiketiyle)
   - Gerçek OpenCode süreciyle entegrasyon testleri (cwd, prompt, streaming,
     cancel, izin, süreç ölümü)
   - Kalıcılık/migration testleri
9. `cargo fmt --check`, `cargo check --workspace`, `cargo test --workspace`,
   `cargo clippy --workspace --all-targets -- -D warnings`; gerçek Wayland
   arayüzünde gerçek OpenCode oturumuyla çalışma zamanı doğrulaması.
10. `PROJECT_STATE.md`, `ARCHITECTURE.md`, `ROADMAP.md`, `TESTING.md`,
    `PERFORMANCE.md`, `QUALITY_STANDARD.md` güncelle; PHASE 2 raporunu üret.

## 9. Önemli kararlar

ADR'ler `docs/adr/` altındadır:
`0001-modular-workspace-and-process-boundaries.md`,
`0002-local-ipc-unix-socket-jsonl-v1.md`,
`0003-cxx-qt-static-qml-module.md`,
`0004-tokio-daemon-sync-desktop-probe.md`.
