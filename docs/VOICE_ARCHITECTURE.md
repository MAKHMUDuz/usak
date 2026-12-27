# USAK — Yerel Ses Mimarisi (PHASE 3)

**Tarih:** 2026-12-26
**Kapsam:** `usak-audio`, `usak-stt`, `usak-tts`, `usakd::voice`,
`daemon.rs` ses olayları ve `ConversationPage.qml` ses arayüzü. Kararlar:
ADR 0007, ADR 0008.

## 1. Bileşenler

```
Kullanıcı tıklama veya Ctrl+Alt+U (toggle)
   │ voice.listen.toggle / start / stop / cancel
   ▼
usakd::voice
   ├─ PwCapture (pw-record 16 kHz mono s16le, stdout pipe)
   │     ├─ sınırlı Vec<i16> (en fazla 60 sn) + EnergyVad
   │     ├─ kısmi STT (≥0.6 sn, konuşma görüldüyse, ~1.2 sn arayla)
   │     └─ nihai WAV (pcm16_to_wav) → SttProvider
   ├─ WhisperServerStt ── HTTP multipart /inference ── whisper-server (Vulkan, :serbest yerel port)
   ├─ TranscriptFinal → submit_chat (aynı OpenCode oturumu)
   ├─ AgentDelta → SpeechFilter → cümle kuyruğu (kapasite 64) → TTS işçisi
   │     └─ PiperTts (python3 -m piper_tts --output-raw) → PwPlayback (pw-play, model örnekleme hızı)
   └─ voice.audio.stop → generation++ / watch → sentez+oynatma kesilir (ajan iptal edilmez)
```

Ses çalışma zamanı daemon'dadır; QML yalnızca `Speak`/`Stop`/durum gösterir.
Ham ses ne diske ne SQLite'a yazılır; yalnızca transkript ve mesajlar
kalıcıdır.

## 2. Cihazlar ve seçim

- `wpctl status` ayrıştırıcısı (`usak-audio/src/devices.rs`) yalnızca `Audio`
  bölümündeki `Sinks:`/`Sources:` girdilerini alır; `Audio` dışındaki (Video)
  bölüm tamamen atlanır (webcam yanlışlıkla ses kaynağı sayılmaz).
- `audio.devices` keşfedilen kaynak/çıkışları, `audio.set_devices { source,
  sink }` daemon belleğindeki seçimi değiştirir. Boş/null sistem varsayılanı
  demektir; **sistem varsayılanı değiştirilmez**.
- `pw-record --target <id|ad>` ve `pw-play --target <id|ad>` kullanılır.
- Testte geçici bir `pw-loopback` sanal kaynak/çıkış çifti yalnızca test
  süresince oluşturulup kapatıldı; kalıcı PipeWire ayarı yapılmadı.

Cihaz kopması: `pw-record` stdout'u kapanır veya okuma hatası verirse yakalama
görevi `TranscriptFailed` + `VoiceStateChanged error` yayınlar ve tamponu
bırakır. Yeni tıklama/kısayol tekrar dener.

## 3. Yakalama, VAD ve tampon

- `PwCapture::start(target)` `pw-record --rate 16000 --channels 1 --format s16
  --raw -` başlatır. stdout baytları little-endian i16 örneklerine çevrilir;
  tek bayt taşması `pending_byte` ile taşınır.
- `MAX_CAPTURE_SECONDS = 60`; tampon kapasitesi buna göre sınırlıdır; sınır
  aşılırsa yeni örnekler alınmaz (`pcm_capped`), bellek büyümez.
- `EnergyVad` (eşik RMS) konuşma görüldüğünde `saw_speech()` döndürür; kısmi
  STT yalnızca konuşma görüldükten sonra ve en az 0,6 sn kayıt biriktiğinde
  başlatılır. Kısmi çıkarım devam ederken yenisini başlatmamak için tek uçuş
  (`partial_handle`) kullanılır; tamamlanınca `TranscriptPartial` yayınlanır.
- Kayıt durdurulunca (`voice.listen.stop` / toggle ikinci tık) `StopFinalize` sinyali gönderilir; yakalama
  döngüsü biter, `pw-record` SIGINT ile kapatılır, bekleyen kısmi çıkarım en
  fazla 5 sn beklenir. Kayıt < 0,25 sn ise "Kayıt çok kısa" hatası verilir.
- `voice.listen.cancel` yalnızca etkin kayıt varken çalışır; `Cancel` sinyali
  kaydı transkripsiyona göndermeden bırakır ve durumu `idle` yapar. Etkin
  kayıt yokken `{ ok: false, message: "Etkin kayıt yok." }` döner.
- Kayıt sürerken gönderim yoktur; yalnızca **nihai** transkript otomatik
  olarak `submit_chat`'e gider. Kısmi metin yalnızca arayüzde gösterilir.
  `EnergyVad.saw_speech()` false ise (sessiz kayıt) STT'ye hiç gidilmez;
  "Konuşma algılanamadı" hatası verilir.

## 4. STT sağlayıcısı

`usak-stt::SttProvider`:

```rust
async fn initialize(&self) -> Result<(), SttError>;
async fn transcribe(&self, wav_bytes: &[u8]) -> Result<TranscriptResult, SttError>;
async fn health_check(&self) -> bool;
async fn unload(&self) -> Result<(), SttError>;
```

`WhisperServerStt`:

- Çalışma zamanı keşfi sırası: `USAK_WHISPER_SERVER` / `USAK_WHISPER_MODEL`
  ortam değişkenleri; yoksa Dikte kullanıcı kurulumu:
  - `$HOME/.local/share/dikte/bin/whisper/<sürüm>/whisper-server`
  - `$HOME/.local/share/dikte/models/whisper/ggml-large-v3-q5_0.bin` (≈1,08 GB)
- İlk transkripsiyonda `127.0.0.1` üzerinde serbest bir port seçilir, süreç
  `--model ... --host 127.0.0.1 --port <p> -l tr -t 4` ile başlatılır; TCP
  hazır olana kadar beklenir. Başlatma `ensure_started` ile serileştirilir.
- İstek: `POST /inference`, `multipart/form-data`: `file` (audio.wav),
  `response_format=json`, `language=tr`, `temperature=0.0`; engellemeyen iş
  `spawn_blocking` içinde `ureq 2` ile yapılır. Yanıt `{ "text": "..." }`.
- `health_check` `/` veya TCP denemesiyle sunucunun yaşadığını kontrol eder;
  `unload` süreci sonlandırır (daemon kapanışında çağrılır). Süreç çökerse
  sonraki çağrı yeniden başlatmayı dener.
- Kullanıcı alanı dışındaki makinede bu dosyalar yoksa `SttRuntime` keşfi
  hata verir; daemon `voice.listen.start` için `unavailable` döner ve UI
  açıkça "STT çalışma zamanı bulunamadı" gösterir. Otomatik indirici yoktur.

## 5. TTS sağlayıcısı ve metin filtresi

`usak-tts::TtsProvider`:

```rust
fn name(&self) -> &'static str;
fn sample_rate(&self) -> u32;
async fn synthesize(&self, text: &str) -> Result<SynthesizedAudio, TtsError>;
async fn unload(&self) -> Result<(), TtsError>;
fn supports_streaming(&self) -> bool; // PiperTts: false (cümle bazlı dış akış)
```

- `SpeechFilter` (`usak-tts/src/text.rs`): üçlü ters tırnak kod bloklarını
  çıkarır, satır içi markdown işaretlerini temizler (kalın/italik, başlık,
  liste, bağlantı), cümle sonlarını (`.` `!` `?` `…` `:` `;` ve satır sonu)
  sınır kabul eder; çok kısa parçaları birleştirir; aynı cümleyi tekrar
  kuyruğa koymaz. Görünen mesaj metni değiştirilmez.
- `PiperTts`: `python3 -m piper_tts --model <onnx> --output-raw` süreci; metin
  stdin'e yazılıp kapatılır, stdout ham s16le PCM (model JSON'undaki
  `audio.sample_rate`, ör. 22050) okunur, 32 MiB üst sınır ve 90 sn timeout
  vardır. Dosya yolları: `USAK_PIPER_PYTHON`,
  `USAK_PIPER_PYTHONPATH` (varsayılan `~/.local/share/usak/tts-pydeps`),
  `USAK_PIPER_MODEL` (varsayılan
  `~/.local/share/usak/models/tts/piper/tr_TR-dfki-medium.onnx`).
- Lisans: `piper1-gpl` GPL-3.0-or-later; `tr_TR-dfki-medium` CC BY-NC-SA 4.0
  (ticari kullanım uygun değil). Ayrıntı ve sonuçları ADR 0008.
- TTS kuyruğu: `tokio::sync::mpsc::channel(64)`. Kuyruk dolarsa yeni cümle
  düşürülür ve `PlaybackStateChanged failed` yayınlanır; bellek sınırsız
  büyümez.
- Ajan yanıtları metin veya sesli kaynaklı fark etmeksizin seslendirilir.
  Konuşma istenmiyorsa `Sesi Durdur` ile kesilir; bu sürümde "sessiz yanıt"
  ayarı yoktur.

## 6. Oynatma, nesil ve barge-in

- `DaemonState` alanları: `playback_generation: AtomicU64`, `stop_tx:
  watch::Sender<u64>`, TTS işçisi `stop_rx: watch::Receiver<u64>`, ses durumu
  `VoiceRuntime`.
- Her `TtsJob` oluşturulurken `generation = playback_generation.load()` alır.
  `stop_audio()` sayacı artırır ve watch kanalına yeni değeri yazar.
- TTS işçisi:
  - kuyruktan iş alınca generation güncel değilse atlar;
  - sentez sırasında watch değişimini `tokio::select!` ile izler; değişince
    alt süreci (kill_on_drop) bırakır, `PlaybackStateChanged interrupted`
    yayınlar, ses durumu `interrupted` olur;
  - oynatma sırasında PCM 8192 baytlık parçalarla `pw-play` stdin'ine yazılır;
    watch değişimi `PwPlayback::cancel()` (stdin kapat + kill + wait) çağırır;
  - `playback.finish()` beklerken de watch izlenir; kesilirse alt süreç
    düşürülerek öldürülür.
  - Cümle tamamlanınca `PlaybackStateChanged completed` yayınlanır; kuyruk
    boşsa ses durumu `idle` olur.
- `voice.audio.stop`, `voice.listen.start` (yeni PTT başlarken) ve yeni
  `chat.send` eski seslendirme neslini geçersiz kılar. **Hiçbiri
  `session/cancel` çağırmaz**; ajan yanıtı üretmeye devam eder. Ajanı
  durdurmak için ayrı `chat.cancel` (UI "Ajanı Durdur") gerekir.
- Gerçek testte `voice.audio.stop` ack'i 0,16 ms'de döndü, `interrupted` olayı
  aynı milisaniyede yayınlandı; ajan tamamlanma olayı `stop_reason:
  "end_turn"` ile geldi (iptal edilmedi).

## 7. Durum makinesi

| Tel durumu | Arayüz etiketi | Anlamı |
|---|---|---|
| `idle` | Hazır | Kayıt/oynatma yok |
| `listening` | Dinliyor | `pw-record` açık, PTT basılı |
| `transcribing` | Yazıya Dökülüyor | Kayıt bitti, nihai STT sürüyor |
| `sending` | Gönderiliyor | Transkript `submit_chat`'e veriliyor |
| `agent_thinking` | Ajan Düşünüyor | Sesli tur için prompt gönderildi |
| `agent_speaking` | Ajan Konuşuyor | TTS kuyruğu işleniyor/oynatılıyor |
| `interrupted` | Kesildi | Ses nesli geçersiz kılındı |
| `error` | Hata | STT/TTS/mikrofon/oturum hatası; ayrıntı `detail` |

Oynatma durumları: `idle`, `preparing`, `playing`, `completed`,
`interrupted`, `failed`. Olaylar `VoiceStateChanged` /
`PlaybackStateChanged` / `TranscriptPartial` / `TranscriptFinal` /
`TranscriptFailed` olarak `ServerEvent.payload` içinde akar (global olay
sırası, `conversation_id`/`session_id` bağlamı ile).

Arayüzde PTT (yenilenen sade Sohbet sayfası):
- Ortada büyük dairesel mikrofon düğmesi: `onPressed → voice.listen.start`,
  `onReleased / onCanceled → voice.listen.stop`. Basılı tut → Türkçe konuş →
  bırak; bırakınca nihai transkript otomatik gönderilir.
- `listening`: mikrofon çevresinde genişleyip sönümlenen 3 halka ve altında
  7 çubuklu ses dalgası animasyonu, durum yazısı "Dinliyorum…".
- `agent_speaking` / oynatma: çevrede dönen 12 altın/mor kıvılcım, nabız gibi
  atan parlama halkası ve "Ajan konuşuyor…" durum yazısı.
- `transcribing` / `sending` / `agent_thinking` durumları yazıyla bildirilir.
- PTT yalnızca bağlı, etkin konuşma `needs_resume` değil, ajan `busy` değil
  ve ses durumu uygunken etkindir. Ajan yanıtlıyorken önce "Ajanı Durdur"
  gerekir (aynı anda hem üretim hem yeni kayıt gönderimi ikinci turu
  çakıştırırdı).
- "Kaydı İptal Et" yalnızca `listening` sırasında etkindir.
- "Sesi Durdur" yalnızca `preparing`/`playing`/`agent_speaking` sırasında
  etkindir.
- "Ajanı Durdur" `chat.cancel` gönderir; "Sesi Durdur" yalnızca
  `voice.audio.stop` gönderir.
- "Klavyeyle Yaz" isteğe bağlı metin girişini açar; "Oturumu Sürdür" yalnızca
  `needs_resume` durumunda görünür.
- Kısa yanlışlıkla tıklama (`< 0,25 sn`) kırmızı hata ekranı bırakmaz; kayıt
  iptal edilip sessizce `idle` durumuna dönülür.

### Karakterler, çerçevesiz widget ve dikte kısayolu (2026-12-26, ADR 0010)
- Widget'ın varsayılan görünümü kullanıcının `karakterler/` klasöründeki
  PNG'lerdir (`USAK_CHARACTERS_DIR` veya XDG/proje kökü keşfi); aynı pencere
  boyutunda `artSize` içine çerçevesiz çizilir. Durum makinesi:
  - `errorActive`: STT/kayıt hataları → `bilmiyorum.png`; diğer hatalar →
    `bu ne laan.png`
  - ajan düşünüyor/transkripsiyon → `dusunuyorum.png`; 3,5 sn aşılırsa veya
    araç çağrısı görülürse `daha fazla dusunuyorum.png`
  - dinleme → `normal.png`
  - yanıt bitişi → son ajan mesajı + araç sayısına göre anahtar kelime
    eşlemesi: `nah yapamassin`, `bu beni asar`, `aslinda guzel fikrim var`,
    `fikrina kabullandim ama hic hos olmadi`, `cildirdim`, `siritmak`,
    `ok anlasildi`, `bilmiyorum`; tepki 18 sn kalır.
  - Karakter modunda dolu daire parlama gizlenir; halkalar/kıvılcımlar kalır.
    Caption kutusu tamamen kaldırıldı: kontur gölgeli düz metin.
- **Dikte mantığı:** Widget tıklaması ve Sohbet mikrofonu artık basılı tutma
  değil; `voice_listen_toggle` çağırır. Yeni IPC `voice.listen.toggle`:
  kayıt yokken başlatır, kayıt varken bitirir ve nihai transkripti otomatik
  gönderir; ajan busy veya transkripsiyon sürerken `conflict` döner.
- **Global `Ctrl+Alt+U`:** Önce XDG Desktop Portal `GlobalShortcuts`
  (`toggle_listen`, `CTRL+ALT+u`), başarısızsa KF6 `KGlobalAccel`/`QAction`
  (`usak_toggle_listen`); ikisi de yoksa masaüstü ayarlarından
  `usak-desktop --toggle-listen` komutuna bağlanabilir. Callback,
  `--toggle-listen` CLI moduyla aynı `control::toggle_listen_from_env()`
  fonksiyonunu çağırır (daemon'a bağlan, etkin oturumu seç/sürdür, toggle).
  KDE'de kısayol System Settings'ten de değiştirilebilir (ADR 0015).
- **Sessiz kayıt koruması:** `EnergyVad.saw_speech()` false ise nihai kayıt
  STT'ye gönderilmez; "Konuşma algılanamadı; tekrar deneyin." hatası verilir.
  Canlı testte sessiz loopback kaydında whisper'ın hayali metin üretip
  ajana gönderdiği görülmüş, bu kontrolle engellenmiştir.
- Gerçek Wayland doğrulaması: `normal.png` başlangıç; `dusunuyorum.png`
  düşünme; `bilmiyorum.png` sessiz kayıt hatası; `ok anlasildi.png` "tamam"
  yanıtı; `Ctrl+Alt+U` ile `Mikrofon dinleniyor` / `Kayıt bitiriliyor`
  geçişleri görüldü. Ekran görüntüleri: `char-idle`, `char-listening2`,
  `char-thinking`, `char-silent`, `char-reply2`.

### Masaüstü widget'ı ve canlı caption (2026-12-26)
- Uygulama açılışta yalnızca sağ kenardaki widget'ı açar; Wayland'da
  layer-shell varsa `LayerOverlay`, `AnchorRight`, dikey üst/orta/alt,
  `KeyboardInteractivityNone`, şeffaf; X11/GNOME'da çerçevesiz, üstte, odak
  çalmayan pencere (ADR 0009, ADR 0015).
- Widget'ta basılı tutma doğrudan `MouseArea` ile `voice.listen.start/stop`
  çağırır; dinleme sırasında düğme devre dışı kalmadığı için PTT kesilmez.
- TTS işçisi her cümleyi oynatmaya başladığında yeni `SpeechCaption { text }`
  olayını yayınlar; `WorkspaceBridge` bunu `speech_caption` özelliği yapar.
  Widget alt yazısı sırasıyla: bağlantı hatası/bağlanıyor → oturum hazırlanıyor
  → dinleme (`voice_partial` veya "Dinliyorum…") → yazıya dökülüyor →
  konuşma (`speech_caption` veya "Ajan konuşuyor…") → düşünüyor → hata;
  boştayken küçük "Basılı tut → konuş" ipucu.
- Görünüm presetleri: Orb, Arch, Kuru Kafa, Mikrofon, Özel görsel; boyut,
  sağ boşluk, dikey konum, etkin ekran takibi, caption ve hareket azaltma
  ayarları `$XDG_CONFIG_HOME/USAK/usak-desktop.conf` içinde kalıcıdır.
- Gerçek Wayland doğrulaması: widget'ın tek başına açılması; Orb/Arch/Skull/
  özel SVG; `center`+`small`+margin; dinleme halkaları ve `Dinliyorum…`;
  konuşma sırasında kıvılcımlar + o an okunan cümlenin (`EFENDIM, hoş
  geldiniz...`) caption'ı; ayarlar penceresinin widget kartı. Sağ tık menüsü
  görsel olarak doğrulandı; gerçek fare sağ tıkı ve basılı tutma kullanıcı
  testine kaldı.

### Düzeltilen ses/arayüz hataları (2026-12-26)
- **PTT basılı tutma:** Dinleme olayı gelince `pttEnabled` içindeki
  `voiceState !== "listening"` koşulu düğmeyi devre dışı bırakıyordu; Qt Quick
  Controls basılı düğme devre dışı kalınca `canceled` yayınca `onCanceled`
  `voice_listen_stop` çağırıyor ve kayıt milisaniyeler içinde bitiyordu.
  Düzeltme: düğme `listening` sırasında etkin kalır; `pttHeld` yalnızca
  basılı tutma boyunca başlatmayı/durdurmayı yönetir.
- **TTS ilk cümle atlama:** İşçi, iş kuyruğa girmeden önce artan nesli
  (ör. `submit_chat` başındaki `stop_audio`) `stop_rx.changed()` ile hemen
  tüketiyor ve `job.generation == borrow()` olduğu için işi `continue` ile
  düşürüyordu. Sonuç: tek cümlelik yanıt tamamen sessiz, çok cümleli yanıtta
  ilk cümle eksik ve `voiceState=agent_speaking/preparing` takılı kalıyordu.
  Düzeltme: iş başında `generation_is_current` (`borrow_and_update`) eski
  değişikliği görüldü işaretler; sonraki `changed()` yalnızca yeni durdurmayı
  yakalar. Birim regresyon testi + izole E2E (`"tamam"` → `preparing, playing,
  completed, idle`) ile doğrulandı.
- **Doğallık analizi:** `tts_worker` tek işçiyle sırayla sentez→oynat yaptığı
  için her cümle arasında ~0,6 sn sentez boşluğu oluşur; her cümle yeni
  Python/Piper süreci başlatır (prozodi sürekliliği yok); `tr_TR-dfki-medium`
  orta kalite, robotik bir sestir; `SpeechFilter` noktalama/emoji temizliği
  doğal tonlamayı azaltabilir. İyileştirme yönü: sentez ile oynatmayı
  örtüşen (prefetch) iki aşamalı işçi ve daha doğal Türkçe ses modeli.

### Sesli acil durdurma (safeword)
Nihai transkript, noktalama/boşluk farkı gözetilmeksizin tam ifade olarak
şunlardan biriyse ajan ve ses anında durdurulur: `dur`, `dur dur`,
`dur dur dur`, `durdur`, `iptal`, `iptal et`, `stop`, `stop stop`, `kes`,
`sus`, `sessiz ol`. Kontrol LLM'e gitmeden daemon içinde deterministik
yapılır (`normalize_phrase` / `safeword_phrase`, `voice.rs`); bu ifade
`chat.send` edilmez. Aktif tur varsa `session/cancel` gönderilir, ses
nesli geçersiz kılınır, `TranscriptFinal` ve
`VoiceStateChanged(interrupted, "Acil durdurma...")` yayınlanır. Normal
cümle içinde geçen "lütfen dur" gibi ifadeler tetiklemez (tam ifade
eşleşmesi).

## 8. Bilinen sınırlar ve yapılmayanlar

- **Echo cancellation yok:** `wpctl status` çıktısında filtre yok; hoparlör
  sesi mikrofonla geri beslenebilir. Bu nedenle tam duplex/wake-word yoktur;
  ajan konuşurken PTT kapalıdır. Sistem/PipeWire ayarı değiştirilmedi.
- **Yeni sade arayüz (Milestone 1):** Gerçek Wayland penceresinde Sohbet
  sayfası varsayılan açılır; oturum otomatik sürdürülür/oluşturulur. QML
  `voice_listen_start` çağrısıyla `listening` durumuna geçildi; ekran
  görüntüsünde dalga halkaları/çubukları, "Dinliyorum…" yazısı ve gerçek
  kısmi transkript ("Sesim") görüldü. Ajan konuşurken kıvılcım animasyonu
  kodda mevcut; bu animasyonun gerçek yanıt sırasında ekran görüntüsü
  alınmadı. Fiziksel fareyle basılı tutma ve kullanıcının kendi sesiyle
  komut verme testi bu oturumda otomatik olarak yapılmadı.
- **Düzeltilen QML hatası:** cxx-qt QML'e özellikleri `snake_case`
  (`agent_json`, `active_conversation_id`, `create_session`...) açar; eski
  QML `camelCase` okuduğu için tüm düğmeler sessizce devre dışı görünüyordu
  (kullanıcı hatası değil). QML adları düzeltildi. Oturum yoksa açılışta
  otomatik oluşturulur/sürdürülür (`WorkspaceBridge::auto_prepare_session`).
- **Fiziksel mikrofonla kullanıcı konuşması testi:** Oturumda varsayılan
  mikrofon 1,8 sn PTT ile açıldı; ortamda duyulan bir konuşma parçası
  "Buraya bizim de zor bir oyunu getirdik." olarak gerçek STT'den geçti ve
  0,628 sn'de nihai transkript döndü. Bu, gerçek mikrofon + STT hattını
  kanıtlar; ancak kontrollü bir "kullanıcının komut cümlesi" testi değildir
  ve otomatik olarak ajana gönderildiği için test sonunda iptal edildi.
- **Kontrollü Türkçe sesli konuşma testi:** Geçici sanal PipeWire loopback
  üzerinden Piper ile üretilmiş "Merhaba, ben USAK. Yerel ses sistemim
  çalışıyor." WAV'ı enjekte edildi; STT "Merhaba ben Usak. Yerel ses sistemi
  çalışıyor." döndürdü; aynı OpenCode oturumunda iki sesli tur tamamlandı,
  TTS yanıtları `pw-play` ile oynatıldı. Bu, gerçek `pw-record` → VAD →
  whisper → ACP → Piper → `pw-play` hattıdır; fiziksel ağızdan konuşma
  değildir.
- Barge-in testi: ajan üretimi tamamlandıktan sonra ilk cümle oynarken
  `voice.audio.stop` gönderildi; oynatma kesildi, ajan `end_turn` ile
  tamamlandı. Ajan hâlâ üretirken kesme senaryosu ayrıca test edilmedi.
- Kısmi transkript için ayrı VAD modeli yoktur; enerji eşiği kullanılır.
- Piper süreci her cümlede yeniden başlar; ilk ses gecikmesi cümle başına
  ~0,6 sn sentez + model yükleme + oynatma süresidir.

### Doğal Türkçe TTS hattı (2026-12-27, ADR 0012)

- **Metin normalizasyonu (`crates/usak-tts/src/text.rs`):** `SpeechFilter`
  cümleleri TTS'e vermeden önce `normalize_for_speech` uygular: Türkçe sayı
  okunuşu (2026 → "iki bin yirmi altı"), ondalık (`3,5`), binlik gruplar
  (`1.250`), yüzde/binde, para birimleri (`%, ₺, TL, USD, EUR`), saat
  (`14:30` → "on dört otuz"), kısaltmalar (`Dr.`, `vb.`, `örn.`...), birimler
  (`km`, `kg`, `MB`, `ms`...) ve URL/e-posta (`bağlantı`, `e-posta adresi`).
  Kod kimlikleri, dosya adları ve sürüm dizeleri korunur.
- **Prosodi:** Piper'a `--length-scale`, `--noise-scale`, `--noise-w-scale`
  geçirilir; varsayılanlar 1.0 / 0.667 / 0.8 (modelin 0.5 / 0.333 düz tonu
  yerine). `USAK_PIPER_LENGTH_SCALE`, `USAK_PIPER_NOISE_SCALE`,
  `USAK_PIPER_NOISE_W_SCALE` ile değiştirilebilir.
- **Ön-sentezleme:** `tts_worker` çalan cümle sürerken kuyruktaki sonraki
  1–2 cümleyi `tokio::spawn` ile sentezler; cümleler arası sentez boşluğu
  kalkar. `stop_audio`/barge-in, `stop_rx` nesliyle bekleyen sentez
  görevlerini iptal eder. Canlı testte iki cümle arası geçiş 0.00 sn ölçüldü.

### Sağlayıcı pluggable TTS ve opt-in OpenAI uyumlu sağlayıcı (2026-12-27, ADR 0013)

- `usak_tts::discover_tts()` artık `Arc<dyn TtsProvider>` döndürür; daemon ve
  `tts_worker` trait object kullanır. Varsayılan `piper`/`local` değişmez.
- `USAK_TTS_PROVIDER=openai` ile opt-in HTTP sağlayıcı: `POST
  {USAK_OPENAI_TTS_BASE_URL}/audio/speech` (`model`, `voice`, `input`,
  `response_format=wav`, isteğe bağlı `instructions`).
- `OPENAI_API_KEY` / `USAK_OPENAI_API_KEY` zorunludur ve hiçbir log/hataya
  yazılmaz; `USAK_OPENAI_TTS_MODEL` (`gpt-4o-mini-tts`), `USAK_OPENAI_TTS_VOICE`
  (`nova`), `USAK_OPENAI_TTS_INSTRUCTIONS` opsiyoneldir. Yanıt PCM16 WAV
  ayrıştırılır, stereo mono'ya indirgenir, 32 MiB sınırı vardır.
- Hugging Face `rhasspy/piper-voices` içinde Türkçe yalnızca `dfki` vardır;
  resmi alternatif Türkçe Piper modeli yoktur. Bu nedenle daha doğal ses için
  opt-in bulut sağlayıcı eklendi; daha doğal **yerel** model araştırması açık.
- `usakd doctor` sağlayıcıya göre rapor verir; anahtarsız OpenAI veya geçersiz
  sağlayıcı `warn` döndürür. OpenAI entegrasyonu gerçek ağ yerine 127.0.0.1
  mock HTTP sunucusuyla test edildi.


### Opt-in Edge neural TTS (2026-12-27, ADR 0014)

- `USAK_TTS_PROVIDER=edge` ile `crates/usak-tts/src/edge.rs`: `python3 -m
  edge_tts` ile Türkçe neural ses (`tr-TR-EmelNeural` varsayılan, alternatif
  `tr-TR-AhmetNeural`), ardından `ffmpeg` ile MP3→PCM16 (24 kHz mono).
- `USAK_EDGE_PYTHONPATH` `edge_tts` paketini içeren dizin olmalı;
  `USAK_EDGE_RATE` varsayılan `+0%`. Metin Microsoft çevrimiçi servisine
  gider, anahtar gerekmez. Varsayılan Piper değişmez.
- Canlı doğrulama: doğal neural sesle iki cümle (`2026`/`%50`/`14:30`) ve
  0.00 sn prefetch geçişi. `cargo test --workspace`: 94 test.
