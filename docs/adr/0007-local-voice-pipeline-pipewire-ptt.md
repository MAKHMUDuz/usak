# ADR 0007 — Yerel ses hattı: PipeWire CLI, PTT ve ayrı TTS/STT sağlayıcıları

**Durum:** Kabul edildi (PHASE 3)
**Tarih:** 2026-12-26

## Bağlam
Gerçek Türkçe sesli sohbet için mikrofon yakalama, VAD, STT, TTS ve oynatma
gerekir. Sistem ses ayarlarını değiştirmeden, kullanıcı alanında çalışan ve
mevcut Dikte/whisper-server kurulumuyla uyumlu bir hat hedeflenir. Ayrıca
ajan yanıtı sürerken sesin kesilebilmesi, ajanın kendisinin istemeden iptal
edilmemesi gerekir.

## Karar
- Ses çalışma zamanı daemon (`usakd`) içindedir; UI yalnızca durum gösterir ve
  PTT/iptal komutları gönderir.
- Yakalama/oynatma PipeWire'ın kullanıcı alanı CLI araçlarıyla (`pw-record`,
  `pw-play`) alt süreç olarak yapılır; PCM boru üzerinden akar. Yakalama
  16 kHz mono s16le'dır ve örnek sayısı 60 saniye ile sınırlı bir bellekte
  tutulur; ham ses diske veya SQLite'a yazılmaz. Oynatma `pw-play`'e
  örnekleme hızı modelden okunarak yapılır.
- Cihaz keşfi `wpctl status` çıktısının sınırlı ayrıştırılmasıyla yapılır;
  video kaynakları (webcam) hariç tutulur. Seçim daemon belleğindedir, sistem
  varsayılanı değiştirilmez; boş seçim sistem varsayılanı demektir.
- VAD: enerji tabanlı `EnergyVad` (konuşma görüldüğünde kısmi transkript
  zamanlamasını tetikler). Sessizlik/konuşma kesin bölütleme için henüz daha
  gelişmiş VAD yoktur.
- STT: `usak-stt::SttProvider`; ilk sağlayıcı `WhisperServerStt`. Kullanıcı
  alanındaki whisper.cpp Vulkan `whisper-server` ilk ihtiyaçta serbest yerel
  portta başlatılır, `/inference` HTTP multipart ile WAV gönderilir, dil `tr`.
  Varsayılan keşif Dikte kurulumunu kullanır; `USAK_WHISPER_SERVER` /
  `USAK_WHISPER_MODEL` ile geçersiz kılınabilir. Model USAK deposuna dahil
  edilmez. Kısmi transkript büyüyen tampon üzerinde en fazla ~1,2 sn'de bir
  tekrar çıkarılır; nihai transkript kayıt bitince alınır ve yalnızca nihai
  metin otomatik olarak ajana gönderilir.
- TTS: `usak-tts::TtsProvider`; ilk sağlayıcı `PiperTts`. Piper Python paketi
  (`piper_tts`, piper1-gpl) ve Türkçe `tr_TR-dfki-medium` modeli kullanıcı
  alanındadır; her cümle ayrı `python3 -m piper_tts --output-raw` sürecinde
  sentezlenir ve PCM16 çıktı `pw-play`'e yazılır. Gerekçe ve lisans sınırı:
  ADR 0008.
- Metin filtresi (`SpeechFilter`) ajan yanıtının **görünen metnini
  değiştirmez**; yalnızca TTS'e giden kopyayı temizler: kod blokları hariç
  tutulur, markdown işaretleri sadeleştirilir, cümle sınırında parçalama
  yapılır. Aynı cümle kuyruğa iki kez eklenmez.
- Cümle kuyruğu bounded (`mpsc` kapasite 64), tek TTS işçisi sırayla
  sentezler/oynatır. Her seslendirme işi bir `generation` (atomik sayaç)
  taşır. `voice.audio.stop` veya yeni bir PTT başlangıcı generation'ı artırır
  ve watch kanalıyla aktif sentez/oynatma iptal edilir; kuyruktaki eski
  nesil işler atlanır. Bu **yalnızca sesi** durdurur; `session/cancel`
  gönderilmez, ajan yanıtı sürmeye devam eder. Ajanı durdurmak ayrı
  `chat.cancel` isteğidir.
- Durum adları: `idle`, `listening`, `transcribing`, `sending`,
  `agent_thinking`, `agent_speaking`, `interrupted`, `error`; oynatma:
  `idle`, `preparing`, `playing`, `completed`, `interrupted`, `failed`.
  Arayüz bunları Türkçe etiketlere eşler.
- Ajan yanıtları metin veya sesli fark etmeksizin cümle bazında seslendirilir;
  kullanıcı `voice.audio.stop` ile kesebilir. PTT basılı tut-yıka (basılı
  tut, bırakınca gönder) mantığındadır.

## Sonuçlar
- `wpctl status` farklı PipeWire sürümlerinde biçim değiştirirse cihaz listesi
  boş kalabilir; seçim yine `USAK_SOCKET` benzeri açık yollarla veya kod
  güncellemesiyle düzeltilir.
- PTT-only çalışılır: PipeWire echo-cancel filtresi bu makinede yoktur; tam
  duplex/wake-word PHASE 10 kapsamındadır. Kullanıcı hoparlörden gelen ajan
  sesi mikrofonla geri beslenebilir; bu nedenle ajan konuşurken PTT kapalıdır.
- Her cümle için yeni Piper süreci modeli yeniden yükler (ölçülen ~0,6 sn/
  cümle sentez); ileride kalıcı süreç/streaming gRPC değerlendirilebilir.
- Whisper sunucusu ilk kullanımda ~0,5 sn'de hazır olur; daemon kapanınca
  unload edilir. GPU Vulkan kullanımı nedeniyle VRAM tüketimi yüksektir
  (ölçümler `docs/PERFORMANCE.md`).
