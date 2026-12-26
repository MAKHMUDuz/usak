# ADR 0002 — Yerel IPC: Unix domain socket + sürümlenmiş JSON Lines

**Durum:** Kabul edildi (PHASE 1)
**Tarih:** 2026-12-26

## Bağlam
Masaüstü ile daemon arasında yerel, güvenli ve gelecekte olay akışına
genişleyebilecek bir kanal gerekir. Ağ portu açmak yerel bir masaüstü
uygulaması için gereksiz saldırı yüzeyi oluşturur.

## Karar
- Taşıma: kullanıcıya özel Unix domain socket
  (`$XDG_RUNTIME_DIR/usak/usakd.sock`, `0700` dizin, `0600` socket).
- Kodlama: JSON Lines, her çerçeve en fazla 64 KiB (PHASE 2'de ajan yanıtları
  ve olaylar için 256 KiB'e yükseltildi; bkz. ADR 0006).
- Protokol sürümü `version` alanındadır; desteklenmeyen sürüm tipli
  `unsupported_version` hatası alır.
- İstek/yanıt eşleşmesi `request_id` ile yapılır; istemci kimlik ve sürüm
  uyuşmazlığını reddeder.
- Çerçeve okuma `fill_buf` tabanlı sınırlıdır; eşzamanlı bağlantılar 64 ile
  sınırlıdır, timeout'lar vardır.
- Sync istemci UI dışı iş parçacığında kullanılır; daemon tarafı Tokio async.
- PHASE 2/3'te protokol v1 genişletildi: ajan/oturum/sohbet/izin/ses istekleri,
  ayrı bağlantıda `events.subscribe` olay akışı (`docs/PROTOCOLS.md`).

## Sonuçlar
- Kolay hata ayıklanabilir, insan okunabilir mesajlar; ağ portu yok.
- JSON Lines yerine ikili protokol daha verimli olabilir; PHASE 1 yükü çok
  küçük olduğu için basitlik ve denetlenebilirlik seçildi. Gelecekte büyük ses
  verisi için ayrı taşıma değerlendirilebilir.
- Yetki doğrulaması şimdilik dosya izinlerine dayanır; `SO_PEERCRED` PHASE 8
  güvenlik işi olarak açık kalmıştır.
