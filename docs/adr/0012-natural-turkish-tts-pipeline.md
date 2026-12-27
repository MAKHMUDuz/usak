# ADR 0012 — Doğal Türkçe TTS hattı: metin normalizasyonu, prosodi ve ön-sentezleme

**Durum:** Kabul edildi ve uygulandı
**Tarih:** 2026-12-27

## Bağlam
Issue #1 kapsamında mevcut Piper (`tr_TR-dfki-medium`) sesi yapay
hissettiriyordu. Model değişikliği ayrı bir araştırma/benchmark işi olmakla
birlikte, aynı modelle bile algılanan doğallığı bozan üç yazılım sorunu vardı:
sayı/kısaltma/saat gibi metinlerin ham okunması, modelin düz prosodi
ayarları ve cümleler arasında sentez süresi kadar sessizlik oluşması.

## Karar

### 1. Türkçe konuşma normalizasyonu (`crates/usak-tts/src/text.rs`)
`SpeechFilter`/`extract_sentences` artık her cümleyi `normalize_for_speech`
ile TTS'e vermeden önce dönüştürür:
- tam sayılar, ondalık (`3,5`), binlik gruplu sayılar (`1.250`), baştaki
  sıfırlı numaralar (`007` → basamak basamak); 0..=999.999.999.999.999
  aralığında Türkçe okunuş (`number_to_turkish`),
- yüzde/binde (`%50` → "yüzde elli"), para birimleri (`₺1.250` → "bin iki yüz
  elli Türk lirası", `TL` → "Türk lirası"),
- saat (`14:30` → "on dört otuz", `09:05` → "dokuz sıfır beş"),
- kısaltmalar (`Dr.`, `Prof.`, `vb.`, `vs.`, `örn.`, `bkz.`, `yy.`, `No.`),
- birimler (`km`, `kg`, `cm`, `MB`, `GB`, `ms`, `sn`, `dk`, `Hz`, `°C`),
- URL ve e-posta adresleri (`bağlantı`, `e-posta adresi`).
Kod kimlikleri, dosya adları (`LoginController.php`) ve sürüm dizeleri
(`v2.6.7`) değiştirilmez. Orijinal mesaj metni UI/veritabanında aynen kalır.

### 2. Piper prosodi ayarları (`crates/usak-tts/src/piper.rs`)
- Sentez komutuna `--length-scale`, `--noise-scale`, `--noise-w-scale`
  eklendi.
- Model config'indeki düz tonu (0.5 / 0.333) dengelemek için varsayılanlar
  `length_scale=1.0`, `noise_scale=0.667`, `noise_w_scale=0.8` yapıldı.
- Ortam değişkenleriyle geçersiz değerler güvenli aralıklara kırpılır:
  `USAK_PIPER_LENGTH_SCALE` (0.5–2.0), `USAK_PIPER_NOISE_SCALE` (0–1.5),
  `USAK_PIPER_NOISE_W_SCALE` (0–1.5).

### 3. Cümle ön-sentezleme (`apps/usakd/src/voice.rs`)
- `tts_worker` oynatma sırasında kuyrukta biriken cümleleri (en fazla 2)
  `tokio::spawn` ile önceden sentezler. Oynatma tamamlanınca sıradaki ses
  hazır olduğu için cümleler arasındaki sentez boşluğu kalkar.
- Oynatma `finish()` beklerken yeni gelen TTS işleri de `select!` içinde
  alınıp ön-sentezlenir.
- `stop_audio` / barge-in: `stop_rx` nesli değişince çalan ses kesilir,
  bekleyen ön-sentez görevleri iptal edilir (`abort`) ve nesli eski işler
  atılır. Mevcut generation güvenliği ve ilk-cümle atlama regresyon testi
  korunur.

## Sonuçlar
- `cargo test --workspace`: 87 test, 0 başarısız (usak-tts 7 test).
- Canlı doğrulama (izole daemon + `pw-loopback` + OpenCode):
  `"2026 yılında %50 tamamlandı. Toplantı 14:30."` yanıtı için
  `SpeechCaption` sırasıyla `"iki bin yirmi altı yılında yüzde elli
  tamamlandı."` ve `"Toplantı on dört otuz."` oldu; ilk cümlenin
  `completed` olayıyla ikinci cümlenin `playing` olayı **aynı zaman
  damgasında (0.00 sn arayla)** geldi.
- Hâlâ açık: daha doğal bir Türkçe ses modeli/alternatif sağlayıcı
  değerlendirmesi (issue #1); ses kalitesi ölçümü ve insan değerlendirmesi
  gerektirir.
