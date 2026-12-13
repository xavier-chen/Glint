<p align="center">
  <img src="assets/glint.svg" width="68" alt="">
</p>

<h1 align="center">Glint</h1>

<p align="center">
  Select text to copy, translate, search, or open a link.<br>
  If the text is part of an image, capture it with screen OCR.
</p>

<p align="center">
  <img src="docs/images/toolbar.png" width="552" alt="Glint's Orbit toolbar with Copy, Paste, Select all, Translate, Open link, Search, and More">
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#shortcuts">Shortcuts</a> ·
  <a href="#offline-setup">Offline setup</a> ·
  <a href="#plugins">Plugins</a> ·
  <a href="#privacy">Privacy</a>
</p>

Glint is a desktop tray app built with Rust and Slint. A small, frameless toolbar appears next to your selection and disappears after a few seconds. Select a phrase to look it up, a domain to open it, or a block of JSON to format it. The translation worker loads its models on demand and exits when the job finishes.

## Quick start

Build from source with a recent stable Rust toolchain (1.95 or newer). The toolbar works without a translation service, Python environment, or OCR engine. Set up those features separately under [Offline setup](#offline-setup) or [Service options](#service-options).

```sh
git clone https://github.com/xavier-chen/Glint.git
cd Glint
```

### Linux · GNOME

Use a desktop session with X11 or XWayland, a session bus, and a StatusNotifier host such as Ubuntu AppIndicators. The build needs a C toolchain, pkg-config, and Fontconfig development headers. On Ubuntu, install the build and runtime dependencies with the following command.

```sh
sudo apt install build-essential pkg-config libfontconfig1-dev libx11-6 \
  libxkbcommon-x11-0 libxrandr2 libxi6 libxcursor1 python3-gi
```

```sh
cargo build --release --locked
bash scripts/install-linux.sh --gnome-keys
"$HOME/.local/bin/glint" --settings
```

The installer adds a launcher for your user account. Omit `--gnome-keys` to skip shortcut registration. Glint leaves existing custom bindings in place and does not enable login startup. To remove the app and its GNOME shortcuts while keeping preferences, plugins, and models, run `bash scripts/uninstall-linux.sh`.

### Windows and macOS

| Platform | Build and launch | Desktop integration |
| --- | --- | --- |
| Windows x64 | Build with `cargo build --release --locked` in a Rust MSVC environment. Run `target\release\glint.exe`. | UI Automation reads selections. Region capture uses Windows PowerShell and Windows Forms. |
| macOS | Install the Xcode command line tools and run `bash scripts/build-macos.sh`. Open `dist/Glint.app`. | The script signs the app locally. Grant Accessibility and Screen Recording access for selection and capture. |

**Verification for 0.6.0** · Tested on Ubuntu with GNOME and XWayland. The Windows x64 build was cross-compiled with the GNU toolchain. The macOS Apple Silicon target passed `cargo check`. Native Windows and macOS sessions still need testing.

## Your first selection

1. Open **Preferences → Toolbar** from the tray and choose **Try toolbar**. Switch the preview from **Text** to **Link** to see the contextual **Open link** button.
2. Choose one of nine themes. Drag buttons to change their order, then choose side-by-side labels, stacked labels, or **Icons only**. The magnifying glass always searches Google and the three dots open additional actions.
3. Select text in an editor. Choose **Copy** to keep it on the clipboard, or **Translate** to open the editable workspace. Closing Preferences leaves Glint in the tray.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/preferences-dark.png">
    <img src="docs/images/preferences.png" width="800" alt="Glint Preferences with the Orbit toolbar, appearance switch, button order, and auto-hide controls">
  </picture>
</p>

**Appearance** · Use the selector above Language in the Preferences sidebar. **System** follows your desktop by default, including changes while Glint is open. **Light** and **Dark** keep Preferences and the workspace in the chosen mode across restarts. The selection toolbar keeps its own theme. [Light preview](docs/images/preferences.png) · [Dark preview](docs/images/preferences-dark.png)

**Language** · Glint starts in English. Select **中文** under **Language** in the lower-left corner of Preferences to [switch to Simplified Chinese](docs/images/preferences-zh-CN.png). The interface and tray menu update immediately. Glint remembers the choice independently of your translation target and OCR languages.

<p align="center">
  <img src="docs/images/compact.png" width="256" alt="Icons-only toolbar for a selected link"><br>
  <sub>Icons only keeps the same button order and restores your previous label layout when switched off.</sub>
</p>

## Shortcuts

| Action | GNOME and Windows | macOS |
| --- | --- | --- |
| Capture text from a screen region | `Ctrl+Alt+O` | `⌘⇧O` |
| Show the toolbar for clipboard text | `Ctrl+Alt+G` | `⌘⇧G` |
| Translate clipboard text | `Ctrl+Alt+Y` | `⌘⇧Y` |

On GNOME, drag over the text in the system screenshot picker. Press **Enter** to confirm or **Esc** to cancel. The recognized text opens in the workspace for editing, copying, or translation. Screen capture requires a working desktop screenshot portal. On Windows and macOS, the shortcuts are active while Glint is running.

**If the toolbar does not appear**, copy the text and use the clipboard shortcut. Some browsers, terminals, canvases, and remote desktops expose limited selection information. Glint uses AT-SPI and X11 PRIMARY on Linux and needs XWayland in a Wayland session. Paste and Select all also depend on the target app's editing support.

## Offline setup

Glint defaults to local processing. OCR and translation are independent, so you can install either component. The source tree contains no model weights.

### Screen OCR

Install Tesseract with the English (`eng`) and Simplified Chinese (`chi_sim`) language packs. On Ubuntu, run `sudo apt install tesseract-ocr tesseract-ocr-eng tesseract-ocr-chi-sim`. Choose **Preferences → Screen OCR** to recognize English, Chinese, or both together.

### English ↔ Chinese translation

For a Linux installation, quit Glint from the tray first. Install `python3-venv` if needed, then run the following commands from the checkout.

```sh
base="$HOME/.local/share/glint"
python3 -m venv "$base/translate"
"$base/translate/bin/python" -m pip install -r scripts/requirements.txt
"$base/translate/bin/python" scripts/models.py "$base/models"
"$HOME/.local/bin/glint" --settings
```

The [model installer](scripts/models.py) downloads two Argos Translate 1.9 packages, checks each SHA-256 digest, and extracts the models with their attribution files. The [worker](scripts/translate.py) uses CTranslate2 and SentencePiece on the CPU. Once installed, translation works offline.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/translation-dark.png">
    <img src="docs/images/translation.png" width="480" alt="Offline translation from English into Simplified Chinese with editable source and result fields">
  </picture>
</p>

For a manual installation on any platform, use the same Python requirements and model installer. Set `GLINT_PYTHON` to the environment's Python executable, `GLINT_MODELS` to the directory containing both extracted model folders, and `GLINT_TESSERACT` to the OCR executable if it is outside `PATH`. The Linux launcher detects the installation paths above automatically.

## Service options

Choose a provider in **Preferences → Translate** or **Preferences → Screen OCR**. Self-hosted translation services accept HTTPS endpoints or local HTTP endpoints on `localhost` and `127.0.0.1`.

| Service | Configuration |
| --- | --- |
| DeepL | Enter a Free or Pro API key. Glint selects the endpoint from the key. |
| LibreTranslate | Set the full `/translate` URL and an API key if your instance requires one. |
| Ollama | Supply the `/api/generate` URL and the name of an installed model. |
| OpenAI-compatible API | Supply the full Chat Completions URL, model name, and key if required. |
| OCR.Space | Select cloud OCR and enter an OCR.Space key. |

Translation targets include English, Simplified Chinese, Japanese, Korean, and French, subject to provider support. **Auto (EN/ZH)** switches between English and Chinese based on the source text.

## Plugins

[Google Search](plugins/google-search.json) and [Open link](plugins/open-link.json) each have a dedicated toolbar button. Disable either in **Preferences → Plugins**. Open link appears for a single HTTP or HTTPS address, including bare domains such as `example.com`, which open over HTTPS.

To add a web action, choose **Plugins → Open folder**, save a file named `wikipedia.json` with the content below, then click **Reload**. Select some text and choose **… → Wikipedia**.

```json
{
  "name": "Wikipedia",
  "action": "url",
  "url": "https://en.wikipedia.org/wiki/Special:Search?search={text}"
}
```

Glint percent-encodes the selection before substituting `{text}` into the HTTPS template. Use a unique name of up to 24 characters and keep the file under 8 KiB. Plugins are declarative JSON files. Local actions include `upper`, `lower`, `compact`, and `json`. See the [DuckDuckGo](plugins/duckduckgo.json), [Bing](plugins/bing-search.json), and [Baidu](plugins/baidu-search.json) examples.

## Privacy

- Glint processes selections locally and keeps no text, OCR, or translation history. The desktop screenshot service may retain captures.
- Choosing a remote translation provider sends text to that provider when you translate. Cloud OCR sends the captured image to OCR.Space when you run recognition.
- Web actions open the destination in your default browser only when clicked. Search terms and URLs can appear in browser history.
- **API keys are stored in plaintext** in `keys.json`. Exclude this file from shared backups and bug reports. Open **Preferences → Shortcuts → Config folder** to find it alongside `config.json` and `plugins/`. On Linux, the default directory is `~/.config/glint`. Set `GLINT_CONFIG_DIR` to use a different directory.

## Command line and testing

On Linux, the installed launcher forwards desktop commands to the running instance. Use `--background` to start in the tray, `--settings` for Preferences, `--work` for the workspace, and `--quit` to exit. The two commands below use the currently configured providers.

```sh
"$HOME/.local/bin/glint" --ocr-file tests/ocr-bilingual.png
printf 'Hello, world!\n' | "$HOME/.local/bin/glint" --translate
```

Run the Rust checks from the project root.

```sh
cargo fmt --check
cargo test --release --locked
cargo build --release --locked
```

On Linux, `python3 tests/x11-selection.py` drives a GTK editor and Glint on an isolated X server. It needs Xvfb, xwininfo, xprop, libXtst, and Python GObject bindings for GTK 3. Browser launches are intercepted locally. Run `bash tests/offline.sh` after installing both offline components to check bilingual OCR and translation in both directions.
