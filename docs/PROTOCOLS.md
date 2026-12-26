# JARVIS — IPC Protokolü v1 (PHASE 1)

**Durum:** Uygulandı ve test edildi (health.get).
**Taşıma:** Kullanıcıya özel Unix domain socket:
`$XDG_RUNTIME_DIR/jarvis/jarvisd.sock` (veya `JARVIS_SOCKET`).
**Kodlama:** UTF-8 JSON Lines — her mesaj tek JSON nesnesi + `\n`.
**Çerçeve sınırı:** `MAX_FRAME_BYTES = 65_536` bayt (satır sonu dahil).
**Protokol sürümü:** `PROTOCOL_VERSION = 1`.

> Bu belge yalnızca PHASE 1'de gerçekten uygulanan yüzeyi anlatır. ACP,
> Codex App Server, Claude stream-json ve MCP protokolleri henüz entegre
> edilmemiştir; ilgili fazlarda ayrı belgelenecektir.

## 1. Kapsam ve kısıtlar

- Yalnızca yerel Unix socket; ağ portu/TCP yoktur.
- Socket dosyası `0600`, üst dizin `0700`'dir; başka kullanıcılar erişemez.
- İstemci bağlantı başına sıralı istek/yanıt gönderir. Bir bağlantı üzerinde
  birden fazla istek sırayla işlenebilir.
- Daemon aynı anda en fazla 64 bağlantıyı işler; fazlası kapatılır.
- İstek okuma timeout'u 5 sn, boşta bağlantı timeout'u 30 sn, yanıt yazma
  timeout'u 5 sn'dir.
- Bilinmeyen sürüm, istek türü ve fazlalık/geçersiz alanlar tipli hata
  döndürür; daemon çökmez.

## 2. İstek zarfları

İstek alanları:

| Alan | Tür | Açıklama |
|---|---|---|
| `version` | sayı | Protokol sürümü; şu an `1` |
| `request_id` | string | `[A-Za-z0-9._-]`, 1–64 bayt; yanıt eşleştirmesi için |
| `type` | string | İstek türü (nokta ayrımlı) |
| `payload` | nesne | İsteğe bağlı; türüne göre |

### 2.1. `health.get`

```json
{"version":1,"request_id":"req_123","type":"health.get"}
```

`payload` gönderilmez (boş nesne `{}` de kabul edilir; dolu payload
`invalid_request` hatasıdır).

## 3. Yanıt zarfları

Başarılı yanıt:

```json
{
  "version": 1,
  "request_id": "req_123",
  "status": "success",
  "payload": {
    "health": {
      "status": "ok",
      "service": "jarvisd",
      "version": "0.1.0",
      "protocol_version": 1,
      "pid": 241045,
      "uptime_ms": 64,
      "started_at": "2026-12-26T11:45:23.977135228Z"
    }
  }
}
```

Hata yanıtı:

```json
{
  "version": 1,
  "request_id": "req_legacy",
  "status": "error",
  "error": {
    "code": "unsupported_version",
    "message": "protokol sürümü desteklenmiyor; desteklenen sürüm: 1",
    "supported_version": 1
  }
}
```

`supported_version` yalnızca `unsupported_version` hatasında bulunur.
`status = "success"` ise yalnızca `payload`, `status = "error"` ise yalnızca
`error` bulunur; ikisinin birlikte veya eksik gelmesi protokol hatasıdır.

### 3.1. Hata kodları

| Kod | Anlamı |
|---|---|
| `invalid_request` | JSON/alan doğrulaması başarısız (ör. bilinmeyen tür, bozuk payload, geçersiz request_id) |
| `unsupported_version` | `version` daemon'ın desteklediği sürüm değil |
| `unsupported_request` | Ayrılmış; ileride yeni istek türleri için |
| `internal_error` | Ayrılmış; beklenmeyen sunucu hatası |

## 4. Sürümleme ve hata davranışı

- İstemci gelen yanıtta `version == 1` değilse `VersionMismatch` üretir.
- Daemon, desteklenmeyen sürümde `response.version = 1` (kendi sürümü) ve
  `supported_version = 1` döndürür; bağlantıyı kapatmak zorunda değildir.
- `request_id` uyuşmayan yanıt istemci tarafından reddedilir
  (`RequestIdMismatch`).
- Geçerli JSON ama tanınmayan `type`: request_id okunabilirse
  `invalid_request` yanıtı yazılır.
- Bozuk/UTF-8 olmayan çerçeve veya request_id çıkarılamayan istek: bağlantı
  güvenle kapatılır; daemon diğer bağlantılara hizmet etmeye devam eder.
- `MAX_FRAME_BYTES` aşımı okuma sırasında fark edilir ve okuma sınırlı bellek
  ile kesilir.

## 5. İstemci tarafı

`jarvis-ipc::health_check(socket_path, timeout)` tek seferlik bağlantı açar ve
`health.get` gönderir. Masaüstü istemcisi bunu 2 saniyede bir, 800 ms read/write
timeout'uyla çağırır. Bağlantı hatası `connected = false`, `status =
"disconnected"` olarak; daemon'ın tipli hata yanıtı `status = "error"` olarak
arayüze yansıtılır. İstemci hiçbir durumda bağlantı varmış gibi göstermez.
