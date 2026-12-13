#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod components;
use components::Pack;
mod config;
mod i18n;
use i18n::tr;
mod platform;
mod services;
mod themes;
mod toolbar;
mod web;
slint::include_modules!();

use config::{Config, Keys, Plugin, Shortcut, LANGS, SERVICES};
use i_slint_backend_winit::{Backend, WinitWindowAccessor};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode};
use std::{
    cell::{Cell, RefCell},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

static PAUSED: AtomicBool = AtomicBool::new(false);
static POPPING: AtomicBool = AtomicBool::new(false);
thread_local! {
    static APP:RefCell<Option<App>>=const {RefCell::new(None)};
    static CREATING_BAR:Cell<bool>=const{Cell::new(false)};
}
fn app(f: impl FnOnce(&App)) {
    APP.with_borrow(|a| {
        if let Some(a) = a {
            f(a)
        }
    })
}
pub fn post(f: impl FnOnce(&App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || app(f));
}
pub fn command(s: &'static str) {
    post(move |a| a.command(s));
}
pub fn paused() -> bool {
    PAUSED.load(Ordering::Relaxed)
}
pub fn popup_visible() -> bool {
    POPPING.load(Ordering::Relaxed)
}
pub fn selected(text: String, position: Option<(i32, i32)>, target: platform::Target) {
    if !paused() && !text.trim().is_empty() && text.len() <= 131072 {
        post(move |a| {
            if !paused() {
                a.offer(text, position, target);
            }
        });
    }
}
fn strings<const N: usize>(a: [&str; N]) -> ModelRc<SharedString> {
    a.map(SharedString::from).into()
}
fn present<T: ComponentHandle>(win: &T) {
    if let Err(e) = win.show() {
        eprintln!("Glint: {e}");
    }
    win.window().with_winit_window(|w| {
        w.set_minimized(false);
        w.focus_window();
    });
}
fn minimize(win: &impl ComponentHandle) {
    // Use the same native window as present() so restoration and repeated
    // minimization work on XWayland even when Slint's state is out of date.
    win.window().with_winit_window(|w| w.set_minimized(true));
}
#[derive(Clone)]
struct Pending {
    pack: Pack,
    resume: Option<u64>,
    stop: Arc<AtomicBool>,
}
pub struct App {
    setup: Setup,
    pending: RefCell<Option<Pending>>,
    settings: Settings,
    work: Work,
    popup: RefCell<Option<Popup>>,
    config: RefCell<Config>,
    keys: RefCell<Keys>,
    plugins: RefCell<Vec<Plugin>>,
    clipboard: RefCell<arboard::Clipboard>,
    text: RefCell<String>,
    target: RefCell<platform::Target>,
    timer: Timer,
    notice: Timer,
    job: Cell<u64>,
    trial: Cell<bool>,
    tray: platform::Integration,
}
impl App {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let config = Config::load();
        let settings = Settings::new()?;
        config.ui_language.apply();
        settings.on_set_option(|key, index| app(|a| a.set(&key, index as usize)));
        settings.on_move_button(|from, to| {
            app(|a| {
                if toolbar::reorder(&mut a.config.borrow_mut().order, from as usize, to as usize) {
                    a.order_changed();
                }
            })
        });
        settings.on_command(|s| app(|a| a.command(&s)));
        let work = Work::new()?;
        work.on_run(|s| app(|a| a.command(&s)));
        work.on_plugin(|n| app(|a| a.plugin(n as usize)));
        work.window().on_close_requested(|| {
            app(|a| a.clear());
            slint::CloseRequestResponse::HideWindow
        });
        let setup = Setup::new()?;
        setup.on_run(|s| app(|a| a.command(&s)));
        setup.window().on_close_requested(|| {
            app(|a| a.cancel_setup());
            slint::CloseRequestResponse::HideWindow
        });
        let this = Self {
            setup,
            pending: RefCell::default(),
            settings,
            work,
            popup: RefCell::new(None),
            config: RefCell::new(config),
            tray: platform::start(),
            keys: RefCell::new(config::read("keys.json")),
            plugins: RefCell::new(config::plugins()),
            clipboard: RefCell::new(arboard::Clipboard::new()?),
            text: RefCell::default(),
            target: RefCell::default(),
            timer: Timer::default(),
            notice: Timer::default(),
            job: Cell::new(0),
            trial: Cell::new(false),
        };
        this.localize();
        this.sync();
        Ok(this)
    }
    fn clear(&self) {
        self.job.set(self.job.get() + 1);
        self.work.set_source_text("".into());
        self.work.set_output("".into());
        self.work.set_busy(false);
        self.work.set_note("".into());
        self.work.set_more(false);
    }
    fn shortcut(&self, slot: Shortcut) -> Option<Plugin> {
        let config = self.config.borrow();
        self.plugins
            .borrow()
            .iter()
            .find(|p| p.shortcut == Some(slot) && p.enabled(&config))
            .cloned()
    }
    fn localize(&self) {
        let s = &self.settings;
        let language = self.config.borrow().ui_language;
        s.set_chinese(language == i18n::Language::Chinese);
        s.set_themes(themes::all().into());
        s.set_services(strings(SERVICES.map(tr)));
        s.set_languages(strings(LANGS.map(tr)));
        s.set_shortcuts(tr(platform::SHORTCUTS).into());
        s.set_ocr_keys(strings(platform::OCR_KEYS));
        s.set_ocr_hint(tr(platform::OCR_HINT).into());
        let heading = self.work.get_heading();
        self.work.set_heading(tr(i18n::source(&heading)).into());
        let note = self.work.get_note();
        self.work.set_note(tr(i18n::source(&note)).into());
        s.set_notice("".into());
    }
    fn sync(&self) {
        let s = &self.settings;
        let c = self.config.borrow();
        s.global::<Style>().set_appearance(c.appearance as i32);
        self.setup
            .global::<Style>()
            .set_appearance(c.appearance as i32);
        self.work
            .global::<Style>()
            .set_appearance(c.appearance as i32);
        s.set_theme(c.theme as i32);
        s.set_mode(c.toolbar_mode());
        s.set_order(c.order.as_slice().into());
        s.set_duration(c.duration as i32);
        s.set_cloud(c.cloud);
        s.set_service(c.provider as i32);
        s.set_target(c.target as i32);
        s.set_ocr_language(c.ocr_lang as i32);
        s.set_paused(paused());
        s.set_url(c.urls[c.provider].as_str().into());
        s.set_model(c.models[c.provider].as_str().into());
        s.set_secret(self.keys.borrow().translation[c.provider].as_str().into());
        s.set_ocr_secret(self.keys.borrow().ocr.as_str().into());
        self.work
            .set_provider(format!("{}  ›", tr(SERVICES[c.provider])).into());
        self.work
            .set_language(format!("{}  ›", tr(LANGS[c.target])).into());
        s.set_google_enabled(self.shortcut(Shortcut::Google).is_some());
        s.set_link_enabled(self.shortcut(Shortcut::Link).is_some());
        let plugins = self.plugins.borrow();
        let items = plugins
            .iter()
            .map(|p| Addon {
                title: tr(&p.name).into(),
                enabled: p.enabled(&c),
                description: match p.shortcut {
                    Some(Shortcut::Google) => tr("Toolbar · Google"),
                    Some(Shortcut::Link) => tr("Toolbar · Links only"),
                    None if p.online() => tr("More · Web"),
                    None => tr("More · Local"),
                }
                .into(),
            })
            .collect::<Vec<_>>();
        s.set_addons(items.as_slice().into());
        let names = plugins
            .iter()
            .filter(|p| p.shortcut.is_none() && p.enabled(&c))
            .map(|p| {
                if p.online() {
                    format!("{}  ↗", tr(&p.name)).into()
                } else {
                    tr(&p.name).into()
                }
            })
            .collect::<Vec<SharedString>>();
        self.work.set_actions(names.as_slice().into());
    }
    fn message(&self, s: &str) {
        self.settings.set_notice(s.into());
        self.notice
            .start(TimerMode::SingleShot, Duration::from_secs(3), || {
                app(|a| a.settings.set_notice("".into()))
            });
    }
    fn save(&self, keys: bool) {
        if config::save("config.json", &*self.config.borrow()).is_err()
            || keys && config::save("keys.json", &*self.keys.borrow()).is_err()
        {
            self.message(tr("Cannot save preferences. Check folder permissions."));
        }
    }
    fn order_changed(&self) {
        self.settings
            .set_order(self.config.borrow().order.as_slice().into());
        self.save(false);
        if self.trial.get() {
            self.hide();
        }
    }
    fn set(&self, key: &str, n: usize) {
        let mut c = self.config.borrow_mut();
        match key {
            "ui-language" => {
                c.ui_language = if n == 1 {
                    i18n::Language::Chinese
                } else {
                    i18n::Language::English
                };
                c.ui_language.apply();
            }
            "service" => {
                c.provider = n;
                if n == 0 && c.target > 2 {
                    c.target = 0;
                }
            }
            "target" => {
                if c.provider == 0 && n > 2 {
                    self.message(tr(
                        "Choose another service to translate beyond English and Chinese.",
                    ));
                    return;
                }
                c.target = n;
            }
            "appearance" => c.appearance = config::Appearance::from_index(n),
            "theme" => c.theme = themes::valid_index(n),
            "mode" => c.layout = n.clamp(1, 2),
            "icons-only" => c.icons_only = n == 1,
            "duration" => c.duration = n,
            "cloud" => c.cloud = n == 1,
            "ocr-lang" => c.ocr_lang = n,
            "plugin" => {
                let name = self.plugins.borrow()[n].name.clone();
                if c.disabled.contains(&name) {
                    c.disabled.retain(|s| *s != name)
                } else {
                    c.disabled.push(name)
                }
            }
            _ => return,
        }
        drop(c);
        if key == "ui-language" {
            self.hide();
            self.localize();
            platform::refresh_tray(&self.tray);
        }
        self.save(false);
        self.sync();
    }
    fn hide(&self) {
        POPPING.store(false, Ordering::Relaxed);
        self.timer.stop();
        self.trial.set(false);
        if let Some(p) = self.popup.take() {
            let _ = p.hide();
        }
        self.text.take();
        self.target.take();
    }
    fn offer(&self, text: String, position: Option<(i32, i32)>, target: platform::Target) {
        self.hide();
        CREATING_BAR.set(true);
        let result = Popup::new();
        CREATING_BAR.set(false);
        let Ok(p) = result else { return };
        let c = self.config.borrow();
        p.set_palette(themes::get(c.theme));
        p.set_mode(c.toolbar_mode());
        p.set_chinese(c.ui_language == i18n::Language::Chinese);
        p.set_order(c.order.as_slice().into());
        p.set_show_google(self.shortcut(Shortcut::Google).is_some());
        p.set_show_link(
            self.shortcut(Shortcut::Link).is_some() && web::selected_link(&text).is_some(),
        );
        p.on_act(|tool| app(|a| a.execute(tool)));
        let (x, y) = position.or_else(platform::pointer).unwrap_or((400, 300));
        let size = (p.get_popup_width(), p.get_popup_height());
        let (px, py) = place((x, y), size, platform::monitor(x, y));
        p.window()
            .set_position(slint::PhysicalPosition::new(px, py));
        if let Err(e) = p.show() {
            eprintln!("Glint: {e}");
            return;
        }
        p.window().with_winit_window(|w| {
            let sz = w.outer_size();
            let (px, py) = place(
                (x, y),
                (sz.width as i32, sz.height as i32),
                platform::monitor(x, y),
            );
            w.set_outer_position(i_slint_backend_winit::winit::dpi::PhysicalPosition::new(
                px, py,
            ));
            platform::popup(w);
        });
        self.text.replace(text);
        self.target.replace(target);
        self.popup.replace(Some(p));
        POPPING.store(true, Ordering::Relaxed);
        self.timer.start(
            TimerMode::SingleShot,
            Duration::from_secs([3, 6, 12][c.duration]),
            || app(App::hide),
        );
    }
    fn execute(&self, tool: Tool) {
        let text = self.text.borrow().clone();
        match tool {
            Tool::Copy => {
                if self.clipboard.borrow_mut().set_text(text.clone()).is_ok() {
                    if let Some(p) = self.popup.borrow().as_ref() {
                        p.set_copied(true)
                    }
                    self.timer
                        .start(TimerMode::SingleShot, Duration::from_millis(340), || {
                            app(App::hide)
                        });
                } else {
                    self.open(&text, tr("Copy failed"));
                }
            }
            Tool::Paste | Tool::SelectAll if self.trial.get() => {
                let content = if tool == Tool::Paste {
                    self.clipboard.borrow_mut().get_text().unwrap_or_default()
                } else {
                    text
                };
                self.open(&content, tr("Toolbar preview"));
                if tool == Tool::SelectAll {
                    self.work.invoke_select_source();
                }
            }
            Tool::Paste | Tool::SelectAll => {
                let t = self.target.take();
                self.hide();
                platform::edit(t, tool == Tool::Paste);
            }
            Tool::Translate => {
                self.open(&text, tr("Translate"));
                self.translate();
            }
            Tool::Google | Tool::Link => {
                let slot = if tool == Tool::Google {
                    Shortcut::Google
                } else {
                    Shortcut::Link
                };
                self.hide();
                if let Some(plugin) = self.shortcut(slot) {
                    if let Err(message) = plugin.run(&text) {
                        self.open(&text, tr(&plugin.name));
                        self.work.set_note(message.into());
                    }
                }
            }
            Tool::More => {
                self.open(&text, tr("More actions"));
                self.work.set_more(true);
            }
        }
    }
    fn open(&self, text: &str, heading: &str) {
        self.hide();
        self.clear();
        self.work.set_heading(heading.into());
        self.work.set_source_text(text.into());
        present(&self.work);
    }
    fn plugin(&self, n: usize) {
        let c = self.config.borrow();
        if let Some(p) = self
            .plugins
            .borrow()
            .iter()
            .filter(|p| p.shortcut.is_none() && p.enabled(&c))
            .nth(n)
        {
            let w = &self.work;
            w.set_more(false);
            w.set_heading(tr(&p.name).into());
            match p.run(&w.get_source_text()) {
                Ok(s) if s.is_empty() => w.set_note(tr("Browser opened").into()),
                Ok(s) => w.set_output(s.into()),
                Err(e) => w.set_note(e.into()),
            }
        }
    }
    fn command(&self, s: &str) {
        let w = &self.work;
        match s {
            "settings" => present(&self.settings),
            "reset-order" => {
                self.config.borrow_mut().order = toolbar::defaults();
                self.order_changed();
            }
            "minimize-settings" => minimize(&self.settings),
            "minimize-work" => minimize(w),
            "minimize-setup" => minimize(&self.setup),
            "cancel-setup" => {
                self.cancel_setup();
                let _ = self.setup.hide();
            }
            "install" => self.install(),
            "setup-ocr" => self.check_setup(Pack::Ocr),
            "setup-translation" => self.check_setup(Pack::Translation),
            "config" | "folder" => {
                let dir = if s == "config" {
                    config::root()
                } else {
                    config::root().join("plugins")
                };
                let _ = open::that_detached(dir);
            }
            "pause" => {
                PAUSED.fetch_xor(true, Ordering::Relaxed);
                self.hide();
                self.sync();
            }
            "quit" => {
                let _ = slint::quit_event_loop();
            }
            "hide" => self.hide(),
            "refresh" | "reload" => {
                self.plugins.replace(config::plugins());
                self.sync();
                if s == "refresh" {
                    self.message(tr("Plugins reloaded"));
                }
            }
            "fields" => {
                let s = &self.settings;
                let mut c = self.config.borrow_mut();
                let mut keys = self.keys.borrow_mut();
                let i = c.provider;
                c.urls[i] = s.get_url().into();
                c.models[i] = s.get_model().into();
                keys.translation[i] = s.get_secret().into();
                keys.ocr = s.get_ocr_secret().into();
                drop(c);
                drop(keys);
                self.save(true);
            }
            "try" => {
                let example = if self.settings.get_link_preview() {
                    "www.example.com"
                } else {
                    "This is a useful tool."
                };
                self.offer(example.into(), None, Default::default());
                self.trial.set(true);
            }
            "work" if w.window().is_visible() => present(w),
            "work" => self.open("", tr("Translate")),
            "clipboard" | "translate-clipboard" => {
                let text = self.clipboard.borrow_mut().get_text().unwrap_or_default();
                if text.is_empty() {
                    self.open("", tr("Clipboard is empty"));
                } else if s == "clipboard" {
                    self.offer(text, None, Default::default());
                } else {
                    self.open(&text, tr("Translate clipboard"));
                    self.translate();
                }
            }
            "ocr" => {
                self.hide();
                if self.config.borrow().cloud && self.keys.borrow().ocr.trim().is_empty() {
                    self.settings.set_page(2);
                    self.message(tr("Enter a cloud API key or use local OCR."));
                    present(&self.settings);
                    return;
                }
                let _ = self.settings.hide();
                let _ = w.hide();
                self.clear();
                self.ocr();
            }
            "provider" => {
                let i = (self.config.borrow().provider + 1) % SERVICES.len();
                self.set("service", i);
            }
            "language" => {
                let c = self.config.borrow();
                let i = (c.target + 1) % if c.provider == 0 { 3 } else { LANGS.len() };
                drop(c);
                self.set("target", i);
            }
            "translate" => self.translate(),
            "copy" | "result" => {
                let value = if s == "copy" {
                    w.get_source_text()
                } else {
                    w.get_output()
                };
                w.set_note(
                    if value.is_empty() {
                        tr("Nothing to copy")
                    } else if self
                        .clipboard
                        .borrow_mut()
                        .set_text(value.to_string())
                        .is_ok()
                    {
                        tr("Copied to clipboard")
                    } else {
                        tr("Copy failed")
                    }
                    .into(),
                );
            }
            "back" => {
                w.set_more(false);
                w.set_heading(tr("Translate").into());
            }
            _ => {}
        }
    }
    fn check_setup(&self, pack: Pack) {
        let lang = self.config.borrow().ocr_lang;
        self.message(tr("Checking offline components…"));
        std::thread::spawn(move || {
            let ready = match pack {
                Pack::Ocr => services::ocr_ready(lang),
                Pack::Translation => services::translation_ready(),
            };
            post(move |a| {
                if ready {
                    a.message(tr("Offline components are ready."));
                } else {
                    a.offer_setup(pack, None);
                }
            });
        });
    }

    fn offer_setup(&self, pack: Pack, resume: Option<u64>) {
        if let Some(pending) = self.pending.borrow_mut().as_mut() {
            if pending.pack == pack && resume.is_some() {
                pending.resume = resume;
            }
            present(&self.setup);
            return;
        }
        self.pending.replace(Some(Pending {
            pack,
            resume,
            stop: Arc::new(AtomicBool::new(false)),
        }));
        self.setup.set_ocr(pack == Pack::Ocr);
        self.setup.set_size_mb(pack.size_mb() as i32);
        self.setup.set_busy(false);
        self.setup.set_failed(false);
        present(&self.setup);
    }

    fn cancel_setup(&self) {
        if let Some(p) = self.pending.take() {
            p.stop.store(true, Ordering::Relaxed);
        }
    }

    fn install(&self) {
        if self.setup.get_busy() {
            return;
        }
        let Some(pending) = self.pending.borrow().clone() else {
            return;
        };
        self.setup.set_percent(0);
        self.setup.set_failed(false);
        self.setup.set_status(tr("Preparing download…").into());
        self.setup.set_busy(true);
        std::thread::spawn(move || {
            let stop = pending.stop;
            let result = components::install(pending.pack, &stop, |phase, n, total| {
                let phase = phase.to_string();
                let flag = stop.clone();
                post(move |a| {
                    if !flag.load(Ordering::Relaxed) {
                        a.setup.set_status(tr(&phase).into());
                        a.setup.set_percent((100 * n / total) as i32);
                    }
                });
            });
            post(move |a| {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                a.setup.set_busy(false);
                if let Err(e) = result {
                    a.setup.set_status(tr(e).into());
                    a.setup.set_failed(true);
                    return;
                }
                let _ = a.setup.hide();
                let Some(p) = a.pending.take() else { return };
                a.message(tr("Offline components are ready."));
                if p.resume == Some(a.job.get()) {
                    match p.pack {
                        Pack::Translation if a.config.borrow().provider == 0 => a.translate(),
                        Pack::Ocr if !a.config.borrow().cloud => a.ocr(),
                        _ => {}
                    }
                }
            });
        });
    }
    fn translate(&self) {
        let text = self.work.get_source_text().to_string();
        let c = self.config.borrow().clone();
        let k = self.keys.borrow().clone();
        let id = self.job.get() + 1;
        self.job.set(id);
        self.work.set_busy(true);
        self.work.set_output("".into());
        self.work.set_note(
            tr("Using {}")
                .replace("{}", tr(SERVICES[c.provider]))
                .into(),
        );
        std::thread::spawn(move || {
            let result = services::translate(&c, &k, &text);
            post(move |a| {
                if a.job.get() != id {
                    return;
                }
                let w = &a.work;
                w.set_busy(false);
                match result {
                    Ok(s) => {
                        w.set_output(s.into());
                        w.set_note(tr("Translation complete").into());
                    }
                    Err(s) if c.provider == 0 && i18n::source(&s) == services::OFFLINE_ERROR => {
                        w.set_note(tr("Offline setup required").into());
                        a.offer_setup(Pack::Translation, Some(id));
                    }
                    Err(s) => w.set_note(s.into()),
                }
            });
        });
    }
    fn ocr(&self) {
        let c = self.config.borrow().clone();
        let k = self.keys.borrow().clone();
        let id = self.job.get();
        std::thread::spawn(move || {
            if !c.cloud && !services::ocr_ready(c.ocr_lang) {
                post(move |a| {
                    if a.job.get() == id {
                        a.offer_setup(Pack::Ocr, Some(id));
                    }
                });
                return;
            }
            std::thread::sleep(Duration::from_millis(260));
            let result = match platform::capture() {
                Ok(None) => return,
                Ok(Some(file)) => {
                    post(move |a| {
                        if a.job.get() == id {
                            a.work.set_busy(true);
                            a.work.set_heading(tr("Reading text…").into());
                            present(&a.work);
                        }
                    });
                    services::ocr(&c, &k, file.path())
                }
                Err(e) => Err(e),
            };
            post(move |a| {
                if a.job.get() == id {
                    match result {
                        Ok(s) => a.open(&s, tr("Screen OCR")),
                        Err(e) => {
                            a.open("", tr("Screen OCR"));
                            a.work.set_note(e.into());
                        }
                    }
                }
            });
        });
    }
}
fn place(
    (x, y): (i32, i32),
    (w, h): (i32, i32),
    (left, top, width, height): (i32, i32, i32, i32),
) -> (i32, i32) {
    let y = if y - h - 9 < top { y + 16 } else { y - h - 9 };
    (
        (x - w / 2).clamp(left, (left + width - w).max(left)),
        y.clamp(top, (top + height - h).max(top)),
    )
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arg = std::env::args().nth(1).unwrap_or_else(|| "settings".into());
    if matches!(arg.as_str(), "--install-ocr" | "--install-translation") {
        Config::load().ui_language.select();
        #[cfg(target_os = "macos")]
        if arg == "--install-ocr" && services::ocr_ready(0) {
            return Ok(());
        }
        components::install_cli(if arg == "--install-ocr" {
            Pack::Ocr
        } else {
            Pack::Translation
        })?;
        return Ok(());
    }
    if arg == "--ocr-file" || arg == "--translate" {
        let c = Config::load();
        c.ui_language.select();
        let k = config::read("keys.json");
        let result = if arg == "--ocr-file" {
            services::ocr(
                &c,
                &k,
                std::path::Path::new(&std::env::args().nth(2).ok_or("missing path")?),
            )
        } else {
            services::translate(&c, &k, &std::io::read_to_string(std::io::stdin())?)
        };
        println!("{}", result?);
        return Ok(());
    }
    let arg = arg.trim_start_matches('-');
    if !matches!(
        arg,
        "settings"
            | "clipboard"
            | "translate-clipboard"
            | "background"
            | "work"
            | "quit"
            | "try"
            | "pause"
            | "ocr"
            | "hide"
    ) {
        return Err("unknown Glint command".into());
    }
    if !platform::primary(arg)? || matches!(arg, "quit" | "hide") {
        return Ok(());
    }
    let backend = Backend::builder()
        .with_window_attributes_hook(|a| {
            if CREATING_BAR.get() {
                platform::attributes(a)
            } else {
                a
            }
        })
        .build()?;
    slint::platform::set_platform(Box::new(backend))?;
    APP.set(Some(App::new()?));
    app(|a| a.command(arg));
    slint::run_event_loop_until_quit()?;
    APP.take();
    Ok(())
}
#[cfg(test)]
mod test {
    #[test]
    fn position() {
        assert_eq!(
            super::place((-2, 10), (420, 82), (-1920, 0, 1920, 1080)),
            (-420, 26)
        );
        assert_eq!(
            super::place((10, 200), (420, 82), (0, 0, 1920, 1080)),
            (0, 109)
        );
    }
}
