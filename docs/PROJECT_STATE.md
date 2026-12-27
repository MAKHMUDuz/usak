# USAK — PROJECT STATE

Bu belge güncel proje durumunun tekil özet kaynağıdır. `PHASE2_3_REPORT.md`
tamamlanan fazların doğrulama kanıtlarını tarihsel kayıt olarak tutar; güncel
durum değiştikçe bu dosya güncellenir.

**Son tamamlanan faz:** PHASE 2 (OpenCode ACP v1) + PHASE 3 (yerel Türkçe ses)
**Tarih:** 2026-12-27
**Proje dizini:** `$HOME/Projects/usak` (git deposu, `main` dalı; son
commit `68c66bc` eski JARVIS adıyla; rename + cursor düzeltmesi + PHASE 2/3
değişiklikleri çalışma ağacında **commit edilmemiş/untracked**)
**Genel durum:** PHASE 2 ve PHASE 3 işlevsel olarak çalışıyor ve gerçek
süreçlerle doğrulandı; arayüz etkileşimi ve birkaç senaryo doğrulanmadı
(aşağıda açıkça listelendi). Tam rapor: `docs/PHASE2_3_REPORT.md`.

## 1. Çalışan özellikler (kanıtlı)

| Özellik | Kanıt |
|---|---|
| `usakd`: güvenli UDS, `0700`/`0600`, stale/ikinci örnek koruması, SIGTERM temiz kapanış | Önceki 4 entegrasyon testi + yeni 1 test; gerçek süreç |
| IPC v1 genişletildi; 256 KiB sınırlı JSONL; ajan/oturum/sohbet/izin/ses/olay istekleri | `usak-ipc` 10 test; `daemon_integration` yeni yüzey testi |
| `events.subscribe`: ayrı bağlantıda ack + `ServerEvent` akışı; 1024 kapasiteli yayın | Kod + canlı E2E python istemcisi + `EventStream` |
| OpenCode keşfi (`opencode v2.6.7`, auth `authenticated`), `opencode acp` ACP v1 | Gerçek `agent.status`; adaptör testleri |
| Resmî `agent-client-protocol 5.10.0` (Apache-2.0) ile initialize, `session/new`, prompt, streaming, cancel, close, resume | Adaptör 2 gerçek OpenCode testi + canlı daemon E2E |
| Oturum oluşturma/listedeleme/sürdürme/kapatma; tek aktif tur guard'ı (`conflict`) | E2E: ikinci eşzamanlı `chat.send` reddedildi |
| SQLite WAL kalıcılık (`agent_sessions`, `conversations`, `messages`, `user_version=1`) | `usak-persistence` 2 test; daemon yeniden başlatma sonrası 10 mesajlık geçmiş korundu |
| Diskten gelen oturumlar `needs_resume`; `session.resume` (replay yok) | E2E restart: `send` önce `conflict`, `resume` 2,82 sn, geçmiş SQLite'tan |
| Araç olayları ayrı (`ToolCall`/`ToolUpdate`) | Gerçek OpenCode `write`/`read` çağrıları E2E'de gözlendi |
| İzin kapısı: UI'ya `PermissionRequested`, `permission.respond`, 300 sn timeout=red, seçenek doğrulama | Kod + IPC `not_found` testi; **gerçek OpenCode izin isteği tetiklenmedi** |
| Masaüstü `WorkspaceBridge`: arka planda istek/olay işçileri, JSON durum özellikleri, tüm komut invokable'ları | Offscreen yükleme; işçi canlı daemon'a bağlandı (`connected=true sessions=1`) |
| Sohbet sayfası (varsayılan): ortada büyük mikrofon, dinleme halkaları/dalga çubukları, konuşurken kıvılcımlar, mesaj balonları, izin kartı, durum yazıları | Gerçek Wayland penceresinde açıldı; `Dinliyorum…` durumu, animasyon ve gerçek kısmi transkript ("Sesim") ekran görüntüsüyle görüldü; QML `voice_listen_start` komutu Rust'a ulaştı |
| Oturum otomatik hazırlama: hazır oturumu seç / disktekini sürdür / yoksa `HOME` ile aç | Gerçek açılış logları: `disk oturumu otomatik sürdürülüyor`, `otomatik OpenCode oturumu oluşturuluyor`; offscreen + Wayland |
| Deterministik sesli safeword (`dur dur dur`, `iptal et`, `stop` ...) | `voice.rs` 2 birim testi; aktif turda `chat.cancel`, her durumda `voice.audio.stop`; ajana gönderilmez |
| QML ad düzeltmesi (snake_case) + kısa tıklamada sessiz `idle` | Offscreen/Wayland yükleme + gerçek komut yolu; eski "her şey çizik/ölü" hatası giderildi |
| Ajanlar sayfası: durum, yetenekler, auth yönlendirmesi, yeni oturum, oturum listesi (Aç/Sürdür/Kapat) | Yüklendi; artık oturum otomatik hazır olduğu için yetenekler gerçek bağlantıdan dolar; manuel tıklama testi yok |
| Ayarlar sayfası: PipeWire mikrofon/hoparlör seçimi, cihaz yenileme, salt okunur socket | QML adları düzeltildi; manuel cihaz değiştirme testi yok |
| Gerçek mikrofon yakalama (`pw-record` 16 kHz mono), 60 sn sınırlı tampon, `EnergyVad`, kısmi/nihai STT | Varsayılan fiziksel mikrofonla 1,8 sn PTT → 0,628 sn'de gerçek transkript |
| Yerel STT: `WhisperServerStt` (Dikte whisper.cpp Vulkan `ggml-large-v3-q5_0`) | Gerçek Türkçe WAV → transkript; 0,33–0,41 sn |
| Yerel TTS: `PiperTts` (`piper1-gpl` + `tr_TR-dfki-medium`), cümle filtreli | Gerçek sentez 0,62 sn/3,42 sn ses; gerçek oynatma E2E'de tamamlandı |
| Sesli sohbet: PTT → STT final → otomatik `chat.send` aynı oturumda → streaming yanıt → cümle bazlı TTS/oynatma | İki sesli tur aynı oturumda; ayrıca iki metin turu |
| Barge-in: `voice.audio.stop` TTS kuyruğu/oynatmayı generation ile keser; `chat.cancel` göndermez | E2E: ack 0,16 ms, `interrupted`, ajan `end_turn` ile tamamlandı |
| Orijinal UI metni korunur; TTS için ayrı `SpeechFilter` kopyası | Kod; `usak-tts` 4 test |
| Sahte durum yok | Başarısız/eksik STT, TTS, auth, resume, izin yolları açık hata gösterir |

## 2. Çalışmayan / henüz olmayan / doğrulanmayan

- **Kullanıcı geri bildirimi sonrası düzeltmeler:** (a) PTT basılı tutma
  kesiliyordu: `listening` gelince düğme devre dışı kalıp `canceled` →
  `voice_listen_stop` tetikliyordu; düğme artık dinleme sırasında etkin ve
  `pttHeld` guard'ı var. (b) Sesli yanıt bazen gelmiyordu: TTS işçisi iş
  kuyruğa girmeden önceki nesil artışını `stop_rx.changed()` ile hemen
  tüketip ilk cümlenin işini sessizce atlıyordu; `borrow_and_update` tabanlı
  `generation_is_current` eklendi, tek kelimelik `"tamam"` yanıtıyla
  `preparing → playing → completed → idle` doğrulandı. (c) Doğallık analizi:
  cümleler arasında sentez sıraya bağlı (önceki oynatma bitmeden sonraki
  sentez başlamıyor → ~0.6 sn boşluk), `tr_TR-dfki-medium` orta kalite/robotik
  ve her cümle ayrı Piper süreci; iyileştirme adayları prefetch'li
  sentez/oynatma hattı ve daha doğal Türkçe ses modeli.
- **Masaüstü widget'ı (ADR 0009) uygulandı:** Uygulama açılışta pencere değil,
  sağ kenarda KDE layer-shell (`org.kde.layershell`, `LayerOverlay`) widget'ı
  açar. Sağ tık → Ayarlar / Sohbeti Aç / Çıkış; ayar/sohbet penceresi kapansa
  da yaşar. Görünümler: Orb, Arch, Kuru Kafa, Mikrofon, özel PNG/SVG/WebP/GIF;
  boyut, sağ boşluk, dikey konum, etkin ekran takibi, caption ve hareket
  azaltma `~/.config/USAK/usak-desktop.conf` içinde kalıcı. Dinleme halkaları,
  konuşma kıvılcımları ve o an okunan cümleyi gösteren `SpeechCaption` olayı
  gerçek Wayland ekran görüntüleriyle doğrulandı. Gerçek fare tıklaması/sağ
  tıkı ve basılı tutma kullanıcı testine kaldı.
- **Linux masaüstü taşınabilirliği (ADR 0015, issue #2):** QML'den Kirigami
  bağımlılığı kaldırıldı (`UsakTheme.qml` SystemPalette tabanlı tema,
  `UsakIcon.qml` glif simgeler); widget arka ucu `PlatformBridge` ile seçilir
  (Wayland layer-shell veya X11/GNOME için çerçevesiz, üstte, odak çalmayan
  yedek pencere; `USAK_WIDGET_BACKEND` zorlaması); Quick Controls stili KDE
  dışında `Fusion`'a düşer; global kısayol önce XDG Desktop Portal
  `GlobalShortcuts`, yoksa KF6 `KGlobalAccel`, ikisi de yoksa
  `usak-desktop --toggle-listen` CLI yolu. `build.rs` Qt6 `moc`'u
  `pkg-config`/`qmake6`/yaygın dizinlerden sürüm doğrulamasıyla bulur; KF6
  `KGlobalAccel` koşullu derlenir. Sahte D-Bus portalıyla `CreateSession →
  BindShortcuts → Activated → Rust callback` doğrulandı; gerçek KDE Wayland
  oturumunda izole `layer-shell` ve `fallback` arka uçları QML hatasız açıldı.
  KDE dışı gerçek masaüstü oturumları, tray entegrasyonu ve PulseAudio-only
  ses henüz yok/doğrulanmadı.
- **Karakterler + dikte + global kısayol (ADR 0010):** Varsayılan widget
  görünümü kullanıcının `karakterler/` klasöründeki PNG'ler; çerçeve/caption
  kutusu yok, aynı widget boyutu. Durum makinesi: normal → düşünüyorum /
  daha fazla düşünüyorum → yanıt/araç içeriğine göre tepki karakteri
  (`ok anlasildi`, `siritmak`, `aslinda guzel fikrim var` vb.) veya hata/
  sessiz kayıtta `bilmiyorum`/`bu ne laan`. Tıklama ve **Ctrl+Alt+U** global
  kısayolu (KGlobalAccel + `usak-desktop --toggle-listen`) dikte mantığıyla
  çalışır: ilk tetikleme dinlemeyi başlatır, ikincisi bitirip nihai
  transkripti ajana gönderir; `EnergyVad.saw_speech()` false ise sessiz kayıt
  STT'ye gitmez. Gerçek Wayland ekran görüntüleriyle `normal`,
  `dusunuyorum`, `bilmiyorum`, `ok anlasildi` doğrulandı; global kısayol
  gerçek daemon üzerinde çalıştı.
- **Çerçevesizlik + eşit boyut (2026-12-27):** Widget `scope: "dock"` ile
  KWin Glass cam çerçevesinden çıkarıldı (`LayerOverlay` korundu, sistem
  ayarı değişmedi). `native/character_trim.cpp` (`QImage`) ile 12 PNG'nin
  saydam kenarları ölçülüp `character_metrics_json` QML'e verildi; tüm
  karakterler aynı görsel yükseklikte (ölçülen: normal 114×130, bilmiyorum
  195×130, ok anlasildi 150×130). Daemon `VoiceStateChanged.detail` bayat
  hata taşıma hatası ve tepki seçimi zamanlaması düzeltildi.
- **Arayüz:** Yeni sade Sohbet sayfası gerçek Wayland penceresinde açıldı;
  otomatik oturum, `connected=true`, `Dinliyorum…` durumu, animasyon ve
  kısmi transkript görüldü. Ancak **gerçek fareyle basılı tutma**, ajan
  konuşurken kıvılcım animasyonunun ekran görüntüsü, Ctrl+1..4 kısayolları
  ve kullanıcının kendi sesiyle komut vermesi bu oturumda otomatik olarak
  doğrulanmadı.
- **Gerçek OpenCode `PermissionRequested`** akışı test edilemedi (OpenCode
  yazma aracını izinsiz çalıştırdı); otomatik onay yok.
- **Ajan üretirken barge-in:** kesme anında ajan tamamlanmıştı; "Dur, dosyayı
  değiştirme" senaryosu ve ajan hâlâ token üretirken ses kesme test edilmedi.
- **Fiziksel mikrofonla kontrollü kullanıcı komutu:** varsayılan mikrofonla
  ortam konuşması transkripte edildi; kontrollü Türkçe test geçici
  `pw-loopback` + Piper WAV ile yapıldı. Kullanıcının kendi sesiyle test yok.
- **Echo cancellation yok:** PipeWire'da filtre yok; tam duplex/wake-word yok,
  PTT-only. Ajan konuşurken PTT kapalı.
- **Cross-restart `session.load` replay** kullanılmaz; resume sonrası geçmiş
  yerelden gelir. OpenCode `loadSession` yeteneği raporlanır.
- **TTS her yanıtı seslendirir** (metin turları dahil); sessiz yanıt ayarı yok.
- STT/TTS çalışma zamanları kullanıcı alanındaki Dikte/Piper kurulumuna
  bağımlıdır; otomatik indirici/kurucu yoktur. Başka makinede dosyalar yoksa
  ilgili özellik dürüst hata verir.
- TTS lisansı: `piper1-gpl` GPL-3.0-or-later, ses modeli CC BY-NC-SA 4.0
  (ticari dağıtım uygun değil) — ADR 0008.
- Codex/Claude/Gemini adaptörleri, terminal/PTY, politika motoru, plugin
  sistemi, yapılandırma dosyası, sistem tepsisi/autostart, gizli bilgi deposu,
  release profili, soak testleri: **yok** (sonraki fazlar). Yerel stdio MCP
  sunucusu (`usak-mcp`) ve `usakd doctor` ilk P0 dilimi olarak eklendi.

## 3. Derleme, lint ve test sonuçları

| Komut | Sonuç |
|---|---|
| `cargo fmt --all -- --check` | Başarılı (yazıldı, kontrol edildi) |
| `cargo check --workspace` | Başarılı |
| `cargo test --workspace` | **98 test, 0 başarısız** (gerçek OpenCode testleri 2 dahil; usakd birim 7; usak-mcp 8; ipc 12; tts 14; desktop 14) |
| `cargo clippy --workspace --all-targets -- -D warnings` | Başarılı, uyarı yok |
| `cargo build -p usakd -p usak-desktop` | Başarılı |
| Offscreen `usak-desktop` + canlı daemon | `ui.ready` + otomatik oturum oluşturma/sürdürme, `connected=true`, QML kök hatası yok |
| Gerçek Wayland pencere (yeni Sohbet) | Varsayılan sayfa Sohbet; otomatik oturum; `voice_listen_start` Rust'a ulaştı; `Dinliyorum…` + halka/dalga + kısmi transkript ekran görüntüsünde |
| Gerçek E2E (Python IPC istemcileri) | Metin/OpenCode, araç olayları, restart-resume, iki sesli tur, barge-in, varsayılan mikrofon testleri geçti (ayrıntı: `docs/TESTING.md` §4) |

Test dağılımı: domain 10, config 7, logging 2, ipc 12, persistence 2,
audio 6, stt 1, tts 14, adaptör birim 8 + gerçek 2, usakd birim 7 (doctor 2 +
voice 5) + entegrasyon 5, usak-mcp 8, desktop 14 (10 + PlatformBridge 3 +
stil 1) = **98** (ipc `SpeechCaption` + `voice.listen.toggle`, doktor raporu,
hızlı komutlar, MCP protokolü, TTS normalizasyonu, Edge/OpenAI sağlayıcıları
ve masaüstü arka uç seçimi testleri dahil).

## 4. Performans özeti (debug, tek örneklem)

- `usakd` RSS ~18,6 MiB (oturum DB'den yüklü, whisper kapalı); desktop
  offscreen software RSS ~91,1 MiB (Wayland yeni UI RSS ölçülmedi; eski
  baseline 212,7 MiB).
- `session.create` 2,81 sn; metin turları 1,0–3,1 sn; `chat.send` ack 1 ms.
- STT: whisper-server hazır 512 ms, transkripsiyon 407 ms (4,23 sn ses),
  sesli turda stop→final 0,333/0,338 sn; varsayılan mikrofonda 0,628 sn.
- TTS: tek cümle sentez 0,618 sn (3,42 sn ses); 3 cümlelik yanıtın tüm
  oynatması ajan bitiminden ~16 sn sonra tamamlandı (cümle başına yeni
  Piper süreci — bilinen darboğaz). whisper ~156 MiB RSS / 1605 MiB VRAM;
  Piper ~228 MiB tepe RSS.
- Ayrıntı: `docs/PERFORMANCE.md`.

## 5. Eksik / kurulu olmayan bağımlılıklar

| Eksik | Etki | Zamanlama |
|---|---|---|
| `claude` | Claude adaptörü test edilemez | PHASE 5 öncesi |
| `gemini` | Gemini adaptörü test edilemez | PHASE 5 öncesi |
| `extra-cmake-modules` | KDE CMake paketlemesi yapılamaz | Paketleme (opsiyonel) |
| `cargo-nextest` | Alternatif test çalıştırıcısı | Opsiyonel |
| PipeWire echo-cancel | Tam duplex yok; PTT-only | PHASE 4/10 değerlendirmesi |
| Piper GPL / model CC BY-NC-SA | Ticari dağıtıma uygun değil | Alternatif TTS veya lisans kararı |

Yeni Rust bağımlılıkları (`Cargo.lock` sabitli): `agent-client-protocol 5.10.0`
(Apache-2.0), `rusqlite 0.32` bundled (MIT), `ureq 2` (MIT/Apache-2.0),
`async-trait` (MIT/Apache-2.0). Kullanıcı alanına indirilenler: piper_tts
1.9.2 + onnxruntime/numpy/pathvalidate (`~/.local/share/usak/tts-pydeps`),
`tr_TR-dfki-medium.onnx` (~61 MB). Sistem paketi kurulmadı, sistem ayarı
değiştirilmedi. Ayrıntı: `docs/DEPENDENCY_AUDIT.md`.

## 6. Kritik hatalar / bilinen riskler

- Bilinen kritik veri kaybı veya çökme hatası yok (test kapsamında).
- `ComboBox.placeholderText` gibi olmayan QML özellikleri kök nesneyi
  düşürebilir; QML değişikliklerinde offscreen yükleme testi çalıştırılmalı.
- Olay yayınında yavaş abone eski olayları atlar; otomatik lag-resync yoktur.
- Piper her cümlede modeli yeniden yükler (gecikme + ~228 MiB tepe RSS).
- SQLite dosyası ayrı `chmod 0600` yapılmaz; kullanıcı veri dizini (varsayılan
  `~/.local/share/usak`) ve dosya kullanıcıya aittir.
- `SO_PEERCRED` doğrulaması yok (tek kullanıcı varsayımı); politika motoru/
  audit log yok.

## 7. Belgeler

- `docs/PHASE2_3_REPORT.md` — PHASE 2+3 final raporu (kabul kriterleri,
  kanıtlar, yapılmayanlar)
- `docs/OPENCODE_INTEGRATION.md`, `docs/VOICE_ARCHITECTURE.md`,
  `docs/PROTOCOLS.md`, `docs/ARCHITECTURE.md`, `docs/TESTING.md`,
  `docs/PERFORMANCE.md`, `docs/SECURITY_MODEL.md`,
  `docs/DEPENDENCY_AUDIT.md`, `docs/ROADMAP.md`
- ADR: `0001`–`0015` (`docs/adr/`)

## 8. Sonraki adım (öneri)

1. Arayüzü gerçek Wayland oturumunda tıklama/klavye/PTT ile doğrula ve ekran
   görüntüsü al; QML etkileşim hatalarını gider.
2. Gerçek OpenCode izin diyaloğunu tetikleyen bir senaryo bul (ör. izin
   politikası `ask` olan bir komut) ve uçtan uca test et.
3. Ajan hâlâ üretirken barge-in ve "Dur, dosyayı değiştirme" senaryosunu test et.
4. TTS gecikmesini azalt (kalıcı Piper süreci/streaming); lisans uyumlu Türkçe
   ses modeli değerlendir.
5. STT/TTS çalışma zamanı kurulumunu belgeleyen/idempotent bir kullanıcı alanı
   kurulum betiği veya ilk çalıştırma denetimi ekle.
6. Commit'leri anlamlı parçalara ayır (rename + cursor, ACP, ses, dokümantasyon).
