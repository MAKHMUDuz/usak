# ADR 0001 — Modüler Rust workspace ve süreç sınırları

**Durum:** Kabul edildi (PHASE 1)
**Tarih:** 2026-12-26

## Bağlam
JARVIS uzun ömürlü, çoklu ajan adaptörü, ses motoru, terminal, kalıcılık ve
eklenti eklenebilecek native bir masaüstü ürünüdür. Tek crate/tek süreç
yaklaşımı iş mantığını UI ve G/Ç ile iç içe geçirir; bir ajan/ses çökmesi
bütün uygulamayı etkiler.

## Karar
- Cargo workspace: `apps/jarvisd`, `apps/jarvis-desktop` ve bağımsız
  `crates/jarvis-{domain,config,logging,ipc}`.
- `jarvis-domain` saf veri/sözleşme tipleridir; G/Ç, Qt, IPC bilmez.
- `jarvisd` masaüstünden bağımsız süreçtir; pencere kapanınca yaşar.
- `jarvis-desktop` Qt/QML sürecidir; QML yalnızca sunum, iş mantığı Rust.
- Gelecek modüller kendi crate'lerine/süreçlerine ayrılır; PHASE 1'de
  kullanılmayan crate'ler için boş placeholder açılmadı.

## Sonuçlar
- Bağımsız derleme/test ve net sorumluluk sınırları.
- Biraz daha fazla crate/bağımlılık yönetimi (kabul edilebilir).
- `jarvis-domain` tipleri PHASE 2'de adaptörler tarafından tüketilecek.
