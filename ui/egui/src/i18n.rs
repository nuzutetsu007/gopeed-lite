use std::collections::HashMap;

use crate::l10n_data;

pub struct I18n {
    pub locale: String,
    map: HashMap<String, String>,
    fallback: HashMap<String, String>,
}

impl I18n {
    pub fn new(locale_pref: &str) -> Self {
        let system = detect_system_locale();
        let locale = if locale_pref.trim().is_empty() {
            system
        } else {
            normalize_locale(locale_pref)
        };
        let fallback = load_map("en");
        let map = if locale == "en" {
            fallback.clone()
        } else {
            fallback.clone().merge(load_map(&locale))
        };
        Self {
            locale,
            map,
            fallback,
        }
    }

    pub fn set_locale(&mut self, locale_pref: &str) {
        *self = Self::new(locale_pref);
    }

    pub fn t(&self, key: &str) -> String {
        self.map
            .get(key)
            .or_else(|| self.fallback.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn t_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut value = self.t(key);
        for (name, replacement) in args {
            value = value.replace(&format!("{{{name}}}"), replacement);
            value = value.replace(&format!("@{name}"), replacement);
        }
        value
    }

    pub fn is_zh(&self) -> bool {
        self.locale.starts_with("zh")
    }
}

trait Merge {
    fn merge(self, other: HashMap<String, String>) -> HashMap<String, String>;
}

impl Merge for HashMap<String, String> {
    fn merge(mut self, other: HashMap<String, String>) -> HashMap<String, String> {
        self.extend(other);
        self
    }
}

fn load_map(locale: &str) -> HashMap<String, String> {
    l10n_data::lookup(locale)
        .and_then(|raw| serde_json::from_str::<HashMap<String, String>>(raw).ok())
        .unwrap_or_default()
}

pub fn normalize_locale(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase().replace('-', "_");
    if lower.starts_with("zh") {
        if lower.contains("tw")
            || lower.contains("hk")
            || lower.contains("mo")
            || lower.contains("hant")
        {
            return "zh_TW".to_string();
        }
        return "zh".to_string();
    }
    for code in l10n_data::LOCALES {
        if *code == "zh_TW" {
            continue;
        }
        if lower == *code || lower.starts_with(&format!("{code}_")) {
            return code.to_string();
        }
    }
    "en".to_string()
}

pub fn detect_system_locale() -> String {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(var)
            && !value.is_empty()
            && value != "C"
            && value != "POSIX"
        {
            return normalize_locale(&value);
        }
    }
    "en".to_string()
}

pub fn locale_label(locale: &str) -> &'static str {
    match locale {
        "en" => "English",
        "zh" => "简体中文",
        "zh_TW" => "繁體中文",
        "ja" => "日本語",
        "ko" => "한국어",
        "fr" => "Français",
        "de" => "Deutsch",
        "es" => "Español",
        "ru" => "Русский",
        "vi" => "Tiếng Việt",
        "pt" => "Português",
        "it" => "Italiano",
        "id" => "Bahasa Indonesia",
        "tr" => "Türkçe",
        "uk" => "Українська",
        "pl" => "Polski",
        _ => "English",
    }
}
