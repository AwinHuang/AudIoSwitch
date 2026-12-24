use audioswitch::{config::Store, profile::*};
use std::fs;
use tempfile::tempdir;

fn side(id: &str) -> Side {
    Side {
        devices: vec![Device {
            id: id.into(),
            name: "共用名稱".into(),
            description: String::new(),
            state: Availability::Active,
        }],
        console: Some(id.into()),
        multimedia: Some(id.into()),
        communications: Some("unrelated".into()),
    }
}
fn profile(id: &str) -> Profile {
    Profile {
        id: id.into(),
        name: "工作".into(),
        icon: "monitor".into(),
        include_in_switcher: true,
        hotkey: None,
        output: side("speaker").current(),
        input: side("mic").current(),
    }
}

#[test]
fn only_general_roles_matter_and_missing_default_is_not_a_read_error() {
    let mut s = [side("speaker"), side("mic")];
    let p = profile("one");
    assert_eq!(status(None, &s), Status::Unselected);
    assert_eq!(status(Some(&p), &s), Status::Applied);
    s[0].communications = None;
    assert_eq!(p.plan(&s), [Decision::Matched; 2]);
    s[0].multimedia = None;
    s[1].console = Some("other".into());
    assert_eq!(status(Some(&p), &s), Status::OutOfSync);
    assert_eq!(p.plan(&s), [Decision::Change; 2]);
}

#[test]
fn offline_takes_precedence_but_other_side_still_changes() {
    let mut s = [side("speaker"), side("mic")];
    let mut p = profile("one");
    s[1].console = None;
    for state in [
        Availability::Unplugged,
        Availability::Disabled,
        Availability::Missing,
    ] {
        s[0].devices[0].state = state;
        assert_eq!(p.plan(&s), [Decision::Unavailable(state), Decision::Change]);
        assert_eq!(status(Some(&p), &s), Status::Unavailable);
    }
    p.output = Target::KeepCurrent;
    assert_eq!(p.plan(&s), [Decision::Keep, Decision::Change]);
    p.input = Target::KeepCurrent;
    assert_eq!(status(Some(&p), &Default::default()), Status::Applied);
}

#[test]
fn identical_names_never_override_id_or_direction() {
    let wrong = [side("mic"), side("speaker")];
    assert_eq!(
        profile("one").plan(&wrong),
        [Decision::Unavailable(Availability::Missing); 2]
    );
}

#[test]
fn preview_boundaries_fixed_order_and_reverse_wrap() {
    assert!(Preview::start(&[], None, &[], Order::Mru, false).is_none());
    let mut p = [profile("a"), profile("b"), profile("c")];
    p[1].include_in_switcher = false;
    let start = |sel| Preview::start(&p, sel, &["c".into()], Order::Fixed, true).unwrap();
    for sel in [None, Some("b"), Some("unknown")] {
        assert_eq!(start(sel).id(), "a");
    }
    let mut round = start(Some("a"));
    assert_eq!(round.id(), "c");
    round.step(1);
    assert_eq!(round.id(), "a");
    p[2].include_in_switcher = false;
    assert_eq!(
        Preview::start(&p, Some("a"), &[], Order::Mru, false)
            .unwrap()
            .id(),
        "a"
    );
}

#[test]
fn default_switcher_keeps_creation_order_across_selections_and_reload() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let (mut store, mut c) = Store::load(dir.path())?;
    c.profiles = vec![profile("b"), profile("a"), profile("c")];
    for (selected, next, previous) in [("a", "c", "b"), ("c", "b", "a"), ("b", "a", "c")] {
        c.select(selected).unwrap();
        store.save(&c)?;
        (store, c) = Store::load(dir.path())?;
        for (reverse, expected) in [(false, next), (true, previous)] {
            let preview = Preview::start(
                &c.profiles,
                c.general.selected_profile.as_deref(),
                &c.general.recent,
                c.hotkeys.order,
                reverse,
            )
            .unwrap();
            assert_eq!(preview.ids, ["b", "a", "c"]);
            assert_eq!(preview.id(), expected);
        }
    }
    Ok(())
}

#[test]
fn mru_changes_only_after_confirm_even_if_profiles_share_devices() {
    let dir = tempdir().unwrap();
    let (_, mut c) = Store::load(dir.path()).unwrap();
    c.profiles = vec![profile("a"), profile("b"), profile("c")];
    c.select("b");
    c.select("c");
    let start = |c: &audioswitch::config::Config| {
        Preview::start(
            &c.profiles,
            c.general.selected_profile.as_deref(),
            &c.general.recent,
            Order::Mru,
            false,
        )
        .unwrap()
    };
    let mut canceled = start(&c);
    canceled.step(1);
    assert_eq!(canceled.id(), "a");
    assert_eq!(c.selected().unwrap().id, "c");
    assert_eq!(c.general.recent, ["c", "b"]);
    c.select(start(&c).id());
    assert_eq!(c.selected().unwrap().id, "b");
    assert_eq!(start(&c).id(), "c");
    c.delete("b");
    assert_eq!(c.selected(), None);
    assert_eq!(c.general.recent, ["c"]);
}

#[test]
fn portable_round_trip_and_previous_valid_backup() {
    let dir = tempdir().unwrap();
    let (mut store, mut c) = Store::load(dir.path()).unwrap();
    assert!(!store.path.exists());
    c.profiles.push(profile("a"));
    store.save(&c).unwrap();
    let first = fs::read_to_string(&store.path).unwrap();
    assert!(!first.contains("selected_profile"));
    c.select("a");
    c.profiles[0].name = "測試".into();
    store.save(&c).unwrap();
    assert_eq!(
        fs::read_to_string(store.path.with_extension("toml.bak")).unwrap(),
        first
    );
    let (_, loaded) = Store::load(dir.path()).unwrap();
    assert_eq!(loaded.selected(), c.selected());
    assert_eq!(loaded.general.recent, ["a"]);
}

#[test]
fn relative_location_rejects_missing_source_and_invalid_selection() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("location.toml"), "data_dir='sub'").unwrap();
    assert!(Store::load(dir.path()).is_err());
    let sub = dir.path().join("sub");
    fs::create_dir(&sub).unwrap();
    let path = sub.join("AudIoSwitch.toml");
    fs::write(
        &path,
        "schema_version=1\n[general]\nselected_profile='stale'\n[appearance]\ntheme='system'",
    )
    .unwrap();
    let (mut store, c) = Store::load(dir.path()).unwrap();
    assert_eq!(store.path, path);
    assert!(c.general.selected_profile.is_none());
    store.save(&c).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("system"));
}

#[test]
fn corrupted_newer_or_externally_changed_files_are_never_replaced() {
    let dir = tempdir().unwrap();
    let (mut store, mut c) = Store::load(dir.path()).unwrap();
    c.profiles.push(profile("a"));
    store.save(&c).unwrap();
    c.select("a");
    for text in ["[bad", "schema_version=99", "schema_version=0"] {
        fs::write(&store.path, text).unwrap();
        assert!(Store::load(dir.path()).is_err());
        assert!(store.save(&c).is_err());
        assert_eq!(fs::read_to_string(&store.path).unwrap(), text);
    }
}

#[test]
fn documented_configuration_parses_and_survives_save() {
    let example = include_str!("../docs/CONFIGURATION.md")
        .split("```toml")
        .nth(2)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("AudIoSwitch.toml"), example).unwrap();
    let (mut store, mut c) = Store::load(dir.path()).unwrap();
    assert_eq!(c.selected().unwrap().id, "meeting");
    c.select("work");
    store.save(&c).unwrap();
    let text = fs::read_to_string(store.path).unwrap();
    assert!(text.contains("icons/headphones.png") && text.contains("Ctrl+Alt+2"));
    assert_eq!(
        Store::load(dir.path()).unwrap().1.selected().unwrap().id,
        "work"
    );
}
