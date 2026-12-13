Glint 0.6.0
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

Offline translation uses optional local model packs and a Python worker.
Local OCR uses Tesseract with eng and chi_sim. The Debian package pulls in
Tesseract and these languages. For other packages, install them separately.
You can also configure translation or OCR providers in Preferences.
For full setup instructions, see https://github.com/xavier-chen/Glint#offline-setup
