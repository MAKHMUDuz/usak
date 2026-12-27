# USAK

**Native Linux AI Agent Desktop · Rust · KDE Plasma 6 · Qt 6 + Kirigami**

<p>
  <img src="https://img.shields.io/badge/Rust-1.101%2B-000000?logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/KDE_Plasma-6.8-1d99f3?logo=kde&logoColor=white" alt="KDE Plasma 6">
  <img src="https://img.shields.io/badge/Qt-6-41cd52?logo=qt&logoColor=white" alt="Qt 6">
  <img src="https://img.shields.io/badge/Wayland-layer--shell-ffbc00" alt="Wayland layer-shell">
  <img src="https://img.shields.io/badge/testler-72%20geçti-brightgreen" alt="72 test">
</p>

> **Durum:** KDE Plasma 6 Wayland masaüstü widget'ı, yerel Türkçe konuşma
> (STT/TTS) ve OpenCode ACP v1 entegrasyonu çalışır durumda. Doğrulama
> kanıtları ve kalan manuel testler için [`docs/TESTING.md`](docs/TESTING.md)
> ve [`docs/PROJECT_STATE.md`](docs/PROJECT_STATE.md) dosyalarına bakın.

USAK, kullanıcının seçtiği CLI yapay zekâ ajanıyla (şu anda **OpenCode ACP v1**)
metin veya **yerel Türkçe ses** üzerinden iletişim kurmasını sağlayan native
bir masaüstü istemcisidir. USAK kendisi ikinci bir LLM değildir; ajanın gerçek
oturumunu, gerçek yanıtını, gerçek araç olaylarını ve oturum geçmişini koruyan
bir aktarım, ses ve masaüstü katmanıdır.

Widget sabit bir simge değil; **ruh haline ve yanıtın tepkisine göre değişen
bir karakterdir**. Tıpkı bir masaüstü arkadaşı gibi dinlerken sakinleşir,
düşünürken kafa yorar, yanıt verirken sevinir, şaşırır, reddeder ya da
"bu beni aşar" der.

## Ruh haline göre yaşayan karakterler

<table>
  <tr>
    <td align="center" width="25%">
      <img src="docs/assets/characters/normal.webp" width="180" alt="normal"><br>
      <b>Normal</b><br><sub>boşta · dinliyor</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/dusunuyorum.webp" width="180" alt="düşünüyorum"><br>
      <b>Düşünüyorum</b><br><sub>ajan çalışıyor</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/daha-fazla-dusunuyorum.webp" width="180" alt="daha fazla düşünüyorum"><br>
      <b>Daha fazla düşünüyorum</b><br><sub>uzun iş · araç çağrısı</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/ok-anlasildi.webp" width="180" alt="ok anlaşıldı"><br>
      <b>OK, anlaşıldı</b><br><sub>onay · kısa yanıt</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="25%">
      <img src="docs/assets/characters/siritmak.webp" width="180" alt="sırıtmak"><br>
      <b>Sırıtıyor</b><br><sub>neşeli · başarılı</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/aslinda-guzel-fikrim-var.webp" width="180" alt="aslında güzel fikrim var"><br>
      <b>Güzel fikrim var</b><br><sub>öneri · alternatif</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/fikrina-kabullandim.webp" width="180" alt="fikrine katılmadım"><br>
      <b>Kabul ettim ama…</b><br><sub>katılmıyor · maalesef</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/nah-yapamassin.webp" width="180" alt="nah yapamazsın"><br>
      <b>Nah yapamazsın</b><br><sub>ret · yetki yok</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="25%">
      <img src="docs/assets/characters/bu-beni-asar.webp" width="180" alt="bu beni aşar"><br>
      <b>Bu beni aşar</b><br><sub>limit · zaman aşımı</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/cildirdim.webp" width="180" alt="çıldırdım"><br>
      <b>Çıldırdım</b><br><sub>3+ araç · çok uzun yanıt</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/bilmiyorum.webp" width="180" alt="bilmiyorum"><br>
      <b>Bilmiyorum</b><br><sub>sessiz kayıt · anlamadı</sub>
    </td>
    <td align="center" width="25%">
      <img src="docs/assets/characters/bu-ne-laan.webp" width="180" alt="bu ne laan"><br>
      <b>Bu ne laan?</b><br><sub>beklenmeyen hata</sub>
    </td>
  </tr>
</table>

### Karakter akışı

```mermaid
stateDiagram-v2
    [*] --> normal
    normal --> dusunuyorum: tıkla → konuş → tekrar tıkla
    dusunuyorum --> daha_fazla_dusunuyorum: 3,5 sn+ veya araç çağrısı
    dusunuyorum --> tepki: yanıt hazır
    daha_fazla_dusunuyorum --> tepki: yanıt hazır
    tepki --> normal: ~18 sn sonra
    normal --> hata: sessiz kayıt / hata
    hata --> normal: yeni tıklama
```

- **Başlangıç ve dinleme:** `normal.png` — sakin, seni dinliyor.
- **Düşünme:** `dusunuyorum.png`; iş 3,5 saniyeyi geçer veya araç çağrısı
  görülürse `daha fazla dusunuyorum.png`.
- **Yanıtın ruh hali:** Ajanın son yanıtı ve kullanılan araç sayısına göre
  deterministik seçim yapılır:

| Tetikleyici | Karakter |
| --- | --- |
| `yapamam`, `mümkün değil`, `yetkim yok`, `izin verilmedi` | `nah yapamassin.png` |
| `limit`, `zaman aşımı`, `başarısız`, `hata`, `kapsam dışı` | `bu beni asar.png` |
| `öneri`, `fikir`, `alternatif`, `plan` | `aslinda guzel fikrim var.png` |
| `katılmıyorum`, `yanlış`, `eksik`, `maalesef`, `ancak` | `fikrina kabullandim ama hic hos olmadi.png` |
| 3+ araç çağrısı veya 900+ karakter yanıt | `cildirdim.png` |
| `merhaba`, `teşekkür`, `harika`, `başardı`, `tamamlandı` | `siritmak.png` |
| `tamam`, `peki`, `evet`, `ok` veya kısa yanıt (≤40 karakter) | `ok anlasildi.png` |
| Boş yanıt | `bilmiyorum.png` |

- **Hatalar:** Sessiz kayıt / STT hatası → `bilmiyorum.png`; diğer hatalar →
  `bu ne laan.png`.
- Seçilen tepki karakteri yaklaşık 18 sn kalır; yeni dinleme, yeni görev veya
  hata geldiğinde temizlenir.

> Galerideki kartlar `docs/assets/characters/` altındaki optimize edilmiş
> WebP önizlemelerdir. Uygulama çalışma zamanında kullanıcının kendi PNG
> klasörünü kullanır (aşağıdaki "Karakter görselleri" bölümü).

## Mevcut durum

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
  - **Sesli acil durdurma (safeword):** nihai transkript tam olarak `dur`,
    `dur dur`, `dur dur dur`, `durdur`, `iptal`, `iptal et`, `stop`,
    `stop stop`, `kes`, `sus` veya `sessiz ol` ise ajan ve ses anında durdurulur
    (`chat.cancel` + `audio.stop`); ajan yanıtına/seslendirmeye verilmez.
- `usak-desktop`: Qt 6 + QML + Kirigami; `DaemonBridge` sağlık probe'u ve
  `WorkspaceBridge` (arka plan istek/olay işçileri, JSON property'ler,
  invokable komutlar).
  - **Masaüstü widget'ı (varsayılan açılış):** Uygulama normal pencere olarak
    değil, **KDE Wayland layer-shell** (`org.kde.layershell`, `LayerOverlay`)
    ile sağ kenarda, diğer pencerelerin üstünde duran şeffaf bir widget
    olarak açılır. **Varsayılan görünüm `Karakterler`**: kullanıcının karakter
    klasöründeki PNG'ler aynı widget boyutunda, **çerçevesiz/arka plansız**
    gösterilir. Saydam kenar boşlukları kırpılıp tüm karakterler aynı görsel
    yüksekliğe ölçeklenir (boyut zıplaması olmaz).
  - **Duruma göre karakter:** Aşağıdaki galeri ve akıştaki gibi boşta
    `normal`, düşünürken `dusunuyorum` / `daha fazla dusunuyorum`, yanıt ve
    hatalarda tepkiye uygun karakter seçilir. Diğer görünümler: Orb, Arch,
    Kuru Kafa, Mikrofon, özel PNG/SVG/WebP/GIF.
  - **Dikte mantığı + global kısayol:** Widget'a bir kez tıklayınca dinleme
    başlar, ikinci tıklayınca kayıt biter ve transkript ajana gönderilir
    (aynı mantık Sohbet sayfasındaki mikrofon için de geçerli). Herhangi bir
    penceredeyken **Ctrl+Alt+U** aynı işi yapar (KDE KGlobalAccel; System
    Settings → Shortcuts'tan değiştirilebilir; `usak-desktop --toggle-listen`
    da aynı komutu çalıştırır). Dinlerken halkalar + "Dinliyorum…" / geçici
    transkript; ajan konuşurken kıvılcımlar ve **o an okunan cümle** altta
    kontur gölgeli küçük yazı olarak görünür (çerçeve/kutu yok). **Sağ tık:**
    Ayarlar / Sohbeti Aç / Çıkış. Ayarlar veya sohbet penceresini kapatmak
    uygulamayı durdurmaz, yalnızca gizler.
  - **Widget ayarları:** Görünüm, boyut, sağ boşluk (8–96 px), dikey konum
    (üst/orta/alt), etkin ekran takibi, küçük yazılar ve hareket azaltma
    `$XDG_CONFIG_HOME/USAK/usak-desktop.conf` içinde saklanır (ADR 0009,
    ADR 0010).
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
    tamamen şeffaf çizilir; sistem/KWin ayarı değiştirilmez. Pencere
    dikdörtgeni içindeki şeffaf alanlar fare girişini yakalar (input region
    maskesi yok).

### Karakter görselleri

Karakter PNG'leri depoya dahil edilmez; kullanıcının kendi klasöründen okunur.
Klasör şu sırayla aranır:

1. `USAK_CHARACTERS_DIR`
2. `$XDG_DATA_HOME/usak/karakterler`
3. `$HOME/.local/share/usak/karakterler`
4. `$HOME/.config/usak/karakterler`
5. Proje kökü `karakterler/` (depo dışı, `.gitignore` içinde)
6. Çalışma dizini `karakterler/`

Beklenen dosya adları: `normal.png`, `dusunuyorum.png`,
`daha fazla dusunuyorum.png`, `bilmiyorum.png`, `bu ne laan.png`,
`bu beni asar.png`, `nah yapamassin.png`, `siritmak.png`,
`ok anlasildi.png`, `aslinda guzel fikrim var.png`,
`fikrina kabullandim ama hic hos olmadi.png`, `cildirdim.png`.
Eksik dosya `normal.png`'ye, o da yoksa `orb` görünümüne düşer. Klasör
bulunamazsa widget `orb` görünümüyle açılır. README'deki WebP kartlar yalnızca
tanıtım önizlemesidir; çalışma zamanı her zaman yukarıdaki klasörlerdeki ham
PNG'leri okur ve saydam kenar boşluklarını kırpıp tüm karakterleri aynı görsel
yüksekliğe ölçekler. Yeni bir PNG eklendiğinde ölçü otomatik hesaplanır;
ölçülemezse kare kutuya sığdırma yedeği kullanılır.

### Açıkça doğrulanmayanlar

- Gerçek fare tıklamasıyla widget toggle'ı, sağ tık menüsü tıklaması ve ayar
  penceresini kapatma davranışı manuel kullanıcı testi bekliyor (QML offscreen
  yüklendi, köprü gerçek daemon'a bağlandı; `Ctrl+Alt+U` `ydotool` ile
  doğrulandı).
- Gerçek OpenCode **izin diyaloğu** tetiklenmedi (izin kapısı kod + IPC
  testiyle mevcut; otomatik onay yok).
- Ajan hâlâ üretirken barge-in / "Dur, dosyayı değiştirme" senaryosu test
  edilmedi.
- Fiziksel mikrofonla kontrollü kullanıcı komutu testi yok; varsayılan
  mikrofonla ortam konuşması gerçek STT'den geçti, kontrollü Türkçe sesli
  turlar geçici PipeWire loopback + Piper WAV enjeksiyonuyla doğrulandı.
- Eko iptali yok (kayıt başlarken oynatma durdurulur); TTS her yanıtı
  seslendirir; TTS lisansı ticari dağıtıma uygun değil (aşağıya bakın).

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
- `pipewire` (`pw-record`, `pw-play`, `wpctl`, `pw-loopback`)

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
kurulu/kimlik doğrulanmış olmalıdır. Ayrıntılı test matrisi ve E2E kanıtları:
[`docs/TESTING.md`](docs/TESTING.md).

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
belirir ve ilk açılışta otomatik OpenCode oturumu hazırlanır (çalışma klasörü
için Ajanlar sayfası kullanılabilir).

3. Kullanım:
   - Widget'a bir kez tıklayın (veya herhangi bir yerde **Ctrl+Alt+U**):
     dinleme başlar; Türkçe konuşup tekrar tıklayın (veya Ctrl+Alt+U):
     kayıt bitirilip transkript ajana gönderilir ve yanıt seslendirilir.
   - "Sesi Durdur" yalnızca sesi keser; "Ajanı Durdur" turu iptal eder.
   - Ayarlar/sohbet penceresi için widget'a **sağ tık → Ayarlar** veya
     **Sohbeti Aç**. Kapatmak uygulamayı durdurmaz; çıkış için **Sağ tık →
     Çıkış**.

## Belgeler

- [`docs/PROJECT_STATE.md`](docs/PROJECT_STATE.md) — güncel durum ve eksikler
- [`docs/TESTING.md`](docs/TESTING.md) — test matrisi ve gerçek E2E kanıtları
- [`docs/PHASE2_3_REPORT.md`](docs/PHASE2_3_REPORT.md) — PHASE 2+3 tarihsel final raporu
- [`docs/OPENCODE_INTEGRATION.md`](docs/OPENCODE_INTEGRATION.md) — ACP/OpenCode entegrasyonu
- [`docs/VOICE_ARCHITECTURE.md`](docs/VOICE_ARCHITECTURE.md) — yerel ses hattı
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — genel mimari
- [`docs/PROTOCOLS.md`](docs/PROTOCOLS.md) — IPC protokolü v1 (genişletilmiş)
- [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) — gerçek ölçümler
- [`docs/SECURITY_MODEL.md`](docs/SECURITY_MODEL.md) — güvenlik modeli
- [`docs/DEPENDENCY_AUDIT.md`](docs/DEPENDENCY_AUDIT.md) — bağımlılıklar/lisanslar
- [`docs/ROADMAP.md`](docs/ROADMAP.md) — faz durumu
- [`docs/QUALITY_STANDARD.md`](docs/QUALITY_STANDARD.md) — kalite ölçütleri
- [`docs/adr/`](docs/adr/) — ADR 0001–0010 (widget: 0009, karakter/dikte: 0010)
- [`docs/ENVIRONMENT_AUDIT.md`](docs/ENVIRONMENT_AUDIT.md) — tarihsel PHASE 0 kaydı

## Lisans durumu

USAK kendi kodu için lisans seçimi kullanıcıya aittir (`publish = false`,
lisans dosyası yok). Buna karşılık kullanıcı alanındaki TTS bileşenlerinin
lisansları (GPL-3.0-or-later, CC BY-NC-SA 4.0) ürün dağıtımı açısından ayrıca
değerlendirilmelidir.
