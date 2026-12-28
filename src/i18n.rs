//! Embedded catalogs. The desktop selects a locale before loading settings.
//! Library callers can also render explicitly without changing process state.
use std::{
    collections::HashMap,
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locale {
    En,
    ZhTw,
    Ja,
    De,
    Fr,
    Es,
}

pub const LANGUAGES: [Locale; 6] = [
    Locale::En,
    Locale::ZhTw,
    Locale::Ja,
    Locale::De,
    Locale::Fr,
    Locale::Es,
];
const SOURCES: [&str; 6] = [
    include_str!("../locales/en.toml"),
    include_str!("../locales/zh-TW.toml"),
    include_str!("../locales/ja.toml"),
    include_str!("../locales/de.toml"),
    include_str!("../locales/fr.toml"),
    include_str!("../locales/es.toml"),
];
type Catalog = HashMap<String, String>;
static CATALOGS: LazyLock<[Catalog; 6]> = LazyLock::new(|| {
    SOURCES.map(|source| {
        toml::from_str(source).unwrap_or_else(|err| {
            eprintln!("Invalid translation catalog: {err}");
            Catalog::new()
        })
    })
});

// Preserve the standalone library's original language until the host initializes it.
static ACTIVE: AtomicUsize = AtomicUsize::new(Locale::ZhTw as usize);

pub fn current() -> Locale {
    LANGUAGES[ACTIVE.load(Ordering::Relaxed)]
}
pub fn activate(preference: &str) {
    ACTIVE.store(resolve_preference(preference) as usize, Ordering::Relaxed);
}
pub fn tr(key: &str) -> &'static str {
    current().text(key)
}

#[cfg(windows)]
fn system_language() -> Option<String> {
    use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut buffer = [0u16; 85];
    // A LANGID with the default sort order has the same numeric LCID.
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage().into(), Some(&mut buffer), 0) };
    (n > 1).then(|| String::from_utf16_lossy(&buffer[..n as usize - 1]))
}

#[cfg(not(windows))]
fn system_language() -> Option<String> {
    None
}

pub fn resolve_preference(preference: &str) -> Locale {
    let system = preference
        .eq_ignore_ascii_case("auto")
        .then(system_language)
        .flatten();
    resolve(preference, system.as_deref())
}

pub fn resolve(preference: &str, system: Option<&str>) -> Locale {
    let exact = |tag: &str| {
        LANGUAGES
            .into_iter()
            .find(|l| l.tag().eq_ignore_ascii_case(tag))
    };
    if !preference.eq_ignore_ascii_case("auto") {
        return exact(preference).unwrap_or(Locale::En);
    }
    let tag = system.unwrap_or_default().to_ascii_lowercase();
    if let Some(locale) = exact(&tag) {
        return locale;
    }
    let mut parts = tag.split('-');
    let language = parts.next().unwrap_or_default();
    if language == "zh" {
        return match parts.next() {
            Some("hant" | "tw" | "hk" | "mo") => Locale::ZhTw,
            _ => Locale::En,
        };
    }
    exact(language).unwrap_or(Locale::En)
}

impl Locale {
    pub fn tag(self) -> &'static str {
        ["en", "zh-TW", "ja", "de", "fr", "es"][self as usize]
    }
    pub fn name(self) -> &'static str {
        [
            "English",
            "繁體中文",
            "日本語",
            "Deutsch",
            "Français",
            "Español",
        ][self as usize]
    }
    pub fn text(self, key: &str) -> &'static str {
        lookup(
            &CATALOGS[self as usize],
            &CATALOGS[Locale::En as usize],
            key,
        )
    }

    pub fn image_count(self, count: usize) -> String {
        let one = match self {
            Self::ZhTw | Self::Ja => false,
            Self::Fr => count <= 1,
            _ => count == 1,
        };
        let key = if one {
            "restore.images.one"
        } else {
            "restore.images.other"
        };
        self.format(key, &[("count", count.to_string())])
    }

    // Scan only the template. Braces in paths, names and API errors are data.
    pub fn format(self, key: &str, args: &[(&str, String)]) -> String {
        let mut rest = self.text(key);
        let mut result = String::with_capacity(rest.len());
        while let Some((before, tail)) = rest.split_once('{') {
            let Some((name, after)) = tail.split_once('}') else {
                return SAFE_ERROR.into();
            };
            let Some((_, value)) = args.iter().find(|(k, _)| *k == name) else {
                eprintln!("Missing argument {name} for {key}");
                return SAFE_ERROR.into();
            };
            result.push_str(before);
            result.push_str(value);
            rest = after;
        }
        result.push_str(rest);
        result
    }
}

const SAFE_ERROR: &str = "AudIoSwitch · Message unavailable";
fn lookup<'a>(catalog: &'a Catalog, english: &'a Catalog, key: &str) -> &'a str {
    catalog
        .get(key)
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            eprintln!("Missing translation: {key}");
            english
                .get(key)
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(SAFE_ERROR)
        })
}

#[macro_export]
macro_rules! msg {
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::current().format($key,&[$((stringify!($name), ($value).to_string())),+])
    };
}

#[cfg(test)]
mod tests;
