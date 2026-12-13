"""Add Glint shortcuts without replacing existing custom bindings."""
from gi.repository import Gio
from pathlib import Path
import sys

schema = "org.gnome.settings-daemon.plugins.media-keys"
main = Gio.Settings.new(schema)
key = "custom-keybindings"
paths = list(main.get_strv(key))
remove = "--remove" in sys.argv
binary = Path("/usr/bin/glint") if "--system" in sys.argv else Path.home() / ".local/bin/glint"
items = [
    ("ocr", "o", "Glint Screen OCR"),
    ("clipboard", "g", "Glint Clipboard toolbar"),
    ("translate-clipboard", "y", "Glint Translate clipboard"),
]
def binding(p):
    return Gio.Settings.new_with_path(schema + ".custom-keybinding", p)
def normalized(s):
    return s.lower().replace("<primary>", "<control>").replace("<ctrl>", "<control>").replace("<alt><control>", "<control><alt>")
for cmd, suffix, label in items:
    path = f"/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/glint-{suffix}/"
    entry = binding(path)
    if remove:
        if path in paths and entry.get_string("command").startswith(f'"{binary}" '):
            paths.remove(path)
            for field in ("name", "binding", "command"):
                entry.reset(field)
        continue
    if path in paths:
        continue
    combo = "<Control><Alt>" + suffix
    if any(normalized(binding(p).get_string("binding")) == normalized(combo) for p in paths):
        print("Already bound, skipped", combo)
        continue
    entry.set_string("name", label)
    entry.set_string("command", f'"{binary}" --{cmd}')
    entry.set_string("binding", combo)
    paths.append(path)
    print(label, combo)
main.set_strv(key, paths)
Gio.Settings.sync()
