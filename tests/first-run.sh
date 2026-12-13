#!/usr/bin/env bash
# Exercise the shipped CLI from a new profile. This test downloads real packages.
set -euo pipefail
cd "$(dirname "$0")/.."
binary=${1:?Pass the installed Glint executable}
arch=${2:-}
invoke() {
    if [ -n "$arch" ]; then
        /usr/bin/arch "-$arch" "$binary" "$@"
    else
        "$binary" "$@"
    fi
}
unset GLINT_TESSERACT TESSDATA_PREFIX GLINT_PYTHON GLINT_MODELS
export GLINT_SETUP_DEBUG=1
export GLINT_CONFIG_DIR
GLINT_CONFIG_DIR=$(mktemp -d)
trap 'rm -rf "$GLINT_CONFIG_DIR"' EXIT
invoke --install-ocr
ocr=$(invoke --ocr-file "$PWD/tests/ocr-bilingual.png")
echo "$ocr"
grep -Fq 'Glint OCR 2026' <<<"$ocr"
grep -Fq '你好' <<<"$ocr"
invoke --install-translation
zh=$(invoke --translate <<<'This is a useful tool.')
en=$(invoke --translate <<<'你好，世界！')
echo "$zh"
echo "$en"
grep -q '工具' <<<"$zh"
grep -iq 'world' <<<"$en"
