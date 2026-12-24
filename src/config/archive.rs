use super::{
    Config, Icon, Store,
    icons::{self, MAX_PNG, bounded},
};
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
        ensure!(file.metadata()?.len() <= MAX_TOTAL + MAX_CONFIG, "ZIP 過大");
        let mut zip = ZipArchive::new(file)?;
        ensure!(zip.len() <= MAX_ICONS + 1, "ZIP 檔案數過多");
        zip.validate_header_consistency()?;
        let main = zip.by_name(MAIN).context("ZIP 缺少 AudIoSwitch.toml")?;
        ensure!(main.is_file() && !main.is_symlink(), "主檔必須是一般檔案");
        let text = bounded(main, MAX_CONFIG)?;
        let mut config = Config::parse(std::str::from_utf8(&text)?)?;
        let paths = config.icon_paths();
        ensure!(
            zip.len() == paths.len() + 1,
            "ZIP 內有未引用的檔案或缺少圖示"
        );
        let mut total = text.len() as u64;
        let mut icons = HashMap::new();
        let mut names = HashSet::new();
        for name in paths {
            icons::validate_path(name)?;
            ensure!(names.insert(name.to_lowercase()), "圖示檔名重複");
            let file = zip
                .by_name(name)
                .with_context(|| format!("ZIP 缺少 {name}"))?;
            ensure!(file.is_file() && !file.is_symlink(), "圖示必須是一般檔案");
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
        format!(
            "將以 {} 個 Profile 取代目前的 {} 個，含 {} 張圖片。\n相同 ID 的 Profile · {}\n保留原主檔為 .bak，圖片依內容另存，沿用本機目錄及登入啟動偏好。",
            self.config.profiles.len(),
            current.profiles.len(),
            self.icons.len(),
            if overlaps.is_empty() {
                "無".into()
            } else {
                overlaps.join("、")
            }
        )
    }

    pub fn restore(mut self, store: &mut Store, current: &Config) -> Result<Config> {
        ensure!(
            super::read(&store.path)? == store.previous,
            "本機設定已變更"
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
        ensure!(!path.try_exists()?, "同名檔案已存在，請另選檔名");
        let text = toml::to_string_pretty(config)?;
        Config::parse(&text)?;
        let mut total = text.len() as u64;
        ensure!(total <= MAX_CONFIG, "主檔過大");
        let paths = config.icon_paths();
        ensure!(paths.len() <= MAX_ICONS, "圖片數量超過上限");
        let mut temp = NamedTempFile::new_in(path.parent().context("無效的 ZIP 位置")?)?;
        let mut zip = ZipWriter::new(temp.as_file_mut());
        let options = SimpleFileOptions::default();
        zip.start_file(MAIN, options)?;
        zip.write_all(text.as_bytes())?;
        for name in paths {
            let bytes = self
                .icon_bytes(name)?
                .with_context(|| format!("找不到 {name}，請先恢復預設或重新匯入"))?;
            total += bytes.len() as u64;
            ensure!(total <= MAX_TOTAL, "備份過大");
            zip.start_file(name, options)?;
            zip.write_all(&bytes)?;
        }
        zip.finish()?.sync_all()?;
        Backup::open(temp.path()).context("備份驗證失敗")?;
        temp.persist_noclobber(path)?;
        Ok(())
    }
}
