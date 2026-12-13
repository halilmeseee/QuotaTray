# QuotaTray

[English](#english) · [Türkçe](#türkçe)

![QuotaTray dark theme](docs/screenshot-dark.png)

## English

QuotaTray is a small Windows 10/11 system tray app (Tauri v2, Rust) that shows how much of your Claude Code, Gemini CLI (Antigravity) and Codex CLI quota you have used, as three ring gauges. It reads local files only. No network, no cookies, no browser sessions.

![QuotaTray light theme, Turkish UI](docs/screenshot-light.png)

### Features

- Three ring gauges with the session percentage in the center. The ring turns amber at 80% and red at 100%; the number keeps counting past 100%.
- Frameless, draggable, rounded window. `×` hides it to the tray, `—` minimizes, `↻` refreshes.
- Tray left click opens the window. Right click opens a small menu with the colored percentages of the installed tools and `Exit`.
- Dark, Light and System themes. Turkish and English UI (`TR | EN` switch, default follows the system language).
- Optional auto refresh (15 s or 30 s) and a "Show tokens" view (spent / left, 7-day total, input / output / cache).
- Tools that are not installed are shown as inactive.
- The window stops rendering while hidden. Counters and the tray tooltip still refresh in the background.

### What it reads

Everything is read-only. Only numeric counters and timestamps are parsed; prompt and conversation text is never kept.

| Tool | Source |
| --- | --- |
| Claude Code | `~/.claude/projects/*/*.jsonl`, only lines with a `usage` object (`input_tokens`, `output_tokens`, `cache_read_input_tokens`, `cache_creation_input_tokens`) |
| Gemini CLI / Antigravity | `~/.gemini/antigravity-cli/conversations/*.db`, opened read-only; user prompts are counted |
| Codex CLI | `~/.codex/sessions/**/*.jsonl`, `token_count` events |

Sessions started from other tools (for example T3 Code) write to the same folders and are counted too.

### How usage is calculated

- **Claude Code**: current rolling 5-hour block. Counts input, output and cache-creation tokens; cache reads are shown in the details but not counted toward the percentage. The 7-day total uses the same formula.
- **Gemini CLI**: user prompts in the last 24 hours. Model and tool steps inside an agent run are not counted. The token fields in the database are undocumented, so only requests are shown.
- **Codex CLI**: tokens of the latest session. If the session file contains a rate-limit percentage, that value is used.

The limits are not available locally, so they are configurable. Edit `config.json` and the app picks it up on the next refresh:

`%APPDATA%\com.halilmeseee.quotatray\config.json`

```json
{
  "theme": "system",
  "lang": "auto",
  "auto_refresh": true,
  "refresh_secs": 30,
  "show_tokens": false,
  "claude_session_tokens": 500000,
  "gemini_daily_requests": 500,
  "codex_session_tokens": 200000
}
```

`theme`: `system`, `dark`, `light`. `lang`: `auto`, `tr`, `en`.

### Install

Windows 10 and 11 only. Download `QuotaTray_Setup.exe` from the [releases page](https://github.com/halilmeseee/QuotaTray/releases) and run it. It installs per user (no administrator rights) and can add QuotaTray to Windows startup. Startup launches hidden in the tray. Uninstall from Settings > Apps > Installed apps. The uninstaller asks whether to keep your settings. A portable `QuotaTray.exe` is also attached to each release. The binaries are not code-signed, so SmartScreen may show a warning.


### Build from source

Requirements:

- Rust (stable).
- MSVC Build Tools and the WebView2 runtime (included in Windows 11). Inno Setup 6 for the installer.

```sh
cargo install tauri-cli --version "^2" --locked   # once
cargo tauri build
```

The binary is `src-tauri/target/release/quotatray.exe`. Plain `cargo build --release --manifest-path src-tauri/Cargo.toml` works too. No Node or Python is needed.

Installer:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build.ps1   # dist\QuotaTray_Setup.exe
```

Run the app with `--hidden` to start in the tray without opening the window.

To regenerate the icons from a source image: `powershell -File scripts/make-icons.ps1 -SourcePath <logo.jpeg>`.

### Project layout

```text
ui/            HTML, CSS and JS frontend (no dependencies, no build step)
src-tauri/     Rust backend: readers, tray, window handling
scripts/       Icon and build scripts
installer/     Inno Setup script
docs/          Screenshots
```

## Türkçe

QuotaTray, yalnızca Windows 10/11 için sunulan ve Claude Code, Gemini CLI (Antigravity) ve Codex CLI kotanızın ne kadarını kullandığınızı üç halka göstergesiyle gösteren küçük bir sistem tepsisi uygulamasıdır (Tauri v2, Rust). Yalnızca yerel dosyaları okur. İnternet isteği, cookie veya tarayıcı oturumu kullanmaz.

### Özellikler

- Ortasında oturum yüzdesi olan üç halka. Halka %80'de kehribar, %100'de kırmızı olur; sayı 100'ün üzerinde de artmaya devam eder.
- Çerçevesiz, sürüklenebilir, yuvarlatılmış pencere. `×` tepsiye gizler, `—` küçültür, `↻` yeniler.
- Tepsi ikonuna sol tık pencereyi açar. Sağ tık, kurulu araçların renkli yüzdelerini ve `Çıkış` düğmesini içeren küçük bir menü açar.
- Koyu, Açık ve Sistem teması. Türkçe ve İngilizce arayüz (`TR | EN` anahtarı, varsayılan sistem dilidir).
- İsteğe bağlı otomatik yenileme (15 sn veya 30 sn) ve "Tokenleri göster" görünümü (harcanan / kalan, 7 günlük toplam, giriş / çıkış / önbellek).
- Kurulu olmayan araçlar pasif görünür.
- Pencere gizliyken arayüz çizilmez. Sayaçlar ve tepsi ipucu arka planda yenilenmeye devam eder.

### Neyi okur

Tüm okumalar salt-okunurdur. Yalnızca sayısal sayaçlar ve zaman damgaları işlenir; istem ve sohbet metinleri tutulmaz.

| Araç | Kaynak |
| --- | --- |
| Claude Code | `~/.claude/projects/*/*.jsonl`, yalnızca `usage` içeren satırlar |
| Gemini CLI / Antigravity | `~/.gemini/antigravity-cli/conversations/*.db`, salt-okunur açılır; kullanıcı istekleri sayılır |
| Codex CLI | `~/.codex/sessions/**/*.jsonl`, `token_count` olayları |

Başka araçlardan (örneğin T3 Code) başlatılan oturumlar aynı klasörlere yazdığı için onlar da sayılır.

### Kullanım nasıl hesaplanır

- **Claude Code**: güncel 5 saatlik kayan blok. Giriş, çıkış ve önbellek oluşturma tokenleri sayılır; önbellek okumaları ayrıntıda görünür ama yüzdeye katılmaz. 7 günlük toplam aynı formülle hesaplanır.
- **Gemini CLI**: son 24 saatteki kullanıcı istekleri. Ajanın iç model ve araç adımları sayılmaz. Veritabanındaki token alanları belgelenmediği için yalnızca istek sayısı gösterilir.
- **Codex CLI**: son oturumun tokenleri. Oturum dosyasında limit yüzdesi varsa o değer kullanılır.

Limitler yerelde bulunmadığı için ayarlanabilir. `config.json` dosyasını düzenleyin; uygulama bir sonraki yenilemede okur:

`%APPDATA%\com.halilmeseee.quotatray\config.json`

Anahtarlar yukarıdaki İngilizce bölümdeki örnekle aynıdır. `theme`: `system`, `dark`, `light`. `lang`: `auto`, `tr`, `en`.

### Kurulum

Yalnızca Windows 10 ve 11. [Releases sayfasından](https://github.com/halilmeseee/QuotaTray/releases) `QuotaTray_Setup.exe` dosyasını indirip çalıştırın. Kullanıcı bazlı kurulur (yönetici hakkı gerekmez) ve istenirse Windows başlangıcına eklenir. Başlangıçta tepsiye gizli açılır. Kaldırmak için Ayarlar > Uygulamalar > Yüklü uygulamalar bölümünü kullanın; kaldırıcı ayarlarınızı koruyup korumayacağını sorar. Her sürümde taşınabilir `QuotaTray.exe` de bulunur. İkili dosyalar imzalı değildir, SmartScreen uyarı gösterebilir.


### Kaynaktan derleme

Gereksinimler:

- Rust (stable).
- MSVC Build Tools ve WebView2 çalışma zamanı (Windows 11'de hazır gelir). Kurulum paketi için Inno Setup 6.

```sh
cargo install tauri-cli --version "^2" --locked   # bir kez
cargo tauri build
```

Çıktı `src-tauri/target/release/quotatray.exe`. `cargo build --release --manifest-path src-tauri/Cargo.toml` de çalışır. Node veya Python gerekmez.

Kurulum paketi: `powershell -ExecutionPolicy Bypass -File scripts/build.ps1` komutu `dist\QuotaTray_Setup.exe` üretir. Uygulamayı `--hidden` ile başlatırsanız pencere açılmadan tepsiye gizli başlar.

## Author / Geliştirici

Halil Meşe · [GitHub](https://github.com/halilmeseee/QuotaTray) · [halilmeseee.dev](https://halilmeseee.dev)

## License / Lisans

MIT, see [LICENSE](LICENSE).
