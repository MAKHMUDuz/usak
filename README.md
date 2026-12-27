# USAK

**Native Linux AI Agent Desktop · Rust · KDE Plasma 6 · Qt 6 + Kirigami**

> **🚧 Hazırlık aşamasında — yakında nihai sürüm paylaşılacaktır.**
> USAK, bilgisayarınızda hâlihazırda kullandığınız CLI ajan modellerine
> konuşma yeteneği kazandıran yerel bir masaüstü widget'ıdır. Nihai widget
> sürümü henüz yayımlanmadı; bu depo geliştirilen çekirdek kodu ve belgeleri
> içerir.

USAK, kullanıcının seçtiği CLI yapay zekâ ajanıyla (şu anda **OpenCode ACP v1**)
metin veya **yerel Türkçe ses** üzerinden iletişim kurmasını sağlayan native
bir masaüstü istemcisidir. USAK kendisi ikinci bir LLM değildir; ajanın gerçek
oturumunu, gerçek yanıtını, gerçek araç olaylarını ve oturum geçmişini koruyan
bir aktarım, ses ve masaüstü katmanıdır.

## Mevcut durum: PHASE 2 + PHASE 3

Tamamlanan ve gerçek süreçlerle doğrulanan kapsam:

- `usakd`: kullanıcıya özel Unix socket üzerinden sürümlenmiş IPC v1 sunar.
  - OpenCode ACP v1 (`agent-client-protocol 5.10.0`, gerçek `opencode acp`):
    oturum oluşturma/listeleme/sürdürme/kapatma, streaming yanıt, tek aktif
    tur guard'ı, cancel, araç olayları, izin kapısı, `events.subscribe` akışı.
  - SQLite WAL kalıcılığı (`agent_sessions`, `conversations`, `messages`);
    daemon yeniden başlatma sonrası oturumlar `needs_resume` olarak dürüstçe
    listelenir ve `session.resume` ile yerel geçmiş yüklenir.
  - Yerel ses: `pw-record` ile 60 sn sınırlı kayıt, `EnergyVad`, kısmi/nihai
    Türkçe STT (Dikte whisper.cpp Vulkan `whisper-server`), cümle bazlı
    Türkçe TTS (Piper + `tr_TR-dfki-medium`), `pw-play` oynatma, generation
    tabanlı barge-in (`voice.audio.stop` yalnızca sesi keser, ajanı iptal etmez).
- `usak-desktop`: Qt 6 + QML + Kirigami; `DaemonBridge` sağlık probe'u ve
  `WorkspaceBridge` (arka plan istek/olay işçileri, JSON property'ler,
  invokable komutlar).
  - **Masaüstü widget'ı (varsayılan açılış):** Uygulama normal pencere olarak
    değil, **KDE Wayland layer-shell** (`org.kde.layershell`, `LayerOverlay`)
    ile sağ kenarda, diğer pencerelerin üstünde duran şeffaf bir widget
    olarak açılır. **Varsayılan görünüm `Karakterler`**: proje kökündeki
    `karakterler/` klasöründeki PNG'ler (veya `USAK_CHARACTERS_DIR` / XDG veri
    dizini) aynı widget boyutunda, **çerçevesiz/arka plansız** gösterilir.
    Saydam kenar boşlukları kırpılıp tüm karakterler aynı görsel yüksekliğe
    ölçeklenir (boyut zıplaması olmaz). Duruma göre otomatik değişir: `normal` → `dusunuyorum` (3,5 sn sonra veya
    araç çağrısında `daha fazla dusunuyorum`) → yanıt içeriğine göre uygun
    tepki (`siritmak`, `ok anlasildi`, `aslinda guzel fikrim var`,
    `nah yapamassin`, `bu beni asar`, `cildirdim`, …) veya hatalarda
    `bilmiyorum` / `bu ne laan`. Diğer görünümler: Orb, Arch, Kuru Kafa,
    Mikrofon, özel PNG/SVG/WebP/GIF.
  - **Dikte mantığı + global kısayol:** Widget'a bir kez tıklayınca dinleme
    başlar, ikinci tıklayınca kayıt biter ve transkript ajana gönderilir
    (aynı mantık Sohbet sayfasındaki mikrofon için de geçerli). Herhangi bir
    penceredeyken **Ctrl+Alt+U** aynı işi yapar (KDE KGlobalAccel; System
    Settings → Shortcuts'tan değiştirilebilir; `usak-desktop --toggle-listen`
    da aynı komutu çalıştırır). Dinlerken halkalar + "Dinliyorum…" / geçici
    transkript; ajan konuşurken kıvılcımlar ve **o an okunan cümle** altta
    kontur gölgeli küçük yazı olarak görünür (çerçeve/kutu yok). **Sağ tık:**
    Ayarlar / Sohbeti Aç / Çıkış. Ayarlar veya sohbet penceresini kapatmak
    uygulamayı durdurmaz, yalnızca gizler. Görünüm, boyut, sağ boşluk
    (8–96 px), dikey konum (üst/orta/alt), etkin ekran takibi, küçük yazılar ve
    hareket azaltma `$XDG_CONFIG_HOME/USAK/usak-desktop.conf` içinde saklanır
    (ADR 0009, ADR 0010).
  - **Ayarlar/sohbet penceresi (widget menüsünden açılır):** **Genel Bakış**
    (daemon bağlantısı, sürüm, PID, uptime, socket); **Sohbet** (aynı büyük
    mikrofon arayüzü, mesaj geçmişi, izin kartı, hata bandı, "Sesi Durdur /
    Ajanı Durdur / Kaydı İptal Et / Oturumu Sürdür", isteğe bağlı klavye
    bestecisi); **Ajanlar** (OpenCode durumu/yetenekleri/auth yönlendirmesi,
    yeni oturum, oturum listesi); **Ayarlar** (widget görünümü + PipeWire
    mikrofon/hoparlör seçimi, cihaz yenileme, salt okunur socket bilgisi).
    Klavye kısayolları (pencere odaktayken): Ctrl+1..4.
  - Widget, KWin Glass efekti (`BlurNonMatching=true`) altında bile
    `scope: "dock"` + `layer: Overlay` sayesinde cam çerçeve/blur olmadan
    tamamen şeffaf çizilir (sistem ayarı değiştirilmez). Pencere dikdörtgeni
    içindeki şeffaf alanlar fare girişini yakalar (input region maskesi yok).

### Açıkça doğrulanmayanlar

- Wayland penceresinde tıklama/klavye/PTT düğmesiyle **manuel arayüz testi
  yapılmadı** (QML offscreen yüklendi, köprü canlı daemon'a bağlandı).
- Gerçek OpenCode **izin diyaloğu** tetiklenmedi (izin kapısı kod + IPC
  testiyle mevcut; otomatik onay yok).
- Ajan hâlâ üretirken barge-in / "Dur, dosyayı değiştirme" senaryosu test
  edilmedi.
- Fiziksel mikrofonla kontrollü kullanıcı komutu testi yok; varsayılan
  mikrofonla ortam konuşması gerçek STT'den geçti, kontrollü Türkçe sesli
  turlar geçici PipeWire loopback + Piper WAV enjeksiyonuyla doğrulandı.
- Echo cancellation yok (PTT-only); TTS her yanıtı seslendirir; TTS lisansı
  ticari dağıtıma uygun değil (aşağıya bakın).
- **Sesli acil durdurma (safeword):** nihai transkript tam olarak `dur`,
  `dur dur`, `dur dur dur`, `durdur`, `iptal`, `iptal et`, `stop`,
  `stop stop`, `kes`, `sus` veya `sessiz ol` ise ajan ve ses anında durdurulur
  (`chat.cancel` + `audio.stop`); ajan yanıtına/seslendirmeye verilmez.

Ayrıntı: [`docs/PHASE2_3_REPORT.md`](docs/PHASE2_3_REPORT.md),
[`docs/PROJECT_STATE.md`](docs/PROJECT_STATE.md),
[`docs/TESTING.md`](docs/TESTING.md).

## Gereksinimler (Arch Linux)

Kurulu olması gerekenler:

- Rust 1.101+ (`rustup`, `rustfmt`, `clippy`)
- `qt6-base`, `qt6-declarative`, `qt6-svg`, `qt6-wayland`
- `kirigami`, `qqc2-desktop-style`, `breeze-icons`
- `layer-shell-qt` (KDE Plasma 6 Wayland; bu makinede 6.8.4 kurulu)
- KF6 `KGlobalAccel` + Qt6DBus geliştirme dosyaları (KDE masaüstünde
  `libKF6GlobalAccel.so` ve başlıkları; `Ctrl+Alt+U` global kısayolu için)
- `gcc` / `g++`, `cmake`, `ninja`, `pkg-config`
- `opencode` (test edilen: v2.6.7) + `opencode auth login`
- `pipewire` (`pw-record`, `pw-play`, `wpctl`, `pw-record` süreçleri için)

Yerel ses için kullanıcı alanı varlıkları (USAK deposuna dahil değildir):

- STT: Dikte kurulumundaki `whisper-server` (Vulkan) ve
  `ggml-large-v3-q5_0.bin`; yollar `USAK_WHISPER_SERVER` /
  `USAK_WHISPER_MODEL` ile değiştirilebilir.
- TTS: `piper_tts` Python paketi + bağımlılıkları
  (`~/.local/share/usak/tts-pydeps`) ve
  `~/.local/share/usak/models/tts/piper/tr_TR-dfki-medium.onnx`; yollar
  `USAK_PIPER_PYTHONPATH` / `USAK_PIPER_MODEL` / `USAK_PIPER_PYTHON` ile
  değiştirilebilir.

> **TTS lisans uyarısı:** `piper-tts` (`piper1-gpl`) **GPL-3.0-or-later**;
> `tr_TR-dfki-medium` ses modeli **CC BY-NC-SA 4.0** (ticari kullanıma uygun
> değil). Bileşenler ayrı süreçte kullanıcı alanından çağrılır, USAK
> tarafından bağlanmaz/dağıtılmaz. Ayrıntı: ADR 0008.

## Derleme ve test

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p usakd -p usak-desktop
```

`cargo test --workspace` gerçek OpenCode testlerini de çalıştırır; `opencode`
kurulu/kimlik doğrulanmış olmalıdır.

## Çalıştırma

1. Terminal 1 — daemon:

```bash
cargo run -p usakd
```

Varsayılan socket: `$XDG_RUNTIME_DIR/usak/usakd.sock` (`USAK_SOCKET` ile
geçersiz kılınabilir). Veritabanı: `$XDG_DATA_HOME/usak/usak.db` veya
`$HOME/.local/share/usak/usak.db` (`USAK_DB_PATH` ile geçersiz kılınabilir).
Günlük: `USAK_LOG` (varsayılan `info`).

2. Terminal 2 — masaüstü arayüzü:

```bash
cargo run -p usak-desktop
```

Wayland oturumunda `QT_QUICK_CONTROLS_STYLE` ayarlı değilse `org.kde.desktop`
kullanılır. Uygulama normal pencere açmaz; sağ kenarda karakter widget'ı
belirir. Widget'a bir kez tıklayın (veya herhangi bir yerde Ctrl+Alt+U):
dinleme başlar; Türkçe konuşup tekrar tıklayın (veya Ctrl+Alt+U): kayıt
bitirilip transkript ajana gönderilir. Ajan yanıtı seslendirilir; "Sesi
Durdur" yalnızca sesi keser, "Ajanı Durdur" turu iptal eder. Ayarlar/sohbet
penceresi için widget'a sağ tıklayıp Ayarlar'ı seçin.

## Belgeler

- [`docs/PHASE2_3_REPORT.md`](docs/PHASE2_3_REPORT.md) — PHASE 2+3 final raporu
- [`docs/PROJECT_STATE.md`](docs/PROJECT_STATE.md) — güncel durum ve eksikler
- [`docs/OPENCODE_INTEGRATION.md`](docs/OPENCODE_INTEGRATION.md) — ACP/OpenCode entegrasyonu
- [`docs/VOICE_ARCHITECTURE.md`](docs/VOICE_ARCHITECTURE.md) — yerel ses hattı
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — genel mimari
- [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) — IPC protokolü v1 (genişletilmiş)
- [`docs/TESTING.md`](docs/TESTING.md) — test matrisi ve gerçek E2E kanıtları
- [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) — gerçek ölçümler
- [`docs/SECURITY_MODEL.md`](docs/SECURITY_MODEL.md) — güvenlik modeli
- [`docs/DEPENDENCY_AUDIT.md`](docs/DEPENDENCY_AUDIT.md) — bağımlılıklar/lisanslar
- [`docs/ROADMAP.md`](docs/ROADMAP.md) — faz durumu
- [`docs/adr/`](docs/adr/) — ADR 0001–0008
- [`docs/ENVIRONMENT_AUDIT.md`](docs/ENVIRONMENT_AUDIT.md) — tarihsel PHASE 0 kaydı

## Lisans durumu

USAK kendi kodu için lisans seçimi kullanıcıya aittir (`publish = false`,
lisans dosyası yok). Buna karşılık kullanıcı alanındaki TTS bileşenlerinin
lisansları (GPL-3.0-or-later, CC BY-NC-SA 4.0) ürün dağıtımı açısından ayrıca
değerlendirilmelidir.
