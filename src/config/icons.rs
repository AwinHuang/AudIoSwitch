use super::{Config, Store};
use crate::{i18n::tr, msg};
use anyhow::{Context, Result, ensure};
use image::{ImageFormat, ImageReader, Limits};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;

pub(super) const MAX_PNG: u64 = 1024 * 1024;

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceIcon {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub endpoint_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(flatten)]
    pub(super) extra: toml::Table,
}

pub(super) fn builtin(name: &str) -> bool {
    matches!(
        name,
        "" | "speaker" | "headphones" | "microphone" | "display"
    )
}

// Accept a single PNG file under icons/. Never let a TOML or ZIP name select
// a Windows device, alternate stream, parent directory or network location.
pub(super) fn validate_path(name: &str) -> Result<()> {
    let file = name.strip_prefix("icons/").context(tr("image.directory"))?;
    let (stem, ext) = file.rsplit_once('.').context(tr("image.png"))?;
    ensure!(
        ext.eq_ignore_ascii_case("png")
            && !stem.is_empty()
            && stem
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '.'))
            && !stem.starts_with(['.', ' '])
            && !stem.ends_with(['.', ' ']),
        tr("image.path")
    );
    let base = stem.split('.').next().unwrap().trim_end().to_uppercase();
    ensure!(
        !matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            && !((base.starts_with("COM") || base.starts_with("LPT"))
                && base.chars().count() == 4
                && base.chars().last().unwrap().is_numeric()),
        tr("image.filename")
    );
    Ok(())
}

pub(super) fn bounded(reader: impl Read, max: u64) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    reader.take(max + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= max, tr("image.size"));
    Ok(bytes)
}

pub struct Icon {
    pub(super) path: String,
    pub(super) png: Vec<u8>,
}

impl Icon {
    pub fn png(&self) -> &[u8] {
        &self.png
    }

    pub fn import(path: &Path) -> Result<Self> {
        let bytes = bounded(fs::File::open(path)?, 16 * 1024 * 1024)?;
        Self::decode(&bytes, false)
    }

    pub(super) fn decode(bytes: &[u8], png_only: bool) -> Result<Self> {
        use ImageFormat::*;
        let format = image::guess_format(bytes)?;
        ensure!(
            format == Png || !png_only && matches!(format, Jpeg | WebP | Ico),
            tr("image.format")
        );
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        let mut limits = Limits::default();
        let edge = if png_only { 512 } else { 4096 };
        limits.max_image_width = Some(edge);
        limits.max_image_height = Some(edge);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let image = reader.decode().context(tr("image.decode"))?;
        ensure!(image.width() > 0 && image.height() > 0, tr("image.empty"));
        let image = if image.width().max(image.height()) > 256 {
            image.thumbnail(256, 256)
        } else {
            image
        };
        let mut png = Cursor::new(vec![]);
        image.to_rgba8().write_to(&mut png, Png)?;
        let png = png.into_inner();
        let path = format!("icons/{}.png", hex::encode(Sha256::digest(&png)));
        Ok(Self { path, png })
    }
}

impl Config {
    pub fn device_icon(&self, id: &str) -> Option<&str> {
        self.devices
            .iter()
            .find(|d| d.endpoint_id == id)
            .map(|d| d.icon.as_str())
            .filter(|s| !s.is_empty())
    }

    pub fn set_device_icon(&mut self, id: &str, name: &str) -> Result<()> {
        ensure!(
            !id.trim().is_empty() && !id.contains('\0'),
            tr("audio.endpoint")
        );
        if !builtin(name) {
            validate_path(name)?;
        }
        if let Some(d) = self.devices.iter_mut().find(|d| d.endpoint_id == id) {
            d.icon = name.into();
            self.devices
                .retain(|d| !d.icon.is_empty() || !d.extra.is_empty());
        } else if !name.is_empty() {
            self.devices.push(DeviceIcon {
                endpoint_id: id.into(),
                icon: name.into(),
                ..Default::default()
            });
        }
        Ok(())
    }

    pub fn icon_paths(&self) -> BTreeSet<&str> {
        self.devices
            .iter()
            .map(|d| d.icon.as_str())
            .filter(|s| !builtin(s))
            .chain(
                self.profiles
                    .iter()
                    .map(|p| p.icon.as_str())
                    .filter(|s| s.starts_with("icons/")),
            )
            .collect()
    }
}

fn check_directory(folder: &Path) -> Result<()> {
    ensure!(
        folder.join("icons").canonicalize()? == folder.canonicalize()?.join("icons"),
        tr("image.redirect")
    );
    Ok(())
}

fn read_icon(folder: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    validate_path(name)?;
    let path = folder.join(name);
    if !path.try_exists()? {
        return Ok(None);
    }
    check_directory(folder)?;
    ensure!(
        path.is_file()
            && !path.is_symlink()
            && path.canonicalize()?.parent()
                == Some(folder.join("icons").canonicalize()?.as_path()),
        tr("image.outside")
    );
    Ok(Some(bounded(fs::File::open(path)?, MAX_PNG)?))
}

pub(super) fn install(folder: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    if let Some(existing) = read_icon(folder, name)? {
        ensure!(existing == bytes, msg!("image.conflict", name = name));
        return Ok(());
    }
    let dir = folder.join("icons");
    fs::create_dir_all(&dir)?;
    check_directory(folder)?;
    let mut temp = NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    ensure!(fs::read(temp.path())? == bytes, tr("image.verify"));
    temp.persist_noclobber(folder.join(name))?;
    Ok(())
}

impl Store {
    pub fn icon_bytes(&self, name: &str) -> Result<Option<Vec<u8>>> {
        read_icon(self.path.parent().context(tr("config.no_folder"))?, name)
    }

    pub fn display_png(&self, name: &str) -> Result<Vec<u8>> {
        let bytes = self.icon_bytes(name)?.context(tr("image.missing"))?;
        Ok(Icon::decode(&bytes, true)?.png)
    }

    pub fn install_icon<'a>(&self, icon: &'a Icon) -> Result<&'a str> {
        install(
            self.path.parent().context(tr("config.no_folder"))?,
            &icon.path,
            &icon.png,
        )?;
        Ok(&icon.path)
    }
}
