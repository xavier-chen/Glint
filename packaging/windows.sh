#!/usr/bin/env bash
# Run on Linux with NSIS 3 using the Windows runner's native MSVC executable.
set -euo pipefail
input=$(realpath "$1")
out=$(realpath -m "$2")
cd "$(dirname "$0")/.."
mkdir -p "$out"
version=$(awk -F'"' '/^version = / {print $2; exit}' Cargo.toml)
name="Glint-$version-Windows-x64"
test -s "$input/Third-party-notices.txt"
file "$input/Glint.exe" | grep -F 'PE32+' | grep -F 'x86-64'
makensis -V2 -DVERSION="$version" -DINPUT="$input" -DOUTPUT="$out/$name-Setup.exe" packaging/windows.nsi
zip -qj "$out/$name-Portable.zip" "$input/Glint.exe" "$input/Third-party-notices.txt" packaging/Readme.txt
unzip -tq "$out/$name-Portable.zip"
