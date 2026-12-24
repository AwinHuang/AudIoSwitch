use anyhow::Result;
use audioswitch::{
    config::{Backup, Icon, Store},
    profile::{Profile, Target},
};
use std::fs;
use tempfile::tempdir;

fn profile(icon: &str) -> Profile {
    Profile {
        id: "work".into(),
        name: "工作".into(),
        icon: icon.into(),
        hotkey: None,
        include_in_switcher: true,
        output: Target::KeepCurrent,
        input: Target::KeepCurrent,
    }
}

#[test]
fn profile_images_are_portable_without_a_device_binding() -> Result<()> {
    let dir = tempdir()?;
    let (mut store, mut config) = Store::load(dir.path())?;
    let source = dir.path().join("我的圖片.png");
    fs::write(&source, include_bytes!("../assets/scenarios/work.png"))?;
    let image = Icon::import(&source)?;
    fs::remove_file(source)?;
    let path = store.install_icon(&image)?;
    let p = profile(path);
    config.profiles.push(p.duplicate("copy".into()));
    config.profiles.push(p);
    config.set_device_icon("mic", path)?;
    assert_eq!(config.icon_paths().len(), 1);
    config.set_device_icon("mic", "")?;
    config.profiles[0].icon = "game".into();
    assert_eq!(config.icon_paths().into_iter().collect::<Vec<_>>(), [path]);
    store.save(&config)?;
    let moved = tempdir()?;
    let relocated = store.copy_to(moved.path(), &config, None)?;
    let (_, saved) = Store::load(moved.path())?;
    assert_eq!(relocated.display_png(path)?, image.png());
    let zip = moved.path().join("備份.zip");
    relocated.export_zip(&saved, &zip)?;
    let backup = Backup::open(&zip)?;
    let dest = tempdir()?;
    let (mut local, old) = Store::load(dest.path())?;
    let restored = backup.restore(&mut local, &old)?;
    assert_eq!(restored.profiles, config.profiles);
    assert_eq!(local.display_png(&restored.profiles[1].icon)?, image.png());
    fs::remove_file(dest.path().join(path))?;
    assert!(
        local
            .export_zip(&restored, &dest.path().join("缺圖.zip"))
            .is_err()
    );
    Ok(())
}

#[test]
fn archive_rekeys_both_kinds_of_icon_and_rejects_unsafe_paths() -> Result<()> {
    let dir = tempdir()?;
    let (store, mut config) = Store::load(dir.path())?;
    let legacy = "icons/會議.png";
    fs::create_dir(dir.path().join("icons"))?;
    fs::write(
        dir.path().join(legacy),
        include_bytes!("../assets/scenarios/meeting.png"),
    )?;
    config.profiles.push(profile(legacy));
    config.set_device_icon("out", legacy)?;
    let zip = dir.path().join("legacy.zip");
    store.export_zip(&config, &zip)?;
    let backup = Backup::open(&zip)?;
    let new_name = &backup.config().profiles[0].icon;
    assert_ne!(new_name, legacy);
    assert_eq!(backup.config().device_icon("out"), Some(new_name.as_str()));
    for invalid in ["icons/../other.png", "icons/NUL.png", "icons/test.jpg"] {
        config.profiles[0].icon = invalid.into();
        fs::write(&store.path, toml::to_string(&config)?)?;
        assert!(Store::load(dir.path()).is_err());
    }
    config.profiles[0].icon = "future".into();
    fs::write(&store.path, toml::to_string(&config)?)?;
    assert_eq!(Store::load(dir.path())?.1.profiles[0].icon, "future");
    Ok(())
}
