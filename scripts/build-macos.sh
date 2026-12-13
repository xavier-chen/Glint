#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked
app="$PWD/dist/Glint.app/Contents"
mkdir -p "$app/MacOS"
install -m755 target/release/glint "$app/MacOS/glint"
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
codesign --force --sign - "$PWD/dist/Glint.app"
echo "Glint.app is in dist/"
