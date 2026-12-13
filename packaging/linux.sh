#!/usr/bin/env bash
# Assemble an x86-64 Debian package and a portable tarball on Linux.
set -euo pipefail
input=$(realpath "$1")
out=$(realpath -m "$2")
cd "$(dirname "$0")/.."
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
mkdir -p "$out"
stage=$(mktemp -d)
name="Glint-$version-Linux-x86_64"
portable="$stage/$name"
deb="$stage/deb"
binary="$input/glint"
test -s "$input/Third-party-notices.txt"
file "$binary" | grep 'ELF 64-bit' | grep 'x86-64'
libc=$(objdump -T "$binary" | sed -n 's/.*(GLIBC_\([0-9.]*\)).*/\1/p' | sort -Vu | tail -1)
test -n "$libc"
echo "glibc requirement: $libc"
install -Dm755 "$binary" "$portable/glint"
install -Dm644 assets/glint.svg "$portable/assets/glint.svg"
mkdir -p "$portable/scripts"
install -m755 scripts/{gnome-hotkeys.py,install-linux.sh,uninstall-linux.sh,launch} "$portable/scripts/"
install -m644 "$input/Third-party-notices.txt" packaging/Readme.txt "$portable/"
for action in install uninstall; do
    printf '#!/usr/bin/env bash\nexec bash "$(dirname "$0")/scripts/%s-linux.sh" "$@"\n' "$action" > "$portable/$action.sh"
    chmod +x "$portable/$action.sh"
done
tar -C "$stage" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"

mkdir -p "$deb/DEBIAN"
install -Dm755 "$binary" "$deb/usr/lib/glint/glint"
install -Dm755 packaging/debian-launch "$deb/usr/bin/glint"
install -Dm644 scripts/gnome-hotkeys.py "$deb/usr/share/glint/gnome-hotkeys.py"
install -Dm644 assets/glint.svg "$deb/usr/share/icons/hicolor/scalable/apps/dev.glint.Glint.svg"
desktop-file-validate packaging/dev.glint.Glint.desktop
install -Dm644 packaging/dev.glint.Glint.desktop "$deb/usr/share/applications/dev.glint.Glint.desktop"
install -Dm644 "$input/Third-party-notices.txt" "$deb/usr/share/doc/glint/copyright"
install -Dm644 packaging/Readme.txt "$deb/usr/share/doc/glint/README"
cat > "$deb/DEBIAN/control" <<CONTROL
Package: glint
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: XavierChen <1475907+xavier-chen@users.noreply.github.com>
Installed-Size: $(du -sk "$deb/usr" | cut -f1)
Depends: libc6 (>= $libc), libgcc-s1, libfontconfig1, libx11-6, libxkbcommon-x11-0, libxi6, libxrandr2, libxcursor1, libx11-xcb1, xdg-utils, python3-gi
Suggests: tesseract-ocr, tesseract-ocr-eng, tesseract-ocr-chi-sim
Recommends: xdg-desktop-portal, xwayland, libnotify-bin
Homepage: https://github.com/xavier-chen/Glint
Description: Text selection toolbar with translation and screen OCR
 Glint presents a compact toolbar for selected text, web searches,
 link handling, configurable translation providers and local screen OCR.
CONTROL
(cd "$deb" && find usr -type f -print0 | sort -z | xargs -0 md5sum >DEBIAN/md5sums)
dpkg-deb -Zxz --root-owner-group --build "$deb" "$out/Glint-$version-Linux-amd64.deb"
