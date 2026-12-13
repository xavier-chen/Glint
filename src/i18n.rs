//! Application language is independent of OCR and translation direction.
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

include!(concat!(env!("OUT_DIR"), "/messages.rs"));

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-CN")]
    Chinese,
}

static CHINESE: AtomicBool = AtomicBool::new(false);

impl Language {
    pub fn select(self) {
        CHINESE.store(self == Self::Chinese, Ordering::Relaxed);
    }
    pub fn apply(self) {
        self.select();
        let code = if self == Self::Chinese { "zh-CN" } else { "en" };
        slint::select_bundled_translation(code).expect("bundled Glint language");
    }
}

pub fn tr(english: &str) -> &str {
    if !CHINESE.load(Ordering::Relaxed) {
        return english;
    }
    MESSAGES
        .binary_search_by_key(&english, |(k, _)| *k)
        .map(|i| MESSAGES[i].1)
        .unwrap_or(english)
}

// Prior versions saved built-in plugin names in Chinese.
pub fn source(label: &str) -> &str {
    MESSAGES
        .iter()
        .find(|(_, zh)| *zh == label)
        .map_or(label, |(en, _)| *en)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_is_independent_and_persistent() {
        let mut c: crate::config::Config =
            serde_json::from_str(r#"{"target":4,"ocr_lang":2}"#).unwrap();
        assert_eq!(c.ui_language, Language::English);
        c.ui_language = Language::Chinese;
        let restored: crate::config::Config =
            serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(restored.ui_language, Language::Chinese);
        assert_eq!((restored.target, restored.ocr_lang), (4, 2));
    }
    #[test]
    fn ordered_catalog_and_legacy_ids() {
        assert!(MESSAGES.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(source("谷歌搜索"), "Google Search");
        assert_eq!(source("打开链接"), "Open link");
        assert_eq!(source("My plugin"), "My plugin");
    }
}
