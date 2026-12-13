#!/bin/bash
# Run against the installed binaries and models, in an empty config directory.
set -eu
cd "$(dirname "$0")/.."
app="${1:-$HOME/.local/bin/glint}"
export GLINT_CONFIG_DIR
GLINT_CONFIG_DIR="$(mktemp -d)"
trap 'rm -rf "$GLINT_CONFIG_DIR"' EXIT
result="$("$app" --ocr-file tests/ocr-bilingual.png)"
printf 'OCR\n%s\n' "$result"
grep -Fq 'Glint OCR 2026' <<<"$result"
grep -Fq '你好，世界' <<<"$result"
zh="$("$app" --translate <<<'This is a useful tool.')"
en="$("$app" --translate <<<'你好，世界！')"
printf 'Translation\n%s\n%s\n' "$zh" "$en"
grep -q '工具' <<< "$zh"
grep -iq 'world' <<< "$en"
