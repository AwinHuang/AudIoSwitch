use audioswitch::{
    config::{Backup, Store},
    i18n::{LANGUAGES, Locale, resolve},
};
use std::{fs, io::Write};

const LEGACY: &str = r#"
schema_version = 1
[general]
selected_profile = "a"
recent = ["b","a"]
future_field = "unchanged"
[hotkeys]
switch_profile = "Ctrl+Alt+J"
[[profiles]]
id = "a"
name = "Profile {name} 測試"
hotkey = "Alt+7"
output = { mode = "keep_current" }
input = { mode = "keep_current" }
[[profiles]]
id = "b"
name = "会議"
output = { mode = "keep_current" }
input = { mode = "keep_current" }
"#;

#[test]
fn old_settings_unknown_tags_and_round_trip() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("AudIoSwitch.toml");
    fs::write(&path, LEGACY)?;
    let (mut store, mut c) = Store::load(dir.path())?;
    assert_eq!(c.general.language, "auto");
    assert_eq!(fs::read_to_string(&path)?, LEGACY);
    for tag in LANGUAGES
        .map(Locale::tag)
        .into_iter()
        .chain(["auto", "future"])
    {
        c.general.language = tag.into();
        store.save(&c)?;
        let (_, mut saved) = Store::load(dir.path())?;
        assert_eq!(saved.general.language, tag);
        assert_eq!(saved.selected().unwrap().name, "Profile {name} 測試");
        assert_eq!(saved.general.recent, ["b", "a"]);
        assert_eq!(saved.profiles[1].id, "b");
        assert_eq!(saved.profiles[0].hotkey.as_deref(), Some("Alt+7"));
        assert_eq!(saved.hotkeys.switch_profile.as_deref(), Some("Ctrl+Alt+J"));
        saved.general.debug_logging = true;
        store.save(&saved)?;
        let doc = fs::read_to_string(&path)?.parse::<toml::Table>()?;
        assert_eq!(doc["general"]["future_field"].as_str(), Some("unchanged"));
        assert_eq!(doc["general"]["language"].as_str(), Some(tag));
    }
    assert_eq!(resolve(&c.general.language, Some("ja")), Locale::En);
    Ok(())
}

#[test]
fn switching_directories_and_restoring_both_zip_versions() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let other = tempfile::tempdir_in(dir.path())?;
    let (mut store, mut c) = Store::load(other.path())?;
    c.general.language = "fr".into();
    store.save(&c)?;
    store.point_to(dir.path())?;
    let (mut active, mut current) = Store::load(dir.path())?;
    assert_eq!(current.general.language, "fr");
    let new = dir.path().join("new.zip");
    store.export_zip(&c, &new)?;
    let old = dir.path().join("old.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&old)?);
    zip.start_file("AudIoSwitch.toml", zip::write::SimpleFileOptions::default())?;
    zip.write_all(LEGACY.as_bytes())?;
    zip.finish()?;
    for (path, tag) in [(old, "auto"), (new, "fr")] {
        let before = fs::read(&active.path)?;
        let backup = Backup::open(&path)?;
        assert_eq!(backup.config().general.language, tag);
        assert_eq!(fs::read(&active.path)?, before);
        current = backup.restore(&mut active, &current)?;
        assert_eq!(Store::load(dir.path())?.1.general.language, tag);
    }
    Ok(())
}
