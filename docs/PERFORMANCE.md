# USAK — Performans Ölçümleri (PHASE 1 baseline + PHASE 2/3 gerçek ölçümler)

**Ölçüm tarihi:** 2026-12-26
**Ortam:** Arch Linux, KDE Plasma 6.8.4 Wayland, AMD Ryzen 7 7735HS (16 iş
parçacığı), 30 GiB RAM, NVIDIA RTX 4060 8 GB (Vulkan whisper-server).
**Profil:** `dev` (debug) binary'ler; release profili ölçülmedi. Süreler
duvar saati (`time.time()` / `date` tabanlı) ve gerçek E2E olay zaman
damgalarıdır; tek örneklemdir, p50/p95 değildir.

## 1. PHASE 1 baseline (Wayland, gerçek pencere)

| Metrik | Değer |
|---|---:|
| Desktop RSS / VmHWM (Wayland, boşta) | 217.848 kB ≈ **212,7 MiB** |
| Daemon RSS (boşta, PHASE 1) | 6.484 kB ≈ **6,3 MiB** |
| Toplam boşta RSS | ≈ **219 MiB** (hedef ≤ 250 MB) |
| Desktop boşta CPU (15 sn ort.) | **%0,067** |
| Daemon boşta CPU (15 sn ort.) | **%0,000** |
| Başlangıç (süreç → `ui.ready`) | **163–287 ms** (temiz çalıştırma 163 ms) |

## 2. PHASE 2/3 bellek ve başlangıç gözlemleri

| Bileşen | Ölçüm | Koşul / yöntem |
|---|---:|---|
| `usakd` RSS | 19.032 kB ≈ **18,6 MiB** | debug binary, kayıtlı oturum DB'den yüklenmiş, whisper-server kapalı; `/proc/<pid>/status` |
| `usak-desktop` RSS (offscreen, software Qt Quick) | 93.296 kB ≈ **91,1 MiB** | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software`, 5 sn sonra; `/proc/<pid>/status` |
| `usak-desktop` RSS (Wayland, yeni UI) | **Yeniden ölçülmedi** | PHASE 1 Wayland baseline 212,7 MiB; yeni sayfaların Wayland RSS'i ölçülmedi |
| whisper-server (Vulkan, `ggml-large-v3-q5_0`) | RSS **160.044 kB ≈ 156,3 MiB**, GPU **1605 MiB** | model yüklü tek transkripsiyon sonrası `/proc` ve `nvidia-smi --query-compute-apps` |
| Piper TTS Python süreci (tek cümle) | tepe RSS **233.592 kB ≈ 228,1 MiB** | `resource.getrusage(RUSAGE_CHILDREN).ru_maxrss` |
| Debug binary boyutları | `usakd` 126.644.528 bayt ≈ 120,8 MiB; `usak-desktop` 111.466.840 bayt ≈ 106,3 MiB | `ls -l`; sembol/debug bilgisi dahil, release değil |
| Offscreen `ui.ready` gecikmesi | ~150 ms (log zaman damgası 50.604 → 50.754) | tek gözlem, soğuk başlatma değil |

Not: Offscreen software Qt Quick RSS'i Wayland GPU compositing ile
karşılaştırılabilir değildir; iki değer de kendi koşuluyla raporlanmıştır.

## 3. PHASE 2 — OpenCode ACP gecikmeleri (gerçek süreç, debug)

| İşlem | Ölçüm | Koşul |
|---|---:|---|
| `agent.status` (ilk keşif) | **0,782 sn** | `opencode --version` + auth durumu; her çağrıda tazelenir |
| `session.create` (spawn + initialize + `session/new`) | **2,814 sn** | ilk oturum, gerçek `opencode acp` |
| `chat.send` ack (istek kuyruğa alınınca) | **0,001 sn** | non-blocking; ajan arka planda |
| Metin turu 1 tamamlanma | **1,95 sn** | "Tek cümleyle kendini tanıt" (5 delta) |
| Metin turu 2 tamamlanma | **3,058 sn** | aynı oturum, "2+2 kaç?" → `4` |
| `session.resume` sonrası tur | **1,034 sn** | "Sadece 'tamam' yaz." |
| Yeniden başlatma sonrası `session.resume` | **2,816 sn** | yeni daemon süreci, aynı SQLite, yeni `opencode acp` |
| İkinci eşzamanlı `chat.send` reddi | anında `conflict` | ağ/ajan beklemesi yok |

Not: `session.create`/`resume` süreleri OpenCode model yapılandırmasının
hazırlanmasını içerir; model çıkarım süresi tur tamamlanma süresine dahildir
ve sağlayıcı yüküne göre değişir. Bu değerler tek örneklemdir, SLO değildir.

## 4. PHASE 3 — Ses hattı gecikmeleri ve bellek (gerçek ölçüm)

| Aşama | Ölçüm | Koşul |
|---|---:|---|
| whisper-server hazır olma (soğuk başlatma) | **512 ms** | `whisper-server --model ... -l tr -t 4`, 127.0.0.1 |
| STT transkripsiyon (4,23 sn WAV) | **407 ms** | Vulkan aktif; RTF ≈ 0,10 |
| Sesli tur 1: `voice.listen.stop` → `TranscriptFinal` | **0,333 sn** | 4,3 sn enjekte WAV, 16 kHz mono; kısmi çıkarım da yapılmış olabilir |
| Sesli tur 2 aynı oturum: stop → `TranscriptFinal` | **0,338 sn** | aynı koşul |
| Varsayılan mikrofon: stop → nihai transkript | **0,628 sn** | 1,8 sn kayıt, ortam konuşması; sunucu sıcak |
| Ajan yanıtı (sesli tur 1) | **2,958 sn** | otomatik gönderilen transkript sonrası |
| Ajan yanıtı (sesli tur 2) | **1,962 sn** | aynı oturum |
| Tek cümle Piper sentezi (3,42 sn ses) | **0,618 sn** | Python süreci başlatma + model yükleme + sentez; RTF ≈ 0,18 |
| İlk cümlenin oynatma tamamlanması (ajan bitiminden sonra) | **+3,963 sn** (tur 1), **+4,016 sn** (tur 2) | sentez + ~3,4 sn oynatma; ilk ses başlama anı ayrı ölçülmedi |
| 3 cümlelik yanıtın tüm seslendirmesi (ajan bitiminden sonra `idle`) | **+16,465 sn** (tur 1), **+16,048 sn** (tur 2) | her cümle ayrı Piper süreci + `pw-play`; ses cihazı geçici loopback |
| `voice.audio.stop` ack | **0,16 ms** | UDS round-trip |
| Barge-in `interrupted` olayı | aynı ms | ack sonrası ilk olay |
| Kuyruk/ses bellek payı | TTS kuyruğu 64 iş, kayıt tamponu ≤ 60 sn × 16 kHz × 2 bayt ≈ 1,92 MB | sabit sınırlar |

Yorum:
- STT hattı hızlıdır (Vulkan); en pahalı adım TTS'tir: her cümle yeni Python
  süreciyle sentezlendiğinden yanıt başına toplam ses süresi ~16 sn'ye
  ulaşmıştır. Bu, gerçek kullanıcı deneyiminde fark edilir bir gecikmedir;
  kalıcı Piper süreci/streaming gelecekteki optimizasyon adayıdır.
- İlk sesli yanıt (2,96 sn ajan + ~4 sn ilk cümle) toplamında ~7 sn
  mertebesindedir; tek örneklemdir.
- whisper-server modeli GPU'da ~1,6 GiB VRAM ve süreçte ~156 MiB RSS tutar;
  daemon kapanınca kapatılır. Piper süreci iş bitince sonlanır.

## 5. Ölçülmeyen / doğrulanmamış alanlar

- Release profili performansı, p50/p95 dağılımları, çoklu eşzamanlı oturum
  yükü altında CPU/RSS/gecikme.
- 8 saat soak, bellek sızıntısı profili, düşük RAM/CPU'lu makinede çalışma.
- Yeni arayüzün Wayland'daki RSS/CPU değerleri (offscreen ölçümü yukarıda).
- Uzun ajan yanıtlarında TTS kuyruğu dolduğunda düşen cümle oranı.
- Fiziksel hoparlör/mikrofon geri besleme (AEC yok) ölçümü.

## 6. Optimizasyon politikası

Ölçüm olmadan iyileştirme iddiası yoktur. Bilinen darboğaz TTS'in cümle
başına süreç başlatmasıdır; ileride kalıcı süreç veya akışlı sentez
eklenirse aynı ölçüm yöntemiyle önce/sonra raporlanmalıdır.
