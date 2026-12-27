# USAK — IPC Protokolü v1 (PHASE 2+3 genişletilmiş yüzey)

**Durum:** Uygulandı ve test edildi (health + ajan/oturum/sohbet/izin/ses/olay).
**Taşıma:** Kullanıcıya özel Unix domain socket:
`$XDG_RUNTIME_DIR/usak/usakd.sock` (veya `USAK_SOCKET`).
**Kodlama:** UTF-8 JSON Lines — her mesaj tek JSON nesnesi + `\n`.
**Çerçeve sınırı:** `MAX_FRAME_BYTES = 262_144` bayt (256 KiB, satır sonu dahil).
**Protokol sürümü:** `PROTOCOL_VERSION = 1` (geriye uyumlu genişletme; `health.get`
şekli değişmedi).
**ACP protokolü ayrıdır:** OpenCode ile `agent-client-protocol 5.10.0` /
ACP v1 konuşur; bu belge yalnızca USAK istemci ↔ daemon arası yüzeydir.
Ayrıntı: `docs/OPENCODE_INTEGRATION.md`.

## 1. Kapsam ve kısıtlar

- Yalnızca yerel Unix socket; ağ portu/TCP yoktur.
- Socket `0600`, runtime dizini `0700`; başka kullanıcılar erişemez.
- İstemci bağlantı başına sıralı istek/yanıt gönderir; birden fazla bağlantı
  paralel açılabilir.
- En fazla 64 eşzamanlı bağlantı; fazlası kapatılır.
- İstek okuma 5 sn, boşta bağlantı 30 sn, yanıt yazma 5 sn timeout.
- İstek/yanıt gövdesi veya transkript içeriği günlüğe yazılmaz.

## 2. İstek/yanıt zarfları

İstek: `{"version":1,"request_id":"req_...","type":"<alan.ad>","payload":{...}}`.
`request_id`: `[A-Za-z0-9._-]`, 1–64 bayt. `payload` boş isteklerde yoktur
veya boş nesnedir; dolu payload `invalid_request`'tır.

Yanıt (başarı): `{"version":1,"request_id":"...","status":"success","payload":{"<tür>":{...}}}`.
Hata: `{"version":1,"request_id":"...","status":"error","error":{"code":"...","message":"...","guidance":"..."}}`.
`guidance` isteğe bağlıdır (ör. `opencode auth login`).

Hata kodları: `invalid_request`, `unsupported_version` (+`supported_version`),
`unsupported_request`, `internal_error`, `not_found`, `conflict`,
`unavailable`.

## 3. İstek türleri

| `type` | `payload` | Başarılı yanıt `payload` anahtarı |
|---|---|---|
| `health.get` | — | `health` |
| `agent.status` | — | `agent_status` |
| `session.create` | `{"working_directory": "<mutlak>"}` | `session_summary` |
| `session.list` | — | `session_list` (`sessions`, `agent`) |
| `session.resume` | `{"local_session_id": "..."}` | `session_summary` |
| `session.close` | `{"local_session_id": "..."}` | `ack` |
| `conversation.history` | `{"conversation_id": "..."}` | `conversation_history` |
| `chat.send` | `{"conversation_id":"...","text":"..."}` | `chat_send_ack` |
| `chat.cancel` | `{"conversation_id":"..."}` | `ack` |
| `permission.respond` | `{"request_id":"...","option_id":"..."\|null}` | `ack` |
| `voice.listen.start` | `{"conversation_id":"..."}` | `ack` |
| `voice.listen.toggle` | `{"conversation_id":"..."}` | `ack` (kayıt yokken başlatır, varken bitirip gönderir) |
| `voice.listen.stop` | — | `ack` |
| `voice.listen.cancel` | — | `ack` |
| `voice.audio.stop` | — | `ack` |
| `audio.devices` | — | `audio_devices` |
| `audio.set_devices` | `{"source":"..."\|null,"sink":"..."\|null}` | `audio_devices` |
| `events.subscribe` | — | `events_subscribed` (ardından akış) |

### 3.1. Tipik akış

1. `session.create` → `session_summary` (`local_session_id`,
   `remote_session_id`, `conversation_id`, `working_directory`, `state`,
   `capabilities`, `model_state`, `replay_on_load: false`...).
2. `events.subscribe` ayrı bağlantıda açılır; `{"events_subscribed":{"stream":"events.v1"}}`
   yanıtından sonra bağlantıda yalnızca `ServerEvent` çerçeveleri akar.
3. `chat.send` hemen `chat_send_ack` (`turn_id`, `user_message_id`,
   `agent_message_id`) döner. Yanıt `MessageAdded`, `AgentDelta`,
   `AgentMessageCompleted` olaylarıyla UI'ya akar.
4. Aynı oturumda tur sürerken ikinci `chat.send` → `conflict`. `chat.cancel`
   `session/cancel` gönderir; tur `cancelled` ile biter.
5. `session.close` sonrası `session.resume` ACP `session/resume` çağırır;
   geçmiş yerel veritabanından `conversation.history` ile okunur.
   Daemon yeniden başladıysa diskteki oturumlar `state: "needs_resume"`
   görünür; yazmadan önce `session.resume` gerekir.

### 3.2. Ses akışı

- `voice.listen.toggle`: dikte mantığı; kayıt yoksa `voice.listen.start`
  gibi başlatır, kayıt varsa `voice.listen.stop` gibi bitirir. Önceki
  transkript hâlâ işleniyorsa `conflict` döner. Ajan yanıt üretirken de kayıt
  başlatılabilir (barge-in ve hızlı komutlar); normal metnin ajana gönderimi
  ise `submit_chat` içindeki tek-aktif-tur korumasına takılır.
  Widget tıklaması, `ConversationPage` mikrofonu ve global `Ctrl+Alt+U`
  kısayolu bu isteği kullanır.
- `voice.listen.start`: konuşma bellekte yüklü bir oturuma ait olmalı;
  yerel STT çalışma zamanı bulunmalı. Başlarken o an çalan ses kesilir
  (ajan iptal edilmez). `ack` kaydın başladığını söyler; ilerleme olaylarla
  gelir.
- `voice.listen.stop`: kaydı bitirir, nihai STT'yi başlatır. Nihai metin
  `TranscriptFinal` olayıyla yayınlanır ve otomatik olarak `chat.send`
  muadili akışla aynı oturuma gönderilir (`MessageAdded` user). Nihai metin
  tam bir safeword ifadesiyse (`dur`, `dur dur`, `dur dur dur`, `durdur`,
  `iptal`, `iptal et`, `stop`, `stop stop`, `kes`, `sus`, `sessiz ol`)
  ajana gönderilmez: aktif tur varsa `session/cancel`, ses durdurulur,
  `VoiceStateChanged { state: "interrupted", detail: "Acil durdurma..." }`
  yayınlanır. Kısa yanlışlıkla tıklama (`< 0,25 sn`) kırmızı hata bırakmaz;
  kayıt sessizce `idle` durumuna döner. Kayıt sırasında `EnergyVad` hiç
  konuşma görmediyse (`saw_speech() == false`) STT'ye hiç gidilmez;
  `TranscriptFailed { message: "Konuşma algılanamadı; tekrar deneyin." }` ve
  `VoiceStateChanged error` yayınlanır (sessizlikte whisper hayali metin
  üretip ajana göndermesin diye).
- `voice.listen.cancel`: yalnızca kayıt sürerken etkilidir; etkin kayıt yoksa
  `ack.ok = false`.
- `voice.audio.stop`: TTS kuyruğu/oynatma neslini geçersiz kılar; `ack`
  hemen döner; `PlaybackStateChanged {state:"interrupted"}` yayınlanır.
- `audio.set_devices`: daemon belleğindeki seçimi değiştirir; sistem
  varsayılanına dokunmaz.

## 4. Olaylar (`ServerEvent`)

```json
{
  "version": 1,
  "event_id": "evt_12",
  "sequence": 12,
  "timestamp": "2026-12-26T13:17:02.123Z",
  "conversation_id": "…",
  "session_id": "…",
  "correlation_id": "turn_id veya request_id",
  "payload": { "AgentDelta": { "message_id": "…", "delta": "Merhaba" } }
}
```

- `sequence` daemon ömrü boyunca monoton artar; `event_id = evt_<sequence>`.
- `conversation_id` / `session_id` / `correlation_id` ilgiliyse bulunur,
  değilse alan yoktur.
- Yayın `tokio::sync::broadcast` kanalı (kapasite 1024) ile yapılır; yavaş
  istemci geride kalırsa eski olaylar atlanır, bağlantı tıkanmaz. İstemci
  bu durumda `session.list`/`conversation.history`/`audio.devices` ile
  tazeleyebilir (arayüzde otomatik lag-resync henüz yoktur).

`payload` tek anahtarlı nesnedir (enum varyantı):

| Varyant | Alanlar |
|---|---|
| `AgentStatusChanged` | `status: AgentStatusPayload` |
| `SessionUpdated` | `session: SessionSummaryPayload` |
| `MessageAdded` | `message: MessagePayload` |
| `AgentDelta` | `message_id`, `delta` |
| `AgentMessageCompleted` | `message_id`, `text`, `stop_reason` |
| `ToolCall` | `tool_call_id`, `title`, `tool_kind`, `status` |
| `ToolUpdate` | `tool_call_id`, `title?`, `tool_kind?`, `status?`, `content_summary?` |
| `PermissionRequested` | `request: { request_id, title, tool_call_id?, options[{option_id,name,kind}] }` |
| `PermissionResolved` | `request_id`, `option_id?` |
| `TurnFailed` | `message_id?`, `message`, `auth_required`, `auth_guidance?` |
| `VoiceStateChanged` | `state`, `detail?` |
| `TranscriptPartial` | `text` |
| `TranscriptFinal` | `text` |
| `TranscriptFailed` | `message` |
| `PlaybackStateChanged` | `state`, `message_id?` |
| `SpeechCaption` | `text` — TTS'in o an oynatmaya başladığı cümle (widget alt yazısı) |

Ses durum adları: `idle`, `listening`, `transcribing`, `sending`,
`agent_thinking`, `agent_speaking`, `interrupted`, `error`.
Oynatma durumları: `idle`, `preparing`, `playing`, `completed`,
`interrupted`, `failed`.

## 5. Sürümleme ve hata davranışı

- `version != 1` istek `unsupported_version` + `supported_version: 1` alır;
  bağlantı kapanmak zorunda değildir.
- Yanıt `version`/`request_id` uyuşmazlığı istemci (`usak-ipc`) tarafından
  reddedilir (`VersionMismatch`, `RequestIdMismatch`).
- Geçersiz JSON/alan veya bilinmeyen tür: request_id çıkarılabiliyorsa
  `invalid_request` yanıtı yazılır ve bağlantı yaşamaya devam eder; UTF-8
  değilse veya request_id yoksa bağlantı kapatılır, daemon ayakta kalır.
- Çerçeve sınırı aşımı okuma sırasında fark edilir; bellek büyümeden kesilir.
- `events.subscribe` yanıtı yazıldıktan sonra o bağlantıda istek kabul
  edilmez; olay akışı bağlantısıdır.
- İstemci kütüphanesi (`usak-ipc`): `IpcClient::connect/request/send/ack/health`,
  `EventStream::subscribe/next_event`, `ClientError`. Masaüstü köprüsü istek
  bağlantısını 180 sn timeout ile, olay okuyucusunu 800 ms okuma timeout'u +
  kopunca 500 ms arayla yeniden bağlanma ile kullanır.

## 6. Yapılandırma ortam değişkenleri

| Değişken | Etki |
|---|---|
| `USAK_SOCKET` | Mutlak socket yolu (varsayılan `$XDG_RUNTIME_DIR/usak/usakd.sock`) |
| `USAK_DB_PATH` | Mutlak SQLite dosya yolu (varsayılan `$XDG_DATA_HOME/usak/usak.db` veya `$HOME/.local/share/usak/usak.db`) |
| `USAK_LOG` | `tracing` `EnvFilter` (varsayılan `info`) |
| `USAK_OPENCODE_PATH` | OpenCode ikilisi için mutlak yol |
| `USAK_WHISPER_SERVER` / `USAK_WHISPER_MODEL` | whisper-server ve model yolu |
| `USAK_PIPER_PYTHON` / `USAK_PIPER_PYTHONPATH` / `USAK_PIPER_MODEL` | Piper çalışma zamanı yolları |
