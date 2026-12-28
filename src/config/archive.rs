use super::{
    Config, Icon, Store,
    icons::{self, MAX_PNG, bounded},
};
use crate::{i18n::tr, msg};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::Path,
};
use tempfile::NamedTempFile;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const MAIN: &str = "AudIoSwitch.toml";
const MAX_CONFIG: u64 = 2 * 1024 * 1024;
const MAX_TOTAL: u64 = 32 * 1024 * 1024;
const MAX_ICONS: usize = 256;

// Keep the validated bytes alive between preview and confirmation. Nothing from
// the archive is extracted by name, and no local data is touched during preview.
pub struct Backup {
    config: Config,
    icons: HashMap<String, Icon>,
}

impl Backup {
    pub fn update_names(&mut self, snapshot: &crate::profile::Snapshot) {
        for profile in &mut self.config.profiles {
            profile.update_names(snapshot);
        }
    }

    pub fn open(path: &Path) -> Result<Self> {
        let file = fs::File::open(path)?;
        ensure!(
            file.metadata()?.len() <= MAX_TOTAL + MAX_CONFIG,
            tr("zip.size")
        );
        let mut zip = ZipArchive::new(file)?;
        ensure!(zip.len() <= MAX_ICONS + 1, tr("zip.count"));
        zip.validate_header_consistency()?;
        let main = zip.by_name(MAIN).context(tr("zip.config"))?;
        ensure!(main.is_file() && !main.is_symlink(), tr("zip.file"));
        let text = bounded(main, MAX_CONFIG)?;
        let mut config = Config::parse(std::str::from_utf8(&text)?)?;
        let paths = config.icon_paths();
        ensure!(zip.len() == paths.len() + 1, tr("zip.extra"));
        let mut total = text.len() as u64;
        let mut icons = HashMap::new();
        let mut names = HashSet::new();
        for name in paths {
            icons::validate_path(name)?;
            ensure!(names.insert(name.to_lowercase()), tr("zip.duplicate"));
            let file = zip
                .by_name(name)
                .with_context(|| msg!("zip.missing", name = name))?;
            ensure!(file.is_file() && !file.is_symlink(), tr("zip.icon"));
            let bytes = bounded(file, MAX_PNG.min(MAX_TOTAL - total))?;
            total += bytes.len() as u64;
            icons.insert(name.to_owned(), Icon::decode(&bytes, true)?);
        }
        // Re-key legacy icons by content. A same-name local image stays intact.
        for path in config
            .devices
            .iter_mut()
            .map(|d| &mut d.icon)
            .chain(config.profiles.iter_mut().map(|p| &mut p.icon))
        {
            if let Some(image) = icons.get(path) {
                path.clone_from(&image.path);
            }
        }
        Ok(Self { config, icons })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn summary(&self, current: &Config) -> String {
        let overlaps = self
            .config
            .profiles
            .iter()
            .filter(|p| current.profiles.iter().any(|old| old.id == p.id))
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>();
        msg!(
            "restore.summary",
            new = self.config.profiles.len(),
            old = current.profiles.len(),
            images = crate::i18n::current().image_count(self.icons.len()),
            names = if overlaps.is_empty() {
                tr("common.none").to_owned()
            } else {
                overlaps.join(", ")
            }
        )
    }

    pub fn restore(mut self, store: &mut Store, current: &Config) -> Result<Config> {
        ensure!(
            super::read(&store.path)? == store.previous,
            tr("zip.changed")
        );
        self.config.general.start_with_windows = current.general.start_with_windows;
        for image in self.icons.values() {
            store.install_icon(image)?;
        }
        store.save(&self.config)?;
        Ok(self.config)
    }
}

impl Store {
    pub fn export_zip(&self, config: &Config, path: &Path) -> Result<()> {
        ensure!(!path.try_exists()?, tr("zip.exists"));
        let text = toml::to_string_pretty(config)?;
        Config::parse(&text)?;
        let mut total = text.len() as u64;
        ensure!(total <= MAX_CONFIG, tr("zip.large"));
        let paths = config.icon_paths();
        ensure!(paths.len() <= MAX_ICONS, tr("zip.images"));
        let mut temp = NamedTempFile::new_in(path.parent().context(tr("zip.path"))?)?;
        let mut zip = ZipWriter::new(temp.as_file_mut());
        let options = SimpleFileOptions::default();
        zip.start_file(MAIN, options)?;
        zip.write_all(text.as_bytes())?;
        for name in paths {
            let bytes = self
                .icon_bytes(name)?
                .with_context(|| msg!("zip.reset", name = name))?;
            total += bytes.len() as u64;
            ensure!(total <= MAX_TOTAL, tr("zip.total"));
            zip.start_file(name, options)?;
            zip.write_all(&bytes)?;
        }
        zip.finish()?.sync_all()?;
        Backup::open(temp.path()).context(tr("zip.verify"))?;
        temp.persist_noclobber(path)?;
        Ok(())
    }
}
