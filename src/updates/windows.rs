use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use gtk::glib;
use tempfile::{NamedTempFile, TempPath};

use super::{Asset, INVALID, Release, UNSAFE_PATH, copy_verified, download, repository};
use crate::i18n::tr;

const INTERNET_ZONE: &str = "[ZoneTransfer]\r\nZoneId=3\r\n";
const MARK_FAILED: &str = "Impossible de marquer le fichier comme provenant d’Internet.";

pub(super) fn filename(version: &str) -> String {
    format!("Glisse-{version}-windows-x86_64-setup.exe")
}

pub fn download_installer(release: &Release, progress: impl Fn(u8)) -> Result<PathBuf> {
    let asset = release.asset.as_ref().context(tr(INVALID))?;
    let repo = repository()?;
    ensure!(
        release.size == asset.size && filename(&release.version) == asset.name,
        tr(INVALID)
    );
    let downloads = glib::user_special_dir(glib::UserDirectory::Downloads)
        .filter(|dir| dir.is_absolute())
        .context(tr("Dossier de téléchargements introuvable."))?;
    progress(0);
    let body = download(repo, asset)?;
    let path = save_installer(&downloads, asset, body.into_reader(), &progress)?;
    progress(100);
    Ok(path)
}

fn zone_path(path: &Path) -> PathBuf {
    let mut zone = path.as_os_str().to_owned();
    zone.push(":Zone.Identifier");
    zone.into()
}

fn ensure_internet_zone(zone: &Path) -> Result<()> {
    let stream = match File::open(zone) {
        Ok(stream) => stream,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let mut file = File::create_new(zone)?;
            file.write_all(INTERNET_ZONE.as_bytes())?;
            file.sync_all()?;
            drop(file);
            File::open(zone)?
        }
        Err(e) => return Err(e.into()),
    };
    let contents = io::read_to_string(stream.take(INTERNET_ZONE.len() as u64 + 1))?;
    ensure!(contents == INTERNET_ZONE, tr(UNSAFE_PATH));
    Ok(())
}

fn save_installer(
    downloads: &Path,
    asset: &Asset,
    input: impl Read,
    progress: impl Fn(u8),
) -> Result<PathBuf> {
    let dir = tempfile::Builder::new()
        .prefix("Glisse-")
        .tempdir_in(downloads)?;
    let mut staged = NamedTempFile::new_in(dir.path())?;
    copy_verified(asset, input, &mut staged, progress)?;
    let file = staged.as_file();
    ensure!(file.metadata()?.len() == asset.size, tr(UNSAFE_PATH));
    file.sync_all()?;
    let staged_zone = TempPath::try_from_path(zone_path(staged.path()))?;
    ensure_internet_zone(&staged_zone)
        .with_context(|| format!("{} ({})", tr(MARK_FAILED), staged_zone.display()))?;

    let path = dir.path().join(&asset.name);
    let unsafe_path = || format!("{} ({})", tr(UNSAFE_PATH), path.display());
    let _installer = staged.persist_noclobber(&path).with_context(unsafe_path)?;
    // NTFS moves the stream with the file. Wine can leave it at the old name.
    drop(staged_zone);
    let meta = fs::symlink_metadata(&path).with_context(unsafe_path)?;
    ensure!(meta.is_file() && meta.len() == asset.size, tr(UNSAFE_PATH));
    let zone = zone_path(&path);
    ensure_internet_zone(&zone)
        .with_context(|| format!("{} ({})", tr(MARK_FAILED), zone.display()))?;
    Ok(dir.keep().join(&asset.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::tests::mock;

    #[test]
    fn only_publish_verified_windows_setup() -> Result<()> {
        let name = filename("2.0.0");
        assert_eq!(name, "Glisse-2.0.0-windows-x86_64-setup.exe");
        let mut release = mock();
        assert!(release.asset("2.0.0", name.clone()).is_err());
        release.assets[0].name = name.clone();
        assert!(release.asset("2.0.0", name.clone()).is_err());
        release.assets[0].browser_download_url =
            format!("https://github.com/example/project/releases/download/v2.0.0/{name}");
        let asset = release.asset("2.0.0", name.clone())?;
        let downloads = tempfile::tempdir()?;
        let save = |bytes: &[u8]| save_installer(downloads.path(), &asset, bytes, |_| {});
        for bytes in ["ab", "abcd", "bad"] {
            assert!(save(bytes.as_bytes()).is_err());
            assert_eq!(fs::read_dir(downloads.path())?.count(), 0);
        }
        let path = save(b"abc").context("save verified setup")?;
        assert_eq!(path.file_name().unwrap(), name.as_str());
        assert_eq!(fs::read(&path).context("read final setup")?, b"abc");
        assert_ne!(save(b"abc").context("save second setup")?, path);
        let zone = path.with_file_name(format!("{name}:Zone.Identifier"));
        assert_eq!(
            fs::read(&zone).with_context(|| format!("read final {zone:?}"))?,
            b"[ZoneTransfer]\r\nZoneId=3\r\n"
        );
        for entry in fs::read_dir(path.parent().unwrap())? {
            let file = entry?.path();
            assert!(file == path || file == zone, "unexpected file: {file:?}");
        }
        Ok(())
    }

    #[test]
    fn verify_existing_zone_without_overwriting_conflicts() -> Result<()> {
        let file = NamedTempFile::new()?;
        let zone = TempPath::try_from_path(zone_path(file.path()))?;
        fs::write(&zone, INTERNET_ZONE)?;
        ensure_internet_zone(&zone)?;
        let other = b"[ZoneTransfer]\r\nZoneId=1\r\n";
        fs::write(&zone, other)?;
        assert!(ensure_internet_zone(&zone).is_err());
        assert_eq!(fs::read(&zone)?, other);
        Ok(())
    }

    #[test]
    fn offline_fixture_cannot_download_setup() {
        let sample = crate::updates::simulated();
        assert!(download_installer(&sample, |_| panic!("started a download")).is_err());
    }
}
