# USAK — Yol Haritası

**Son güncelleme:** 2026-12-27
İşaretler: `[x]` tamamlandı ve kanıtlandı · `[ ]` yapılmadı / doğrulanmadı.
Ayrıntılı kanıt: `docs/PHASE2_3_REPORT.md`, `docs/TESTING.md`.

## PHASE 0 — Environment Audit `[x]`

- [x] Salt okunur ortam denetimi (`docs/ENVIRONMENT_AUDIT.md`)
- [x] Mimari/ADR kayıtları, eksik bağımlılıkların raporlanması

## PHASE 1 — Project Foundation `[x]`

- [x] Cargo workspace, domain/config/logging/ipc crate'leri, `usakd` + `usak-desktop`
- [x] Güvenli UDS yaşam döngüsü, health.get, bounded IPC, CXX-Qt köprüsü
- [x] Wayland gerçek pencere doğrulaması, cursor workaround (ADR 0005)
- [ ] Lisans seçimi (kullanıcı kararı; `publish = false`)

## PHASE 2 — Agent Protocol Core `[x]`

- [x] `usak-agent-api`: adaptör/bağlantı/olay/izin sözleşmeleri, `UnsupportedCapability`
      (`load_session` ayrı metot değil; `resume_session` + dürüst `session_load` bayrağı)
- [x] Güncel ACP sürümü ve resmî Rust SDK incelemesi (ACP v1, `agent-client-protocol 5.10.0`, Apache-2.0; ADR 0006)
- [x] OpenCode keşfi (`opencode v2.6.7`), auth durumu, `opencode acp`
- [x] Alt süreç yönetimi: stdin/stdout ACP, stderr debug log, çökme/bağlantı durumu, sınırlı yeniden bağlanma
- [x] initialize + yetenek müzakeresi; gerçek yeteneklerin raporlanması
- [x] `session/new` (mutlak cwd), `session/prompt`, streaming `session/update`, delta/final tekilleştirme, `session/cancel`, `session/close`, `session/resume`
- [x] İzin isteklerinin daemon → UI akışı ve yanıtı; 300 sn timeout = red
      (gerçek OpenCode izin diyaloğu tetiklenemedi; uçtan uca UI testi açık)
- [x] SQLite kalıcılık (`usak-persistence`, WAL, migration v1, oturum/konuşma/mesaj)
- [x] IPC protokol v1 genişletme: ajan/oturum/sohbet/izin/ses + `events.subscribe` olay akışı (256 KiB sınır)
- [x] Sohbet/Ajan sayfaları gerçek durum, streaming, araç paneli, izin kartı, oturum yönetimiyle bağlandı
      (offscreen yükleme + köprü bağlantısı doğrulandı; Wayland manuel etkileşim doğrulanmadı)
- [x] Mock ve gerçek OpenCode testleri (`real_opencode` 2 test + canlı daemon E2E)
- [x] `cargo fmt/check/test/clippy`; gerçek daemon E2E. Wayland'da tıklamalı UI doğrulaması `[ ]`

## PHASE 3 — Native Voice Core `[x]`

- [x] PipeWire ses backend (`pw-record`/`pw-play`), cihaz keşfi (`wpctl status`, video kaynakları hariç), PCM capture/playback
- [x] VAD (`EnergyVad`), 60 sn sınırlı tampon, cihaz kopma hata yolu
- [x] STT sağlayıcı katmanı + gerçek Türkçe model (`WhisperServerStt` + Dikte whisper.cpp Vulkan `ggml-large-v3-q5_0`, 1,08 GB, kullanıcı alanı)
- [x] TTS sağlayıcı katmanı + gerçek Türkçe model (`PiperTts` + `tr_TR-dfki-medium`), cümle filtresi/kuyruğu, generation ile kesme; lisans sınırı ADR 0008
- [x] Echo-cancel değerlendirmesi: bu makinede PipeWire filtresi **yok**; PTT-only, tam duplex yok
- [x] Gerçek Türkçe transkript ve yerel okuma testleri (enjekte WAV + varsayılan mikrofon ortam konuşması)
- [ ] Fiziksel mikrofonla kontrollü kullanıcı komutu testi (ajan konuşamaz; enjekte WAV kullanıldı)

## PHASE 4 — Real Voice Agent Conversation `[~]` (kısmen PHASE 2+3 ile teslim edildi)

- [x] STT → aynı OpenCode oturumu → streaming yanıt → UI olayları + TTS (iki sesli tur aynı oturumda)
- [x] Cümle bazlı streaming TTS, playback generation ID, eski kuyruk iptali
- [x] Barge-in: `voice.audio.stop` sesi keser, `chat.cancel`'dan ayrıdır; PTT durum etiketleri
- [x] Deterministik sesli safeword (`dur dur dur`, `iptal et`, `stop`...): ajana göndermeden turu/sesi durdurur
- [x] Sade büyük mikrofon arayüzü (halka/dalga animasyonu, konuşurken kıvılcımlar), otomatik oturum hazırlama, QML snake_case düzeltmesi
- [x] PTT basılı tutma düzeltmesi (`listening` sırasında düğme etkin, `pttHeld` guard'ı)
- [x] Dikte mantığı: tıklama/kısayol ile başlat-durdur-gönder (`voice.listen.toggle`), global `Ctrl+Alt+U` (KGlobalAccel), `--toggle-listen`
- [x] Karakter durumu: `karakterler/` PNG'leri, çerçevesiz widget, duruma göre otomatik karakter seçimi (ADR 0010)
- [x] Sessiz kayıt koruması: `EnergyVad.saw_speech()` false ise STT'ye göndermeme
- [x] Tamamen çerçevesiz karakter widget'ı (`scope: "dock"` + `LayerOverlay`; KWin Glass blur'u hariç) ve tüm karakterlerde eşit görsel yükseklik (QImage trim + `character_metrics_json`)
- [x] `usakd doctor [--json]` ortam/servis teşhisi
- [x] Deterministik hızlı ses komutları (sesi durdur / kaydı gönderme; model çağrısı yok)
- [x] `usak-mcp` yerel stdio MCP sunucusu (8 araç; dış ajanlar için)
- [x] TTS ilk cümle atlama yarışı düzeltmesi (`generation_is_current`, regresyon testi + `"tamam"` E2E)
- [ ] "Dur, dosyayı değiştirme" kesme senaryosu
- [ ] Ajan hâlâ üretirken barge-in testi
- [ ] Wayland arayüzünde gerçek fare tıklamasıyla toggle (dikte) ve ajan konuşurken kıvılcım görselinin manuel doğrulanması
- [x] TTS doğallığı (yazılım tarafı): Türkçe metin normalizasyonu (sayı/yüzde/para/saat/kısaltma/URL), prosodi ayarları ve cümle ön-sentezleme (ADR 0012)
- [x] Sağlayıcı pluggable TTS: Piper varsayılan + opt-in OpenAI uyumlu sağlayıcı, `usakd doctor` raporu (ADR 0013)
- [x] Opt-in Edge neural TTS (`tr-TR-EmelNeural`/`tr-TR-AhmetNeural`), MP3→PCM16 ffmpeg, canlı E2E (ADR 0014)
- [ ] Daha doğal **yerel** Türkçe ses modeli/alternatif sağlayıcı araştırması ve insan değerlendirmesi (issue #1)
- [x] KDE layer-shell yüzen widget: varsayılan açılış, sağ kenar `LayerOverlay`, sağ tık menüsü, gizli ayar/sohbet penceresi, Orb/Arch/Kuru Kafa/Mikrofon/özel görsel, canlı `SpeechCaption`, kalıcı widget ayarları (ADR 0009)
- [ ] Widget'ta gerçek fare tıklaması (toggle), sağ tık menüsü tıklaması ve ayarlar penceresini kapatma davranışının kullanıcı tarafından doğrulanması
- [x] QML'den Kirigami bağımlılığını kaldırma (`UsakTheme.qml`, `UsakIcon.qml`), KDE dışında `Fusion` stili (ADR 0015)
- [x] Widget arka ucu seçimi: Wayland layer-shell / X11-GNOME çerçevesiz odak-çalmayan yedek pencere (`USAK_WIDGET_BACKEND`, ADR 0015)
- [x] Global kısayolda XDG Desktop Portal `GlobalShortcuts` + KF6 `KGlobalAccel` koşullu yedeği + `--toggle-listen`; sahte portal ve izole KDE Wayland oturumu doğrulaması
- [x] `build.rs` Qt6 `moc`/pkg-config taşınabilirliği; KDE Frameworks zorunlu derleme bağımlılığı değil
- [ ] KDE dışı gerçek masaüstü oturumlarında (GNOME, XFCE, COSMIC, Cinnamon, Hyprland/wlroots, MATE, Mir) görsel/etkileşim doğrulaması (issue #2 devamı)
- [ ] Sistem tepsisi (tray) entegrasyonu ve PulseAudio-only ses arka ucu (issue #2 devamı)

## PHASE 5 — Multi-Agent Support `[ ]`

- [ ] Codex App Server adaptörü; Claude Code; Gemini CLI; diğer ACP ajanları; generic PTY
- [ ] Adaptör izolasyonu testleri (her ajan ayrı süreç/oturum)

## PHASE 6 — Live Terminal `[ ]`

- [ ] ACP terminal olayları / generic PTY, ANSI, scroll, resize, girdi/çıktı, çıkış kodu
- [ ] Terminal çıktısını TTS'den ayrı tutma

## PHASE 7 — Session and Memory `[~]`

- [x] SQLite WAL, migration v1, ayrı conversation/agent session entity'leri (PHASE 2'de geldi)
- [x] Resume desteği + desteklenmeyen/yüklenmemiş durumların dürüst bildirimi (`needs_resume`; `load` replay yok)
- [ ] Başlık kalıcılığı, arama, arşivleme, migration ileri sürümleri

## PHASE 8 — Security and Permissions `[ ]`

- [ ] Policy engine, risk sınıfları, audit log, secret management (KWallet/Secret Service)
- [ ] `SO_PEERCRED` doğrulaması, oturum izolasyonu, DB dosya izni sıkılaştırması
- [x] İzin isteği timeout = red (300 sn) ve seçenek doğrulama (PHASE 2)

## PHASE 9 — Extension Platform `[ ]`

- [ ] MCP araç entegrasyonu
- [ ] Plugin manifest + WASM/WASI değerlendirmesi, UI'dan kurulum/kaldırma

## PHASE 10 — Advanced Intelligence `[ ]`

- [ ] Wake word, hands-free, full duplex (echo-cancel gerektirir)
- [ ] İleri prosodi, context engine, ekran bağlamı
- [ ] Çoklu ajan orkestrasyonu, workflow, proaktif bildirimler
