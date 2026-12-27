# ADR 0008 — TTS sağlayıcı: Piper (GPL-3.0-or-later) ve Türkçe model lisansı

**Durum:** Kabul edildi (PHASE 3), lisans sınırı kullanıcı tarafından bilinerek kullanılmalı
**Tarih:** 2026-12-26

## Bağlam
Türkçe yerel TTS için hızlı, çevrimdışı ve kurulumu kullanıcı alanında
yapılabilen bir sağlayıcı gerekir. Kurulu eski `piper` 1.2 ikilisi
`tr_TR-dfki-medium` modeliyle çalışmadı (`Phonemes must be one codepoint`).

## Karar
- `piper1-gpl` Python paketi (`piper_tts` 1.9.2 wheel) ve
  `tr_TR-dfki-medium.onnx` ses modeli kullanıcı alanına geçici bir indirme
  dizininden alınıp `$HOME/.local/share/usak/` altına açılarak kuruldu.
- USAK bu bileşenleri **bağlamaz, yeniden dağıtmaz veya depoya koymaz**;
  daemon yalnızca kullanıcının ortamındaki `python3 -m piper_tts` komutunu
  ayrı süreç olarak çalıştırır. Model yolu `USAK_PIPER_MODEL`, Python
  bağımlılık dizini `USAK_PIPER_PYTHONPATH`, yorumlayıcı `USAK_PIPER_PYTHON`
  ile değiştirilebilir.
- Bağımlılıklar (kullanıcı alanı): `onnxruntime 1.32.0 cp314`,
  `numpy 2.5.5`, `pathvalidate 3.3.1`, `piper_tts 1.9.2` (wheel içeriği).
  Sistem paketi kurulmadı, `sudo` kullanılmadı.

## Lisans sınırları (açıkça raporlanır)
- `piper-tts` / `piper1-gpl`: **GPL-3.0-or-later**. Ayrı süreçte çağrıldığı
  için USAK koduyla statik bağlantı oluşmaz; ancak ürün dağıtımında bu
  bileşenin dağıtımı/lisans yükümlülükleri ayrıca değerlendirilmelidir.
- `tr_TR-dfki-medium` ses modeli: **CC BY-NC-SA 4.0** — ticari kullanım için
  uygun değildir; türev/dağıtımda atıf ve aynı lisans koşulları geçerlidir.
- Bu nedenle mevcut TTS yapılandırması ticari ürün dağıtımına hazır değildir.
  Alternatif sağlayıcılar `TtsProvider` arkasından eklenebilir; sağlayıcı
  değiştirmek protokolü etkilemez.

## Sonuçlar
- Yerel, çevrimdışı Türkçe TTS çalışır; tek cümle sentezi ~0,62 sn (3,42 sn
  ses), Python süreci tepe RSS ~228 MiB ölçüldü.
- Kullanıcı alanı kurulumu otomatik indirici değildir; başka makinede bu
  dosyalar yoksa TTS "çalışma zamanı bulunamadı" hatası verir ve UI bunu
  dürüstçe gösterir.
