"""Test mouse selection and the popup in a private, disposable X server."""
import ctypes
import json
import os
import re
from urllib.parse import parse_qs, urlsplit
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import time


def run(app, tmp, number):
    os.environ.update(
        DISPLAY=f":{number}", GDK_BACKEND="x11", NO_AT_BRIDGE="1",
        GLINT_CONFIG_DIR=tmp, XDG_RUNTIME_DIR=tmp, GLINT_ISOLATED="1",
        DBUS_SESSION_BUS_ADDRESS=f"unix:path={tmp}/no-session-bus",
    )
    os.environ.pop("WAYLAND_DISPLAY", None)
    for key in ("GLINT_PYTHON", "GLINT_MODELS", "GLINT_TESSERACT"):
        os.environ.pop(key, None)
    import gi
    gi.require_version("Gtk", "3.0")
    gi.require_version("Gdk", "3.0")
    from gi.repository import Gdk, Gtk

    def pump(seconds):
        stop = time.monotonic() + seconds
        while time.monotonic() < stop:
            while Gtk.events_pending():
                Gtk.main_iteration_do(False)
            time.sleep(0.005)

    x11 = ctypes.CDLL("libX11.so.6")
    test = ctypes.CDLL("libXtst.so.6")
    x11.XOpenDisplay.restype = ctypes.c_void_p
    display = ctypes.c_void_p(x11.XOpenDisplay(None))
    assert display

    def move(x, y):
        test.XTestFakeMotionEvent(display, 0, x, y, 0)
        x11.XFlush(display)
        pump(.08)

    def button(pressed):
        test.XTestFakeButtonEvent(display, 1, pressed, 0)
        x11.XFlush(display)
        pump(.08)

    def click(x, y):
        move(x, y)
        button(1)
        button(0)

    window = Gtk.Window(title="Glint test")
    entry = Gtk.Entry()
    entry.set_text("Hello from Glint - afternoon")
    window.add(entry)
    window.move(370, 420)
    window.set_default_size(450, 55)
    window.show_all()
    # Capture the browser hand-off in a private PATH. No URL leaves the test.
    opened = Path(tmp) / "opened"
    mock = Path(tmp) / "xdg-open"
    mock.write_text("""#!/bin/sh
printf '%s\\n' "$1" >> "$XDG_RUNTIME_DIR/opened"
""")
    mock.chmod(0o700)
    def launch():
        return subprocess.Popen([app, "--background"], stderr=subprocess.PIPE,
                                env={**os.environ, "PATH": tmp})

    def command(action):
        subprocess.run([app, action], check=True, timeout=2)
        pump(.35)

    process = launch()

    def popup(title="Glint · Selection"):
        tree = subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
        for line in tree.splitlines():
            if title in line:
                size = re.search(r"(\d+)x(\d+)\+(\d+)\+(\d+)",line)
                return tuple(map(int, size.groups()))
        raise AssertionError("toolbar not found")

    def popup_click(offset):
        width, height, x, y = popup()
        click(x + offset, y + 31)
        pump(.45)

    def drag(text):
        entry.set_text(text)
        click(785, 446)
        pump(.4)
        move(379,446)
        button(1)
        move(786,446)
        button(0)
        pump(.5)
        assert entry.get_selection_bounds() == (0, len(text)), entry.get_selection_bounds()

    def check_panel(command, title, close_y):
        for _ in range(2):
            subprocess.run([app, command], check=True, timeout=2)
            pump(.35)
            info = subprocess.check_output(["xwininfo", "-name", title], text=True)
            assert "Map State: IsViewable" in info
            hints = subprocess.check_output(
                ["xprop", "-name", title, "_MOTIF_WM_HINTS"], text=True)
            flags, _, decorations, *_ = [int(v, 16) for v in re.findall(r"0x[0-9a-fA-F]+", hints)]
            assert flags & 2 and decorations == 0, hints
            x, y, width = [int(re.search(pattern + r":\s*(-?\d+)", info)[1])
                           for pattern in ("Absolute upper-left X", "Absolute upper-left Y", "Width")]
            click(x + width - 56, y + close_y)
            pump(.18)
            hidden = subprocess.check_output(["xwininfo", "-name", title], text=True)
            assert "Map State: IsUnMapped" in hidden and process.poll() is None
        print(f"PASS: {title} is frameless and can close and reopen.")

    def check_panel_colors(dark):
        # Both frameless windows open at (0, 0) on a bare X server.
        # Sample the header away from titles and buttons.
        pump(.12)
        sample = Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(), 228, 72, 1, 1)
        rgb = sample.get_pixels()[:3]
        assert (max(rgb) < 90 if dark else min(rgb) > 215), tuple(rgb)

    def move_tile(start, end):
        # A bare Xvfb display places the settings panel at (0, 0).
        move(272 + 83 * start, 484)
        button(1)
        move(272 + 83 * end, 484)
        button(0)
        pump(.2)

    try:
        pump(.75)
        click(612, 446)
        pump(.5)
        move(379, 446)
        button(1)
        move(481, 446)
        button(0)
        pump(.55)
        bounds = entry.get_selection_bounds()
        assert len(bounds) == 2, bounds
        selected = entry.get_text()[bounds[0]:bounds[1]]
        assert selected and selected != entry.get_text()
        popup_click(54)
        copied = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text()
        assert copied == selected, (copied, selected)
        assert bounds == entry.get_selection_bounds()
        print("PASS: the popup copied the selected substring without losing focus.")
        term = "中文 C++ & café #?"
        drag(term)
        plain_width, plain_height, _, _ = popup()
        assert (plain_width, plain_height) == (454, 68)  # includes shadow
        assert not opened.exists()
        popup_click(plain_width - 74)
        destinations = opened.read_text().splitlines()
        assert len(destinations) == 1
        search = urlsplit(destinations[0])
        assert search.scheme == "https" and search.netloc == "www.google.com"
        assert search.path == "/search" and parse_qs(search.query) == {"q": [term]}
        assert Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text() == copied
        print("PASS: Google search passes the exact selection to the browser once.")
        link = "example.com/path?a=1&b=2#ok"
        drag(link)
        width = popup()[0]
        assert width > plain_width
        assert opened.read_text().splitlines() == destinations
        popup_click(width - 142)
        assert opened.read_text().splitlines() == destinations + ["https://" + link]
        assert Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text() == copied
        print("PASS: open link preserves parameters and leaves the clipboard intact.")
        for action in ("--ocr", "--translate-clipboard"):
            command(action)
            pump(.35)
            title = "Glint  ·  Offline setup"
            info = subprocess.check_output(["xwininfo", "-name", title], text=True)
            assert "Map State: IsViewable" in info, action
            assert not (Path(tmp) / "components").exists()
            _, _, x, y = popup(title)
            click(x + 200, y + 230)  # Not now
            pump(.15)
            info = subprocess.check_output(["xwininfo", "-name", title], text=True)
            assert "Map State: IsUnMapped" in info
            assert not (Path(tmp) / "components").exists()
        click(518, 51)
        print("PASS: missing OCR and translation prompt on first use and respect deferral.")
        check_panel("--settings", "Glint  ·  Preferences", 60)
        check_panel("--work", "Glint  ·  Workspace", 51)
        command("--settings")
        config = Path(tmp) / "config.json"
        check_panel_colors(False)  # No portal or system preference on this display.
        click(166, 384)
        check_panel_colors(True)
        assert json.loads(config.read_text())["appearance"] == "dark"
        click(802, 60)
        command("--work")
        check_panel_colors(True)
        click(518, 51)
        command("--settings")
        click(151, 450)
        assert json.loads(config.read_text())["ui_language"] == "zh-CN"
        command("--try")
        assert popup("Glint · 划词")[:2] == (366, 68)
        command("--hide")
        command("--quit")
        assert process.wait(timeout=3) == 0
        process = launch()
        pump(.6)
        command("--settings")
        assert "Glint  ·  偏好设置" in subprocess.check_output(["xwininfo", "-root", "-tree"], text=True)
        check_panel_colors(True)
        click(124, 384)
        check_panel_colors(False)
        assert json.loads(config.read_text())["appearance"] == "light"
        click(66, 384)
        check_panel_colors(False)
        assert json.loads(config.read_text())["appearance"] == "system"
        print("PASS: panel appearance persists and follows the desktop again after an override.")
        click(70, 450)
        assert json.loads(config.read_text())["ui_language"] == "en"
        command("--try")
        assert popup()[:2] == (454, 68)
        command("--hide")
        print("PASS: English is the default, Chinese persists and switching back updates the popup.")
        for i in range(9):
            click(263 + round(i * 64.45), 316)
            assert json.loads(config.read_text())["theme"] == i
        print("PASS: all nine swatches select and save the expected theme.")
        move_tile(5, 0)
        move_tile(6, 1)
        move_tile(5, 6)
        assert json.loads(config.read_text())["order"] == [
            "google", "more", "copy", "paste", "select-all", "open-link", "translate"]
        command("--quit")
        assert process.wait(timeout=3) == 0
        process = launch()
        pump(.6)
        drag(term)
        popup_click(36)
        assert opened.read_text().splitlines() == destinations + ["https://" + link, destinations[0]]
        drag(link)
        popup_click(388)  # link appears just before translate
        assert opened.read_text().splitlines()[-1] == "https://" + link
        print("PASS: reordered search and URL actions survive a restart.")
        command("--try")
        popup_click(74)
        work = subprocess.check_output(
            ["xwininfo", "-name", "Glint  ·  Workspace"], text=True)
        assert "Map State: IsViewable" in work
        click(518, 51)
        command("--settings")
        click(777, 444)
        assert json.loads(config.read_text())["order"] == [
            "copy", "paste", "select-all", "translate", "open-link", "google", "more"]
        assert json.loads(config.read_text())["theme"] == 8
        print("PASS: the moved three-dot button opens the work panel and reset restores the order.")
        click(731, 384)  # stacked text layout
        click(343, 384)  # icons only
        saved = json.loads(config.read_text())
        assert saved["icons_only"] and saved["layout"] == 2
        command("--quit")
        assert process.wait(timeout=3) == 0
        process = launch()
        pump(.6)
        drag(term)
        assert popup()[:2] == (224, 60)
        popup_click(160)
        assert opened.read_text().splitlines()[-1] == destinations[0]
        drag(link)
        assert popup()[:2] == (256, 60)
        popup_click(160)
        assert opened.read_text().splitlines()[-1] == "https://" + link
        command("--settings")
        click(343, 384)
        command("--try")
        assert popup()[:2] == (414, 84)
        print("PASS: compact mode persists and switching it off restores stacked labels.")
        subprocess.run([app, "--quit"], check=True, timeout=2)
        assert process.wait(timeout=3) == 0
    finally:
        if process.poll() is None:
            process.terminate()
            process.wait()
        window.destroy()
        x11.XCloseDisplay(display)


if __name__ == "__main__":
    executable = Path(__file__).resolve().parents[1] / "target/release/glint"
    with TemporaryDirectory() as directory:
        server = subprocess.Popen(
            ["Xvfb", "-displayfd", "1", "-screen", "0", "1220x790x24", "-nolisten", "tcp", "-noreset"],
            stdout=subprocess.PIPE,
        )
        try:
            run(executable, directory, int(server.stdout.readline()))
        finally:
            server.terminate()
            server.wait()
