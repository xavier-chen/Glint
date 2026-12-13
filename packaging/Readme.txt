Glint 0.7.0
https://github.com/xavier-chen/Glint

Open Glint, choose Try toolbar, then select text in an editor. Close Preferences
to keep Glint running in the system tray. Choose Quit Glint before updating.
Preferences > Appearance switches between System, Light and Dark. The toolbar
has its own colors. Choose Language > 中文 to use Simplified Chinese.

macOS 12 or later (Apple Silicon and Intel)
Drag Glint to Applications. Allow Accessibility for text selection and Screen
Recording for OCR. This build is ad-hoc signed and has no Apple notarization.
Use Command+Shift with O, G or Y for capture, clipboard or translation.

Windows 10/11 x64
Run Setup and open Glint from Start. This installer is unsigned.
Use Ctrl+Alt with O, G or Y for capture, clipboard or translation.

Linux x86-64
Use a desktop with X11 or XWayland, a tray host and a screenshot portal.
In the portable archive, run ./glint or bash install.sh --gnome-keys.
After installing the Debian package, run glint --gnome-keys to register
the optional shortcuts. Use Ctrl+Alt with O, G or Y.

The first offline translation offers to install both English and Chinese
models. Linux and Windows also offer local OCR if the selected Tesseract
languages are missing. On macOS the app uses Apple Vision for OCR.
Choose Download and install to continue, or use Check offline setup in
Preferences to prepare for travel. After setup, both features work offline.
See https://github.com/xavier-chen/Glint#offline-setup
