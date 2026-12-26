# JARVIS — Performans Baseline (PHASE 1)

**Ölçüm tarihi:** 2026-12-26
**Ortam:** Arch Linux, KDE Plasma 6.8.4 Wayland, Ryzen 7 7735HS, 30 GiB RAM,
RTX 4060 8 GB (PHASE 1'de GPU kullanılmıyor).
**Profil:** `dev` (debug) binary'ler (`target/debug/jarvisd`,
`target/debug/jarvis-desktop`); release profili ölçülmedi.
**Yöntem:** `/proc/<pid>/status` (`VmRSS`, `VmHWM`) ve `/proc/<pid>/stat`
(`utime+stime`, `SC_CLK_TCK=100`); 15 saniyelik boşta örneklem. Başlangıç
süresi: süreç başlatma anından `jarvis-desktop` günlüğündeki `ui.ready`
(QML `Component.onCompleted` → `DaemonBridge::ready()`) satırına kadar geçen
duvar saati süresi (5 ms çözünürlüklü bash döngüsü). Bu bir çekirdek/kullanıcı
profili değil, üst sınır niteliğinde bir gözlemdir; mikrobenchmark değildir.

## 1. Ölçülen değerler

| Metrik | Ölçüm | Hedef | Durum |
|---|---:|---:|---|
| Desktop RSS (boşta) | 217.848 kB ≈ **212,7 MiB** | — | Baseline |
| Daemon RSS (boşta) | 6.484 kB ≈ **6,3 MiB** | — | Baseline |
| Toplam RSS (UI + daemon) | ≈ **219,0 MiB** | ≤ 250 MB | **Karşılandı** |
| Desktop VmHWM | 217.848 kB (artış yok) | — | Stabil |
| Desktop idle CPU (15 sn ort.) | **%0,067** (tek çekirdek yüzdesi) | ≤ %1 | **Karşılandı** |
| Daemon idle CPU (15 sn ort.) | **%0,000** | ≤ %1 | **Karşılandı** |
| Başlangıç (süreç → `ui.ready`) | **163–287 ms** (temiz son çalıştırma 163 ms; ilk ölçüm 265 ms, ikinci 270 ms) | ≤ 2 sn | **Karşılandı** |
| Boşta denetim aralığı | 2 sn | — | 800 ms timeout |
| Socket / runtime izinleri | `0600` / `0700` | — | Doğrulandı |

Notlar:
- 5 saniyelik kısa bir ilk örnekte desktop CPU %1,2 görülmüştür (başlatma ve
  ilk probe ısınması); 15 saniyelik kararlı örnekte %0,067 ölçülmüştür.
  Raporlanan değer 15 sn örneğidir ve bu ayrım gizlenmemelidir.
- Debug binary boyutları: `jarvisd` 36,8 MB, `jarvis-desktop` 97,9 MB
  (sembol/debug bilgisi dahil; release boyutu değildir).
- İlk fazda AI modeli yüklenmediği için "model yüklenmemiş idle RAM"
  doğrudan bu 219 MiB toplamıdır.

## 2. Ölçülmeyen / doğrulanmamış alanlar

Aşağıdakiler PHASE 1'de özellik olarak bulunmadığından **ölçülmedi**; tahmini
değer raporlanmaz:

- İlk transkript gecikmesi, STT model RSS/VRAM'i
- TTS ilk ses gecikmesi (p50/p95), TTS model RSS/VRAM'i
- Toplam ilk ses gecikmesi (ajan + STT + TTS)
- Barge-in / yerel oynatma kesme gecikmesi (p95)
- 8 saat kesintisiz çalışma soak testi
- Release profili RSS/CPU/başlangıç
- Çoklu ajan/oturum yük altında bellek ve IPC throughput'u

## 3. Optimizasyon politikası

- Ölçüm olmadan optimizasyon iddiası yoktur.
- Ölçülen darboğazlar (ör. QML property güncelleme sıklığı) gerekirse
  PHASE 3/4'te gerçek ses latency ölçümleriyle birlikte ele alınacaktır.
