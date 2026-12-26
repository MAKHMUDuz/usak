# USAK — OpenCode ACP Entegrasyonu (PHASE 2)

**Tarih:** 2026-12-26
**Kapsam:** `usak-agent-api`, `adapters/opencode`, `usak-persistence`,
`usak-ipc` ajan yüzeyi, `usakd` oturum/sohbet/izin yöneticisi ve masaüstü
köprüsü. Kararlar: ADR 0006.

## 1. Doğrulanan ortam

| Öğe | Değer | Kaynak |
|---|---|---|
| OpenCode | `/usr/bin/opencode`, `opencode v2.6.7` | `opencode --version` |
| Kimlik doğrulama | `OpenCode Personal stored` (kullanıcı alanı) | `opencode auth list` |
| ACP komutu | `opencode acp` (stdin/stdout JSON-RPC, stderr log) | adaptör süreci |
| Protokol | ACP **v1** (schema 1.26.1), SDK `agent-client-protocol 5.10.0` | Cargo.lock, SDK kaynağı |
| SDK lisansı | Apache-2.0 | crates.io / SDK deposu |

`agent-client-protocol` 5.10.0 `process` feature'ı ile gelir; kendi
JSON-RPC/taşıma katmanımız yoktur. `Client.v1()` istemci tarafını,
`AcpAgent` alt süreci yönetir. Alt süreç `opencode acp` ile shell'siz başlatılır.

## 2. Crate ve akış

```
usak-desktop (WorkspaceBridge: QML ↔ IPC, ayrı olay bağlantısı)
      │ Unix socket, JSON Lines v1
      ▼
usakd (DaemonState)
  ├─ usak-ipc        istek/yanıt + events.subscribe ServerEvent akışı
  ├─ usak-persistence SQLite (oturum, konuşma, mesaj)
  ├─ usak-agent-api  AgentAdapter / AgentConnection / AgentEventSink / PermissionGateway
  └─ usak-adapter-opencode (OpenCodeAdapter) ── agent-client-protocol 5.10.0 ── opencode acp
```

`usak-agent-api` sözleşmesi (`crates/usak-agent-api/src/lib.rs`):

- `AgentAdapter::describe()` → ikili yolu, sürüm, kimlik doğrulama durumu,
  yönlendirme; `connect(events, permissions)` → `Arc<dyn AgentConnection>`.
- `AgentConnection`: `capabilities`, `state`, `raw_capabilities_json`,
  `create_session(cwd)`, `resume_session(id, cwd)`, `send_prompt(id, text)`,
  `cancel(id)`, `close_session(id)`, `shutdown()`.
- `AgentEventSink::emit(AgentEventEnvelope)` ve `connection_state_changed`.
- Normalize güncellemeler: `MessageDelta`, `ThoughtDelta`, `ToolCall`,
  `ToolUpdate`, `Plan`, `ModeUpdate`, `ConfigOptions`, `SessionInfo`, `Usage`,
  `Notice`. Araç olayları mesaj delta'sından ayrıdır.
- `UnsupportedCapability` sessiz başarı değildir; `AuthRequired` → IPC
  `unavailable` + `guidance: "opencode auth login"`.
- `load_session` ayrı bir trait metodu olarak yoktur; `resume_session`
  `session/resume` kullanır. Yetenek yanıtındaki `session_load` bayrağı
  olduğu gibi raporlanır; arayüz bunu "Oturum yükleme" olarak gösterir.

Adaptör modülleri (`adapters/opencode/src/`):

| Modül | Sorumluluk |
|---|---|
| `discovery.rs` | `USAK_OPENCODE_PATH` veya `PATH` üzerinden ikili keşfi, sürüm, auth durumu |
| `config.rs` | mutlak çalışma klasörü doğrulaması (`canonicalize`, dizin olmalı) |
| `process.rs` | `AcpAgentConfig` + `opencode acp`; stderr satırı debug log (600 karakter kırpma) |
| `connection.rs` | `Client.v1()` bağlantısı, initialize, oturum komutları, prompt/cancel, izin handler'ı, bağlantı durumu |
| `capabilities.rs` | ACP yeteneklerinin `usak_domain::AgentCapabilities`'e eşlenmesi |
| `events.rs` | `session/update` bildirimlerinin normalize olaylara çevrilmesi; delta/final tekilleştirme |
| `adapter.rs` | `AgentAdapter` uygulaması; `describe()` ve `connect()` |
| `error.rs` | ACP/taşıma hatalarının `AgentApiError`'a eşlenmesi |

### Gerçek OpenCode yetenek yanıtı (initialize)

Araçla gözlenen yanıt:

- `loadSession: true`
- `mcpCapabilities: { http: true, sse: false }`
- `promptCapabilities: { embeddedContext: true, image: true }`
- `sessionCapabilities: { additionalDirectories, close, delete, fork, list, resume }`
- `_meta.steering.supported = true`
- `agentInfo: { name: "OpenCode", version: "2.6.7" }`

`session/new` yanıtındaki `configOptions` modele ait gerçek seçenekleri taşır
(ör. `model = opencode-go/deepseek-v4.1-flash`, `effort = default`,
`mode = build`) ve `SessionSummary.model_state` içinde arayüze aktarılır.
Model seçimi bu sürümde değiştirilemez; yalnızca raporlanır.

## 3. Oturum ve sohbet yaşam döngüsü

1. `session.create { working_directory }`: daemon yolu mutlaklaştırır/doğrular,
   gerekirse ACP bağlantısını kurar (`opencode acp` + initialize), `session/new`
   çağırır. Yerel `local_session_id = UUID`, uzak `remote_session_id`
   (`ses_...`), yetenekler ve çalışma klasörü SQLite'a yazılır; bir
   `conversations` satırı oluşturulur.
2. `session.list`: bellekteki oturumlar + disktekiler. Diskten gelen ve bu
   süreçte yüklenmemiş oturumlar `state = "needs_resume"` olarak döner;
   `closed` korunur. `agent` alanı tazelenmiş keşif/bağlantı durumunu taşır.
3. `chat.send { conversation_id, text }`:
   - metin doğrulanır (boş değil, ≤ 16.000 karakter; IPC payload sınırı ayrıca
     uygulanır);
   - konuşma → yerel oturum eşlemesi `conversation_index` üzerinden bulunur;
   - oturum bellekte değilse `conflict` ("önce Sürdür") döner;
   - aynı oturumda `active_turn` varsa `conflict` döner (tek aktif tur);
   - kullanıcı mesajı ve boş `agent` mesajı SQLite'a yazılır; `MessageAdded`
     olayları yayınlanır; oturum `busy` olur;
   - `session/prompt` arka plan görevinde çalışır, `chat.send` hemen `ack`
     (turn_id, mesaj kimlikleri) döner.
4. `session/update` akışı: metin parçaları `AgentDelta` olayına ve mesaj
   metnine eklenir; aynı anda `SpeechFilter`'a beslenir (ses cümle kuyruğu).
   Araç çağrıları `ToolCall` / `ToolUpdate` olaylarıdır. Düşünce parçaları
   (`agent_thought_chunk`) UI'ya mesaj olarak yazılmaz.
5. Tur bitişi: `stop_reason` ile `AgentMessageCompleted` yayınlanır; mesaj
   `complete = 1`; oturum `ready` olur. `cancelled` yanıtı boş/yarım metinle
   tamamlanır; hata halinde `TurnFailed` yayınlanır.
6. `chat.cancel { conversation_id }`: bekleyen izin istekleri iptal edilir,
   `session/cancel` gönderilir; tur `AgentMessageCompleted { stop_reason:
   "cancelled" }` veya `TurnFailed` ile sonlanır.
7. `session.close`: ACP `session/close` (destekleniyorsa) + yerel durum
   `closed`; olay `SessionUpdated`.
8. `session.resume`: `session/resume` + yeni ACP oturumu; ardından oturum
   bellekte `ready` olur. Geçmiş **yerel SQLite'tan** `conversation.history`
   ile gelir; `session/load` çağrılmadığı için OpenCode geçmişi yeniden
   oynatmaz.
9. `conversation.history { conversation_id }`: son 400 mesaj (oluşturulma
   sırasına göre) döner.

Delta ve final tekilleştirmesi: `usak-adapter-opencode/src/events.rs` final
metin snapshot'ını ayrı bir olay olarak taşır; daemon delta'ların üzerine
final metni yazmaz/eklemez (`complete_agent_message` yalnızca bayrağı
kapatır, mesaj boşsa final metni kullanır). TTS yalnızca `SpeechFilter`'ın
delta akışından ürettiği cümleleri kullanır; final snapshot'tan ikinci kez
seslendirme yapılmaz.

## 4. Hata eşlemesi ve dürüst durumlar

| Durum | Davranış |
|---|---|
| OpenCode ikilisi yok | `agent.available = false`; `session.create` → `unavailable` + kurulum yönlendirmesi |
| Kimlik doğrulama yok | `auth_required`; hata `unavailable` + `guidance: "opencode auth login"`; `TurnFailed.auth_guidance` |
| Çalışma klasörü göreli/yok/dizin değil | `session.create` → `invalid_request`; arayüzde hata bandı |
| bağlantı çökmüş/kapanmış | `agent.status` gerçek durumu gösterir; sonraki istek yeniden bağlanmayı dener; oturum bellekte yoksa `conflict` / Sürdür gerekir |
| desteklenmeyen yetenek | `UnsupportedCapability` sessizce yutulmaz |
| aktif tur varken ikinci mesaj | `conflict`; ilk yanıt etkilenmez |
| bilinmeyen izin `request_id` / seçenek | `not_found` / `invalid_request` |
| izin yanıtı 300 sn gelmez | `Cancelled` (ret) olarak ajana bildirilir |

## 5. Kalıcılık

`crates/usak-persistence` (`rusqlite 0.32`, `bundled`):

- `agent_sessions(local_session_id PK, agent_id, agent_type, remote_session_id,
  working_directory, protocol_version, capabilities_json, created_at,
  updated_at, last_known_state)`
- `conversations(id PK, session_id FK, title, created_at, updated_at)`
- `messages(id PK, conversation_id FK, session_id FK, role CHECK IN
  ('user','agent'), text, complete, turn_id, created_at, updated_at)` +
  `idx_messages_conversation(conversation_id, created_at)`
- `PRAGMA user_version = 1`, `journal_mode = WAL`, `foreign_keys = ON`,
  `busy_timeout = 5000`. Şema migration'ı transaction içindedir.
- Kullanıcı mesajı tek transaction'da eklenir ve konuşma `updated_at` güncellenir.
- Başlık OpenCode `session_info_update` başlık bildirimi geldiğinde bellekte
  güncellenir; kalıcı başlık kolonu bu sürümde ayrıca yazılmaz (yeniden
  başlatmada başlık `null` görünebilir; geçmiş mesajlar kaybolmaz).

## 6. Gerçek OpenCode doğrulama sonuçları

Ayrıntılı komutlar `docs/TESTING.md` §4, ölçümler `docs/PERFORMANCE.md`.
Özet:

- `cargo test --workspace`: `usak-adapter-opencode` birim 8 test + gerçek
  OpenCode entegrasyon testleri 2 test geçti (initialize, `session/new`,
  prompt streaming, ikinci prompt reddi, cancel, shutdown).
- Python ile canlı daemon üzerinden gerçek akış: `session.create` (~2,8 sn),
  iki ayrı metin turu, eşzamanlı ikinci `chat.send` → `conflict`,
  `chat.cancel` → `cancelled`, aynı oturumda sonraki tur, `session.close`,
  `session.resume`, tekrar tur, daemon yeniden başlatma sonrası
  `needs_resume` → `session.resume` → geçmişin SQLite'tan gelmesi.
- Gerçek araç olayları: `write` ve `read` çağrıları `ToolCall`/`ToolUpdate`
  olarak ayrı olaylarda gözlendi (test dosyası yalnızca geçici çalışma
  klasöründe oluşturuldu).
- **Gerçek izin istemi gözlenmedi:** OpenCode bu ortamda `write` aracını izin
  sormadan çalıştırdı; `PermissionRequested` üretilmedi. İzin kapısı kodu ve
  UI kartı hazırdır; `permission.respond` bilinmeyen istek için `not_found`
  testi ve sözleşme testleri vardır, ancak gerçek bir izin diyaloğu uçtan uca
  test edilmedi. Testlerde otomatik onay kullanılmadı.
- Oturum `load` (replay) yolu kullanılmadı; yeniden bağlanma/yeniden başlatma
  sonrası geçmiş yerel veritabanından yüklendi.
