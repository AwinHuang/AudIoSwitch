use audioswitch::config::Store;
use std::{fs, path::Path};
use tempfile::tempdir;

#[cfg(windows)]
#[test]
fn folder_picker_case_survives_portable_move() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let root = dir.path().join("Portable");
    let launcher = dir.path().join("portable");
    let data = root.join("中文 Data");
    fs::create_dir_all(&data)?;
    let (mut source, c) = Store::load(&launcher)?;
    source.save(&c)?;
    let copied = source.copy_to(&data, &c, None)?;
    copied.point_to(&launcher)?;
    let pointer: toml::Table = toml::from_str(&fs::read_to_string(root.join("location.toml"))?)?;
    assert_eq!(pointer["data_dir"].as_str(), Some("中文 Data"));
    let moved = dir.path().join("Moved");
    fs::rename(root, &moved)?;
    assert_eq!(
        Store::load(&moved)?.0.path,
        moved.join("中文 Data/AudIoSwitch.toml")
    );
    let (default, _) = Store::existing(dir.path().join("moved/AudIoSwitch.toml"))?;
    default.point_to(&moved)?;
    assert!(!moved.join("location.toml").exists());
    Ok(())
}

#[cfg(windows)]
fn read_only(path: &Path, test: impl FnOnce()) -> anyhow::Result<()> {
    let original = path.metadata()?.permissions();
    let mut locked = original.clone();
    locked.set_readonly(true);
    fs::set_permissions(path, locked)?;
    test();
    fs::set_permissions(path, original)?;
    Ok(())
}

#[cfg(windows)]
#[test]
fn read_only_target_and_pointer_keep_old_data_active() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let folder = dir.path().join("中文 data");
    fs::create_dir(&folder)?;
    let (mut source, config) = Store::load(dir.path())?;
    source.save(&config)?;
    let target = folder.join("AudIoSwitch.toml");
    let backup = target.with_extension("toml.bak");
    let original = "schema_version = 1";
    fs::write(&target, original)?;
    fs::write(&backup, original)?;
    read_only(&target, || {
        assert!(source.copy_to(&folder, &config, Some(original)).is_err());
    })?;
    assert_eq!(fs::read_to_string(&target)?, original);
    assert_eq!(fs::read_to_string(&backup)?, original);
    let moved = source.copy_to(&folder, &config, Some(original))?;
    moved.point_to(dir.path())?;
    read_only(&dir.path().join("location.toml"), || {
        assert!(source.point_to(dir.path()).is_err());
    })?;
    assert_eq!(Store::load(dir.path())?.0.path, target);
    Ok(())
}

#[test]
fn existing_config_sanitizes_stale_references_and_preserves_unknown_tables() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("AudIoSwitch.toml");
    let original =
        "schema_version=1\n[general]\nselected_profile='gone'\nrecent=['gone']\n[extension]\nx=42";
    fs::write(&path, original)?;
    let (mut store, c) = Store::existing(path.clone())?;
    assert!(c.general.selected_profile.is_none() && c.general.recent.is_empty());
    assert_eq!(fs::read_to_string(&path)?, original);
    store.save(&c)?;
    let saved: toml::Table = toml::from_str(&fs::read_to_string(&path)?)?;
    assert_eq!(saved["extension"]["x"].as_integer(), Some(42));
    assert_eq!(
        fs::read_to_string(path.with_extension("toml.bak"))?,
        original
    );
    fs::write(&path, "schema_version=99")?;
    assert!(store.save(&c).is_err());
    assert_eq!(fs::read_to_string(path)?, "schema_version=99");
    Ok(())
}
