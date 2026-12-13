use crate::command;
use crate::i18n::tr;
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;

pub fn primary(_: &str) -> Result<bool, Box<dyn std::error::Error>> {
    Ok(true)
}
pub type Integration = (Option<TrayIcon>, Option<GlobalHotKeyManager>);
pub fn refresh_tray(tray: &Integration) {
    if let Some(icon) = &tray.0 {
        icon.set_menu(Some(Box::new(localized_menu())));
    }
}
fn localized_menu() -> Menu {
    let menu = Menu::new();
    for (cmd, label) in [
        ("settings", tr("Glint · Preferences")),
        ("ocr", tr("Screen OCR")),
        ("clipboard", tr("Clipboard")),
        ("translate-clipboard", tr("Translate clipboard")),
        ("work", tr("Workspace")),
        ("pause", tr("Pause / Resume")),
        ("quit", tr("Quit Glint")),
    ] {
        let _ = menu.append(&MenuItem::with_id(cmd, label, true, None));
    }
    menu
}
pub fn start() -> Integration {
    listen();
    let menu = localized_menu();
    MenuEvent::set_event_handler(Some(|e: MenuEvent| {
        crate::post(move |a| a.command(&e.id.0))
    }));
    let icon = Icon::from_rgba(super::icon(false), 32, 32).unwrap();
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Glint")
        .with_icon(icon)
        .build()
        .ok();
    let manager = GlobalHotKeyManager::new().ok();
    let mods = if cfg!(target_os = "macos") {
        Modifiers::SUPER | Modifiers::SHIFT
    } else {
        Modifiers::CONTROL | Modifiers::ALT
    };
    let keys = [Code::KeyO, Code::KeyG, Code::KeyY].map(|code| HotKey::new(Some(mods), code));
    if let Some(ref manager) = manager {
        for key in keys {
            let _ = manager.register(key);
        }
    }
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed {
            if let Some(index) = keys.iter().position(|key| key.id() == event.id) {
                command(["ocr", "clipboard", "translate-clipboard"][index]);
            }
        }
    }));
    (tray, manager)
}
