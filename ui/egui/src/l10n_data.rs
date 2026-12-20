// Generated from the ARB localization catalogs
pub fn lookup(locale: &str) -> Option<&'static str> {
    match locale {
        "ar" => Some(include_str!("../assets/l10n/ar.json")),
        "az" => Some(include_str!("../assets/l10n/az.json")),
        "ca" => Some(include_str!("../assets/l10n/ca.json")),
        "de" => Some(include_str!("../assets/l10n/de.json")),
        "en" => Some(include_str!("../assets/l10n/en.json")),
        "es" => Some(include_str!("../assets/l10n/es.json")),
        "fa" => Some(include_str!("../assets/l10n/fa.json")),
        "fr" => Some(include_str!("../assets/l10n/fr.json")),
        "hu" => Some(include_str!("../assets/l10n/hu.json")),
        "id" => Some(include_str!("../assets/l10n/id.json")),
        "it" => Some(include_str!("../assets/l10n/it.json")),
        "ja" => Some(include_str!("../assets/l10n/ja.json")),
        "ko" => Some(include_str!("../assets/l10n/ko.json")),
        "pl" => Some(include_str!("../assets/l10n/pl.json")),
        "pt" => Some(include_str!("../assets/l10n/pt.json")),
        "ru" => Some(include_str!("../assets/l10n/ru.json")),
        "sk" => Some(include_str!("../assets/l10n/sk.json")),
        "sv" => Some(include_str!("../assets/l10n/sv.json")),
        "ta" => Some(include_str!("../assets/l10n/ta.json")),
        "tr" => Some(include_str!("../assets/l10n/tr.json")),
        "uk" => Some(include_str!("../assets/l10n/uk.json")),
        "vi" => Some(include_str!("../assets/l10n/vi.json")),
        "zh" => Some(include_str!("../assets/l10n/zh.json")),
        "zh_TW" => Some(include_str!("../assets/l10n/zh_TW.json")),
        _ => None,
    }
}
pub const LOCALES: &[&str] = &[
    "ar", "az", "ca", "de", "en", "es", "fa", "fr", "hu", "id", "it", "ja", "ko", "pl", "pt", "ru",
    "sk", "sv", "ta", "tr", "uk", "vi", "zh", "zh_TW",
];
