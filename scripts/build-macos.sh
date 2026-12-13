#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
if [ "$#" -eq 0 ]; then
    cargo build --release --locked
fi
binary="${1:-target/release/glint}"
bundle="${2:-$PWD/dist/Glint.app}"
app="$bundle/Contents"
mkdir -p "$app/MacOS"
install -m755 "$binary" "$app/MacOS/glint"
cat > "$app/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>glint</string>
<key>CFBundleName</key><string>Glint</string>
<key>CFBundleIdentifier</key><string>dev.glint.Glint</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>7</string>
<key>CFBundleShortVersionString</key><string>0.6.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
plutil -lint "$app/Info.plist"
codesign --force --sign - "$bundle"
echo "Built $bundle"
