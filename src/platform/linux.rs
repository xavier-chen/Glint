use super::Capture;
use crate::i18n::tr;
use crate::{command, paused, popup_visible, selected};
use i_slint_backend_winit::winit::{
    platform::x11::WindowAttributesExtX11,
    window::{Window, WindowAttributes},
};
use std::{
    collections::HashMap,
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    sync::{
        atomic::{AtomicU64, Ordering},
        OnceLock,
    },
    thread,
    time::Duration,
};
use x11rb::{
    connection::Connection as _,
    protocol::{
        randr::ConnectionExt as _,
        xfixes::{self, ConnectionExt as _},
        xinput::{self, ConnectionExt as _},
        xproto::{self, ConnectionExt as _},
        xtest::ConnectionExt as _,
        Event,
    },
};
use zbus::{
    blocking::{Connection, MessageIterator, Proxy},
    zvariant::{OwnedObjectPath, OwnedValue, Value},
    MatchRule,
};
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;
pub const OCR_KEYS: [&str; 3] = ["Ctrl", "Alt", "O"];
pub const OCR_HINT: &str = "Select a region. Press Enter to capture or Esc to cancel.";
pub const SHORTCUTS:&str="Ctrl + Alt + O          Read text from the screen\n\nCtrl + Alt + G          Show the clipboard toolbar\n\nCtrl + Alt + Y          Translate clipboard text";
#[derive(Default, Clone)]
pub enum Target {
    #[default]
    Manual,
    X11(u32),
    Accessible(Connection, String, String, i32, i32, String),
}
pub fn primary(s: &str) -> Fallible<bool> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(crate::config::root);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("glint.sock");
    if let Ok(mut stream) = UnixStream::connect(&path) {
        stream.write_all(s.as_bytes())?;
        return Ok(false);
    }
    if matches!(s, "quit" | "hide") {
        return Ok(false);
    }
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(path)?;
    thread::spawn(move || {
        for mut client in listener.incoming().flatten() {
            let _ = client.set_read_timeout(Some(Duration::from_secs(1)));
            let mut buf = [0; 32];
            if let Ok(n) = client.read(&mut buf) {
                if let Ok(s) = std::str::from_utf8(&buf[..n]) {
                    if matches!(
                        s,
                        "settings"
                            | "pause"
                            | "clipboard"
                            | "translate-clipboard"
                            | "ocr"
                            | "work"
                            | "quit"
                            | "try"
                            | "hide"
                    ) {
                        let s = s.to_owned();
                        crate::post(move |a| a.command(&s));
                    }
                }
            }
        }
    });
    Ok(true)
}

pub fn attributes(a: WindowAttributes) -> WindowAttributes {
    a.with_active(false)
        .with_override_redirect(true)
        .with_decorations(false)
}
pub fn popup(_: &Window) {}
pub fn pointer() -> Option<(i32, i32)> {
    let (c, n) = x11rb::connect(None).ok()?;
    let p = c
        .query_pointer(c.setup().roots[n].root)
        .ok()?
        .reply()
        .ok()?;
    Some((p.root_x as i32, p.root_y as i32))
}
pub fn monitor(x: i32, y: i32) -> (i32, i32, i32, i32) {
    if let Ok((c, n)) = x11rb::connect(None) {
        let root = &c.setup().roots[n];
        if let Ok(q) = c.randr_get_monitors(root.root, true) {
            if let Ok(reply) = q.reply() {
                for m in reply.monitors {
                    let r = (m.x as i32, m.y as i32, m.width as i32, m.height as i32);
                    if (r.0..r.0 + r.2).contains(&x) && (r.1..r.1 + r.3).contains(&y) {
                        return r;
                    }
                }
            }
        }
        return (
            0,
            0,
            root.width_in_pixels as i32,
            root.height_in_pixels as i32,
        );
    }
    (0, 0, 1920, 1080)
}
pub struct Tray;
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "glint".into()
    }
    fn title(&self) -> String {
        tr("Glint · Selection toolbar").into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data: super::icon(true),
        }]
    }
    fn activate(&mut self, _: i32, _: i32) {
        command("settings")
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        let item = |title: &str, cmd: &'static str| {
            StandardItem {
                label: title.to_owned(),
                activate: Box::new(move |_| command(cmd)),
                ..Default::default()
            }
            .into()
        };
        vec![
            item(tr("Glint  ·  Preferences"), "settings"),
            MenuItem::Separator,
            item(tr("Screen OCR       Ctrl+Alt+O"), "ocr"),
            item(tr("Clipboard toolbar    Ctrl+Alt+G"), "clipboard"),
            item(
                tr("Translate clipboard    Ctrl+Alt+Y"),
                "translate-clipboard",
            ),
            item(tr("Workspace"), "work"),
            MenuItem::Separator,
            item(tr("Pause / Resume"), "pause"),
            item(tr("Quit Glint"), "quit"),
        ]
    }
}
pub type Integration = Option<ksni::blocking::Handle<Tray>>;
pub fn refresh_tray(tray: &Integration) {
    if let Some(handle) = tray {
        handle.update(|_| ());
    }
}
pub fn start() -> Integration {
    use ksni::blocking::TrayMethods;
    if std::env::var_os("GLINT_ISOLATED").is_none() {
        thread::spawn(|| {
            if let Err(e) = atspi() {
                eprintln!("AT-SPI: {e}")
            }
        });
    }
    thread::spawn(|| {
        if let Err(e) = x11() {
            eprintln!("X11: {e}")
        }
    });
    match Tray.assume_sni_available(true).spawn() {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("Glint tray: {e}");
            None
        }
    }
}

static SEQ: AtomicU64 = AtomicU64::new(0);
static AX_TIME: OnceLock<std::sync::Mutex<Option<std::time::Instant>>> = OnceLock::new();
fn ax_recent() -> bool {
    AX_TIME
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(450))
}
fn x11() -> Fallible<()> {
    use arboard::{GetExtLinux, LinuxClipboardKind};
    let (c, n) = x11rb::connect(None)?;
    let root = c.setup().roots[n].root;
    c.xfixes_query_version(5, 0)?.reply()?;
    c.xfixes_select_selection_input(
        root,
        xproto::AtomEnum::PRIMARY.into(),
        xfixes::SelectionEventMask::SET_SELECTION_OWNER,
    )?
    .check()?;
    if c.xinput_xi_query_version(2, 0)?.reply().is_ok() {
        let _ = c
            .xinput_xi_select_events(
                root,
                &[xinput::EventMask {
                    deviceid: 1,
                    mask: vec![
                        xinput::XIEventMask::RAW_BUTTON_PRESS | xinput::XIEventMask::RAW_KEY_PRESS,
                    ],
                }],
            )?
            .check();
    }
    c.flush()?;
    let (tx, rx) = std::sync::mpsc::channel::<u32>();
    thread::spawn(move || {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            return;
        };
        while let Ok(mut owner) = rx.recv() {
            while let Ok(new) = rx.recv_timeout(Duration::from_millis(155)) {
                owner = new;
            }
            if owner == 0 || paused() || ax_recent() {
                continue;
            }
            let Ok((c, n)) = x11rb::connect(None) else {
                continue;
            };
            let root = c.setup().roots[n].root;
            let mut ready = false;
            for _ in 0..40 {
                let Ok(q) = c.query_pointer(root) else { break };
                let Ok(p) = q.reply() else { break };
                if !p.mask.contains(xproto::KeyButMask::BUTTON1) {
                    ready = true;
                    break;
                }
                thread::sleep(Duration::from_millis(55));
            }
            if !ready || ax_recent() {
                continue;
            }
            let Ok(q) = c.get_selection_owner(xproto::AtomEnum::PRIMARY.into()) else {
                continue;
            };
            if !q.reply().is_ok_and(|r| r.owner == owner) {
                continue;
            }
            let Ok(q) = c.get_input_focus() else { continue };
            let Ok(focus) = q.reply() else { continue };
            if let Ok(text) = clipboard
                .get()
                .clipboard(LinuxClipboardKind::Primary)
                .text()
            {
                if !ax_recent() {
                    selected(text, pointer(), Target::X11(focus.focus))
                }
            }
        }
    });
    loop {
        match c.wait_for_event()? {
            Event::XfixesSelectionNotify(e) if !paused() => {
                let _ = tx.send(e.owner);
            }
            Event::XinputRawKeyPress(_) if popup_visible() => command("hide"),
            Event::XinputRawButtonPress(_) if popup_visible() => {
                if let Some((x, y)) = pointer() {
                    crate::post(move |a| {
                        let inside = a.popup.borrow().as_ref().is_some_and(|p| {
                            use slint::ComponentHandle;
                            let pos = p.window().position();
                            let sz = p.window().size();
                            x >= pos.x
                                && x < pos.x + sz.width as i32
                                && y >= pos.y
                                && y < pos.y + sz.height as i32
                        });
                        if !inside {
                            a.hide();
                        }
                    });
                }
            }
            _ => {}
        }
    }
}
// GTK 4 exposes descendants lazily. Ask for child object paths once per new
// top-level window so TextSelectionChanged reaches us even on its first use.
// Never request document text while discovering the accessibility tree.
type Node = (String, OwnedObjectPath);
const ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESS: &str = "org.a11y.atspi.Accessible";
fn children(bus: &Connection, d: &str, p: &str) -> Vec<Node> {
    bus.call_method(Some(d), p, Some(ACCESS), "GetChildren", &())
        .ok()
        .and_then(|m| m.body().deserialize().ok())
        .unwrap_or_default()
}
fn gtk_path(p: &str) -> bool {
    p.contains("/a11y/") && !p.starts_with("/org/a11y/")
}
fn realize(bus: &Connection, (d, p): Node) {
    if !gtk_path(&p) || paused() {
        return;
    }
    let mut queue = std::collections::VecDeque::from([p]);
    let start = std::time::Instant::now();
    for _ in 0..160 {
        let Some(path) = queue.pop_front() else { break };
        if start.elapsed() > Duration::from_millis(250) {
            break;
        }
        for (dest, child) in children(bus, &d, &path) {
            if dest == d && gtk_path(&child) {
                queue.push_back(child);
            }
        }
    }
}
fn gtk_windows(bus: Connection) -> Fallible<()> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.a11y.atspi.Cache")?
        .member("AddAccessible")?
        .build();
    let iter = MessageIterator::for_match_rule(rule, &bus, Some(512))?;
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    let worker = bus.clone();
    thread::spawn(move || {
        for (dest, path) in children(&worker, "org.a11y.atspi.Registry", ROOT) {
            for node in children(&worker, &dest, &path) {
                realize(&worker, node);
            }
        }
        for item in rx {
            realize(&worker, item);
        }
    });
    type Entry = (
        Node,
        Node,
        Node,
        i32,
        i32,
        Vec<String>,
        String,
        u32,
        String,
        Vec<u32>,
    );
    for msg in iter.flatten() {
        let Ok((node, _, parent, _, _, _, _, _, _, _)) = msg.body().deserialize::<Entry>() else {
            continue;
        };
        if parent.1.as_str() == ROOT
            && gtk_path(&node.1)
            && msg.header().sender().is_some_and(|s| s.as_str() == node.0)
        {
            let _ = tx.try_send(node);
        }
    }
    Ok(())
}

fn atspi() -> Fallible<()> {
    let session = Connection::session()?;
    let address: String = Proxy::new(&session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")?
        .call("GetAddress", &())?;
    let bus = zbus::blocking::connection::Builder::address(address.as_str())?
        .method_timeout(Duration::from_millis(700))
        .build()?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface("org.a11y.atspi.Event.Object")?
        .member("TextSelectionChanged")?
        .build();
    let events = MessageIterator::for_match_rule(rule, &bus, Some(256))?;
    let registry = Proxy::new(
        &bus,
        "org.a11y.atspi.Registry",
        "/org/a11y/atspi/registry",
        "org.a11y.atspi.Registry",
    )?;
    let _: () = registry.call(
        "RegisterEvent",
        &("object:text-selection-changed", Vec::<String>::new(), ""),
    )?;
    let monitor = bus.clone();
    thread::spawn(move || {
        let _ = gtk_windows(monitor);
    });
    let (tx, rx) = std::sync::mpsc::channel::<(String, String, u64)>();
    let conn = bus.clone();
    thread::spawn(move || {
        while let Ok(mut data) = rx.recv() {
            while let Ok(new) = rx.recv_timeout(Duration::from_millis(115)) {
                data = new;
            }
            if !paused() {
                let _ = ax_selection(&conn, &data.0, &data.1, data.2);
            }
        }
    });
    for message in events {
        if paused() {
            continue;
        }
        let m = message?;
        let h = m.header();
        if let (Some(sender), Some(path)) = (h.sender(), h.path()) {
            let seq = SEQ.fetch_add(1, Ordering::Relaxed) + 1;
            let _ = tx.send((sender.to_string(), path.to_string(), seq));
        }
    }
    Ok(())
}
fn ax_selection(c: &Connection, dest: &str, path: &str, seq: u64) -> Fallible<()> {
    let obj = Proxy::new(c, dest, path, "org.a11y.atspi.Accessible")?;
    let role: u32 = obj.call("GetRole", &())?;
    if role == 40 {
        return Ok(());
    } // ATSPI_ROLE_PASSWORD_TEXT
    let text = Proxy::new(c, dest, path, "org.a11y.atspi.Text")?;
    let count: i32 = text.call("GetNSelections", &())?;
    if count != 1 {
        if popup_visible() {
            command("hide")
        }
        return Ok(());
    }
    let (start, end): (i32, i32) = text.call("GetSelection", &(0i32,))?;
    let (start, end) = (start.min(end), start.max(end));
    if start < 0 || end <= start || end - start > 32768 {
        return Ok(());
    }
    let content: String = text.call("GetText", &(start, end))?;
    let mut point = pointer();
    // GTK 4 on Wayland may reject screen coordinates altogether. XWayland
    // then reports its previous pointer position, which can be inside our last
    // popup. Prefer window-relative bounds to a repeatedly drifting anchor.
    if gtk_path(path) && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        if let Ok(component) = Proxy::new(c, dest, path, "org.a11y.atspi.Component") {
            if let Ok((x, y, w, h)) =
                component.call::<_, _, (i32, i32, i32, i32)>("GetExtents", &(1u32,))
            {
                let (px, py) = point.unwrap_or_default();
                let (left, top, width, height) = monitor(px, py);
                if w > 0 && h > 0 && x >= 0 && y >= 0 {
                    point = Some((
                        left + (x + w / 2).clamp(width / 4, 3 * width / 4),
                        top + (y + h / 3).clamp(100, height.max(200) - 100),
                    ));
                }
            }
        }
    }
    if let Ok((x, y, w, h)) =
        text.call::<_, _, (i32, i32, i32, i32)>("GetCharacterExtents", &(end - 1, 0u32))
    {
        if x > 0 && y > 0 && w >= 0 && h > 0 && h < 300 {
            point = Some((x + w, y));
        }
    }
    if seq == SEQ.load(Ordering::Relaxed) && !content.trim().is_empty() {
        AX_TIME
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .replace(std::time::Instant::now());
        selected(
            content.clone(),
            point,
            Target::Accessible(c.clone(), dest.into(), path.into(), start, end, content),
        );
    }
    Ok(())
}
pub fn edit(target: Target, paste: bool) {
    thread::spawn(move || {
        let result = match target {
            Target::Accessible(c, d, p, start, end, expected) => {
                ax_edit(&c, &d, &p, start, end, &expected, paste)
            }
            Target::X11(focus) => shortcut(Some(focus), paste),
            Target::Manual => shortcut(None, paste),
        };
        if result.is_err() {
            let _ = std::process::Command::new("notify-send")
                .args([
                    "Glint",
                    if paste {
                        tr("Paste is unavailable here. Use Ctrl+V.")
                    } else {
                        tr("Select all is unavailable here. Use Ctrl+A.")
                    },
                ])
                .status();
        }
    });
}
fn ax_edit(
    c: &Connection,
    d: &str,
    p: &str,
    start: i32,
    end: i32,
    expected: &str,
    paste: bool,
) -> Fallible<()> {
    let t = Proxy::new(c, d, p, "org.a11y.atspi.Text")?;
    let selected: (i32, i32) = t.call("GetSelection", &(0i32,))?;
    if selected != (start, end) && selected != (end, start) {
        return Err("selection changed".into());
    }
    if paste {
        let obj = Proxy::new(c, d, p, "org.a11y.atspi.Accessible")?;
        let state: Vec<u32> = obj.call("GetState", &())?;
        // GTK may drop FOCUSED when the user clicks a popup. Validate the
        // exact original field, range, text and EDITABLE state instead.
        let required = 1 << 7;
        if state.first().copied().unwrap_or_default() & required != required {
            return Err("read only".into());
        }
        let e = Proxy::new(c, d, p, "org.a11y.atspi.EditableText")?;
        let value = arboard::Clipboard::new()?.get_text()?;
        if value.is_empty() {
            return Err("empty".into());
        }
        // Do not delete the selected range unless the insertion has succeeded.
        let original: String = t.call("GetText", &(start, end))?;
        if original != expected {
            return Err("selection changed".into());
        }
        let inserted: bool = e.call("InsertText", &(end, value.as_str(), value.len() as i32))?;
        if !inserted {
            return Err("insert".into());
        }
        let check: String = t.call("GetText", &(end, end + value.chars().count() as i32))?;
        let unchanged: String = t.call("GetText", &(start, end))?;
        if check != value || original != unchanged {
            return Err("insert refused".into());
        }
        if !e.call::<_, _, bool>("DeleteText", &(start, end))? {
            return Err("delete refused".into());
        }
    } else {
        let len: i32 = t.get_property("CharacterCount")?;
        if !t.call::<_, _, bool>("SetSelection", &(0i32, 0i32, len))? {
            return Err("select".into());
        }
    }
    Ok(())
}
fn shortcut(focus: Option<u32>, paste: bool) -> Fallible<()> {
    let (c, _) = x11rb::connect(None)?;
    let current = c.get_input_focus()?.reply()?.focus;
    if current <= 1 || focus.is_some_and(|x| x != current) {
        return Err("focus".into());
    }
    let code = if paste { 55 } else { 38 };
    for (event, key) in [(2, 37), (2, code), (3, code), (3, 37)] {
        c.xtest_fake_input(event, key, 0, 0, 0, 0, 0)?;
    }
    c.flush()?;
    let _ = c.get_input_focus()?.reply()?;
    Ok(())
}
pub fn capture() -> Result<Option<Capture>, String> {
    portal().map_err(|e| tr("Could not capture the screen. {e}").replace("{e}", &e.to_string()))
}
fn portal() -> Fallible<Option<Capture>> {
    let c = Connection::session()?;
    let token = format!(
        "glint{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    );
    let name = c
        .unique_name()
        .ok_or("D-Bus")?
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");
    let request = format!("/org/freedesktop/portal/desktop/request/{name}/{token}");
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.portal.Desktop")?
        .path(request.as_str())?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let mut events = MessageIterator::for_match_rule(rule, &c, Some(2))?;
    let p = Proxy::new(
        &c,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot",
    )?;
    let opts = HashMap::from([
        ("interactive", Value::from(true)),
        ("handle_token", Value::from(token.as_str())),
    ]);
    let _: OwnedObjectPath = p.call("Screenshot", &("", opts))?;
    let msg = events.next().ok_or(tr("No screenshot returned."))??;
    let (code, mut data): (u32, HashMap<String, OwnedValue>) = msg.body().deserialize()?;
    if code == 1 {
        return Ok(None);
    }
    let uri = String::try_from(data.remove("uri").ok_or(tr("No image returned."))?)?;
    let path = percent_encoding::percent_decode_str(
        uri.strip_prefix("file://")
            .ok_or(tr("Invalid screenshot path."))?,
    )
    .decode_utf8()?
    .into_owned()
    .into();
    Ok(Some(Capture { path, temp: None }))
}
