# JARVIS — Güvenlik Modeli (PHASE 1)

**Durum:** PHASE 1'de uygulanan kontroller ve bilinen sınırlar.
**Varsayım:** Tek kullanıcılı yerel masaüstü oturumu; tüm süreçler aynı
kullanıcı (`mahmud`, uid 1000) altında çalışır.

## 1. Uygulanan kontroller

### Dosya sistemi ve IPC
- Socket yalnızca `$XDG_RUNTIME_DIR/jarvis` altında (veya `JARVIS_SOCKET` ile
  açıkça verilen mutlak bir yolda) oluşturulur; ağ portu açılmaz.
- Runtime dizini `0700`, sahibi geçerli kullanıcı olmalı, symlink olamaz;
  daemon başlarken izinleri `0700`'e çeker.
- Socket dosyası `0600`'dır. Var olan yol symlink veya normal dosya ise
  **asla silinmez**, daemon hata ile çıkar.
- Stale socket yalnızca sahipli bir socket ise ve `connect()` başarısız
  olduysa (`ConnectionRefused`/`NotFound`) kaldırılır. Çalışan bir daemon
  varsa ikinci örnek reddedilir.
- Socket üst dizini farklıysa (root olmayan, kullanıcıya ait, symlink
  olmayan mevcut dizin) kabul edilir; `JARVIS_SOCKET` yolu config'te mutlak
  olmalı ve `sockaddr_un` sınırına (≤ 107 bayt) uymalıdır.

### IPC dayanıklılığı
- Tüm çerçeveler `MAX_FRAME_BYTES = 64 KiB` ile sınırlıdır; okuma
  `fill_buf` tabanlıdır, sınır aşılmadan kesilir (sınırsız `read_line` yok).
- Eşzamanlı bağlantılar `Semaphore(64)` ile sınırlıdır; yavaş istemci diğer
  bağlantıları kilitlemez.
- Okuma 5 sn, yazma 5 sn, boşta bağlantı 30 sn timeout'a tabidir.
- Tipli protokol doğrulaması: sürüm, request_id, bilinmeyen tür, tutarsız
  yanıt zarfları reddedilir.
- Kod kopyalama (Fono GPL-3.0 vb.) yapılmamıştır; bağımlılıklar MIT/Apache-2.0
  veya BSD/MIT ruhsatlı crates ile sistem Qt/Kirigami kütüphaneleridir.

### Ses, ajan, gizli bilgi
- PHASE 1'de mikrofon erişimi, ses kaydı, ses dosyası saklama yoktur.
- Ajan süreci başlatma, komut çalıştırma, terminal/PTY yoktur.
- Ortam değişkenleri ve ortam bilgileri loglanmaz; `jarvis-logging` yalnızca
  olay alanlarını yazar. Kimlik bilgisi/API anahtarı/token saklanmaz.
- `sudo`, paket kurulumu, servis değişikliği yapılmaz; süreçler kullanıcı
  yetkisiyle çalışır.
- Uygulama açılışta mikrofonu veya ağı etkinleştirmez.
- QML'de sahte bağlantı, sahte ajan veya sahte terminal durumu gösterilmez;
  bağlantı durumu yalnızca gerçek sağlık yanıtından türetilir.

### Süreç yaşam döngüsü
- SIGINT/SIGTERM temiz kapanış; socket dosyası yalnızca bizim oluşturduğumuz
  socket ise silinir. Masaüstü kapanması daemon'ı öldürmez.
- Masaüstünde daemon probe'u Qt ana iş parçacığında bloklamaz
  (`CxxQtThread::queue`); 800 ms timeout sonrası durum `disconnected` olur.

## 2. Henüz uygulanmayan kontroller (sonraki fazlar)

- **İzin motoru / risk sınıfları / komut politikası:** PHASE 8 (domain'de
  `PermissionRisk`, `PermissionRequest`, `PermissionDecision` tipleri hazır).
- **Denetim kaydı (audit log) ve kalıcılık:** PHASE 7/8.
- **Secret Service / KWallet:** PHASE 8.
- **Ajan ve terminal süreç izolasyonu, PTY yetkileri:** PHASE 2/5/6.
- **Plugin manifest/WASM izolasyonu:** PHASE 9.
- **Echo cancellation / mikrofon izin akışı:** PHASE 3.
- **Süreç sertleştirme (seccomp, sandbox, systemd user unit):** paketleme ve
  güvenlik fazlarında değerlendirilecek.

## 3. Tehdit modeli notları

- Aynı kullanıcı altında çalışan zararlı bir süreç socket'e erişebilir;
  PHASE 1'de dosya izinleri ötesinde kimlik doğrulama yoktur. Çok kullanıcılı
  sistemlerde bu kabul edilebilir bir tek-kullanıcı varsayımıdır ve ileride
  peer credential (`SO_PEERCRED`) doğrulaması eklenmelidir (PHASE 8).
- Yerel DoS'a karşı bağlantı sayısı, çerçeve boyutu ve timeout'lar
  sınırlandırılmıştır.
- Bilinen kritik güvenlik açığı yoktur; ancak yukarıdaki eksikler nedeniyle
  ürün henüz **Release Gate** için hazır değildir.
