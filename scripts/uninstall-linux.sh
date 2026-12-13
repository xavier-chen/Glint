#!/usr/bin/env bash
set -eu
base="$HOME/.local/share/glint"
if [ -S "${XDG_RUNTIME_DIR:-/nonexistent}/glint.sock" ] && [ -x "$HOME/.local/bin/glint" ]; then
    "$HOME/.local/bin/glint" --quit
fi
if [ -f "$base/gnome-hotkeys.py" ] && [[ "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then
    /usr/bin/python3 "$base/gnome-hotkeys.py" --remove
fi
rm -f "$HOME/.local/bin/glint" "$HOME/.local/share/applications/dev.glint.Glint.desktop"
rm -f "$base/glint" "$base/glint.svg" "$base/gnome-hotkeys.py"
echo "Removed application. User configuration, plugins, and local models were preserved."
