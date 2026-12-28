use super::*;
use std::collections::BTreeMap;

fn arguments(mut s: &str) -> Vec<&str> {
    let mut names = vec![];
    while let Some((before, tail)) = s.split_once('{') {
        assert!(!before.contains('}'));
        let (name, after) = tail.split_once('}').unwrap();
        assert!(!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        names.push(name);
        s = after;
    }
    assert!(!s.contains('}'));
    names.sort();
    names
}

#[test]
fn raw_catalog_contracts() {
    let contract = |source: &'static str| {
        let table: BTreeMap<String, String> = toml::from_str(source).unwrap();
        table
            .into_iter()
            .map(|(key, value)| {
                assert!(!value.trim().is_empty(), "{key}");
                (
                    key,
                    arguments(&value)
                        .into_iter()
                        .map(str::to_owned)
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    for locale in LANGUAGES {
        let mut expected = contract(SOURCES[0]);
        if matches!(locale, Locale::Ja | Locale::ZhTw) {
            expected.remove("restore.images.one").unwrap();
        }
        assert_eq!(contract(SOURCES[locale as usize]), expected, "{locale:?}");
    }
}

#[test]
fn resolves_ui_tags_with_script_priority() {
    for (tag, locale) in [
        ("de-AT", Locale::De),
        ("FR-ca", Locale::Fr),
        ("es-MX", Locale::Es),
        ("ja-JP", Locale::Ja),
        ("zh-Hant-CN", Locale::ZhTw),
        ("ZH-tW", Locale::ZhTw),
        ("zh-HK", Locale::ZhTw),
        ("zh-MO", Locale::ZhTw),
        ("zh-Hant", Locale::ZhTw),
        ("zh-Hans-TW", Locale::En),
        ("zh-CN", Locale::En),
        ("zh-SG", Locale::En),
        ("zh", Locale::En),
        ("it", Locale::En),
    ] {
        assert_eq!(resolve("auto", Some(tag)), locale);
        assert_eq!(resolve("ja", Some(tag)), Locale::Ja);
    }
    assert_eq!(resolve("auto", None), Locale::En);
    assert_eq!(resolve("future", Some("de")), Locale::En);
    for locale in LANGUAGES {
        assert_eq!(resolve(locale.tag(), None), locale);
    }
}

#[test]
fn isolated_messages_and_safe_fallback() {
    assert_eq!(lookup(&Catalog::new(), &CATALOGS[0], "common.save"), "Save");
    assert_eq!(
        lookup(&Catalog::new(), &Catalog::new(), "unknown"),
        SAFE_ERROR
    );
    std::thread::scope(|scope| {
        for (lang, expected) in [(Locale::En, "Save"), (Locale::ZhTw, "儲存")] {
            scope.spawn(move || {
                assert_eq!(lang.text("common.save"), expected);
                let path = r"D:\{error}\<a>&";
                let msg = lang.format(
                    "startup.load",
                    &[("path", path.into()), ("error", "HRESULT".into())],
                );
                assert!(msg.contains(path) && msg.contains("HRESULT"));
            });
        }
    });
}

#[test]
fn image_plurals() {
    for (locale, words) in LANGUAGES.into_iter().zip([
        ["0 images", "1 image", "2 images"],
        ["0 張圖片", "1 張圖片", "2 張圖片"],
        ["画像 0 枚", "画像 1 枚", "画像 2 枚"],
        ["0 Bilder", "1 Bild", "2 Bilder"],
        ["0 image", "1 image", "2 images"],
        ["0 imágenes", "1 imagen", "2 imágenes"],
    ]) {
        assert_eq!([0, 1, 2].map(|n| locale.image_count(n)), words);
    }
}
