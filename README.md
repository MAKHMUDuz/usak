# USAK

**Native Linux AI Agent Desktop · Rust · Qt 6 QML · KDE Plasma 6 / Wayland / X11**

<p>
  <img src="https://img.shields.io/badge/Rust-1.101%2B-000000?logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/KDE_Plasma-6.8-1d99f3?logo=kde&logoColor=white" alt="KDE Plasma 6">
  <img src="https://img.shields.io/badge/Qt-6-41cd52?logo=qt&logoColor=white" alt="Qt 6">
  <img src="https://img.shields.io/badge/Wayland-layer--shell-ffbc00" alt="Wayland layer-shell">
  <img src="https://img.shields.io/badge/Linux-Wayland%20%2B%20X11-1d99f3" alt="Wayland ve X11">
  <img src="https://img.shields.io/badge/testler-98%20geçti-brightgreen" alt="98 test">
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
    TTS metni konuşma için normalize edilir (sayı, yüzde, para, saat,
    kısaltma, birim, URL); cümleler oynatma sırasında önceden sentezlenir
    (prefetch) ve cümleler arasında sentez boşluğu oluşmaz.
  - **Sesli acil durdurma (safeword):** nihai transkript tam olarak `dur`,
    `dur dur`, `dur dur dur`, `durdur`, `iptal`, `iptal et`, `stop`,
    `stop stop`, `kes`, `sus` veya `sessiz ol` ise ajan ve ses anında durdurulur
    (`chat.cancel` + `audio.stop`); ajan yanıtına/seslendirmeye verilmez.
  - **Hızlı sesli komutlar (model çağrısı yok):** `sesi durdur`, `sesi kes`,
    `sesi kapat`, `sesi sustur`, `sessize al` → TTS oynatmasını durdurur;
    `kaydı iptal et`, `kaydı sil`, `kaydı gönderme`, `bunu gönderme`,
    `gönderme`, `mikrofonu kapat` → transkripti ajana göndermeden atar.
    Ajan konuşurken de kayıt başlatılabilir (barge-in): dinlemeyi açıp komutu
    söyleyip bitirmeniz yeterli.
  - **Teşhis:** `usakd doctor [--json]` yapılandırma, daemon, görüntü sunucusu,
    masaüstü, OpenCode, STT, TTS, PipeWire ve karakter klasörünü kontrol eder;
    eksikler için düz Türkçe öneri verir.
- `usak-desktop`: Qt 6 + QML (Kirigami zorunlu değil); `DaemonBridge` sağlık
  probe'u, `WorkspaceBridge` (arka plan istek/olay işçileri, JSON property'ler,
  invokable komutlar) ve `PlatformBridge` (widget arka ucu seçimi).
  - **Masaüstü widget'ı (varsayılan açılış):** Wayland'da layer-shell mevcutsa
    (`org.kde.layershell`, KDE Plasma, Hyprland/wlroots, ...) **layer-shell
    `LayerOverlay`** ile sağ kenarda, diğer pencerelerin üstünde duran şeffaf
    widget açılır. X11, GNOME veya layer-shell eklentisi yoksa otomatik olarak
    **çerçevesiz, her zaman üstte, odak çalmayan normal pencere** yedeğine
    düşülür (`USAK_WIDGET_BACKEND=fallback|layer-shell` ile zorlanabilir).
    Tema renkleri Qt sistem paletinden gelir (`UsakTheme.qml`); KDE QML
    bileşenleri gerekmez. **Varsayılan görünüm `Karakterler`**: kullanıcının karakter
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
    penceredeyken **Ctrl+Alt+U** aynı işi yapar: önce XDG Desktop Portal
    `GlobalShortcuts`, portal yoksa KDE `KGlobalAccel`; ikisi de yoksa
    masaüstü ayarlarından `usak-desktop --toggle-listen` komutuna bağlanabilir.
    Dinlerken halkalar + "Dinliyorum…" / geçici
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
  - KDE Wayland'da widget, KWin Glass efekti (`BlurNonMatching=true`) altında
    bile `scope: "dock"` + `layer: Overlay` sayesinde cam çerçeve/blur olmadan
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
- KDE dışı masaüstleri (GNOME, XFCE, Cinnamon, MATE, COSMIC, Hyprland, Sway)
  gerçek oturumda test edilmedi; yedek pencere ve `PlatformBridge` seçimi
  offscreen test + sahte D-Bus portal testiyle doğrulandı.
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
- `qt6-base` (`Qt6Core`, `Qt6Gui`, `Qt6DBus` geliştirme dosyaları dahil),
  `qt6-declarative`, `qt6-svg`, `qt6-wayland`
- `gcc` / `g++`, `cmake`, `ninja`, `pkg-config` (Qt6 yolları ve Qt6 `moc`
  `pkg-config`/`qmake6` ile bulunur; `kirigami` gerekmez)
- İsteğe bağlı: `layer-shell-qt` (Wayland layer-shell; yoksa yedek pencere),
  `qqc2-desktop-style` (KDE Quick Controls görünümü; yoksa Fusion),
  KF6 `KGlobalAccel` (`libKF6GlobalAccel.so` + başlıklar; yalnızca portal
  yoksa kullanılan KDE kısayol yedeği; yoksa KDE'siz derlenir),
  `breeze-icons` (standart Qt denetim simgeleri)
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
  değiştirilebilir. Prosodi ayarları: `USAK_PIPER_LENGTH_SCALE` (0.5–2.0;
  varsayılan 1.0), `USAK_PIPER_NOISE_SCALE` (0–1.5; varsayılan 0.667),
  `USAK_PIPER_NOISE_W_SCALE` (0–1.5; varsayılan 0.8).
- Sağlayıcı seçimi (`USAK_TTS_PROVIDER`): `piper` (varsayılan, yerel) veya
  `openai` (opt-in OpenAI uyumlu HTTP TTS). OpenAI için `OPENAI_API_KEY` veya
  `USAK_OPENAI_API_KEY` gerekir; `USAK_OPENAI_TTS_BASE_URL`,
  `USAK_OPENAI_TTS_MODEL` (`gpt-4o-mini-tts`), `USAK_OPENAI_TTS_VOICE`
  (`nova`) ve isteğe bağlı `USAK_OPENAI_TTS_INSTRUCTIONS` kullanılabilir;
  verilmezse doğal/sıcak/duygulu Türkçe okuma yönlendirmesi kullanılır.
  Bulut sağlayıcı yalnızca açıkça seçilirse çalışır; yanıt metni o sağlayıcıya
  gider (ADR 0013).
- `edge` / `edge-tts` / `microsoft` (opt-in Microsoft Edge neural TTS;
  anahtar gerekmez, metin Microsoft çevrimiçi servisine gider):
  `USAK_EDGE_PYTHON` (varsayılan `python3`), `USAK_EDGE_PYTHONPATH`
  (`edge_tts` paketini içeren dizin), `USAK_EDGE_VOICE` (varsayılan
  `tr-TR-EmelNeural`; alternatif `tr-TR-AhmetNeural`), `USAK_EDGE_RATE`
  (varsayılan `+0%`). `ffmpeg` gerekir. Kurulum için aşağıdaki Edge TTS
  bölümüne bakın (ADR 0014).

> **TTS lisans uyarısı:** `piper-tts` (`piper1-gpl`) **GPL-3.0-or-later**;
> `tr_TR-dfki-medium` ses modeli **CC BY-NC-SA 4.0** (ticari kullanıma uygun
> değil). Bileşenler ayrı süreçte kullanıcı alanından çağrılır, USAK
> tarafından bağlanmaz/dağıtılmaz. Ayrıntı: ADR 0008.

### Edge neural TTS kurulumu (opsiyonel)

Anahtar gerektirmez, ancak metin Microsoft'un çevrimiçi TTS servisine gider ve
`ffmpeg` gerekir. Python paketi kullanıcı alanındaki bir venv'e kurulur:

```bash
python3 -m venv ~/.local/share/usak/edge-venv
~/.local/share/usak/edge-venv/bin/pip install edge-tts

export USAK_TTS_PROVIDER=edge
export USAK_EDGE_PYTHONPATH="$(~/.local/share/usak/edge-venv/bin/python -c 'import sysconfig; print(sysconfig.get_paths()["purelib"])')"
cargo run -p usakd
```

Başka terminalde `cargo run -p usak-desktop`. Erkek neural ses için
`USAK_EDGE_VOICE=tr-TR-AhmetNeural` kullanın.

## Derleme ve test

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p usakd -p usak-desktop -p usak-mcp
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

`QT_QUICK_CONTROLS_STYLE` ayarlı değilse KDE masaüstünde `org.kde.desktop`,
diğerlerinde `Fusion` kullanılır. Wayland'da layer-shell varsa widget sağ
kenarda layer-shell yüzeyi olarak; X11/GNOME'da çerçevesiz, her zaman üstte,
odak çalmayan normal pencere olarak açılır (`USAK_WIDGET_BACKEND=fallback`
veya `layer-shell` ile zorlanabilir). İlk açılışta otomatik OpenCode oturumu
hazırlanır (çalışma klasörü için Ajanlar sayfası kullanılabilir).

3. Kullanım:
   - Widget'a bir kez tıklayın (veya herhangi bir yerde **Ctrl+Alt+U**):
     dinleme başlar; Türkçe konuşup tekrar tıklayın (veya Ctrl+Alt+U):
     kayıt bitirilip transkript ajana gönderilir ve yanıt seslendirilir.
   - "Sesi Durdur" yalnızca sesi keser; "Ajanı Durdur" turu iptal eder.
   - Ayarlar/sohbet penceresi için widget'a **sağ tık → Ayarlar** veya
     **Sohbeti Aç**. Kapatmak uygulamayı durdurmaz; çıkış için **Sağ tık →
     Çıkış**.

### Teşhis: `usakd doctor`

```bash
cargo run -p usakd -- doctor          # insan okunur rapor
cargo run -p usakd -- doctor --json   # makine okunur JSON
```

Çıkış kodu yalnızca `fail` kontrol varsa 1'dir; daemon'ın kapalı olması veya
KDE dışı masaüstü uyarıdır. Doctor hiçbir ayarı/dosyayı değiştirmez.

### MCP sunucusu: dış ajanlar USAK'ı kullanabilsin

`usak-mcp`, aynı kullanıcının `usakd` socket'ine bağlanan **stdio MCP
sunucusudur** (ağ portu açmaz). Claude Code, Codex, Cursor gibi MCP
istemcilerine `command` olarak `usak-mcp` ikilisini verin:

```bash
cargo build -p usak-mcp
```

```json
{
  "mcpServers": {
    "usak": {
      "command": "/path/to/usak/target/release/usak-mcp"
    }
  }
}
```

Araçlar: `usak_status`, `usak_list_sessions`, `usak_resume_session`,
`usak_get_history`, `usak_send_message`, `usak_toggle_listen`, `usak_cancel`,
`usak_stop_audio`. Ajanın izin kapısı ve masaüstü onayları değişmez.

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
- [`docs/adr/`](docs/adr/) — ADR 0001–0014 (widget: 0009, karakter/dikte: 0010, doctor/MCP: 0011, doğal TTS: 0012–0014)
- [`docs/ENVIRONMENT_AUDIT.md`](docs/ENVIRONMENT_AUDIT.md) — tarihsel PHASE 0 kaydı

## Lisans durumu

USAK kendi kodu için lisans seçimi kullanıcıya aittir (`publish = false`,
lisans dosyası yok). Buna karşılık kullanıcı alanındaki TTS bileşenlerinin
lisansları (GPL-3.0-or-later, CC BY-NC-SA 4.0) ürün dağıtımı açısından ayrıca
değerlendirilmelidir.
