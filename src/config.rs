use crate::profile::{Order, Profile};
use crate::{i18n::tr, msg};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

mod archive;
mod icons;
mod remap;
pub use archive::Backup;
pub use icons::{DeviceIcon, Icon};
pub use remap::MissingDevice;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: String,
    pub selected_profile: Option<String>,
    pub minimize_to_tray: bool,
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub debug_logging: bool,
    pub retry_startup_devices: bool,
    #[serde(default)]
    pub recent: Vec<String>,
    #[serde(flatten)]
    extra: toml::Table,
}
impl Default for General {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            selected_profile: None,
            minimize_to_tray: true,
            start_with_windows: false,
            start_minimized: true,
            debug_logging: false,
            retry_startup_devices: false,
            recent: Vec::new(),
            extra: toml::Table::new(),
        }
    }
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Hotkeys {
    pub switch_profile: Option<String>,
    #[serde(default)]
    pub order: Order,
    #[serde(flatten)]
    extra: toml::Table,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Animation {
    #[default]
    System,
    Reduced,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: Theme,
    pub animation: Animation,
    pub show_osd: bool,
    pub osd_duration_ms: u64,
    #[serde(flatten)]
    extra: toml::Table,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            animation: Animation::System,
            show_osd: true,
            osd_duration_ms: 1000,
            extra: toml::Table::new(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notifications {
    pub profile_mismatch: bool,
    pub device_unavailable: bool,
    #[serde(flatten)]
    extra: toml::Table,
}
impl Default for Notifications {
    fn default() -> Self {
        Self {
            profile_mismatch: true,
            device_unavailable: true,
            extra: toml::Table::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    schema_version: u32,
    #[serde(default)]
    pub general: General,
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default)]
    pub notifications: Notifications,
    #[serde(default)]
    pub hotkeys: Hotkeys,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<DeviceIcon>,
    #[serde(flatten)]
    extra: toml::Table,
}

impl Config {
    fn parse(text: &str) -> Result<Self> {
        let mut c: Self = toml::from_str(text)?;
        ensure!(
            c.schema_version == 1,
            msg!("config.schema", version = c.schema_version)
        );
        let mut ids = std::collections::HashSet::new();
        for p in &c.profiles {
            ensure!(
                !p.id.trim().is_empty() && ids.insert(&p.id) && !p.name.trim().is_empty(),
                tr("config.profile")
            );
            if p.icon.starts_with("icons/") {
                icons::validate_path(&p.icon)?;
            }
            for id in p.targets().iter().filter_map(|t| t.id()) {
                ensure!(
                    !id.trim().is_empty() && !id.contains('\0'),
                    tr("audio.endpoint")
                );
            }
        }
        c.general.recent.retain(|id| ids.contains(id));
        let mut endpoints = std::collections::HashSet::new();
        for device in &c.devices {
            ensure!(
                device.endpoint_id.is_empty() || endpoints.insert(&device.endpoint_id),
                tr("config.duplicate")
            );
        }
        if c.selected().is_none() {
            c.general.selected_profile = None;
        }
        Ok(c)
    }
    pub fn selected(&self) -> Option<&Profile> {
        self.profiles
            .iter()
            .find(|p| Some(&p.id) == self.general.selected_profile.as_ref())
    }
    pub fn select(&mut self, id: &str) -> Option<Profile> {
        let p = self.profiles.iter().find(|p| p.id == id)?.clone();
        self.general.selected_profile = Some(p.id.clone());
        self.general.recent.retain(|other| other != id);
        self.general.recent.insert(0, p.id.clone());
        Some(p)
    }
    pub fn reorder(&mut self, id: &str, destination: &str) -> bool {
        let index = |id: &str| self.profiles.iter().position(|p| p.id == id);
        let (Some(from), Some(to)) = (index(id), index(destination)) else {
            return false;
        };
        if from == to {
            return false;
        }
        let item = self.profiles.remove(from);
        self.profiles.insert(to, item);
        true
    }
    pub fn delete(&mut self, id: &str) {
        self.profiles.retain(|p| p.id != id);
        self.general.recent.retain(|p| p != id);
        if self.general.selected_profile.as_deref() == Some(id) {
            self.general.selected_profile = None;
        }
    }
}

#[derive(Clone)]
pub struct Store {
    pub path: PathBuf,
    previous: Option<String>,
}

fn read(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| path.display().to_string()),
    }
}

#[derive(Serialize, Deserialize)]
struct Location {
    data_dir: PathBuf,
}

impl Store {
    pub fn resolve(dir: &Path) -> Result<PathBuf> {
        let location = read(&dir.join("location.toml"))?;
        let folder = match &location {
            Some(text) => {
                let loc: Location = toml::from_str(text).context("location.toml")?;
                ensure!(!loc.data_dir.as_os_str().is_empty(), tr("config.empty"));
                dir.join(loc.data_dir)
            }
            None => dir.to_owned(),
        };
        Ok(folder.join("AudIoSwitch.toml"))
    }
    pub fn load(dir: &Path) -> Result<(Self, Config)> {
        let path = Self::resolve(dir)?;
        let custom = dir.join("location.toml").try_exists()?;
        let previous = read(&path)?;
        ensure!(
            previous.is_some() || !custom && !path.with_extension("toml.bak").try_exists()?,
            msg!("config.missing", path = path.display())
        );
        let config = Config::parse(previous.as_deref().unwrap_or("schema_version = 1"))
            .with_context(|| path.display().to_string())?;
        Ok((Self { path, previous }, config))
    }
    pub fn existing(path: PathBuf) -> Result<(Self, Config)> {
        let text = fs::read_to_string(&path).with_context(|| path.display().to_string())?;
        let config = Config::parse(&text).with_context(|| path.display().to_string())?;
        Ok((
            Self {
                path,
                previous: Some(text),
            },
            config,
        ))
    }
    pub fn restore(path: &Path) -> Result<()> {
        let backup = fs::read_to_string(path.with_extension("toml.bak"))?;
        Config::parse(&backup)?;
        if path.try_exists()? {
            let original = fs::read(path)?;
            if let Ok(s) = std::str::from_utf8(&original)
                && let Ok(table) = toml::from_str::<toml::Table>(s)
                && let Some(version) = table.get("schema_version")
            {
                ensure!(version.as_integer() == Some(1), tr("config.version"));
            }
            let mut temp = tempfile::Builder::new()
                .prefix("AudIoSwitch-")
                .suffix(".damaged")
                .tempfile_in(path.parent().context(tr("config.path"))?)?;
            temp.write_all(&original)?;
            temp.as_file().sync_all()?;
            temp.keep()?;
            ensure!(fs::read(path)? == original, tr("config.changed"));
        }
        replace(path, &backup)
    }

    // Preserve only referenced, local PNG files when moving an existing data set.
    fn copy_icons(&self, folder: &Path, config: &Config) -> Result<()> {
        for icon in config.icon_paths() {
            if let Some(bytes) = self.icon_bytes(icon)? {
                icons::install(folder, icon, &bytes)?;
            }
        }
        Ok(())
    }

    // Confirm replacements against the exact target contents the user saw.
    pub fn copy_to(&self, folder: &Path, config: &Config, expected: Option<&str>) -> Result<Self> {
        ensure!(read(&self.path)? == self.previous, tr("config.source"));
        let path = folder.join("AudIoSwitch.toml");
        ensure!(read(&path)?.as_deref() == expected, tr("config.target"));
        if let Some(old) = expected {
            Config::parse(old)?;
        }
        ensure!(
            expected.is_some() || !path.with_extension("toml.bak").try_exists()?,
            tr("config.backup")
        );
        self.copy_icons(folder, config)?;
        let mut target = Self {
            path,
            previous: expected.map(str::to_owned),
        };
        target.save(config)?;
        let (verified, _) = Self::existing(target.path)?;
        ensure!(verified.previous == target.previous, tr("config.verify"));
        Ok(verified)
    }
    pub fn point_to(&self, exe_dir: &Path) -> Result<()> {
        ensure!(
            read(&self.path)? == self.previous && self.previous.is_some(),
            tr("config.gone")
        );
        let folder = self.path.parent().context(tr("config.path"))?;
        ensure!(
            !fs::metadata(&self.path)?.permissions().readonly(),
            tr("config.readonly_target")
        );
        NamedTempFile::new_in(folder)
            .context(tr("config.write"))?
            .close()?;
        let path = exe_dir.join("location.toml");
        // Windows may return different casing for the launcher and the folder
        // picker. Resolve both before comparing, but keep unrelated paths as entered.
        let base = exe_dir.canonicalize()?;
        let target = folder.canonicalize()?;
        if path.try_exists()? {
            ensure!(
                !fs::metadata(&path)?.permissions().readonly(),
                tr("config.pointer")
            );
        }
        if target == base {
            if path.try_exists()? {
                fs::remove_file(path)?;
            }
        } else {
            let loc = Location {
                data_dir: target.strip_prefix(&base).unwrap_or(folder).to_owned(),
            };
            let mut temp = NamedTempFile::new_in(exe_dir)?;
            temp.write_all(toml::to_string(&loc)?.as_bytes())?;
            temp.as_file().sync_all()?;
            let saved: Location = toml::from_str(&fs::read_to_string(temp.path())?)?;
            ensure!(saved.data_dir == loc.data_dir, tr("config.check_path"));
            temp.persist(path)?;
        }
        Ok(())
    }
    pub fn save(&mut self, config: &Config) -> Result<()> {
        let text = toml::to_string_pretty(config)?;
        ensure!(read(&self.path)? == self.previous, tr("config.external"));
        if self.previous.as_ref() == Some(&text) {
            return Ok(());
        }
        if let Some(old) = &self.previous {
            ensure!(
                !fs::metadata(&self.path)?.permissions().readonly(),
                tr("config.readonly")
            );
            Config::parse(&text)?;
            replace(&self.path.with_extension("toml.bak"), old)?;
        }
        replace(&self.path, &text)?;
        self.previous = Some(text);
        Ok(())
    }
}

fn replace(path: &Path, text: &str) -> Result<()> {
    let mut temp = NamedTempFile::new_in(path.parent().context(tr("config.path"))?)?;
    temp.write_all(text.as_bytes())?;
    temp.as_file().sync_all()?;
    Config::parse(&fs::read_to_string(temp.path())?)?;
    temp.persist(path)?;
    Ok(())
}

#[test]
fn legacy_config_keeps_shortcuts_and_defaults_to_tray() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("AudIoSwitch.toml");
    fs::write(
        path,
        r#"
        schema_version = 1
        [general]
        selected_profile = "a"
        [hotkeys]
        switch_profile = "Ctrl+Alt+J"
        [[profiles]]
        id = "a"
        name = "工作"
        hotkey = "Alt+7"
        output = { mode = "keep_current" }
        input = { mode = "keep_current" }
    "#,
    )?;
    let (mut store, mut c) = Store::load(dir.path())?;
    assert!(c.general.minimize_to_tray);
    c.general.minimize_to_tray = false;
    c.profiles[0].name = "剪輯".into();
    store.save(&c)?;
    let (_, saved) = Store::load(dir.path())?;
    assert!(!saved.general.minimize_to_tray);
    assert_eq!(saved.hotkeys.switch_profile.as_deref(), Some("Ctrl+Alt+J"));
    let p = saved.selected().unwrap();
    assert_eq!(p.name, "剪輯");
    assert_eq!(p.hotkey.as_deref(), Some("Alt+7"));
    Ok(())
}
