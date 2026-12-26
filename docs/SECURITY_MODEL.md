# USAK — Güvenlik Modeli (PHASE 2+3)

**Durum:** PHASE 2 (OpenCode ACP) ve PHASE 3 (yerel ses) sonrası uygulanan
kontroller ve açık sınırlar.
**Varsayım:** Tek kullanıcılı yerel masaüstü oturumu; tüm süreçler aynı
kullanıcı (`mahmud`, uid 1000) altında çalışır. Ürün Release Gate'e hazır
değildir.

## 1. Uygulanan kontroller

### Dosya sistemi, IPC ve kalıcılık
- Socket `$XDG_RUNTIME_DIR/usak` (veya `USAK_SOCKET`) altında; dizin `0700`,
  socket `0600`; ağ portu dinlenmez. Stale/ikinci örnek/symlink/non-socket
  korumaları korunur.
- Tüm IPC çerçeveleri `MAX_FRAME_BYTES = 256 KiB`; okuma `fill_buf`
  tabanlı sınırlı; 64 eşzamanlı bağlantı; 5/5/30 sn timeout; 64 KiB'den
  büyütme gerekçesi ADR 0006.
- Olay akışı aynı UDS üzerinde ayrı bağlantı; yayın kanalı 1024 kapasiteli
  broadcast; yavaş abone bellek büyütmez, eski olayları atlar.
- SQLite dosyası `$XDG_DATA_HOME/usak/usak.db` veya `USAK_DB_PATH`; veri
  dizini yoksa `0700` oluşturulur. İçerik: oturum eşlemesi, yetenek JSON'u,
  çalışma klasörü, kullanıcı/ajan mesaj metni, durum. **Kimlik bilgisi,
  token, API anahtarı ve ham ses yazılmaz.** DB dosyası için ayrıca `0600`
  sıkılaştırması yapılmaz; kullanıcı dizini varsayımına dayanır.
- Günlükler gövde/transkript içeriğini yazmaz; `WorkspaceBridge` debug
  günlüğü yalnızca olay kimliği/sıra numarasıdır. ACP stdin/stdout hiç
  loglanmaz; stderr 600 karakterle kısaltılıp debug loglanır.

### Ajan süreci ve izinler
- `opencode acp` shell kullanılmadan sabit argümanlarla başlatılır;
  `USAK_OPENCODE_PATH` mutlak yol doğrulamasından geçer. Çalışma klasörü
  `session.create` öncesi mutlaklaştırılır/doğrulanır.
- ACP izin istekleri **otomatik onaylanmaz**: UI'ya `PermissionRequested`
  gider, seçenek `option_id`'si izin listesine karşı doğrulanır, 300 sn
  yanıt gelmezse `Cancelled` (ret) uygulanır. Testlerde otomatik onay yoktur.
  (Gerçek OpenCode izin diyaloğu bu oturumda tetiklenmedi; sınırlama olarak
  kayıtlıdır.)
- Hata yanıtları auth gerektiğinde `opencode auth login` yönlendirmesi verir;
  kimlik bilgisi USAK tarafından saklanmaz.
- Ajan çökmesi/bağlantı kopması `AgentStatusChanged` ile dürüstçe bildirilir;
  yeniden bağlanma sınırlıdır ve oturum bellekte değilse `needs_resume`/`conflict`.

### Ses ve mikrofon
- Mikrofon yalnızca PTT basılıyken (`voice.listen.start` → stop/cancel)
  açıktır; sürekli dinleme/wake-word yoktur. Uygulama açılışta mikrofonu
  veya ağı etkinleştirmez.
- Kayıt 16 kHz mono, en fazla 60 sn bellekte tutulur; ham ses diske/DB'ye
  yazılmaz. Nihai transkript kullanıcı mesajı olarak DB'ye yazılır.
- STT: yerel whisper-server yalnızca `127.0.0.1` üzerinde serbest portta
  dinler; dışa açık port yoktur. Model/ikili kullanıcı alanındaki Dikte
  kurulumundan gelir (`USAK_WHISPER_*` mutlak yollarla değiştirilebilir).
- TTS: Piper Python süreci kullanıcı alanındaki model/paketlerle çalışır;
  GPL-3.0-or-later / CC BY-NC-SA 4.0 lisans sınırı ADR 0008'dedir.
- Barge-in yalnızca sesi keser (`voice.audio.stop`), ajanı iptal etmez;
  ajan iptali ayrı `chat.cancel` isteğidir.
- Sistem ses ayarları/varsayılan cihaz değiştirilmez; seçim daemon belleğinde.
- Masaüstü widget'ı KDE layer-shell (`LayerOverlay`, `scope: usak-widget`)
  ile diğer pencerelerin üstünde çizilir; klavye odağı almaz
  (`KeyboardInteractivityNone`), fare girişi yalnızca widget dikdörtgeninde
  yakalanır. Sağ tık menüsü pencere içinde çizilir. Widget ayarları
  `$XDG_CONFIG_HOME/USAK/usak-desktop.conf` dosyasında tutulur; gizli bilgi
  içermez. Özel görsel yolu kullanıcının seçtiği yerel dosyadan salt okunur
  yüklenir. `karakterler/` klasörü de yalnızca kullanıcı yerel dosyalarından
  okunur; depoya eklenmez. Global `Ctrl+Alt+U` kısayolu KDE KGlobalAccel
  üzerinden `usak-desktop --toggle-listen` yardımcısını çalıştırır; yardımcı
  yalnızca kullanıcının daemon socket'ine bağlanıp `voice.listen.toggle`
  ister. Sessiz kayıtlar VAD tarafından reddedilip STT'ye gönderilmez.

### Süreç yaşam döngüsü
- SIGINT/SIGTERM: yeni bağlantı kabul edilmez, ses kaydı iptal, ses durdur,
  bekleyen izinler ret, whisper-server unload, ACP bağlantısı shutdown,
  SQLite kapanır, socket yalnızca socket ise silinir.
- Masaüstü kapanması daemon'ı öldürmez; `/WorkspaceBridge` kendi arka plan
  iş parçacıklarını `Drop` ile durdurur. Qt ana iş parçacığı dosya/soket
  G/Ç'siyle bloklanmaz.

## 2. Uygulanmayan / açık kontroller

- `SO_PEERCRED` doğrulaması yoktur; aynı kullanıcı altındaki süreçler
  socket'e erişebilir.
- Politika motoru, risk sınıfları, kalıcı audit log, KWallet/Secret Service
  yoktur; izin yalnızca ACP isteği başına UI kararıdır.
- ACP alt süreci ve STT/TTS alt süreçleri için sandbox/seccomp/cgroup yoktur;
  OpenCode kendi ağ erişimine ve dosya sistemi yetkilerine kullanıcı olarak
  sahiptir. Çalışma klasörü sınırlaması OpenCode'un kendi davranışına bağlıdır.
- Echo cancellation yoktur; hoparlör sesi mikrofona geri beslenebilir.
  PTT-only çalışılır; ajan konuşurken PTT kapalıdır.
- Mikrofon izni için portal/polkit akışı yoktur (kullanıcı alanı PipeWire
  erişimi varsayılır).
- Olay lag'i sonrası otomatik tam yenileme yoktur (istemci `refresh` çağırır).
- Bağımlılık bütünlüğü: Piper wheel'leri indirildi ancak kurulum otomatik ve
  hash-doğrulamalı bir betikle yapılmadı; model dosyası checksum'ı bu
  oturumda ayrıca doğrulanmadı (Dikte whisper model sha256'sı PHASE 0/3
  notlarında `d75795ec...` olarak kayıtlıdır).

## 3. Tehdit modeli notları

- Yerel DoS: bağlantı sayısı (64), çerçeve boyutu (256 KiB), timeout'lar,
  TTS kuyruğu (64), kayıt tamponu (60 sn), STT çıktı sınırı (32 MiB) ve olay
  kanalı (1024) ile sınırlıdır.
- Kötü niyetli/kırılgan ajan çıktıları: QML'de HTML/markdown yorumlanmaz,
  metin düz gösterilir; TTS kodu bloklarını okumaz; izin seçenekleri UI'da
  açık etiketle gösterilir.
- Bilinen kritik güvenlik açığı yoktur; ancak yukarıdaki eksikler nedeniyle
  ürün **Release Gate** için hazır değildir.
