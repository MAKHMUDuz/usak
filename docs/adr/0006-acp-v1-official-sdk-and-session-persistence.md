# ADR 0006 — OpenCode ACP v1, resmî SDK ve kalıcı oturumlar

**Durum:** Kabul edildi (PHASE 2)
**Tarih:** 2026-12-26

## Bağlam
USAK'ın ilk ajanı OpenCode (`opencode acp`). Kendi JSON-RPC taşıma katmanımızı
yazmak protokol/hata/yeniden bağlanma yükünü ve uyumsuzluk riskini artırır.
Oturumların daemon yeniden başlasa bile kaybolmaması, ancak "diskte var" ile
"bu süreçte yüklü" durumlarının karıştırılmaması gerekir.

## Karar
- Taşıma için resmî Rust SDK'sı `agent-client-protocol = "5.10.0"` (Apache-2.0,
  ACP schema 1.26.1) `process` feature'ı ile kullanılır; `Client.v1()` sabit
  ACP v1 sözleşmesidir. Ayrıntı: `docs/OPENCODE_INTEGRATION.md`.
- Alt süreç yalnızca `opencode acp` argümanıyla, shell kullanılmadan başlatılır;
  stdin/stdout ACP'ye aittir, stderr satırları 600 karakterle kısaltılıp
  `debug` seviyesinde loglanır. stdin/stdout asla loglanmaz.
- `usak-agent-api` adaptör sözleşmesini tanımlar; OpenCode adaptörü
  `adapters/opencode` altındadır. Desteklenmeyen yetenek sessizce başarı
  dönmez, `UnsupportedCapability` üretir.
- Oturum kimliği `local_session_id` (USAK UUID) ile `remote_session_id`
  (OpenCode `ses_...`) ayrı tutulur; eşleme SQLite'ta kalıcıdır.
- SQLite `rusqlite 0.32` `bundled` ile kullanılır: WAL, foreign key,
  `busy_timeout=5000`, `PRAGMA user_version=1`. Tablolar: `agent_sessions`,
  `conversations`, `messages`. Kimlik bilgisi, token ve ham ses yazılmaz.
- Varsayılan veritabanı `$XDG_DATA_HOME/usak/usak.db` (yoksa
  `$HOME/.local/share/usak/usak.db`), `USAK_DB_PATH` mutlak yolla geçersiz
  kılınabilir. Veri dizini yoksa `0700` ile oluşturulur.
- `session/resume` kullanılır; `session/load` geçmişi yeniden oynatır ve çift
  TTS/gösterim riski taşıdığından bu sürümde çağrılmaz. Geçmiş yerel SQLite'tan
  yüklenir. Daemon yeniden başladığında diskteki oturumlar `needs_resume`
  durumuyla dürüstçe listelenir; yazma/sürdürme öncesi açık `resume` gerekir.
- Delta'lar (`AgentDelta`) mesaj metnine eklenir; nihai `AgentMessageCompleted`
  metin snapshot'ı mesajı değiştirir ve tamamlar. Aynı metin iki kez eklenmez.
- IPC protokolü v1 genişletildi; çerçeve sınırı 64 KiB'den **256 KiB**'e
  yükseltildi. Olaylar ayrı bir Unix bağlantısında `events.subscribe` ack'i
  sonrası `ServerEvent` JSON çerçeveleri olarak akar; yayın kanalı 1024
  kapasiteli `broadcast`'tir. Yavaş abone geride kalırsa eski olaylar atlanır
  (bellek sınırsız büyümez); bu sürümde atlama sonrası otomatik tam yenileme
  yoktur, istemci `refresh()` ile eşitleyebilir.
- Bir oturumda aynı anda tek aktif prompt vardır: daemon `active_turn`
  guard'ı ikinci `chat.send`'i `conflict` ile reddeder; `chat.cancel`
  `session/cancel` gönderir.
- İzin istekleri UI'ya `PermissionRequested` olarak gider; yanıt
  `permission.respond` ile gelir. Seçenek kimliği doğrulanır; 300 sn içinde
  yanıt gelmezse `Cancelled` (izin verilmez). Testlerde otomatik onay yoktur.

## Sonuçlar
- Protokol ayrıntıları SDK'ya bırakıldı; sürüm yükseltmeleri tek crate'te
  toplanır. Buna karşılık SDK davranışı (ör. handler'ların dispatch döngüsünü
  bloklaması) sürüm yükseltmelerinde test edilmelidir.
- Diskten gelen oturumları "hazır" göstermemek kullanıcıyı yanıltmaz; tek
  tıkla `resume` gerekir.
- 256 KiB çerçeve sınırı büyük yanıt/araç özetlerini taşır; ses verisi IPC
  üzerinden geçmez, bu nedenle daha büyük sınıra ihtiyaç beklenmez.
