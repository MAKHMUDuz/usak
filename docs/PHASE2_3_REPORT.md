# USAK — PHASE 2 + PHASE 3 Final Raporu

Bu rapor PHASE 2 ve PHASE 3 tamamlandığındaki doğrulama kanıtlarının tarihsel
kaydını tutar. Güncel durum için `PROJECT_STATE.md` esas alınmalıdır.

**Tarih:** 2026-12-26
**Kapsam:** PHASE 2 (OpenCode ACP v1 entegrasyonu) ve PHASE 3 (yerel Türkçe
sesli konuşma altyapısı), gerçek uçtan uca sesli ajan akışı dahil.
**Ortam:** Arch Linux, KDE Plasma 6.8.4 / Wayland, Rust 1.101, Qt 6.12.1,
Kirigami 6.33, PipeWire 1.6.12, OpenCode 2.6.7 (`opencode acp`), NVIDIA
RTX 4060 (Vulkan whisper-server).
**Çalışma ağacı notu:** Son commit `68c66bc` eski JARVIS adıyladır; USAK
rename'i, cursor düzeltmesi (ADR 0005) ve tüm PHASE 2/3 değişiklikleri
commit edilmemiştir. Push yapılmadı.

## 1. Yönetici özeti

- PHASE 2 tamamlandı: OpenCode ACP v1 resmî SDK (`agent-client-protocol
  5.10.0`) ile gerçek `opencode acp` alt süreci üzerinden oturum oluşturma,
  streaming yanıt, tur iptali, araç olayları, SQLite kalıcılık, restart
  sonrası resume, izin kapısı, olay yayını ve masaüstü köprüsü/sayfaları
  çalışıyor.
- PHASE 3 tamamlandı: gerçek PipeWire yakalama/oynatma, VAD, Dikte
  whisper-server Vulkan ile Türkçe STT, Piper ile Türkçe TTS, cümle bazlı
  kuyruk, generation tabanlı barge-in (yalnızca sesi keser), PTT durum
  makinesi ve aynı OpenCode oturumunda gerçek sesli turlar çalışıyor.
- Gerçek ölçümler: sesli bir turda `voice.listen.stop` → nihai transkript
  0,333 sn; ajan yanıtı 1,96–2,96 sn; tek cümle TTS sentezi 0,62 sn;
  `session.create` 2,81 sn; `voice.audio.stop` ack 0,16 ms. 3 cümlelik
  yanıtın tüm seslendirmesi ~16 sn sürüyor (bilinen TTS darboğazı).
- Test: `cargo test --workspace` **72 test, 0 başarısız**; clippy uyarısız;
  offscreen QML yükleme + canlı daemon köprü bağlantısı doğrulandı.
- **Açıkça yapılmayan/doğrulanmayan:** arayüzün Wayland'da tıklama/klavye/
  PTT ile manuel etkileşimi; gerçek OpenCode izin diyaloğu (izin isteği
  tetiklenmedi); ajan hâlâ üretirken barge-in / "Dur, dosyayı değiştirme"
  senaryosu; fiziksel mikrofonla kontrollü kullanıcı komutu (varsayılan
  mikrofonla ortam konuşması gerçek STT'den geçti, kontrollü Türkçe ses
  geçici PipeWire loopback + Piper WAV ile enjekte edildi).
- TTS lisans sınırı: `piper1-gpl` GPL-3.0-or-later; `tr_TR-dfki-medium`
  CC BY-NC-SA 4.0 (ticari kullanıma uygun değil). Bileşenler kullanıcı
  alanındadır, USAK tarafından dağıtılmaz/bağlanmaz.

## 2. Kabul kriterleri tablosu

| Kriter | Durum | Kanıt / not |
|---|---|---|
| OpenCode keşfi, sürüm, auth durumu | ✅ | `agent.status`: `/usr/bin/opencode`, `v2.6.7`, `authenticated` |
| `opencode acp` süreci, stdin/stdout ACP JSON-RPC, stderr log | ✅ | `agent-client-protocol 5.10.0` process feature; stderr 600 kr debug log; gerçek testler |
| Yetenek müzakeresi (initialize) | ✅ | Gerçek yanıt `docs/OPENCODE_INTEGRATION.md` §2'de; `AgentStatusPayload.raw_capabilities_json` |
| Mutlak/kanonik çalışma klasörü | ✅ | `validate_workspace` + `session.create`; göreli/yok reddi |
| `session/new` + tek eşzamanlı tur guard'ı | ✅ | Gerçek E2E: ikinci eşzamanlı `chat.send` → `conflict` |
| Streaming `session/update` → UI; delta/final tekilleştirme | ✅ | `AgentDelta`, `AgentMessageCompleted`; mesaj metni ve TTS çiftlenmez |
| Araç olayları ayrı | ✅ | Gerçek `write`/`read` → `ToolCall`/`ToolUpdate`; ayrı UI paneli |
| İzin istekleri UI'ya ve yanıtı | ⚠️ Kod var, gerçek diyalog test edilmedi | `PermissionRequested/Resolved`, `permission.respond`, 300 sn timeout=red, seçenek doğrulama, `not_found` testi. OpenCode `write` izni sormadan çalıştı. |
| Cancel | ✅ | Gerçek E2E: `chat.cancel` → `stop_reason: cancelled`; sonraki tur çalıştı |
| Oturum kalıcılığı (SQLite) | ✅ | WAL, `user_version=1`, 3 tablo, 2 test; restart sonrası 10 mesaj korundu |
| Reload/resume dürüst davranış | ✅ | Diskten gelen oturum `needs_resume`; `chat.send` conflict; `session.resume` 2,82 sn; `session/load` replay kullanılmaz, geçmiş yerelden |
| Masaüstü Ajan + Sohbet UI | ✅ Milestone 1 (kısmî manuel doğrulama) | Yeni sade Sohbet sayfası varsayılan; gerçek Wayland penceresinde otomatik oturum, `Dinliyorum…` + animasyon + kısmi transkript ekran görüntüsü; `snake_case` QML hatası düzeltildi. Gerçek fareyle basılı tutma ve ajan konuşurken kıvılcım görüntüsü ayrıca denenmedi. |
| Gerçek OpenCode testleri | ✅ | `real_opencode` 2 test + canlı daemon E2E |
| Gerçek mikrofon yakalama (PipeWire) | ✅ | `pw-record`; varsayılan fiziksel mikrofon 1,8 sn PTT → gerçek transkript |
| VAD / kısmi-nihai ayrımı | ✅ (enerji VAD) | `EnergyVad`; kısmi `TranscriptPartial` UI'da, yalnız final otomatik gönderilir |
| Türkçe STT sağlayıcı + gerçek model | ✅ | `SttProvider` / `WhisperServerStt`; Dikte whisper.cpp Vulkan `ggml-large-v3-q5_0`; Türkçe WAV → doğru transkript |
| Türkçe TTS sağlayıcı + gerçek model | ✅ | `TtsProvider` / `PiperTts`; `tr_TR-dfki-medium`; gerçek sentez + `pw-play` |
| Sınırlı PCM tamponları | ✅ | Kayıt ≤ 60 sn (~1,92 MB), TTS kuyruğu 64, çıkarılan ses 32 MiB sınırı |
| Cümle bazlı streaming TTS | ✅ | `SpeechFilter` → cümle kuyruğu → işçi; 3 cümle sırayla sentez/oynatıldı |
| Oynatma durumu / generation | ✅ | `PlaybackStateChanged`; `AtomicU64` generation + watch iptali |
| Barge-in sesi durdurur, `session/cancel` göndermez | ✅ (kısmi senaryo) | `voice.audio.stop` ack 0,16 ms, `interrupted`; ajan `end_turn` ile tamamlandı. Ajan üretirken kesme test edilmedi. |
| Orijinal UI metni korunur, konuşma normalize edilir | ✅ | Mesaj metni ham; `SpeechFilter` yalnız TTS kopyası; 4 birim test |
| PTT UI durumları | ✅ | `idle/listening/transcribing/sending/agent_thinking/agent_speaking/interrupted/error` → Türkçe etiketler |
| Gerçek sesli konuşma aynı oturumda | ✅ | Enjekte Türkçe WAV ile iki sesli tur aynı OpenCode oturumunda; gerçek ACP + TTS + oynatma |
| Dokümantasyon | ✅ | `PROJECT_STATE`, `ARCHITECTURE`, `ROADMAP`, `TESTING`, `PERFORMANCE`, `OPENCODE_INTEGRATION`, `VOICE_ARCHITECTURE`, `PROTOCOLS`, `SECURITY_MODEL`, `DEPENDENCY_AUDIT`, ADR 0006–0008 |
| Sistem paketi kurmama / ayar değiştirmeme | ✅ | Sistem paketi kurulmadı, sudo yok; yalnızca kullanıcı alanı indirmeleri; geçici `pw-loopback` test sonunda kapatıldı |

## 3. Mimari özet

- **`usak-agent-api`**: adaptör/bağlantı/olay havuzu/izin kapısı trait'leri,
  `UnsupportedCapability`, normalize `AgentUpdate` türleri.
- **`adapters/opencode`**: keşif, ACP v1 bağlantısı, oturum yaşam döngüsü,
  olay normalizasyonu, izin yönlendirmesi.
- **`usak-persistence`**: SQLite WAL; oturum/konuşma/mesaj; migration v1.
- **`usak-ipc`**: protokol v1 genişletmesi; 256 KiB çerçeve; `IpcClient`,
  `EventStream`; tüm istek/olay tipleri.
- **`usak-audio` / `usak-stt` / `usak-tts`**: PipeWire CLI sarmalayıcıları,
  WAV/PCM, VAD, STT/TTS trait'leri ve gerçek sağlayıcılar, `SpeechFilter`.
- **`usakd`**: `DaemonState` (oturumlar, aktif tur, izin bekleyenler, olay
  yayını), `voice.rs` (yakalama, STT, TTS işçisi, generation/barge-in),
  `service.rs` (daemon dispatch + olay akışı), `main.rs` (DB + state + clean
  shutdown).
- **`usak-desktop`**: `WorkspaceBridge` (istek işçisi + olay okuyucu iş
  parçacığı + JSON özellikler + invokable komutlar), yenilenen
  `ConversationPage`, `AgentPage`, `SettingsPage`.

## 4. Gerçek ölçümler (özet)

| Ölçüm | Değer |
|---|---:|
| `session.create` (spawn + initialize + `session/new`) | 2,814 sn |
| `chat.send` ack | 0,001 sn |
| Metin turları (gerçek OpenCode) | 1,95 sn / 3,06 sn / resume sonrası 1,03 sn |
| Restart sonrası `session.resume` | 2,816 sn |
| whisper-server hazır / 4,23 sn WAV transkripsiyon | 512 ms / 407 ms |
| Sesli tur: stop → `TranscriptFinal` | 0,333 sn / 0,338 sn |
| Varsayılan mikrofon: stop → nihai transkript | 0,628 sn |
| Piper tek cümle sentezi (3,42 sn ses) | 0,618 sn |
| Sesli tur ajan yanıtı | 2,958 sn / 1,962 sn |
| 3 cümlelik yanıtın tüm seslendirmesi (ajan bitiminden sonra) | ~16,0–16,5 sn |
| `voice.audio.stop` ack / `interrupted` | 0,16 ms / aynı ms |
| `usakd` RSS (debug, oturum yüklü, whisper kapalı) | 18,6 MiB |
| whisper-server RSS / GPU belleği | ~156 MiB / 1605 MiB |
| Piper Python tepe RSS | ~228 MiB |
| Desktop RSS (offscreen software) | 91,1 MiB (Wayland yeni UI ölçülmedi) |
| Test sonucu | 72 test, 0 başarısız; clippy uyarısız |

Ayrıntı ve koşullar: `docs/PERFORMANCE.md`.

## 5. Gerçek doğrulama kanıtları

1. **Adaptör testleri:** `cargo test --workspace` içinde
   `real_opencode_acp_initialize_session_prompt_and_shutdown` ve
   `real_opencode_rejects_second_prompt_while_first_is_active` geçti.
2. **Canlı metin E2E:** oturum oluşturma, iki metin turu, çakışma reddi,
   cancel, aynı oturumda yeni tur, close/resume, restart sonrası
   `needs_resume` → resume → geçmiş.
3. **Araç olayları:** gerçek `write`/`read` çağrıları `ToolCall`/`ToolUpdate`
   olaylarına düştü; geçici çalışma klasöründe dosya oluşturuldu.
4. **Gerçek ses hattı:** geçici `pw-loopback` üzerinden Piper Türkçe WAV
   enjekte edildi; `pw-record` → VAD → whisper STT → OpenCode ACP → streaming
   yanıt → Piper TTS → `pw-play` zinciri iki sesli turda aynı oturumda
   tamamlandı; transkript "Merhaba ben Usak. Yerel ses sistemi çalışıyor."
   olarak döndü; cümle başına `preparing/playing/completed` ve ses durumları
   doğru sırada gözlendi.
5. **Barge-in:** oynatma sırasında `voice.audio.stop` → anında `interrupted`,
   ajan iptal edilmedi (`stop_reason: end_turn`); sonraki 2 sn'de yeniden
   oynatma yok.
6. **Fiziksel mikrofon:** varsayılan mikrofon 1,8 sn kaydetti; gerçek
   whisper akışı 0,628 sn'de nihai transkript döndürdü (ortam konuşması;
   test sonunda otomatik gönderilen tur iptal edildi, ses durduruldu).
   **Milestone 1 eki:** Gerçek Wayland penceresinde yeni Sohbet sayfası
   açıldı; oturum otomatik sürdürüldü/oluşturuldu, QML
   `voice_listen_start` komutu Rust işçisine ulaştı, `Dinliyorum…` durumu,
   halka/dalga animasyonu ve gerçek kısmi transkript (`"Sesim"`) ekran
   görüntüsünde görüldü. Sesli safeword eklendi (2 birim testi).
7. **Masaüstü yükleme:** offscreen Qt ile tüm QML sayfaları yüklendi;
   `WorkspaceBridge` canlı daemon'a bağlandı ve oturum listesini aldı.
   (Wayland'da manuel etkileşim yapılmadı.)

### 5.0. Masaüstü widget'ı (ADR 0009)

- Uygulama açılışta normal pencere değil, sağ kenarda `LayerOverlay`
  layer-shell widget'ı açar; ayarlar/sohbet penceresi gizli başlar ve sağ tık
  menüsünden (Ayarlar / Sohbeti Aç / Çıkış) açılır; kapatınca gizlenir.
- 5 görünüm (Orb, Arch, Kuru Kafa, Mikrofon, özel PNG/SVG/WebP/GIF), boyut,
  sağ boşluk, dikey konum, etkin ekran takibi, caption ve hareket azaltma;
  `$XDG_CONFIG_HOME/USAK/usak-desktop.conf` kalıcılığı.
- Dinleme halkaları, konuşma kıvılcımları, o an okunan cümleyi gösteren yeni
  `SpeechCaption` IPC olayı ve widget alt yazısı gerçek Wayland ekran
  görüntüleriyle doğrulandı. Gerçek fare PTT/sağ tık tıklaması kullanıcı
  testine kaldı.

### 5.1. Kullanıcı geri bildirimi sonrası düzeltmeler (2026-12-26)

- **PTT basılı tutma:** Dinleme başlayınca düğmenin devre dışı kalması Qt
  Quick Controls'ün `canceled` sinyaliyle kaydı milisaniyeler içinde
  kesiyordu; düğme dinleme sırasında etkin bırakıldı, `pttHeld` guard'ı
  eklendi. Gerçek fareyle basılı tutma testi kullanıcı tarafından
  doğrulanmalı (eski süreçler yeniden başlatılmalı).
- **Sesli yanıtın bazen gelmemesi:** TTS işçisi, iş kuyruğa girmeden önceki
  nesil artışını `stop_rx.changed()` ile hemen tüketip ilk cümleyi (tek
  cümlelik yanıtta tüm yanıtı) sessizce atlıyordu. `borrow_and_update`
  tabanlı `generation_is_current` düzeltmesi + regresyon testi + izole
  gerçek E2E (`"tamam"` → `preparing`, `playing`, `completed`, `idle`) ile
  doğrulandı.
- **Doğallık:** Cümle başına yeni Piper süreci ve sıralı sentez/oynatma
  nedeniyle ~0,6 sn'lik cümle arası boşluklar + `tr_TR-dfki-medium`'ın
  robotik tonu. Öneriler: sentez/oynatma prefetch hattı ve daha doğal
  Türkçe TTS modeli (test edilmeden varsayılan değiştirilmemeli).
- **Tanıtım deposu:** `https://github.com/MAKHMUDuz/usak` (public, README;
  nihai sürüm henüz yayınlanmadı).

## 6. Bilinen sınırlar ve yapılmayanlar

- Arayüz etkileşimi (tıklama, klavye, PTT düğmesi, ekran görüntüsü) manuel
  doğrulanmadı; bu nedenle UI'nin gerçek kullanımda çalıştığı iddia edilmez.
- Gerçek OpenCode izin diyaloğu tetiklenmedi; izin kapısı kod ve IPC testiyle
  sınırlı.
- Ajan hâlâ üretirken barge-in ve "Dur, dosyayı değiştirme" senaryosu test
  edilmedi.
- Fiziksel mikrofonla kontrollü kullanıcı komutu testi yok; sesli komut
  testleri enjekte WAV iledir.
- Echo cancellation yok (PipeWire'da filtre yok), PTT-only; ajan konuşurken
  PTT kapalı.
- TTS her ajan yanıtını seslendirir; sessiz mod ayarı yok.
- STT/TTS çalışma zamanları kullanıcı alanındaki Dikte/Piper dosyalarına
  bağımlı; otomatik kurulum/indirme yok.
- TTS lisansı ticari dağıtıma uygun değil (ADR 0008); TTS gecikmesi yüksek
  (cümle başına yeni Piper süreci).
- Olay akışında yavaş abone için otomatik lag-resync yok; release profili,
  soak ve düşük kaynaklı cihaz ölçümleri yok.
- Git commit/push yapılmadı.

## 7. Dokunulan / eklenen başlıca dosyalar

- Yeni crate'ler: `crates/usak-persistence`, `crates/usak-agent-api`,
  `crates/usak-audio`, `crates/usak-stt`, `crates/usak-tts`,
  `adapters/opencode`
- Daemon: `apps/usakd/src/{daemon.rs,voice.rs,service.rs,main.rs,lib.rs}`,
  `apps/usakd/tests/daemon_integration.rs`
- Masaüstü: `apps/usak-desktop/src/bridge/{workspace_bridge.rs,mod.rs}`,
  `apps/usak-desktop/build.rs`, `Cargo.toml`,
  `apps/usak-desktop/qml/{Main,MainPage,Navigation,ConversationPage,AgentPage,SettingsPage}.qml`
- IPC/kalıcılık: `crates/usak-ipc/src/{protocol.rs,client.rs,lib.rs}`,
  `crates/usak-ipc/tests/protocol_contract.rs`, `crates/usak-config/src/lib.rs`
- Dokümantasyon: bu rapor + `docs/{PROJECT_STATE,ARCHITECTURE,ROADMAP,TESTING,PERFORMANCE,OPENCODE_INTEGRATION,VOICE_ARCHITECTURE,PROTOCOLS,SECURITY_MODEL,DEPENDENCY_AUDIT}.md`,
  `docs/adr/0006-*`, `0007-*`, `0008-*`, `README.md`
