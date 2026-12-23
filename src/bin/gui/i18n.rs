//! Système d'internationalisation centralisé basé sur `locales/*.json`.
//! Pour ajouter une langue : ajouter `locales/<code >.json`, une variante dans `Lang` et sa ligne dans `catalog`.
use g502_hub::parity;
use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock};

const EN_JSON: &str = include_str!("../../../locales/en.json");
const FR_JSON: &str = include_str!("../../../locales/fr.json");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Fr,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LangPref {
    Auto,
    En,
    Fr,
}

impl Lang {
    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Fr => "Français",
        }
    }
}

impl LangPref {
    pub const ALL: &'static [Self] = &[Self::Auto, Self::Fr, Self::En];

    pub fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::En => "en",
            Self::Fr => "fr",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "fr" => Self::Fr,
            "en" => Self::En,
            _ => Self::Auto,
        }
    }

    pub fn resolve(self) -> Lang {
        match self {
            Self::Auto => detect_system_lang(),
            Self::En => Lang::En,
            Self::Fr => Lang::Fr,
        }
    }
}

pub fn detect_system_lang() -> Lang {
    for var in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("c")
                || trimmed.eq_ignore_ascii_case("posix")
            {
                continue;
            }
            let first = trimmed.split(':').next().unwrap_or(trimmed).to_lowercase();
            if first.starts_with("fr") {
                return Lang::Fr;
            }
            return Lang::En;
        }
    }
    Lang::En
}

fn parse_catalog(src: &str) -> HashMap<String, String> {
    serde_json::from_str(src).expect("Invalid embedded locale JSON")
}

fn catalog(lang: Lang) -> &'static HashMap<String, String> {
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    static FR: OnceLock<HashMap<String, String>> = OnceLock::new();
    match lang {
        Lang::En => EN.get_or_init(|| parse_catalog(EN_JSON)),
        Lang::Fr => FR.get_or_init(|| parse_catalog(FR_JSON)),
    }
}

/// Retourne la chaîne traduite pour `key` (avec repli automatique vers l'anglais).
pub fn tr(lang: Lang, key: &str) -> &str {
    if let Some(val) = catalog(lang).get(key) {
        return val.as_str();
    }
    if lang != Lang::En
        && let Some(val) = catalog(Lang::En).get(key)
    {
        return val.as_str();
    }
    key
}

/// Retourne la chaîne traduite avec substitution de paramètres `{nom}`.
pub fn tr_fmt(lang: Lang, key: &str, vars: &[(&str, &str)]) -> String {
    let mut out = tr(lang, key).to_string();
    for &(name, val) in vars {
        out = out.replace(&format!("{{{name}}}"), val);
    }
    out
}

pub fn button_name(lang: Lang, idx: usize) -> &'static str {
    let key = match idx {
        0 => "btn.name.0",
        1 => "btn.name.1",
        2 => "btn.name.2",
        3 => "btn.name.3",
        4 => "btn.name.4",
        5 => "btn.name.5",
        6 => "btn.name.6",
        7 => "btn.name.7",
        8 => "btn.name.8",
        9 => "btn.name.9",
        10 => "btn.name.10",
        _ => "btn.name.fallback",
    };
    tr(lang, key)
}

pub fn shortcut_label(lang: Lang, en_label: &str) -> String {
    let key = format!("shortcut.{en_label}");
    catalog(lang)
        .get(&key)
        .cloned()
        .unwrap_or_else(|| en_label.to_string())
}

pub fn binding_label(lang: Lang, raw: &str, typing: &HashMap<char, (u8, u16)>) -> String {
    let key = format!("bind.{raw}");
    if let Some(val) = catalog(lang).get(&key) {
        return val.clone();
    }
    parity::friendly_binding(raw, typing)
}

pub fn assignment_label(
    lang: Lang,
    settings: &Value,
    slot: usize,
    layer: usize,
    btn: usize,
    raw: &str,
    typing: &HashMap<char, (u8, u16)>,
) -> String {
    if let Some(mid) = parity::macro_on(settings, slot, layer, btn, raw)
        && let Some(m) = settings["macros"]
            .as_array()
            .and_then(|a| a.iter().find(|m| m["id"].as_str() == Some(mid.as_str())))
    {
        return format!("Macro · {}", m["name"].as_str().unwrap_or("Macro"));
    }
    binding_label(lang, raw, typing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn locale_catalogs_have_identical_keys() {
        let en: BTreeSet<&String> = catalog(Lang::En).keys().collect();
        let fr: BTreeSet<&String> = catalog(Lang::Fr).keys().collect();
        assert_eq!(en, fr, "Locale key mismatch between en.json and fr.json");
    }
}
