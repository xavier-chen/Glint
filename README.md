https://github.com/user-attachments/assets/466da93e-c004-4baf-a4ef-d30aa2057aaa

<p align="center"><em>Unmute for English narration and music.</em></p>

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
  <a href="https://github.com/xavier-chen/Glint/releases/latest">Download</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#shortcuts">Shortcuts</a> ·
  <a href="#offline-setup">Offline setup</a> ·
  <a href="#plugins">Plugins</a> ·
  <a href="#privacy">Privacy</a>
</p>

Glint is a desktop tray app built with Rust and Slint. A small, frameless toolbar appears next to your selection and disappears after a few seconds. Select a phrase to look it up, a domain to open it, or a block of JSON to format it. The translation worker loads its models on demand and exits when the job finishes.

## Quick start

Choose a package from the [latest release](https://github.com/xavier-chen/Glint/releases/latest). Quit any running copy of Glint before installing an update.

| Platform | Download 0.7.0 | First launch |
| --- | --- | --- |
| Linux x86-64, glibc 2.35+ | [Debian / Ubuntu](https://github.com/xavier-chen/Glint/releases/download/v0.7.0/Glint-0.7.0-Linux-amd64.deb) · [Portable tarball](https://github.com/xavier-chen/Glint/releases/download/v0.7.0/Glint-0.7.0-Linux-x86_64.tar.gz) | Open the Debian package with the system installer or extract the tarball and run `./glint`. |
| Windows 10/11 x64 | [Setup](https://github.com/xavier-chen/Glint/releases/download/v0.7.0/Glint-0.7.0-Windows-x64-Setup.exe) · [Portable ZIP](https://github.com/xavier-chen/Glint/releases/download/v0.7.0/Glint-0.7.0-Windows-x64-Portable.zip) | Run Setup or extract the ZIP and open `Glint.exe`. Both builds are unsigned. |
| macOS 12+, Apple Silicon and Intel | [Universal DMG](https://github.com/xavier-chen/Glint/releases/download/v0.7.0/Glint-0.7.0-macOS-universal.dmg) | Drag Glint into Applications. The app uses an ad-hoc signature and has no Apple notarization. |

On GNOME, enable shortcuts after installing the Debian package with `glint --gnome-keys`. Use `glint --remove-gnome-keys` before uninstalling to clear them. From the extracted Linux tarball, run `bash install.sh --gnome-keys` for a user installation or `bash uninstall.sh` to remove it.

The toolbar works immediately. When you first use offline translation or screen OCR, Glint checks for the local components and offers to [install what you need](#offline-setup). You can also [choose a service](#service-options). Check the [SHA-256 file](https://github.com/xavier-chen/Glint/releases/download/v0.7.0/SHA256SUMS) to verify your download.

## Build from source

Use a recent stable Rust toolchain (1.95 or newer).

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

### Building the installers

The [Desktop builds](.github/workflows/desktop.yml) workflow compiles the native executables on Ubuntu, Windows, and macOS. It preserves both Mac architectures for packaging. Run [Package and test installers](.github/workflows/installers.yml) with the successful build run ID to assemble the five packages and `SHA256SUMS`. The packaging workflow signs the universal Mac app locally and tests a copy from the mounted disk image. It also checks Linux and Windows installation, startup, and removal. Release publication is a separate step.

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

Select text and choose **Translate**, or start **Screen OCR**. If a required component is missing, Glint shows the download size. Choose **Download and install** to continue. When setup completes, Glint translates the current selection or opens the region picker. You can minimize the installer or choose **Not now** to defer setup.

To prepare before going offline, open **Preferences → Translate → Offline** or **Preferences → Screen OCR → Local OCR** and choose **Check offline setup**. Both features work without a connection after installation.

| Platform | English ↔ Simplified Chinese translation | Local OCR |
| --- | ---: | ---: |
| Linux x86-64 | 223 MB | 44 MB |
| Windows x64 | 207 MB | 53 MB |
| macOS Apple Silicon | 182 MB | Included with macOS |
| macOS Intel | 197 MB | Included with macOS |

Sizes are approximate first downloads, rounded up to whole megabytes. Linux and Windows share a private Python runtime between the two features. Glint installs it once in your user data directory without changing your system Python or requiring administrator access.

- **Translation** uses two Argos Translate 1.9 models with CTranslate2 and SentencePiece. The CPU worker exits after each request.
- **Screen OCR** uses Apple Vision in the Mac app. On Linux and Windows, Glint checks for Tesseract and the selected languages before offering its own engine with English and Simplified Chinese data.
- **Downloads** use HTTPS and a [versioned list of file sizes and SHA-256 digests](resources/components.json). Glint verifies each file before extraction, tests the engine before activation, and can reuse verified downloads after an interruption. If setup fails, check your connection and available space, then choose **Try again**. Setup never sends your selections or screenshots.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/translation-dark.png">
    <img src="docs/images/translation.png" width="480" alt="Offline translation from English into Simplified Chinese with editable source and result fields">
  </picture>
</p>

**Existing installations** · Glint can still use a Python interpreter and models configured with `GLINT_PYTHON` and `GLINT_MODELS`, or a Tesseract executable set with `GLINT_TESSERACT`. Glint-managed packages take precedence over those paths. The Linux user launcher detects the previous installation layout automatically.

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

For unattended provisioning, `glint --install-translation` and `glint --install-ocr` explicitly request the offline packages. For an isolated test with real downloads, run `bash tests/first-run.sh "$PWD/target/release/glint"` on Linux. The installer workflow also exercises both features using each packaged app.

Run the Rust checks from the project root.

```sh
cargo fmt --check
cargo test --release --locked
cargo build --release --locked
```

On Linux, `python3 tests/x11-selection.py` drives a GTK editor and Glint on an isolated X server. It needs Xvfb, xwininfo, xprop, libXtst, and Python GObject bindings for GTK 3. Browser launches are intercepted locally. Use `bash tests/offline.sh` to check a legacy Linux installation with externally configured models.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev/)
