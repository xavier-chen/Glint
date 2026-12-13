use crate::platform::Capture;
use core_foundation::{
    base::{CFType, CFTypeRef, TCFType},
    string::{CFString, CFStringRef},
};
use core_graphics::{
    display::CGDisplay,
    event::{CGEvent, CGEventFlags, CGEventTapLocation},
    event_source::{CGEventSource, CGEventSourceStateID},
};
use i_slint_backend_winit::winit::window::{Window, WindowAttributes};
use objc2::{rc::Retained, runtime::AnyObject, MainThreadMarker};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventMask, NSView, NSWorkspace,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
pub const OCR_KEYS: [&str; 3] = ["⌘", "Shift", "O"];
pub const OCR_HINT: &str = "Drag to select a region and release to read its text.";
pub const SHORTCUTS:&str="⌘ + Shift + O          Capture text\n\n⌘ + Shift + G          Clipboard toolbar\n\n⌘ + Shift + Y          Translate clipboard";
pub type Target = i32;
pub fn attributes(a: WindowAttributes) -> WindowAttributes {
    a.with_active(false).with_decorations(false)
}
pub fn popup(w: &Window) {
    if let Ok(h) = w.window_handle() {
        if let RawWindowHandle::AppKit(handle) = h.as_raw() {
            let view = unsafe { &*handle.ns_view.as_ptr().cast::<NSView>() };
            if let Some(win) = view.window() {
                win.setHidesOnDeactivate(false);
                win.setLevel(8);
                win.orderFrontRegardless();
            }
        }
    }
}
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        name: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
}
fn attribute(element: &CFType, name: &str) -> Option<CFType> {
    let mut value = std::ptr::null();
    unsafe {
        if AXUIElementCopyAttributeValue(
            element.as_CFTypeRef(),
            CFString::new(name).as_concrete_TypeRef(),
            &mut value,
        ) != 0
            || value.is_null()
        {
            return None;
        }
        Some(CFType::wrap_under_create_rule(value))
    }
}
fn read() -> Option<String> {
    unsafe {
        let raw = AXUIElementCreateSystemWide();
        if raw.is_null() {
            return None;
        }
        let system = CFType::wrap_under_create_rule(raw);
        let focus = attribute(&system, "AXFocusedUIElement")?;
        if attribute(&focus, "AXSubrole")
            .and_then(|s| s.downcast::<CFString>())
            .is_some_and(|s| s.to_string() == "AXSecureTextField")
        {
            return None;
        }
        Some(
            attribute(&focus, "AXSelectedText")?
                .downcast::<CFString>()?
                .to_string(),
        )
    }
}
fn source() -> Option<CGEventSource> {
    CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()
}
fn scale() -> f64 {
    let d = CGDisplay::main();
    (d.pixels_wide() as f64 / d.bounds().size.width).max(1.)
}
pub fn pointer() -> Option<(i32, i32)> {
    let p = CGEvent::new(source()?).ok()?.location();
    Some(((p.x * scale()) as i32, (p.y * scale()) as i32))
}
pub fn monitor(x: i32, y: i32) -> (i32, i32, i32, i32) {
    let s = scale();
    for id in CGDisplay::active_displays().unwrap_or_default() {
        let b = CGDisplay::new(id).bounds();
        let r = (
            (b.origin.x * s) as i32,
            (b.origin.y * s) as i32,
            (b.size.width * s) as i32,
            (b.size.height * s) as i32,
        );
        if (r.0..r.0 + r.2).contains(&x) && (r.1..r.1 + r.3).contains(&y) {
            return r;
        }
    }
    (0, 0, 1440, 900)
}
thread_local! {static MONITOR:std::cell::RefCell<Option<Retained<AnyObject>>>=const{std::cell::RefCell::new(None)};}
pub fn listen() {
    if let Some(main) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }
    let handler = block2::RcBlock::new(|_: std::ptr::NonNull<NSEvent>| {
        if crate::paused() {
            return;
        }
        crate::command("hide");
        if let Some(active) = NSWorkspace::sharedWorkspace().frontmostApplication() {
            let pid = active.processIdentifier();
            let point = pointer();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(75));
                if let Some(text) = read() {
                    crate::selected(text, point, pid)
                }
            });
        }
    });
    MONITOR.set(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
        NSEventMask::LeftMouseUp,
        &handler,
    ));
}
pub fn edit(target: Target, paste: bool) {
    let Some(src) = source() else { return };
    for down in [true, false] {
        if let Ok(event) = CGEvent::new_keyboard_event(src.clone(), if paste { 9 } else { 0 }, down)
        {
            event.set_flags(CGEventFlags::CGEventFlagCommand);
            if target > 0 {
                event.post_to_pid(target)
            } else {
                event.post(CGEventTapLocation::HID)
            }
        }
    }
}
pub fn capture() -> Result<Option<Capture>, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path().join("capture.png");
    let _ = std::process::Command::new("/usr/sbin/screencapture")
        .args(["-i", "-x", "-s"])
        .arg(&path)
        .status()
        .map_err(|e| e.to_string())?;
    Ok(path.exists().then_some(Capture {
        path,
        temp: Some(dir),
    }))
}
