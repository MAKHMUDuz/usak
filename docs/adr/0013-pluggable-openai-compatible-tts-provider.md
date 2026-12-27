# ADR 0013 — Sağlayıcı pluggable TTS ve opt-in OpenAI uyumlu sağlayıcı

**Durum:** Kabul edildi ve uygulandı
**Tarih:** 2026-12-27

## Bağlam
ADR 0012'deki metin normalizasyonu, prosodi ve prefetch iyileştirmelerinden
sonra asıl doğallık sorunu ses modeline dayanıyordu. Hugging Face
`rhasspy/piper-voices` ağacında Türkçe (`tr/tr_TR`) yalnızca **dfki** modeli
bulunuyor; resmi başka Türkçe Piper alternatifi yok. Doğal bir Türkçe ses
seçeneği gerekirken yerel-öncelikli/gizlilik varsayılanından da
vazgeçilmemeli.

## Karar

### Sağlayıcı fabrikası
- `crates/usak-tts::discover_tts()` artık `Arc<dyn TtsProvider>` döndürür.
- `USAK_TTS_PROVIDER`:
  - `piper` / `local` (varsayılan): mevcut yerel Piper davranışı aynen korunur.
  - `openai` / `openai-compatible`: opt-in HTTP TTS sağlayıcısı.
- Daemon (`DaemonState.tts`) ve `tts_worker` artık trait object kullanır;
  gelecekteki sağlayıcılar daemon değişikliği olmadan eklenebilir.

### OpenAI uyumlu opt-in sağlayıcı
- Uç nokta: `POST {base_url}/audio/speech`, `model`, `voice`, `input`,
  `response_format=wav`; isteğe bağlı `instructions`.
- Ortam değişkenleri:
  - `OPENAI_API_KEY` veya `USAK_OPENAI_API_KEY` (zorunlu; hiçbir log/hata
    metnine yazılmaz),
  - `USAK_OPENAI_TTS_BASE_URL` (varsayılan `https://api.openai.com/v1`;
    yerel/uyumlu sunucu da olabilir),
  - `USAK_OPENAI_TTS_MODEL` (varsayılan `gpt-4o-mini-tts`),
  - `USAK_OPENAI_TTS_VOICE` (varsayılan `nova`),
  - `USAK_OPENAI_TTS_INSTRUCTIONS` (opsiyonel stil direktifi; verilmezse
    doğal/sıcak/duygulu Türkçe okuma için varsayılan yönlendirme).
- Yanıt PCM16 WAV olarak ayrıştırılır (`usak_audio::parse_wav_pcm16`);
  stereo yanıtlar mono'ya ortalanır; 32 MiB sınırı vardır. Sağlayıcı
  HTTP/transport hatasını `TtsError::Http` olarak döndürür.
- Yerel/varsayılan Piper hiç değişmez; bulut yalnızca kullanıcı açıkça
  sağlayıcı seçerse ve anahtar verirse etkinleşir.

### Teşhis ve test
- `usakd doctor` sağlayıcı adına göre raporlar: Piper modeli/oranı veya uzak
  sağlayıcı adı/örnekleme hızı. Anahtarsız OpenAI veya geçersiz sağlayıcı
  `warn` + yönlendirme üretir.
- OpenAI sağlayıcısı gerçek bulut çağrısı yapmadan `127.0.0.1` mock HTTP
  sunucusuyla test edilir: istek gövdesi/auth, WAV ayrıştırma, HTTP hatası
  (anahtar sızıntısı yok) ve stereo→mono dönüşümü.

## Sonuçlar
- `cargo test --workspace`: 91 test, 0 başarısız; clippy/fmt temiz.
- Varsayılan Piper canlı E2E'si geriledi mi diye kontrol edildi: normalizasyon
  ve 0.00 sn prefetch geçişi korundu.
- OpenAI bulut TTS'si gerçek anahtarla çalıştırılmadı (ağ/ücret ve gizlilik
  nedeniyle); entegrasyon mock sunucuyla doğrulandı. Daha doğal yerel model
  araştırması issue #1'de açık.
