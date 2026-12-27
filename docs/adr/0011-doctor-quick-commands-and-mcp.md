# ADR 0011 — `usakd doctor`, deterministik hızlı ses komutları ve `usak-mcp`

**Durum:** Kabul edildi ve uygulandı
**Tarih:** 2026-12-27

## Bağlam
Freefall projesi incelendi (MIT lisanslı, Python + SwiftUI, ses + ekran ajanı).
Forklamadan, yalnızca desen olarak USAK'a Rust/Qt yapısına uygun ilk P0
dilimi eklendi:
- kurulum/ortam teşhisi (`doctor`),
- model çağırmadan çalışan deterministik hızlı ses komutları,
- dış ajanların USAK'ı kullanabilmesi için yerel stdio MCP sunucusu.

Freefall kaynak kodu kopyalanmadı; yalnızca ürün/mimari desenlerinden
yararlanıldı.

## Karar

### 1. `usakd doctor [--json]`
- `apps/usakd/src/doctor.rs` ortam kontrollerini çalıştırır: yapılandırma
  yolları, daemon sağlığı, görüntü sunucusu, masaüstü oturumu, OpenCode
  ikilisi/kimlik doğrulaması, Whisper STT, Piper TTS + Python, PipeWire
  araçları ve karakter klasörü.
- Her kontrol `ok | warn | fail` ve düz Türkçe `hint` döndürür. Çıkış kodu
  yalnızca `fail` varsa 1'dir; daemon kapalı olmak veya KDE dışı masaüstü
  uyarıdır.
- `--json` makine okunur rapor verir. Doctor hiçbir dosya/servis değiştirmez.
- Karakter klasörü keşfi `crates/usak-config::discover_characters_dir()`
  altına taşındı; hem desktop (`WorkspaceBridge`) hem doctor aynı sırayı kullanır.

### 2. Hızlı sesli komutlar
- Safeword'lar (`dur`, `iptal`, `stop`, `sus`...) ajanı ve sesi durdurmaya
  devam eder.
- Yeni `QuickCommand` eşleşmeleri tam ifade (noktalama/büyük-küçük harf
  toleranslı, `ı→i` normalizasyonlu) çalışır ve ajana gönderilmez:
  - `StopAudio`: `sesi durdur`, `sesi kes`, `sesi kapat`, `sesi sustur`,
    `sessize al` → TTS oynatmasını durdurur.
  - `DiscardTranscript`: `kaydi iptal`, `kaydi iptal et`, `kaydi sil`,
    `kaydi gönderme`, `bunu gönderme`, `gönderme`, `mikrofonu kapat` →
    transkripti ajana göndermeden atar.
- İşlem sonrası `TranscriptFinal` yayınlanır ve ses durumu `interrupted` +
  açıklayıcı detay olur; karakter hata durumuna düşmez. Ajan yanıt üretirken
  de kayıt başlatılabilir; hızlı komutlar böylece TTS/barge-in sırasında da
  STT'ye ulaşır (normal metin ise `submit_chat` tek-tur korumasına takılır).

### 3. `usak-mcp` stdio MCP sunucusu
- Yeni `apps/usak-mcp` ikilisi, mevcut `usak-ipc` istemcisiyle aynı
  kullanıcının `usakd` Unix socket'ine bağlanır; ağ portu açmaz, ek bağımlılık
  gerektirmez (elle JSON-RPC 2.0 newline-delimited stdio).
- `initialize` desteklenen protokolleri (`2025-06-18`, `2025-03-26`,
  `2024-11-05`) görüşür; `tools/list` ve `tools/call` sunar. Bildirimlere
  yanıt verilmez; araç hataları MCP `isError: true` içeriği olarak döner.
- Araçlar: `usak_status`, `usak_list_sessions`, `usak_resume_session`,
  `usak_get_history` (limit 1–100), `usak_send_message`,
  `usak_toggle_listen`, `usak_cancel`, `usak_stop_audio`.
- `conversation_id` verilmezse etkin `ready`/`busy` oturum seçilir;
  `needs_resume` ise `session.resume` ile sürdürülür. Ajanın izin kapısı ve
  masaüstü onay akışı değişmez.
- stdout yalnızca MCP protokolüne ayrılmıştır; tanılama stderr'e gider.

## Sonuçlar
- `cargo test --workspace`: 84 test, 0 başarısız; clippy/fmt temiz.
- Canlı doğrulama: `usakd doctor` 8 OK / 1 uyarı; `usak-mcp` stdio üzerinden
  `session.create → usak_status → usak_get_history → usak_send_message
  (gerçek OpenCode) → usak_stop_audio` başarılı.
- Hızlı ses komutları birim testleriyle doğrulandı; mikrofon E2E ayrıca
  test edilmedi.
