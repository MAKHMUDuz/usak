# ADR 0004 — Daemon Tokio async, masaüstü senkron probe worker

**Durum:** Kabul edildi (PHASE 1)
**Tarih:** 2026-12-26

## Bağlam
Daemon ileride çok sayıda eşzamanlı bağlantı, ajan alt süreçleri ve olay akışı
yönetecek. Masaüstünde ise Qt olay döngüsü ana iş parçacığıdır; soket G/Ç'si
asla UI'yi bloklamamalıdır. Qt ana iş parçacığına yabancı bir async runtime
yerleştirmek karmaşıklık ve yaşam döngüsü riski getirir.

## Karar
- `jarvisd`: Tokio çok iş parçacıklı runtime; `tokio::select!` ile kapanma
  sinyali/accept; bağlantı başına görev; bounded async çerçeveleme.
- `jarvis-desktop`: Qt ana iş parçacığı yalnızca QML ve `DaemonBridge`'i
  yönetir. `start()` bir arka plan OS iş parçacığı başlatır; worker senkron
  `jarvis-ipc::health_check` çağırır (800 ms timeout), sonucu
  `CxxQtThread::queue` ile Qt iş parçacığına kuyruklar. Yenileme/durdurma
  `Mutex + Condvar` ile yapılır; nesne yok edilince worker çıkar.

## Sonuçlar
- UI thread bloklanmaz; async runtime UI sürecine girmez.
- 2 sn'lik her probe yeni bir kısa bağlantı açar; ölçülen boşta CPU binde
  yedidir (%0,067). Gelecekte sürekli bağlantı + olay akışına geçiş
  değerlendirilebilir.
- Senkron ve async çerçeveleme aynı protokol tiplerini paylaşır; kod
  tekrarı küçük ve sınırlıdır.
