# ADR 0014 — Opt-in Edge neural TTS sağlayıcısı

**Durum:** Kabul edildi ve uygulandı
**Tarih:** 2026-12-27

## Bağlam
ADR 0012/0013 sonrası yerel Piper hâlâ robotikti; Hugging Face
`rhasspy/piper-voices` içinde Türkçe yalnızca `dfki` var. Daha doğal bir Türkçe
ses için bulut kullanımı kabul edilebilirse anahtarsız, erişilebilir bir
seçenek gerekiyordu. `edge-tts` paketinin Türkçe neural sesleri
`tr-TR-AhmetNeural` ve `tr-TR-EmelNeural` bulunmaktadır.

## Karar

### `USAK_TTS_PROVIDER=edge` sağlayıcısı
- `crates/usak-tts/src/edge.rs` (`EdgeTts`) `python3 -m edge_tts` ile sentez
  yapar ve `ffmpeg` ile MP3→PCM16 dönüşümü yapar (24 kHz mono).
- `discover_tts()` fabrikasına `edge` / `edge-tts` / `microsoft` eklendi;
  varsayılan Piper değişmez.
- Konfigürasyon:
  - `USAK_EDGE_PYTHON` (varsayılan `python3`),
  - `USAK_EDGE_PYTHONPATH` (varsayılan `~/.local/share/usak/tts-pydeps`;
    içinde `edge_tts` klasörü aranır),
  - `USAK_EDGE_VOICE` (varsayılan `tr-TR-EmelNeural`; alternatif
    `tr-TR-AhmetNeural`),
  - `USAK_EDGE_RATE` (varsayılan `+0%`),
  - `ffmpeg` (sistemde mevcut) zorunludur.
- Metin Microsoft çevrimiçi TTS servisine gider; **bulut kullanımı opt-in**
  olduğu için varsayılan davranış/gizlilik değişmez. API anahtarı gerekmez.
- 2000 karakter sınırı, 90 sn zaman aşımı, 32 MiB PCM sınırı ve hata
  metinlerinde program adı/çıkış kodu korunur. Geçici dosyalar `tempfile`
  dizininde üretilip otomatik temizlenir.

## Sonuçlar
- `edge-tts` izole `/tmp` venv ile doğrulandı:
  `tr-TR-EmelNeural`, 4.128 sn MP3, PCM16 dönüşümü başarılı.
- USAK daemon canlı E2E (`USAK_TTS_PROVIDER=edge` + `pw-loopback`):
  `"2026 yılında %50 tamamlandı. Toplantı 14:30."` yanıtı
  `"iki bin yirmi altı yılında yüzde elli tamamlandı."` ve
  `"Toplantı on dört otuz."` caption'larıyla oynatıldı; cümleler arası geçiş
  0.00 sn (prefetch korundu).
- `cargo test --workspace`: 94 test, 0 başarısız; clippy/fmt temiz.
- Yerel Piper varsayılan olarak değişmedi; doğal ses isteyen kullanıcı
  `USAK_TTS_PROVIDER=edge` seçebilir. Daha doğal **yerel** model araştırması
  açık (issue #1).
