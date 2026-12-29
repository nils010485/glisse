use std::env;
use std::fs::{self, File, Metadata, Permissions};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, ensure};
use nix::libc;
use tempfile::NamedTempFile;

use super::{
    Asset, INVALID, Release, UNSAFE_PATH, VERSION, copy_verified, download, metadata, repository,
};
use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    AppImage,
    User,
    Deb,
    Rpm,
    Portable,
}

impl Kind {
    pub(super) fn filename(self, version: &str) -> String {
        match self {
            Self::AppImage | Self::Portable => format!("Glisse-{version}-x86_64.AppImage"),
            Self::User => format!("glisse-{version}-x86_64-linux"),
            Self::Deb => format!("glisse_{version}-1_amd64.deb"),
            Self::Rpm => format!("glisse-{version}-1.x86_64.rpm"),
        }
    }
}

fn package_kind(os_release: &str) -> Kind {
    for key in ["ID=", "ID_LIKE="] {
        let Some(value) = os_release.lines().find_map(|line| line.strip_prefix(key)) else {
            continue;
        };
        for id in value.trim_matches(['\'', '"']).split_whitespace() {
            match id {
                "debian" | "ubuntu" | "linuxmint" | "pop" => return Kind::Deb,
                "fedora"
                | "rhel"
                | "centos"
                | "rocky"
                | "almalinux"
                | "suse"
                | "opensuse"
                | "opensuse-leap"
                | "opensuse-tumbleweed" => return Kind::Rpm,
                _ => (),
            }
        }
    }
    Kind::Portable
}

pub(super) fn installation() -> (Kind, Option<Target>) {
    let Ok(exe) = env::current_exe() else {
        return (Kind::Portable, None);
    };
    if exe == Path::new("/usr/bin/glisse") {
        let os = fs::read_to_string("/etc/os-release").unwrap_or_default();
        return (package_kind(&os), None);
    }
    if let Some(home) = env::var_os("HOME")
        && exe == Path::new(&home).join(".local/bin/glisse")
        && let Ok(target) = Target::inspect(exe.clone())
        && let Ok(running) = fs::metadata("/proc/self/exe")
        && same_file(&target.original, &running)
    {
        return (Kind::User, Some(target));
    }
    if let (Some(image), Some(dir)) = (env::var_os("APPIMAGE"), env::var_os("APPDIR"))
        && exe == Path::new(&dir).join("usr/bin/glisse")
        && let Ok(target) = Target::inspect(image.into())
    {
        return (Kind::AppImage, Some(target));
    }
    (Kind::Portable, None)
}

// Check each ancestor before descending or creating anything. A sticky directory
// such as /tmp may contain a private directory, but is never a staging directory.
fn trusted_directory(path: &Path, create: bool) -> Result<u32> {
    let uid = fs::metadata("/proc/self")?.uid();
    ensure!(path.is_absolute(), tr(UNSAFE_PATH));
    let mut dir = PathBuf::new();
    for part in path.components() {
        ensure!(part != Component::ParentDir, tr(UNSAFE_PATH));
        dir.push(part);
        let meta = match fs::symlink_metadata(&dir) {
            Err(e) if create && e.kind() == io::ErrorKind::NotFound => {
                fs::DirBuilder::new().mode(0o700).create(&dir)?;
                fs::symlink_metadata(&dir)?
            }
            result => result?,
        };
        ensure!(
            meta.is_dir()
                && (meta.uid() == uid || meta.uid() == 0)
                && (meta.mode() & 0o022 == 0 || meta.mode() & 0o1000 != 0),
            tr(UNSAFE_PATH)
        );
        if dir == path {
            ensure!(
                meta.uid() == uid && meta.mode() & 0o222 == 0o200,
                tr(UNSAFE_PATH)
            );
        }
    }
    Ok(uid)
}

fn same_file(a: &Metadata, b: &Metadata) -> bool {
    a.is_file() && b.is_file() && a.dev() == b.dev() && a.ino() == b.ino()
}

#[derive(Clone, Debug)]
pub(super) struct Target {
    path: PathBuf,
    original: Metadata,
}

impl Target {
    fn inspect(path: PathBuf) -> Result<Self> {
        let uid = trusted_directory(path.parent().context(tr(UNSAFE_PATH))?, false)?;
        let original = fs::symlink_metadata(&path)?;
        ensure!(
            original.is_file()
                && original.uid() == uid
                && original.nlink() == 1
                && original.mode() & 0o100 != 0
                && original.mode() & 0o7022 == 0,
            tr(UNSAFE_PATH)
        );
        Ok(Self { path, original })
    }

    fn unchanged(&self, meta: &Metadata) -> Result<()> {
        ensure!(
            same_file(&self.original, meta)
                && meta.nlink() == 1
                && self.original.uid() == meta.uid()
                && self.original.mode() == meta.mode()
                && self.original.len() == meta.len()
                && self.original.ctime() == meta.ctime()
                && self.original.ctime_nsec() == meta.ctime_nsec(),
            tr(UNSAFE_PATH)
        );
        Ok(())
    }

    fn checked_parent(&self) -> Result<&Path> {
        let parent = self.path.parent().context(tr(UNSAFE_PATH))?;
        trusted_directory(parent, false)?;
        self.unchanged(&fs::symlink_metadata(&self.path)?)?;
        Ok(parent)
    }

    fn lock(&self) -> Result<File> {
        self.checked_parent()?;
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&self.path)?;
        file.try_lock()?;
        self.unchanged(&file.metadata()?)?;
        Ok(file)
    }

    fn replace(&self, staged: NamedTempFile) -> Result<()> {
        let dir = File::open(self.checked_parent()?)?;
        // link(2) never clobbers a previous backup (including a dangling symlink).
        let mut backup = self.path.as_os_str().to_owned();
        backup.push(".bak");
        let _ = fs::hard_link(&self.path, backup);
        ensure!(
            same_file(&self.original, &fs::symlink_metadata(&self.path)?),
            tr(UNSAFE_PATH)
        );
        staged.persist(&self.path)?;
        dir.sync_all()?;
        Ok(())
    }
}

fn cache_directory() -> Result<tempfile::TempDir> {
    let root = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| Path::new(&p).join(".cache")))
        .context(tr(UNSAFE_PATH))?
        .join("glisse");
    trusted_directory(&root, true)?;
    Ok(tempfile::Builder::new()
        .prefix("update-")
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in(root)?)
}

fn stage(
    dir: &Path,
    asset: &Asset,
    input: impl Read,
    mode: u32,
    progress: &impl Fn(u8),
) -> Result<NamedTempFile> {
    let mut staged = NamedTempFile::new_in(dir)?;
    copy_verified(asset, input, &mut staged, progress)?;
    let file = staged.as_file();
    let meta = file.metadata()?;
    ensure!(
        meta.nlink() == 1
            && meta.len() == asset.size
            && same_file(&meta, &fs::symlink_metadata(staged.path())?),
        tr(UNSAFE_PATH)
    );
    file.set_permissions(Permissions::from_mode(mode))?;
    file.sync_all()?;
    Ok(staged)
}

pub fn install(release: &Release, progress: impl Fn(u8)) -> Result<PathBuf> {
    let asset = release.asset.as_ref().context(tr(INVALID))?;
    let repo = repository()?;
    ensure!(
        release.size == asset.size
            && release.kind.filename(&release.version) == asset.name
            && release.target.is_some() == matches!(release.kind, Kind::AppImage | Kind::User),
        tr(INVALID)
    );
    progress(0);
    let path = if let Some(target) = &release.target {
        let original = target.lock()?;
        if release.kind == Kind::AppImage {
            // APPIMAGE is only a hint: the running executable lives inside the mount.
            // Authenticate the *old* image too before trusting this replacement path.
            let current = metadata(repo, &format!("tags/v{VERSION}"))?
                .context(tr(INVALID))?
                .asset(VERSION, Kind::AppImage.filename(VERSION))?;
            copy_verified(&current, &original, io::sink(), |_| {})?;
        }
        let body = download(repo, asset)?;
        let staged = stage(
            target.checked_parent()?,
            asset,
            body.into_reader(),
            target.original.mode() & 0o755,
            &progress,
        )?;
        target.replace(staged)?;
        target.path.clone()
    } else {
        let dir = cache_directory()?;
        let mode = if release.kind == Kind::Portable {
            0o700
        } else {
            0o600
        };
        let staged = stage(
            dir.path(),
            asset,
            download(repo, asset)?.into_reader(),
            mode,
            &progress,
        )?;
        staged.persist_noclobber(dir.path().join(&asset.name))?;
        dir.keep().join(&asset.name)
    };
    progress(100);
    Ok(path)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::updates::tests::mock;

    #[test]
    fn os_release_uses_exact_ids() {
        assert_eq!(package_kind("ID=foo\nID_LIKE=\"ubuntu debian\""), Kind::Deb);
        assert_eq!(package_kind("ID='fedora'"), Kind::Rpm);
        assert_eq!(package_kind("NAME=Fedora\nID=notdebian"), Kind::Portable);
    }

    fn fixture() -> Result<(tempfile::TempDir, Target, Asset)> {
        let dir = tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir()?;
        let path = dir.path().join("glisse");
        fs::write(&path, "old")?;
        fs::set_permissions(&path, Permissions::from_mode(0o700))?;
        Ok((
            dir,
            Target::inspect(path)?,
            mock().asset("2.0.0", Kind::User.filename("2.0.0"))?,
        ))
    }

    #[test]
    fn verify_before_atomic_replacement_and_keep_original() -> Result<()> {
        let (dir, target, asset) = fixture()?;
        let original = target.lock()?;
        for bytes in ["ab", "abcd", "bad"] {
            assert!(stage(dir.path(), &asset, bytes.as_bytes(), 0o700, &|_| {}).is_err());
            assert_eq!(fs::read(&target.path)?, b"old");
            assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        }
        let staged = stage(dir.path(), &asset, &b"abc"[..], 0o700, &|p| {
            assert_eq!(p, 99)
        })?;
        assert_eq!(fs::read(&target.path)?, b"old");
        target.replace(staged)?;
        assert_eq!(fs::read(&target.path)?, b"abc");
        assert_eq!(fs::metadata(&target.path)?.mode() & 0o7777, 0o700);
        let backup = dir.path().join("glisse.bak");
        assert_eq!(fs::read(&backup)?, b"old");
        assert!(same_file(&original.metadata()?, &fs::metadata(backup)?));
        assert!(target.lock().is_err());
        Ok(())
    }

    #[test]
    fn refuse_aliases_unsafe_modes_and_unrelated_replacements() -> Result<()> {
        let (dir, target, asset) = fixture()?;
        let alias = dir.path().join("alias");
        symlink(dir.path(), &alias)?;
        assert!(Target::inspect(alias.join("glisse")).is_err());
        let old = dir.path().join("old");
        fs::hard_link(&target.path, &old)?;
        assert!(Target::inspect(target.path.clone()).is_err());
        fs::remove_file(&target.path)?;
        fs::write(&target.path, "unrelated")?;
        fs::set_permissions(&target.path, Permissions::from_mode(0o720))?;
        assert!(Target::inspect(target.path.clone()).is_err());
        fs::set_permissions(&target.path, Permissions::from_mode(0o700))?;
        let staged = stage(dir.path(), &asset, &b"abc"[..], 0o700, &|_| {})?;
        assert!(target.replace(staged).is_err());
        assert_eq!(fs::read(target.path)?, b"unrelated");
        Ok(())
    }

    #[test]
    fn refuse_swapped_target_and_never_clobber_backup_symlink() -> Result<()> {
        let (dir, target, asset) = fixture()?;
        let backup = dir.path().join("glisse.bak");
        let other = dir.path().join("other");
        fs::write(&other, "unrelated")?;
        symlink(&other, &backup)?;
        let staged = || stage(dir.path(), &asset, &b"abc"[..], 0o700, &|_| {});
        target.replace(staged()?)?;
        assert!(backup.is_symlink());
        let target = Target::inspect(target.path)?;
        fs::remove_file(&target.path)?;
        symlink(&other, &target.path)?;
        assert!(Target::inspect(target.path.clone()).is_err());
        assert!(target.replace(staged()?).is_err());
        assert!(target.path.is_symlink());
        assert_eq!(fs::read(other)?, b"unrelated");
        Ok(())
    }
}
