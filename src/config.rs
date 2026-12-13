use crate::i18n::tr;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub fn root() -> PathBuf {
    if let Some(path) = std::env::var_os("GLINT_CONFIG_DIR") {
        return path.into();
    }
    ProjectDirs::from("dev", "Glint", "glint")
        .unwrap()
        .config_dir()
        .into()
}
pub const SERVICES: [&str; 5] = ["Offline", "DeepL", "LibreTranslate", "Ollama", "OpenAI API"];
pub const LANGS: [&str; 6] = [
    "Auto (EN/ZH)",
    "Chinese",
    "English",
    "Japanese",
    "Korean",
    "French",
];

// Stored by name so the app appearance is independent of toolbar theme IDs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light = 1,
    Dark = 2,
    #[default]
    #[serde(other)]
    System = 0,
}

impl Appearance {
    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::System,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub appearance: Appearance,
    pub ui_language: crate::i18n::Language,
    pub theme: usize,
    pub layout: usize,
    pub icons_only: bool,
    pub duration: usize,
    #[serde(with = "crate::toolbar")]
    pub order: Vec<crate::Tool>,
    pub provider: usize,
    pub target: usize,
    pub cloud: bool,
    pub ocr_lang: usize,
    pub urls: [String; 5],
    pub models: [String; 5],
    pub disabled: Vec<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            appearance: Default::default(),
            ui_language: Default::default(),
            theme: 0,
            layout: 1,
            icons_only: false,
            duration: 1,
            order: crate::toolbar::defaults(),
            provider: 0,
            target: 0,
            cloud: false,
            ocr_lang: 0,
            urls: [
                "",
                "",
                "http://127.0.0.1:5000/translate",
                "http://127.0.0.1:11434/api/generate",
                "https://api.openai.com/v1/chat/completions",
            ]
            .map(Into::into),
            models: ["", "", "", "qwen2.5:3b", "gpt-4o-mini"].map(Into::into),
            disabled: vec![],
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    pub translation: [String; 5],
    pub ocr: String,
}

pub fn read<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    fs::read(root().join(name))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
pub fn save(name: &str, value: &impl Serialize) -> std::io::Result<()> {
    let dir = root();
    fs::create_dir_all(&dir)?;
    let mut f = tempfile::NamedTempFile::new_in(&dir)?;
    f.write_all(&serde_json::to_vec_pretty(value)?)?;
    f.persist(dir.join(name))?;
    Ok(())
}
impl Config {
    pub fn load() -> Self {
        let mut c: Config = read("config.json");
        for id in &mut c.disabled {
            if matches!(
                id.as_str(),
                "谷歌搜索" | "打开链接" | "转换为大写" | "转换为小写" | "整理空格" | "格式化 JSON"
            ) {
                *id = crate::i18n::source(id).to_owned();
            }
        }
        c.theme = crate::themes::valid_index(c.theme);
        // The old three-way selector used layout 0 for icons. Keep the last
        // text layout separately so turning the switch off restores it.
        c.icons_only |= c.layout == 0;
        c.layout = c.layout.clamp(1, 2);
        c.duration = c.duration.min(2);
        c.provider = c.provider.min(SERVICES.len() - 1);
        c.target = c.target.min(LANGS.len() - 1);
        c.ocr_lang = c.ocr_lang.min(2);
        c
    }
    pub fn toolbar_mode(&self) -> i32 {
        if self.icons_only {
            0
        } else {
            self.layout as i32
        }
    }
    pub fn target_for(&self, text: &str) -> &'static str {
        let mut n = self.target;
        if n == 0 {
            let han = text
                .chars()
                .filter(|c| ('\u{3400}'..='\u{9fff}').contains(c))
                .count();
            let latin = text.chars().filter(char::is_ascii_alphabetic).count();
            n = if han > 0 && han * 6 >= latin { 2 } else { 1 };
        }
        ["auto", "zh", "en", "ja", "ko", "fr"][n]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Google,
    Link,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Plugin {
    // Only the bundled manifests can occupy the two toolbar positions.
    #[serde(skip)]
    pub shortcut: Option<Shortcut>,
    pub name: String,
    pub action: String,
    #[serde(default)]
    pub url: String,
}
impl Plugin {
    fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.name.chars().count() <= 24
            && (matches!(
                self.action.as_str(),
                "upper" | "lower" | "compact" | "json" | "open_link"
            ) || (self.action == "url"
                && self.url.starts_with("https://")
                && self.url.contains("{text}")))
    }
    pub fn enabled(&self, c: &Config) -> bool {
        !c.disabled.contains(&self.name)
    }
    pub fn online(&self) -> bool {
        matches!(self.action.as_str(), "url" | "open_link")
    }
    fn destination(&self, text: &str) -> Result<String, String> {
        match self.action.as_str() {
            "url" => crate::web::fill_template(&self.url, text),
            "open_link" => crate::web::selected_link(text)
                .map(String::from)
                .ok_or_else(|| tr("Select a complete URL.").into()),
            _ => Err(tr("This plugin has no web action.").into()),
        }
    }
    pub fn run(&self, text: &str) -> Result<String, String> {
        if !self.valid() {
            return Err(tr("Invalid plugin configuration.").into());
        }
        Ok(match self.action.as_str() {
            "upper" => text.to_uppercase(),
            "lower" => text.to_lowercase(),
            "compact" => text.split_whitespace().collect::<Vec<_>>().join(" "),
            "json" => serde_json::from_str::<serde_json::Value>(text)
                .ok()
                .and_then(|s| serde_json::to_string_pretty(&s).ok())
                .ok_or(tr("The selection is not valid JSON."))?,
            _ => {
                open::that_detached(self.destination(text)?)
                    .map_err(|_| tr("Could not open the browser."))?;
                return Ok(String::new());
            }
        })
    }
}
fn web_plugins() -> Vec<Plugin> {
    [
        (
            Shortcut::Google,
            include_str!("../plugins/google-search.json"),
        ),
        (Shortcut::Link, include_str!("../plugins/open-link.json")),
    ]
    .into_iter()
    .map(|(slot, json)| {
        let mut p: Plugin = serde_json::from_str(json).expect("bundled plugin manifest");
        p.shortcut = Some(slot);
        p
    })
    .collect()
}

pub fn plugins() -> Vec<Plugin> {
    let mut list = web_plugins();
    let dir = root().join("plugins");
    let _ = fs::create_dir_all(&dir);
    for (name, action) in [
        ("Uppercase", "upper"),
        ("Lowercase", "lower"),
        ("Normalize spaces", "compact"),
        ("Format JSON", "json"),
    ] {
        list.push(Plugin {
            shortcut: None,
            name: name.into(),
            action: action.into(),
            url: String::new(),
        });
    }
    let mut paths: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .collect();
    paths.sort();
    for path in paths {
        if let Some(p) = load_plugin(&path) {
            if !list.iter().any(|x| x.name == p.name) {
                list.push(p);
            }
        }
    }
    list
}
fn load_plugin(path: &Path) -> Option<Plugin> {
    if path.extension()? != "json" || fs::metadata(path).ok()?.len() > 8192 {
        return None;
    }
    let p: Plugin = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    p.valid().then_some(p)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn appearance_is_independent_of_toolbar_theme() {
        let mut c: Config = serde_json::from_str(r#"{"theme":7,"icons_only":true}"#).unwrap();
        assert_eq!(c.appearance, Appearance::System);
        for (index, name) in ["system", "light", "dark"].into_iter().enumerate() {
            c.appearance = Appearance::from_index(index);
            assert_eq!(c.appearance as usize, index);
            let saved = serde_json::to_value(&c).unwrap();
            assert_eq!(saved["appearance"], name);
            let restored: Config = serde_json::from_value(saved).unwrap();
            assert_eq!(restored.appearance, c.appearance);
            assert_eq!(restored.theme, 7);
            assert!(restored.icons_only);
        }
        let future: Config = serde_json::from_str(r#"{"appearance":"other","theme":2}"#).unwrap();
        assert_eq!((future.appearance, future.theme), (Appearance::System, 2));
    }

    #[test]
    fn web_actions_are_independent() {
        let list = web_plugins();
        let mut c = Config::default();
        assert!(list.iter().all(|p| p.valid() && p.enabled(&c)));
        let term = "中文 Rust + C++ & café #?=100%";
        let google = &list[0];
        let link = &list[1];
        let dest = url::Url::parse(&google.destination(term).unwrap()).unwrap();
        assert_eq!(dest.host_str(), Some("www.google.com"));
        assert_eq!(dest.path(), "/search");
        assert!(dest.fragment().is_none());
        assert_eq!(
            dest.query_pairs().collect::<Vec<_>>(),
            vec![("q".into(), term.into())]
        );
        assert!(google.destination("   ").is_err());
        assert!(link.destination(term).is_err());
        assert_eq!(
            link.destination("example.com").unwrap(),
            "https://example.com/"
        );
        c.disabled.push(google.name.clone());
        assert!(!google.enabled(&c) && link.enabled(&c));
        c.disabled = vec![link.name.clone()];
        assert!(google.enabled(&c) && !link.enabled(&c));
    }
    #[test]
    fn language() {
        let c = Config::default();
        assert_eq!(c.target_for("你好 Glint"), "en");
        assert_eq!(c.target_for("Hello"), "zh");
    }
    #[test]
    fn manifest() {
        let mut p = Plugin {
            shortcut: None,
            name: "测试".into(),
            action: "shell".into(),
            url: "".into(),
        };
        assert!(p.run("hello").is_err());
        p.action = "url".into();
        p.url = "file:///{text}".into();
        assert!(!p.valid());
        p.action = "compact".into();
        assert_eq!(p.run("a\n   b").unwrap(), "a b");
    }
}
