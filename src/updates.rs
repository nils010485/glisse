#[cfg(unix)]
mod linux;
#[cfg(any(windows, test))]
mod windows;

use std::io::{Read, Write};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use ureq::http::{Response, StatusCode};

use crate::i18n::tr;
#[cfg(unix)]
pub use linux::{Kind, install as update};
#[cfg(windows)]
pub use windows::download_installer as update;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_SIZE: u64 = 256 * 1024 * 1024;
const INVALID: &str = "Publication GitHub de Glisse non valide.";
const UNSAFE_PATH: &str = "Le fichier ou le dossier de mise à jour n’est pas sûr.";
const MISMATCH: &str = "La taille ou l’empreinte SHA-256 du fichier ne correspond pas.";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub size: u64,
    #[cfg(unix)]
    pub kind: Kind,
    asset: Option<Asset>,
    #[cfg(unix)]
    target: Option<Box<linux::Target>>,
}

#[cfg(test)]
pub fn simulated() -> Release {
    let current = Version::parse(VERSION).unwrap();
    Release {
        version: Version::new(current.major, current.minor, current.patch + 1).to_string(),
        notes: "Improved profile switching.\nFixed battery notifications.".into(),
        url: "https://github.com/".into(),
        size: 32 * 1024 * 1024,
        #[cfg(unix)]
        kind: Kind::Portable,
        asset: None,
        #[cfg(unix)]
        target: None,
    }
}

#[derive(Clone, Debug)]
struct Asset {
    id: u64,
    name: String,
    size: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    id: u64,
    url: String,
    html_url: String,
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    id: u64,
    url: String,
    name: String,
    state: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

fn repository_id() -> Option<u64> {
    let value = option_env!("GLISSE_REPOSITORY_ID")?;
    let id = value.parse::<u64>().ok()?;
    let supported = cfg!(all(
        any(target_os = "linux", windows),
        target_arch = "x86_64"
    ));
    (supported && id != 0 && value == id.to_string()).then_some(id)
}

pub fn configured() -> bool {
    repository_id().is_some()
}

fn repository() -> Result<u64> {
    repository_id().context(tr(
        "Les mises à jour ne sont pas configurées pour cette version.",
    ))
}

fn get(url: &str, accept: &str, seconds: u64) -> Result<Response<ureq::Body>, ureq::Error> {
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .proxy(None)
        .user_agent(concat!("Glisse/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .new_agent();
    agent.get(url).header("Accept", accept).call()
}

fn metadata(repo: u64, selector: &str) -> Result<Option<GithubRelease>> {
    let url = format!("https://api.github.com/repositories/{repo}/releases/{selector}");
    let response = match get(&url, "application/vnd.github+json", 15) {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        result => result?,
    };
    ensure!(response.status() == StatusCode::OK, tr(INVALID));
    let bytes = response
        .into_body()
        .into_with_config()
        .limit(1024 * 1024)
        .read_to_vec()?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .context(tr(INVALID))
}

fn valid_slug(slug: &str) -> bool {
    let Some((owner, name)) = slug.split_once('/') else {
        return false;
    };
    (1..=39).contains(&owner.len())
        && !owner.starts_with('-')
        && !owner.ends_with('-')
        && owner
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        && (1..=100).contains(&name.len())
        && !matches!(name, "." | "..")
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

impl GithubRelease {
    fn newer(&self, current: &Version) -> Option<String> {
        let version = Version::parse(self.tag_name.strip_prefix('v')?).ok()?;
        (!self.draft
            && !self.prerelease
            && version.pre.is_empty()
            && version.build.is_empty()
            && version > *current)
            .then(|| version.to_string())
    }

    fn asset(&self, version: &str, name: String) -> Result<Asset> {
        let tag = format!("v{version}");
        let slug = self
            .html_url
            .strip_prefix("https://github.com/")
            .and_then(|path| path.strip_suffix(&format!("/releases/tag/{tag}")))
            .filter(|slug| valid_slug(slug))
            .context(tr(INVALID))?;
        let api = format!("https://api.github.com/repos/{slug}/releases");
        ensure!(
            self.id != 0
                && !self.draft
                && !self.prerelease
                && self.tag_name == tag
                && self.url == format!("{api}/{}", self.id),
            tr(INVALID)
        );
        let mut matches = self.assets.iter().filter(|a| a.name == name);
        let asset = matches.next().context(tr(
            "Le fichier de mise à jour pour cette installation est introuvable.",
        ))?;
        ensure!(
            matches.next().is_none()
                && asset.id != 0
                && asset.url == format!("{api}/assets/{}", asset.id)
                && asset.state == "uploaded"
                && (1..=MAX_SIZE).contains(&asset.size)
                && asset.browser_download_url
                    == format!("https://github.com/{slug}/releases/download/{tag}/{name}"),
            tr(INVALID)
        );
        let digest = asset
            .digest
            .as_deref()
            .and_then(|s| s.strip_prefix("sha256:"))
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .context(tr(
                "L’empreinte SHA-256 de GitHub est absente ou non valide.",
            ))?;
        Ok(Asset {
            id: asset.id,
            name,
            size: asset.size,
            sha256: digest.to_ascii_lowercase(),
        })
    }
}

pub fn check() -> Result<Option<Release>> {
    // GitHub returns 404 until the first stable release is published.
    let Some(latest) = metadata(repository()?, "latest")? else {
        return Ok(None);
    };
    let Some(version) = latest.newer(&Version::parse(VERSION)?) else {
        return Ok(None);
    };
    #[cfg(unix)]
    let (kind, target) = linux::installation();
    #[cfg(unix)]
    let name = kind.filename(&version);
    #[cfg(windows)]
    let name = windows::filename(&version);
    let asset = latest.asset(&version, name)?;
    let notes = latest
        .body
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .take(4000)
        .collect();
    Ok(Some(Release {
        version,
        notes,
        url: latest.html_url,
        size: asset.size,
        #[cfg(unix)]
        kind,
        asset: Some(asset),
        #[cfg(unix)]
        target: target.map(Box::new),
    }))
}

// Only the numeric asset endpoint may delegate a download, once, to GitHub's CDN.
fn release_cdn(url: &str, repo: u64) -> bool {
    let prefix = format!(
        "https://release-assets.githubusercontent.com/github-production-release-asset/{repo}/"
    );
    let Some((key, query)) = url.strip_prefix(&prefix).and_then(|s| s.split_once('?')) else {
        return false;
    };
    !key.is_empty()
        && key.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
        && !query.contains('#')
        && query
            .split('&')
            .any(|p| p.starts_with("sig=") && p.len() > 4)
}

fn download(repo: u64, asset: &Asset) -> Result<ureq::Body> {
    let url = format!(
        "https://api.github.com/repositories/{repo}/releases/assets/{}",
        asset.id
    );
    let mut response = get(&url, "application/octet-stream", 300)?;
    if response.status() == StatusCode::FOUND {
        let url = response
            .headers()
            .get("Location")
            .and_then(|h| h.to_str().ok())
            .filter(|url| release_cdn(url, repo))
            .context(tr(INVALID))?;
        response = get(url, "application/octet-stream", 300)?;
    }
    ensure!(response.status() == StatusCode::OK, tr(INVALID));
    let body = response.into_body();
    ensure!(
        body.content_length().is_none_or(|n| n == asset.size),
        tr(MISMATCH)
    );
    Ok(body)
}

fn copy_verified(
    asset: &Asset,
    input: impl Read,
    mut output: impl Write,
    progress: impl Fn(u8),
) -> Result<()> {
    let mut input = input.take(asset.size + 1);
    let mut hash = Sha256::new();
    let mut total = 0;
    let mut last = 0;
    let mut buf = [0; 32 * 1024];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        ensure!(total <= asset.size, tr(MISMATCH));
        hash.update(&buf[..n]);
        output.write_all(&buf[..n])?;
        let percent = (total * 99 / asset.size) as u8;
        if percent != last {
            progress(percent);
            last = percent;
        }
    }
    ensure!(
        total == asset.size && format!("{:x}", hash.finalize()) == asset.sha256,
        tr(MISMATCH)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER_FILE: &str = "glisse-2.0.0-x86_64-linux";

    pub(super) fn mock() -> GithubRelease {
        serde_json::from_value(serde_json::json!({
            "id": 71, "url": "https://api.github.com/repos/example/project/releases/71",
            "html_url": "https://github.com/example/project/releases/tag/v2.0.0",
            "tag_name": "v2.0.0", "draft": false, "prerelease": false,
            "assets": [{
                "id": 94, "state": "uploaded", "name": USER_FILE,
                "url": "https://api.github.com/repos/example/project/releases/assets/94",
                "browser_download_url": format!("https://github.com/example/project/releases/download/v2.0.0/{USER_FILE}"),
                "size": 3, "digest": "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            }]
        })).unwrap()
    }

    #[test]
    fn offline_fixture_is_newer_but_cannot_install() {
        let sample = simulated();
        assert!(Version::parse(&sample.version).unwrap() > Version::parse(VERSION).unwrap());
        assert!(!sample.notes.is_empty());
        assert!(update(&sample, |_| panic!("started a download")).is_err());
    }

    #[test]
    fn only_newer_stable_tags() {
        let current = Version::new(1, 0, 0);
        let mut r = mock();
        assert_eq!(r.newer(&current).as_deref(), Some("2.0.0"));
        r.draft = true;
        assert!(r.newer(&current).is_none());
        r.draft = false;
        r.prerelease = true;
        assert!(r.newer(&current).is_none());
        r.prerelease = false;
        for tag in [
            "v1.0.0",
            "v0.9.9",
            "2.0.0",
            "v2.0",
            "v02.0.0",
            "v2.0.0-rc.1",
            "v2.0.0+build",
            "v2.0.0/",
        ] {
            r.tag_name = tag.into();
            assert!(r.newer(&current).is_none(), "{tag}");
        }
    }

    #[test]
    fn exact_release_and_asset_origins() {
        for url in [
            "http://github.com/example/project/releases/tag/v2.0.0",
            "https://github.com.evil.test/example/project/releases/tag/v2.0.0",
            "https://github.com/example/project/releases/tag/v2.0.0?x",
            "https://github.com/example/project/releases/tag/v2.0.1",
            "https://github.com/other/project/releases/tag/v2.0.0",
            "https://github.com/example/../project/releases/tag/v2.0.0",
        ] {
            let mut r = mock();
            r.html_url = url.into();
            assert!(r.asset("2.0.0", USER_FILE.into()).is_err(), "{url}");
        }
        let mut r = mock();
        r.assets[0].url = "https://api.github.com/repos/other/project/releases/assets/94".into();
        assert!(r.asset("2.0.0", USER_FILE.into()).is_err());
        let mut r = mock();
        r.assets[0].browser_download_url.push_str("/other");
        assert!(r.asset("2.0.0", USER_FILE.into()).is_err());
        let url = "https://release-assets.githubusercontent.com/github-production-release-asset/42/ab-cd?sig=test";
        assert!(release_cdn(url, 42));
        assert!(!release_cdn(url, 43));
        assert!(!release_cdn(&url.replace("https:", "http:"), 42));
        assert!(!release_cdn(&url.replace(".com/", ".com.evil.test/"), 42));
        assert!(!release_cdn(&url.replace("ab-cd", "../abcd"), 42));
        assert!(!release_cdn(&url.replace("sig=", "other="), 42));
    }

    #[test]
    fn require_one_matching_asset_with_size_and_github_digest() {
        let mut r = mock();
        assert!(r.asset("2.0.0", windows::filename("2.0.0")).is_err());
        for digest in [
            None,
            Some("sha256:abcd".into()),
            Some(format!("sha256:{}", "g".repeat(64))),
            Some(format!("md5:{}", "a".repeat(64))),
        ] {
            r.assets[0].digest = digest;
            assert!(r.asset("2.0.0", USER_FILE.into()).is_err());
        }
        for size in [0, MAX_SIZE + 1] {
            let mut r = mock();
            r.assets[0].size = size;
            assert!(r.asset("2.0.0", USER_FILE.into()).is_err());
        }
        let mut r = mock();
        r.assets.extend(mock().assets);
        assert!(r.asset("2.0.0", USER_FILE.into()).is_err());
    }
}
