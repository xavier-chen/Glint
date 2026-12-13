use crate::i18n::tr;
use crate::platform::Capture;
use i_slint_backend_winit::winit::{
    platform::windows::WindowAttributesExtWindows,
    window::{Window, WindowAttributes},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::thread;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::*,
    System::Com::*,
    UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub const OCR_KEYS: [&str; 3] = ["Ctrl", "Alt", "O"];
pub const OCR_HINT: &str = "Drag to select a region and release to read its text.";
pub const SHORTCUTS:&str="Ctrl + Alt + O          Capture text\n\nCtrl + Alt + G          Clipboard toolbar\n\nCtrl + Alt + Y          Translate clipboard";
pub type Target = isize;
pub fn attributes(a: WindowAttributes) -> WindowAttributes {
    a.with_skip_taskbar(true)
        .with_active(false)
        .with_decorations(false)
}
pub fn popup(w: &Window) {
    if let Ok(h) = w.window_handle() {
        if let RawWindowHandle::Win32(handle) = h.as_raw() {
            unsafe {
                let hwnd = HWND(handle.hwnd.get() as _);
                let flags = GetWindowLongW(hwnd, GWL_EXSTYLE);
                SetWindowLongW(
                    hwnd,
                    GWL_EXSTYLE,
                    flags | WS_EX_NOACTIVATE.0 as i32 | WS_EX_TOOLWINDOW.0 as i32,
                );
            }
        }
    }
}
pub fn pointer() -> Option<(i32, i32)> {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        Some((p.x, p.y))
    }
}
pub fn monitor(x: i32, y: i32) -> (i32, i32, i32, i32) {
    unsafe {
        let m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(m, &mut info).as_bool() {
            return (0, 0, 1920, 1080);
        }
        let r = info.rcWork;
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    }
}
static SIGNAL: std::sync::OnceLock<std::sync::mpsc::SyncSender<()>> = std::sync::OnceLock::new();
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 && !crate::paused() {
        if w.0 as u32 == WM_LBUTTONUP && !crate::popup_visible() {
            if let Some(tx) = SIGNAL.get() {
                let _ = tx.try_send(());
            }
        }
        if w.0 as u32 == WM_LBUTTONDOWN && crate::popup_visible() {
            let point = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
            let mut pid = 0;
            GetWindowThreadProcessId(WindowFromPoint(point), Some(&mut pid));
            if pid != std::process::id() {
                crate::command("hide");
            }
        }
    }
    CallNextHookEx(None, code, w, l)
}
unsafe fn read_text(api: &IUIAutomation) -> windows::core::Result<String> {
    let elem = api.GetFocusedElement()?;
    if elem.CurrentIsPassword()?.as_bool() || elem.CurrentProcessId()? == std::process::id() as i32
    {
        return Ok(String::new());
    }
    let pattern: IUIAutomationTextPattern = elem.GetCurrentPatternAs(UIA_TextPatternId)?;
    let ranges = pattern.GetSelection()?;
    if ranges.Length()? != 1 {
        return Ok(String::new());
    }
    Ok(ranges.GetElement(0)?.GetText(32768)?.to_string())
}
pub fn listen() {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let _ = SIGNAL.set(tx);
    thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let Ok(api) =
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        else {
            return;
        };
        while rx.recv().is_ok() {
            thread::sleep(std::time::Duration::from_millis(80));
            let hwnd = GetForegroundWindow();
            if let Ok(text) = read_text(&api) {
                crate::selected(text, pointer(), hwnd.0 as isize);
            }
        }
    });
    thread::spawn(|| unsafe {
        let Ok(h) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0) else {
            return;
        };
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(h);
    });
}
pub fn edit(target: Target, paste: bool) {
    unsafe {
        if target != 0 && target != GetForegroundWindow().0 as isize {
            return;
        }
        let key = if paste { b'V' } else { b'A' };
        for (code, flags) in [(17, 0), (key, 0), (key, 2), (17, 2)] {
            keybd_event(code, 0, KEYBD_EVENT_FLAGS(flags), 0);
        }
    }
}
pub fn capture() -> Result<Option<Capture>, String> {
    use std::os::windows::process::CommandExt;
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path().join("capture.png");
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-STA",
            "-Command",
            include_str!("capture.ps1"),
        ])
        .env("GLINT_CAPTURE", &path)
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(tr("Could not start screen capture.").into());
    }
    Ok(path.exists().then_some(Capture {
        path,
        temp: Some(dir),
    }))
}
