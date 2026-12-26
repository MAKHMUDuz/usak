# JARVIS — Yol Haritası

**Son güncelleme:** 2026-12-26
İşaretler: `[x]` tamamlandı ve kanıtlandı · `[ ]` yapılmadı.

## PHASE 0 — Environment Audit `[x]`

- [x] Salt okunur ortam denetimi (OS, KDE, Wayland, Rust, Qt/Kirigami,
      PipeWire, ajan CLI'ları, GPU, RAM, disk)
- [x] `docs/ENVIRONMENT_AUDIT.md`, `docs/DEPENDENCY_AUDIT.md`
- [x] Mimari/ADR kayıtları
- [x] Eksik bağımlılıkların raporlanması (`claude`, `gemini`,
      `extra-cmake-modules`, `cargo-nextest`)

## PHASE 1 — Project Foundation `[x]`

- [x] Cargo workspace (`apps/jarvisd`, `apps/jarvis-desktop`,
      `crates/jarvis-domain`, `jarvis-config`, `jarvis-logging`, `jarvis-ipc`)
- [x] `Cargo.lock` üretildi ve sabitlendi
- [x] Domain modeli: newtype kimlikler, ajan yeteneği/durumu, mesaj/araç/
      terminal olayları, izin tipleri, ses/transkript, konuşma durum makinesi
- [x] Configuration crate: XDG yolları, socket override, yol doğrulama
- [x] Logging crate: `tracing` + `JARVIS_LOG`
- [x] IPC crate: protokol v1, bounded JSON Lines, senkron istemci, Tokio
      çerçeveleme
- [x] `jarvisd`: güvenli socket yaşam döngüsü, `health.get`, sınırlı eşzamanlı
      bağlantı, SIGINT/SIGTERM ile temiz kapanış
- [x] `jarvis-desktop`: Qt 6 + QML + Kirigami; CXX-Qt 0.10 köprüsü
- [x] QML–Rust köprüsü: `DaemonBridge`, arka plan iş parçacığı, `CxxQtThread`
- [x] Navigasyon: Genel Bakış, Sohbet, Ajanlar, Ayarlar
- [x] Gerçek daemon bağlantı durumu (bağlı / bağlantı yok / bağlanıyor / hata)
- [x] Gerçek süreç entegrasyon testleri + birim/sözleşme testleri
- [x] Wayland'da gerçek pencere doğrulaması (ekran görüntüsü + KWin + log)
- [x] Performans baseline ölçümü
- [x] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` başarılı
- [ ] Lisans seçimi (kullanıcı kararı bekliyor; `publish = false`)
- [ ] İsteğe bağlı: CMake/ECM paketleme (ECM kurulu değil)

## PHASE 2 — Agent Protocol Core `[ ]` (sıradaki faz)

- [ ] `jarvis-agent-api` crate: ortak adaptör sözleşmesi
      (`connect`, `initialize`, `get_capabilities`, `create_session`,
      `load_session`, `resume_session`, `send_message`, `subscribe_events`,
      `interrupt`, `cancel`, `close`, `health_check`) ve
      `UnsupportedCapability` sonucu
- [ ] Güncel ACP sürümü ve resmî ACP Rust SDK'sının lisans/API incelemesi
- [ ] OpenCode ACP başlatma (`opencode acp`), binary/sürüm keşfi
- [ ] Child process yönetimi: STDIN/STDOUT JSON-RPC, STDERR log, süreç
      supervisor'ı, çökme/hata temizliği, yeniden bağlanma sınırı
- [ ] `initialize` + capability negotiation; yetenekleri runtime'dan okuma
- [ ] `session/new` (mutlak cwd), `session/prompt`, `session/update` akışı,
      delta/final birleştirme (çift gösterim/çift TTS yok), `session/cancel`
- [ ] İzin isteklerinin daemon → UI akışı ve yanıtı
- [ ] Oturum kimliği kalıcılığı (SQLite, migration; `jarvis-persistence`)
- [ ] Daemon IPC'sini ajan istekleri/olayları için genişletme (protokol
      sürümlemesi ve bounded event yayını)
- [ ] Sohbet/Ajan sayfalarının gerçek ajan durumu, gönderim ve streaming ile
      bağlanması (QML'de iş mantığı yok)
- [ ] Mock ve gerçek OpenCode süreç testleri (ayrı etiketli)
- [ ] `cargo fmt/check/test/clippy` + gerçek UI çalışma zamanı doğrulaması

## PHASE 3 — Native Voice Core `[ ]`

- [ ] PipeWire audio backend, cihaz keşfi, PCM capture/playback
- [ ] VAD, bounded ring buffer, cihaz kopma toparlanması
- [ ] STT provider katmanı + ilk Türkçe model (lisans/checksum doğrulamalı)
- [ ] TTS provider katmanı + ilk Türkçe model, streaming, kesme
- [ ] Echo-cancel değerlendirmesi (mevcut PipeWire durumu ölçülerek)
- [ ] Gerçek Türkçe transkript ve yerel okuma testleri

## PHASE 4 — Real Voice Agent Conversation `[ ]`

- [ ] STT → aynı OpenCode oturumu → streaming yanıt → UI + TTS
- [ ] Cümle bazlı streaming TTS, playback generation ID, eski kuyruk iptali
- [ ] Barge-in ve konuşma durum makinesi entegrasyonu
- [ ] "Dur, dosyayı değiştirme" kesme senaryosu

## PHASE 5 — Multi-Agent Support `[ ]`

- [ ] Codex App Server adaptörü
- [ ] Claude Code adaptörü (CLI stream-json / Agent SDK incelemesi)
- [ ] Gemini CLI adaptörü
- [ ] Diğer ACP ajanları
- [ ] Generic PTY adaptörü (sınırlı yetenekler dürüstçe gösterilir)
- [ ] Adaptör izolasyonu: bir ajanın hatası diğer oturumları etkilemez

## PHASE 6 — Live Terminal `[ ]`

- [ ] ACP terminal olayları ve generic PTY
- [ ] ANSI renk/escape, scroll, resize, input/output, exit code
- [ ] Terminal çıktısını TTS'den ayrı tutma

## PHASE 7 — Session and Memory `[ ]`

- [ ] SQLite WAL, migration'lar
- [ ] Conversation ve Agent Session ayrı entity'ler
- [ ] Session resume/load desteği ve desteklenmiyorsa dürüst bildirim

## PHASE 8 — Security and Permissions `[ ]`

- [ ] Policy engine, risk sınıfları, onay akışı, timeout = red
- [ ] Audit log, secret management (KWallet/Secret Service)
- [ ] Oturum izolasyonu, `SO_PEERCRED` doğrulaması

## PHASE 9 — Extension Platform `[ ]`

- [ ] MCP araç entegrasyonu
- [ ] Plugin manifest + WASM/WASI değerlendirmesi
- [ ] UI'dan plugin kurulum/kaldırma

## PHASE 10 — Advanced Intelligence `[ ]`

- [ ] Wake word, hands-free, full duplex
- [ ] İleri prosodi, context engine, screen context
- [ ] Multi-agent orkestrasyon, workflow, proactive bildirimler
