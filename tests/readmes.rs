use audioswitch::i18n::{LANGUAGES, Locale};
use std::{fs, path::Path};

fn filename(locale: Locale) -> String {
    if locale == Locale::En {
        "README.md".into()
    } else {
        format!("README.{}.md", locale.tag())
    }
}

fn anchor(heading: &str) -> String {
    heading
        .trim_start_matches('#')
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

#[test]
fn localized_guides_link_to_existing_sections_and_match_the_ui() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for locale in LANGUAGES {
        let file = filename(locale);
        let body = fs::read_to_string(root.join(&file)).unwrap();
        let nav = body.lines().nth(2).unwrap();
        for other in LANGUAGES {
            let label = if locale == other {
                format!("**{}**", other.name())
            } else {
                format!("[{}]({})", other.name(), filename(other))
            };
            assert!(nav.contains(&label), "{file}: {label}");
        }
        let image_dir = format!("docs/assets/readme/{}/", locale.tag());
        for link in body.split("](").skip(1) {
            let target = link.split_once(')').unwrap().0;
            if target.ends_with(".png") || target.ends_with(".gif") {
                assert!(target.starts_with(&image_dir), "{file}: {target}");
            }
            if target.starts_with("https://") {
                continue;
            }
            let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
            let path = root.join(if path.is_empty() { &file } else { path });
            assert!(path.is_file(), "{file}: {target}");
            if !fragment.is_empty() {
                let doc = fs::read_to_string(&path).unwrap();
                assert!(
                    doc.lines()
                        .any(|s| s.starts_with('#') && anchor(s) == fragment),
                    "{file}: {target}"
                );
            }
        }
        for asset in [
            "switcher-light.png",
            "switcher-dark.png",
            "switcher.gif",
            "profiles.png",
            "editor.png",
        ] {
            let link = format!("]({image_dir}{asset})");
            assert!(body.contains(&link), "{file}: {link}");
        }
        for text in [
            "https://github.com/AwinHuang/AudIoSwitch/releases/latest",
            "(LICENSE)",
            "(assets/tabler/LICENSE)",
            "cargo build --release --locked",
            "Ctrl+Alt+Shift+J",
            "Esc",
        ] {
            assert!(body.contains(text), "{file}: {text}");
        }
        for key in [
            "settings.general",
            "settings.language",
            "settings.save",
            "nav.settings",
            "profile.new",
            "profile.copy",
            "device.choose",
            "profile.keep",
            "common.save",
            "profile.preview",
            "profile.apply",
            "status.applied",
            "shortcut.global",
            "shortcut.record",
            "shortcut.direct",
            "profile.fixed",
            "profile.edit",
            "profile.reapply",
            "profile.clear",
            "nav.devices",
            "image.import",
            "tray.exit",
            "settings.login",
            "zip.export",
            "zip.restore",
            "remap.action",
        ] {
            assert!(body.contains(locale.text(key)), "{file}: {key}");
        }
    }
}
