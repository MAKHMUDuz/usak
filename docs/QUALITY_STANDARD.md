# USAK — JQS 1000 Kalite Değerlendirmesi (PHASE 1 geçici)

**Tarih:** 2026-12-26

> **Güncelleme notu (2026-12-26):** Bu belge PHASE 1 kapsamı için alınmış
> tarihsel bir anlık görüntüdür; puanlar PHASE 2+3 öncesidir ve güncel
> değildir. Güncel durum/eksikler için `docs/PHASE2_3_REPORT.md` ve
> `docs/PROJECT_STATE.md` esas alınır. Yeni bir JQS puanlaması yapılmamıştır.

**Uyarı:** Bu puanlama ürünün tamamı için değil, **PHASE 1'de uygulanan
kapsam** için kanıtlanmış olgunluktur. Ses ve ajan özellikleri henüz
geliştirilmediği için ilgili alanlar 0'dır; bu bir başarısızlık değil, kapsam
dürüstlüğüdür. Ürün Release Gate'e hazır değildir.

Yöntem: Her alan 0–5 olgunluk seviyesi × alan puanı / 5. Yalnızca test,
ölçüm veya gerçek çalışma zamanı kanıtı olan davranışlar puanlanmıştır.

| Alan | Puan | Seviye (0–5) | Kazanılan | Kanıt / eksik |
|---|---:|---:|---:|---|
| Functional correctness | 150 | 3 | 90 | PHASE 1 akışı (daemon+IPC+UI) uçtan uca çalışıyor ve testli; Sohbet/Ajanlar/Ayarlar işlevleri henüz yok |
| Voice quality | 150 | 0 | 0 | STT/TTS/VAD yok; ölçüm yok |
| Agent compatibility | 150 | 0 | 0 | Adaptör yok; OpenCode/Codex CLI'ları yalnızca envanterde |
| Reliability | 120 | 2 | 48 | Temiz kapanış, stale socket, ikinci örnek reddi, eşzamanlı istemciler, bozuk istek sonrası canlılık, yeniden bağlanma testli; 8 saat soak ve fault injection derinliği yok |
| Security | 120 | 3 | 72 | 0700/0600, sahiplik/symlink/non-socket reddi, bounded çerçeve/bağlantı/timeout, ağ portu yok, secret loglama yok; `SO_PEERCRED`, policy engine, audit, secret store yok |
| Performance | 100 | 3 | 60 | Ölçülen boşta RSS ≈219 MiB < 250 MB; 15 sn idle CPU %0,067 < %1; başlangıç 163–287 ms < 2 sn; ses gecikmeleri, 8 saat, release profili yok |
| Native KDE UX | 70 | 3 | 42 | Gerçek Kirigami Wayland penceresi, sol navigasyon, anlamlı durum kartı, tema renkleri, metinle durum (renk tek başına değil); ekran okuyucu/klavye odak testi ve diğer sayfaların gerçek işlevi yok |
| Extensibility | 60 | 2 | 24 | Workspace ve crate sınırları, domain sözleşmesi, adaptör eklemeye uygun IPC; plugin API, MCP, çoklu adaptör yok |
| Observability and maintenance | 50 | 2 | 20 | `tracing` logları, hata türleri, dokümantasyon, testler; metrik/telemetry, yapılandırılmış audit, CI yapılandırması yok |
| Language and accessibility | 30 | 2 | 12 | Türkçe arayüz, açık hata metinleri, kontrast tema renkleriyle sağlanıyor; ekran okuyucu testi, klavye gezinme testi, çoklu dil altyapısı yok |
| **Toplam** | **1000** | — | **368** | PHASE 1 için geçici ve kanıta dayalı |

## Doğrulanmayan (NOT VERIFIED)

- WCAG kontrast oranlarının ölçüm aracıyla ölçümü (yalnızca KDE tema renkleri
  kullanıldı; sayısal oran ölçülmedi).
- Ekran okuyucu (Orca) ile erişilebilirlik testi.
- Klavye-only tam gezinme testi.
- 8 saat kesintisiz kullanım.
- Release profili performansı.
- Ses/ajan kalitesi (özellik yok).

## Release Gate

**Geçilmedi / uygulanamaz:** PHASE 1 kapsamında kritik güvenlik veya veri
kaybı açığı yoktur; ancak ürün tamamlanmadığı için tam ürün Release Gate'i
değerlendirmesi yapılmamıştır. Mock testler gerçek ajan testi olarak
sayılmamıştır.
