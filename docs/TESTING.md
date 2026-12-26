# JARVIS — Test Kılavuzu

## 1. Komutlar

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo test -p jarvis-ipc --features tokio
cargo clippy --workspace --all-targets -- -D warnings
```

`cargo-nextest` bu makinede kurulu değildir; opsiyoneldir.

## 2. Test matrisi

| Paket | Dosya | Adet | Tür | Kapsam |
|---|---|---:|---|---|
| `jarvis-domain` | `tests/domain_contract.rs` | 10 | Birim/sözleşme | `AgentId` doğrulama, JSON round-trip, UUID kimlik ayrımı, yetenek varsayılanları (hepsi `false`), `SessionState`, konuşma durum makinesi yasak geçişleri (`Closed → *`, `Interrupted → Speaking`, `WaitingForPermission → Speaking`), risk sıralaması, `AudioFrame` tutarlılığı, UTC damga |
| `jarvis-config` | `tests/paths.rs` | 7 | Birim | XDG runtime/config çözümleme, `XDG_CONFIG_HOME` önceliği, boş env davranışı, socket override, göreli/eksik env reddi, 107 bayt socket sınırı |
| `jarvis-logging` | `src/lib.rs` | 2 | Birim | Geçerli `JARVIS_LOG`, boş/geçersiz env için varsayılana düşme |
| `jarvis-ipc` | `tests/protocol_contract.rs` | 9 (+1 tokio) | Sözleşme + mock sunucu | Tel formatı, bozuk istekler, yanıt zarfları, hata kodları, bounded çerçeveleme, timeout/sınır davranışı; mock UnixListener ile istemci başarı/hata/versiyon/request_id eşleşmesi |
| `jarvisd` | `tests/daemon_integration.rs` | 4 | **Gerçek süreç entegrasyonu** | Gerçek `jarvisd` binary'si; UDS health, socket/runtime izinleri, 8 eşzamanlı istemci, desteklenmeyen sürüm, bilinmeyen tür, bozuk JSON sonrası daemon canlılığı, SIGTERM temiz çıkış + socket silme, stale socket kurtarma, ikinci örnek reddi, non-socket dosyaya dokunmama |
| `jarvis-desktop` | `src/monitor.rs` | 7 | Birim + mock sunucu | Uptime/bağlantı görünümü eşlemesi; 3 test **mock** Unix socket sunucusuyla `probe()` connected/error/disconnected eşlemesini doğrular |

Toplam: **40 test** (`cargo test --workspace`; workspace birleştirmesi
`jarvis-ipc`'nin `tokio` feature'ını etkinleştirdiği için async çerçeveleme
testi dahil). Tek başına `cargo test -p jarvis-ipc` varsayılan feature'larla
9, `--features tokio` ile 10 test çalıştırır. Tümü geçti.

### Mock ve gerçek test ayrımı

- `jarvis-desktop` içindeki `probe_*` testleri **mock daemon** kullanır
  (`std::os::unix::net::UnixListener` ile test içinde sahte yanıt üretilir).
  Gerçek ajan veya gerçek daemon testi olarak raporlanmamalıdır.
- `jarvis-ipc` istemci testleri de mock sunucu kullanır.
- `jarvisd` entegrasyon testleri gerçek `jarvisd` sürecini başlatır, gerçek
  Unix socket ve gerçek `jarvis-ipc` istemcisiyle konuşur.
- PHASE 1'de gerçek ajan (OpenCode/Codex/Claude) testi **yoktur**.

## 3. Masaüstü / QML doğrulaması

QML dosyaları uygulama başlatıldığında `qmlcachegen` ile derlenir ve
`QQmlApplicationEngine` tarafından yüklenir. Yükleme hatasında
`on_object_creation_failed` yakalanır ve süreç `1` ile çıkar.

PHASE 1 sonunda gerçek Wayland oturumunda yapılan manuel doğrulama:

1. `cargo run -p jarvisd` ile daemon başlatma; socket izinleri `0700`/`0600`.
2. `cargo run -p jarvis-desktop` ile native pencere açma; KWin
   `queryWindowInfo`: `caption: JARVIS`, `desktopFile: org.jarvis.desktop`,
   `resourceClass: org.jarvis.desktop`.
3. Daemon yokken başlatma → ekran görüntüsünde **"Bağlantı yok"**, açıklama
   "Daemon socket'i bulunamadı; jarvisd çalışmıyor olabilir."; sürüm/PID/süre
   `-`.
4. Aynı pencere açıkken daemon başlatma → 2 sn içinde **"Bağlı"**, gerçek
   `jarvisd 0.1.0`, gerçek PID, çalışma süresi, socket yolu, son denetim
   saati görünür.
5. Daemon'ı SIGTERM ile durdurma → bağlantı `disconnected`/`Bağlantı yok`;
   desktop süreci yaşamaya devam eder.
6. Desktop'ı kapatma → daemon çalışmaya devam eder; Python ile bağımsız
   `health.get` yanıtı doğrulanır; ardından SIGTERM ile daemon temiz kapanır,
   çıkış kodu `0`, socket kaldırılmış.

Bu doğrulama için ekran görüntüleri çalışma zamanında
`/tmp/opencode/jarvis-run/` altına alınmıştır (depoya eklenmez).

### Tekrarlanabilir duman testi

`scripts/smoke_phase1.sh` gerçek daemon + masaüstü süreçlerini başlatır,
health yanıtını bağımsız Python ile doğrular, desktop'ı kapatıp daemon'ın
yaşadığını kontrol eder ve temizler. Wayland oturumu gerekir; mevcut bir
`jarvisd` socket'i varsa çalışmayı reddeder.
