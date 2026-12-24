use audioswitch::{
    config::{Animation, Store, Theme},
    profile::*,
};
use std::fs;
use tempfile::tempdir;

fn profile(id: &str) -> Profile {
    Profile {
        id: id.into(),
        name: "會議".into(),
        icon: "headset".into(),
        hotkey: Some("Ctrl+Alt+Q".into()),
        include_in_switcher: false,
        output: Target::Endpoint {
            endpoint_id: "out-1".into(),
            last_known_name: "舊名稱".into(),
        },
        input: Target::KeepCurrent,
    }
}
#[test]
fn copy_has_independent_identity_and_preserves_selection() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let (mut store, mut config) = Store::load(dir.path())?;
    let p = profile("first");
    config.profiles.push(p.clone());
    config.select("first");
    let copy = p.duplicate("another".into());
    assert_eq!(copy.hotkey, None);
    assert_eq!(copy.icon, p.icon);
    assert!(!copy.include_in_switcher);
    assert_eq!(copy.targets(), p.targets());
    config.profiles.push(copy.clone());
    store.save(&config)?;
    let (_, saved) = Store::load(dir.path())?;
    assert_eq!(saved.selected(), Some(&p));
    assert_eq!(saved.general.recent, ["first"]);
    assert_eq!(saved.profiles[1], copy);
    Ok(())
}

#[test]
fn reorder_survives_reload_and_does_not_change_mru() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let (mut store, mut config) = Store::load(dir.path())?;
    config.profiles = ["a", "b", "c", "d"]
        .map(|id| Profile {
            include_in_switcher: id != "b",
            hotkey: None,
            ..profile(id)
        })
        .to_vec();
    config.select("a");
    config.select("c");
    assert!(!config.reorder("a", "a"));
    assert!(!config.reorder("x", "b"));
    assert!(config.reorder("a", "d"));
    assert!(config.reorder("d", "c"));
    store.save(&config)?;
    let (_, saved) = Store::load(dir.path())?;
    assert_eq!(saved.general.recent, ["c", "a"]);
    assert_eq!(saved.selected().unwrap().id, "c");
    let preview = |order| {
        Preview::start(&saved.profiles, None, &saved.general.recent, order, false)
            .unwrap()
            .ids
    };
    assert_eq!(preview(Order::Fixed), ["d", "c", "a"]);
    assert_eq!(preview(Order::Mru), ["c", "a", "d"]);
    Ok(())
}

#[test]
fn device_search_and_last_name_use_direction_and_id() {
    let mut p = profile("a");
    let device = |id: &str| Device {
        id: id.into(),
        name: "USB 耳機".into(),
        state: Availability::Active,
        description: String::new(),
    };
    let mut snapshot: Snapshot = Default::default();
    snapshot[0].devices = vec![device("out-2"), device("out-1")];
    assert_eq!(snapshot[0].search(" usB ").count(), 2);
    assert_eq!(snapshot[0].search("OUT-1").next().unwrap().id, "out-1");
    assert_eq!(snapshot[0].search("missing").count(), 0);
    assert_eq!(snapshot[1].search("out-1").count(), 0);
    assert!(p.update_names(&snapshot));
    assert!(!p.update_names(&snapshot));
    snapshot[0].devices[1].name = "重新命名".into();
    assert!(p.update_names(&snapshot));
    snapshot[0].devices[1].state = Availability::Unplugged;
    snapshot[0].devices[1].name = "不可讀".into();
    assert!(!p.update_names(&snapshot));
    assert_eq!(p.output.name(&snapshot[0]), "重新命名");
    snapshot[0].devices.pop();
    assert_eq!(p.output.name(&snapshot[0]), "重新命名");
    assert_eq!(
        p.plan(&snapshot)[0],
        Decision::Unavailable(Availability::Missing)
    );
}

#[test]
fn vertical_navigation_handles_short_last_row() {
    for count in [1, 2, 3, 4, 7, 20] {
        let mut preview = Preview {
            ids: (0..count).map(|i| i.to_string()).collect(),
            index: 0,
        };
        for i in 0..count {
            preview.index = i;
            preview.vertical(true);
            assert!(preview.index < count);
            if i + 3 < count {
                assert_eq!(preview.index, i + 3);
            }
            preview.index = i;
            preview.vertical(false);
            assert!(preview.index < count);
            if i >= 3 {
                assert_eq!(preview.index, i - 3);
            }
        }
    }
}

#[test]
fn v1_defaults_and_preferences_round_trip() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let (mut store, mut c) = Store::load(dir.path())?;
    assert!(!c.general.start_with_windows && c.general.start_minimized && !c.general.debug_logging);
    assert!(
        c.appearance.show_osd
            && c.notifications.profile_mismatch
            && c.notifications.device_unavailable
    );
    assert_eq!(c.appearance.theme, Theme::System);
    assert_eq!(c.appearance.osd_duration_ms, 1000);
    c.general.start_with_windows = true;
    c.general.start_minimized = false;
    c.general.debug_logging = true;
    c.appearance.theme = Theme::Dark;
    c.appearance.animation = Animation::Reduced;
    c.appearance.osd_duration_ms = 2000;
    c.appearance.show_osd = false;
    c.notifications.profile_mismatch = false;
    store.save(&c)?;
    let (_, saved) = Store::load(dir.path())?;
    assert!(
        saved.general.start_with_windows
            && !saved.general.start_minimized
            && saved.general.debug_logging
    );
    assert!(
        !saved.appearance.show_osd
            && !saved.notifications.profile_mismatch
            && saved.notifications.device_unavailable
    );
    assert_eq!(saved.appearance.theme, Theme::Dark);
    assert_eq!(saved.appearance.animation, Animation::Reduced);
    assert_eq!(saved.appearance.osd_duration_ms, 2000);
    Ok(())
}

#[test]
fn move_validates_both_files_before_switching_relative_pointer() -> anyhow::Result<()> {
    let parent = tempdir()?;
    let dir = parent.path().join("portable");
    let folder = dir.join("會議 data");
    fs::create_dir_all(&folder)?;
    let (mut source, mut c) = Store::load(&dir)?;
    c.profiles.push(profile("p"));
    source.save(&c)?;
    let original = fs::read(&source.path)?;
    let target = folder.join("AudIoSwitch.toml");
    fs::write(&target, "schema_version = 1")?;
    assert!(source.copy_to(&folder, &c, None).is_err());
    assert!(!dir.join("location.toml").exists());
    let moved = source.copy_to(&folder, &c, Some("schema_version = 1"))?;
    assert_eq!(
        fs::read_to_string(target.with_extension("toml.bak"))?,
        "schema_version = 1"
    );
    fs::write(&target, "[broken")?;
    assert!(moved.point_to(&dir).is_err());
    assert!(!dir.join("location.toml").exists());
    assert_eq!(fs::read(&source.path)?, original);
    fs::write(&target, &original)?;
    moved.point_to(&dir)?;
    assert!(!fs::read_to_string(dir.join("location.toml"))?.contains("portable"));
    let new = parent.path().join("moved");
    fs::rename(&dir, &new)?;
    let (loaded, config) = Store::load(&new)?;
    assert_eq!(loaded.path, new.join("會議 data/AudIoSwitch.toml"));
    assert_eq!(config.profiles, c.profiles);
    let pointer = fs::read(new.join("location.toml"))?;
    fs::rename(new.join("會議 data"), new.join("offline"))?;
    assert!(Store::load(&new).is_err());
    assert_eq!(fs::read(new.join("location.toml"))?, pointer);
    let (default, _) = Store::existing(new.join("AudIoSwitch.toml"))?;
    default.point_to(&new)?;
    assert!(!new.join("location.toml").exists());
    Ok(())
}

#[test]
fn copied_icons_are_verified_and_never_replace_a_conflict() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let target = dir.path().join("other");
    fs::create_dir(&target)?;
    let main = dir.path().join("AudIoSwitch.toml");
    fs::write(
        &main,
        "schema_version=1\n[[devices]]\nicon='icons/work.png'",
    )?;
    fs::create_dir(dir.path().join("icons"))?;
    let source = dir.path().join("icons/work.png");
    fs::write(&source, b"original")?;
    let (store, c) = Store::load(dir.path())?;
    let moved = store.copy_to(&target, &c, None)?;
    let copy = target.join("icons/work.png");
    assert_eq!(fs::read(&copy)?, b"original");
    fs::write(&copy, b"other")?;
    assert!(
        store
            .copy_to(&target, &c, Some(&fs::read_to_string(&moved.path)?))
            .is_err()
    );
    assert_eq!(fs::read(copy)?, b"other");
    assert_eq!(fs::read(source)?, b"original");
    assert!(!dir.path().join("location.toml").exists());
    Ok(())
}

#[test]
fn restore_preserves_damaged_file_and_refuses_newer_schema() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let main = dir.path().join("AudIoSwitch.toml");
    let backup = main.with_extension("toml.bak");
    fs::write(&main, [0xff, 0x01])?;
    for invalid in ["[bad", "schema_version=99", "schema_version=0"] {
        fs::write(&backup, invalid)?;
        assert!(Store::restore(&main).is_err());
        assert_eq!(fs::read(&main)?, [0xff, 0x01]);
    }
    fs::write(&backup, "schema_version = 1")?;
    Store::restore(&main)?;
    Store::load(dir.path())?;
    assert!(
        fs::read_dir(dir.path())?
            .flatten()
            .any(|f| fs::read(f.path()).unwrap() == [0xff, 0x01])
    );
    fs::write(&main, "schema_version = 99")?;
    assert!(Store::restore(&main).is_err());
    assert_eq!(fs::read_to_string(main)?, "schema_version = 99");
    Ok(())
}
