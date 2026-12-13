#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
base="$HOME/.local/share/glint"
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
mkdir -p "$base" "$bin" "$apps"
binary="target/release/glint"
if [ -x ./glint ] && [ ! -f Cargo.toml ]; then
    binary=./glint
fi
install -m 755 "$binary" "$base/glint.next"
mv -f "$base/glint.next" "$base/glint"
install -m 644 assets/glint.svg "$base/glint.svg"
install -m 755 scripts/launch "$bin/glint"
install -m 644 scripts/gnome-hotkeys.py "$base"
cat > "$apps/dev.glint.Glint.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Glint
GenericName=Selection toolbar
GenericName[zh_CN]=划词工具
Comment=Translate, copy and recognize selected text
Comment[zh_CN]=划词翻译、复制和截图识字
Exec="$bin/glint" --settings
Icon=$base/glint.svg
StartupWMClass=glint
Terminal=false
Categories=Utility;Accessibility;
Keywords=Glint;OCR;划词;翻译;截图;
Actions=OCR;Clipboard;Translate;Quit;

[Desktop Action OCR]
Name=Screen OCR
Name[zh_CN]=截图识字
Exec="$bin/glint" --ocr

[Desktop Action Clipboard]
Name=Clipboard toolbar
Name[zh_CN]=剪贴板工具
Exec="$bin/glint" --clipboard

[Desktop Action Translate]
Name=Translate clipboard
Name[zh_CN]=翻译剪贴板
Exec="$bin/glint" --translate-clipboard

[Desktop Action Quit]
Name=Quit Glint
Name[zh_CN]=退出 Glint
Exec="$bin/glint" --quit
EOF
if [ "${1:-}" = "--gnome-keys" ]; then
    /usr/bin/python3 scripts/gnome-hotkeys.py
fi
echo "Installed $bin/glint"
