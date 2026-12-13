#!/usr/bin/env bash
# Package both CPU architectures on a Mac with the Xcode command line tools.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
out="$PWD/dist"
mkdir -p "$out"
stage=$(mktemp -d)
volume="$stage/image-root"
mkdir -p "$volume"
app="$volume/Glint.app"
export MACOSX_DEPLOYMENT_TARGET=12.0
arm=aarch64-apple-darwin
intel=x86_64-apple-darwin
rustup target add "$arm" "$intel"
cargo build --locked --release --target "$arm" --target "$intel"
lipo -create "target/$arm/release/glint" "target/$intel/release/glint" -output "$stage/universal-bin"
lipo -verify_arch arm64 x86_64 "$stage/universal-bin"
lipo -info "$stage/universal-bin"
bash scripts/build-macos.sh "$stage/universal-bin" "$app"
resources="$app/Contents/Resources"
mkdir -p "$resources" "$stage/Glint.iconset"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" packaging/Glint.png --out "$stage/Glint.iconset/icon_${size}x${size}.png" >/dev/null
    sips -z "$((2*size))" "$((2*size))" packaging/Glint.png --out "$stage/Glint.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$stage/Glint.iconset" -o "$resources/Glint.icns"
/usr/libexec/PlistBuddy -c 'Add :CFBundleIconFile string Glint.icns' "$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Add :LSMinimumSystemVersion string $MACOSX_DEPLOYMENT_TARGET" "$app/Contents/Info.plist"
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$version"
python3 packaging/notices.py "$arm" "$intel" > "$resources/Third-party notices.txt"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
ln -s /Applications "$volume/Applications"
cp packaging/Readme.txt "$volume/Readme.txt"
dmg="$out/Glint-$version-macOS-universal.dmg"
hdiutil create -ov -volname "Glint $version" -srcfolder "$volume" -fs HFS+ -format UDZO "$dmg"
hdiutil verify "$dmg"
mkdir "$stage/mount"
hdiutil attach "$dmg" -readonly -nobrowse -mountpoint "$stage/mount"
codesign --verify --deep --strict "$stage/mount/Glint.app"
lipo -verify_arch arm64 x86_64 "$stage/mount/Glint.app/Contents/MacOS/glint"
test -L "$stage/mount/Applications"
hdiutil detach "$stage/mount"
