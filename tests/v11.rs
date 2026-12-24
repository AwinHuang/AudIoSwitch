use anyhow::Result;
use audioswitch::{
    config::{Backup, Icon, Store},
    profile::*,
};
use image::{ImageFormat, Rgba, RgbaImage};
use std::{fs, io::Write, path::Path};
use tempfile::tempdir;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn picture(dir: &Path, width: u32, height: u32, format: ImageFormat) -> Result<Icon> {
    let path = dir.join("sample.bin");
    let image = RgbaImage::from_pixel(width, height, Rgba([20, 100, 200, 96]));
    if format == ImageFormat::Jpeg {
        image::DynamicImage::from(image)
            .into_rgb8()
            .save_with_format(&path, format)?;
    } else {
        image.save_with_format(&path, format)?;
    }
    let icon = Icon::import(&path);
    fs::remove_file(path)?;
    icon
}

#[test]
fn image_import_is_bounded_shared_and_independent_of_original() -> Result<()> {
    let dir = tempdir()?;
    let (mut store, mut c) = Store::load(dir.path())?;
    for format in [
        ImageFormat::Png,
        ImageFormat::WebP,
        ImageFormat::Jpeg,
        ImageFormat::Ico,
    ] {
        let (w, h) = if format == ImageFormat::Ico {
            (32, 16)
        } else {
            (512, 256)
        };
        let icon = picture(dir.path(), w, h, format)?;
        let path = store.install_icon(&icon)?;
        assert_eq!(path, store.install_icon(&icon)?);
        let image = image::load_from_memory(&store.display_png(path)?)?.to_rgba8();
        assert_eq!(image.dimensions(), (w.min(256), h.min(128)));
        if format != ImageFormat::Jpeg {
            assert_eq!(image[(0, 0)].0[3], 96);
        }
        c.set_device_icon("out", path)?;
        c.set_device_icon("in", path)?;
        c.set_device_icon("out", "")?;
        assert_eq!(c.device_icon("out"), None);
        assert_eq!(c.device_icon("in"), Some(path));
    }
    c.set_device_icon("out", "speaker")?;
    store.save(&c)?;
    let (_, saved) = Store::load(dir.path())?;
    assert_eq!(saved.device_icon("out"), Some("speaker"));
    assert!(picture(dir.path(), 4097, 1, ImageFormat::Png).is_err());
    fs::write(dir.path().join("fake.png"), b"not an image")?;
    assert!(Icon::import(&dir.path().join("fake.png")).is_err());
    Ok(())
}

fn device(id: &str, name: &str) -> Device {
    Device {
        id: id.into(),
        name: name.into(),
        description: String::new(),
        state: Availability::Active,
    }
}

#[test]
fn remap_is_explicit_directional_and_updates_every_reference() -> Result<()> {
    let dir = tempdir()?;
    let (mut store, mut config) = Store::load(dir.path())?;
    for id in ["a", "b"] {
        config.profiles.push(Profile {
            id: id.into(),
            name: id.into(),
            icon: "game".into(),
            include_in_switcher: id == "b",
            hotkey: None,
            output: Target::Endpoint {
                endpoint_id: "old".into(),
                last_known_name: "USB".into(),
            },
            input: Target::KeepCurrent,
        });
    }
    config.select("b");
    config.set_device_icon("old", "headphones")?;
    let mut snapshot = Snapshot::default();
    snapshot[0].devices = vec![
        device("y", "Other"),
        device("new", "USB"),
        device("other", "USB"),
    ];
    snapshot[1].devices = vec![device("wrong", "USB")];
    let missing = config.missing_devices(&snapshot);
    assert_eq!(missing.len(), 1);
    let item = &missing[0];
    assert_eq!(item.profiles, ["a", "b"]);
    assert_eq!(item.candidates(&snapshot)[0].id, "new");
    assert!(config.remap(item, "wrong", &snapshot).is_err());
    config.set_device_icon("new", "speaker")?;
    assert!(config.remap(item, "new", &snapshot).is_err());
    config.set_device_icon("new", "")?;
    snapshot[0].devices.push(device("old", "USB"));
    for state in [
        Availability::Active,
        Availability::Disabled,
        Availability::Unplugged,
    ] {
        snapshot[0].devices[3].state = state;
        assert!(config.missing_devices(&snapshot).is_empty());
        assert!(config.remap(item, "new", &snapshot).is_err());
    }
    snapshot[0].devices[3].state = Availability::Missing;
    assert_eq!(config.profiles[0].output.id(), Some("old"));
    config.remap(item, "new", &snapshot)?;
    assert!(config.remap(item, "new", &snapshot).is_err());
    store.save(&config)?;
    let (_, saved) = Store::load(dir.path())?;
    assert_eq!(saved.device_icon("old"), None);
    assert_eq!(saved.device_icon("new"), Some("headphones"));
    assert_eq!(saved.selected().unwrap().id, "b");
    assert_eq!(saved.general.recent, ["b"]);
    for p in saved.profiles {
        assert_eq!(p.output.id(), Some("new"));
        assert_eq!(p.input, Target::KeepCurrent);
        assert_eq!(p.icon, "game");
    }
    Ok(())
}

#[test]
fn zip_roundtrip_previews_then_restores_only_referenced_files() -> Result<()> {
    let dir = tempdir()?;
    let (mut store, mut c) = Store::load(dir.path())?;
    let icon = picture(dir.path(), 64, 32, ImageFormat::Png)?;
    let name = store.install_icon(&icon)?;
    c.set_device_icon("out", name)?;
    c.set_device_icon("in", name)?;
    c.general.start_with_windows = true;
    store.save(&c)?;
    for other in [
        "icons/orphan.png",
        "AudIoSwitch.log",
        "location.toml",
        "AudIoSwitch.exe",
    ] {
        fs::write(dir.path().join(other), "excluded")?;
    }
    let path = dir.path().join("資料.zip");
    store.export_zip(&c, &path)?;
    assert!(store.export_zip(&c, &path).is_err());
    let mut zip = ZipArchive::new(fs::File::open(&path)?)?;
    assert_eq!(zip.len(), 2);
    assert!(zip.by_name(name).is_ok());
    drop(zip);
    let local = tempdir()?;
    let (mut dest, old) = Store::load(local.path())?;
    dest.save(&old)?;
    let original = fs::read(&dest.path)?;
    let preview = Backup::open(&path)?;
    assert!(preview.summary(&old).contains("1 張圖片"));
    assert_eq!(fs::read(&dest.path)?, original);
    assert!(!local.path().join("icons").exists());
    fs::remove_file(&path)?;
    let saved = preview.restore(&mut dest, &old)?;
    assert!(!saved.general.start_with_windows);
    assert_eq!(saved.device_icon("in"), Some(name));
    assert_eq!(dest.display_png(name)?, store.display_png(name)?);
    assert_eq!(fs::read(dest.path.with_extension("toml.bak"))?, original);
    assert!(!local.path().join("location.toml").exists());
    fs::remove_file(dir.path().join(name))?;
    assert!(store.export_zip(&c, &path).is_err());
    assert!(!path.exists());
    Ok(())
}

fn make_zip(path: &Path, main: &str, other: Option<(&str, &[u8])>) -> Result<()> {
    let mut zip = ZipWriter::new(fs::File::create(path)?);
    let opts = SimpleFileOptions::default();
    zip.start_file("AudIoSwitch.toml", opts)?;
    zip.write_all(main.as_bytes())?;
    if let Some((name, bytes)) = other {
        zip.start_file(name, opts)?;
        zip.write_all(bytes)?;
    }
    zip.finish()?;
    Ok(())
}

#[test]
fn invalid_zip_and_changed_destination_cannot_overwrite_current_data() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("test.zip");
    let (mut store, c) = Store::load(dir.path())?;
    store.save(&c)?;
    let original = fs::read(&store.path)?;
    let main = "schema_version=1";
    for invalid in ["schema_version=99", "schema_version=0", "[bad"] {
        make_zip(&path, invalid, None)?;
        assert!(Backup::open(&path).is_err());
    }
    make_zip(&path, main, Some(("location.toml", b"data_dir='other'")))?;
    assert!(Backup::open(&path).is_err());
    for name in [
        "icons/../outside.png",
        "icons/NUL.png",
        "icons/a:b.png",
        "icons/a.png",
        r"icons\abc.png",
    ] {
        let text = format!("{main}\n[[devices]]\nendpoint_id='x'\nicon='{name}'");
        make_zip(&path, &text, Some((name, b"invalid")))?;
        assert!(Backup::open(&path).is_err());
        make_zip(&path, &text, None)?;
        assert!(Backup::open(&path).is_err());
    }
    make_zip(
        &path,
        &format!("{main}\n#{}", "x".repeat(2 * 1024 * 1024)),
        None,
    )?;
    assert!(Backup::open(&path).is_err());
    assert_eq!(fs::read(&store.path)?, original);
    make_zip(&path, main, None)?;
    let preview = Backup::open(&path)?;
    fs::write(&store.path, "schema_version=99")?;
    assert!(preview.restore(&mut store, &c).is_err());
    assert_eq!(fs::read_to_string(&store.path)?, "schema_version=99");
    Ok(())
}
