#[cfg(target_os = "linux")]
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::hid::Device;
use crate::i18n::tr;
use crate::mouse::{Mouse, models::version};

pub const HUB: &str = "https://hub.atkgear.com/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub usb: u32,
    pub tag: &'static str,
    pub installed: Option<String>,
    pub receiver: bool,
    pub coupled: bool,
    standalone: bool,
}

impl Target {
    pub fn from_mouse(m: &Mouse) -> Vec<Self> {
        let model = m.settings.model;
        let coupled = matches!(model.id, [1, _] | [2, 134 | 135]);
        let mut targets = vec![Self {
            usb: model.usb,
            tag: model.firmware_tag,
            installed: Some(m.firmware.clone()),
            receiver: false,
            standalone: false,
            coupled,
        }];
        if m.device.wireless {
            targets.push(Self {
                usb: m.device.usb,
                tag: "dongle",
                installed: m.receiver_firmware.clone(),
                receiver: true,
                standalone: false,
                coupled: coupled
                    || matches!(
                        m.device.usb,
                        0x373b_11d8 | 0x373b_11d9 | 0x373b_11fd | 0x373b_11fe | 0x373b_1278
                            ..=0x373b_127a | 0x373b_12cc | 0x373b_1303
                    ),
            });
        }
        targets
    }

    // A receiver connected alongside a cable need not belong to that mouse.
    pub fn standalone_receiver(mouse: Option<&Mouse>) -> Option<Self> {
        if mouse.is_some_and(|m| m.device.wireless) {
            return None;
        }
        let devices = Device::detect().ok()?;
        let mut receivers = devices.iter().filter(|d| d.wireless);
        let device = receivers.next()?;
        if receivers.next().is_some() {
            return None;
        }
        let installed = crate::mouse::receiver_version(&mut device.open().ok()?)?;
        Some(Self {
            usb: device.usb,
            tag: "dongle",
            installed: Some(installed),
            receiver: true,
            coupled: false,
            standalone: true,
        })
    }

    #[cfg(test)]
    pub(crate) fn simulated_receiver() -> Self {
        Self {
            usb: 0x373b_111b,
            tag: "dongle",
            installed: Some("2.00".to_owned()),
            receiver: true,
            coupled: false,
            standalone: true,
        }
    }

    fn endpoint(&self) -> String {
        let vid = self.usb >> 16;
        let pid = self.usb & 0xffff;
        format!(
            "https://api-hub-cloud.atk.pro/firmware/{vid}/{pid}/{}/list",
            self.tag
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Current,
    Newer,
    Ahead,
    Unknown,
}

#[derive(Debug)]
pub struct Report {
    pub version: String,
    pub comparison: Comparison,
    pub notes: String,
    #[cfg(target_os = "linux")]
    pub install: Option<Upgrade>,
}

#[derive(Deserialize)]
struct Catalogue {
    #[serde(rename = "statusCode")]
    status: u16,
    data: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    version: String,
    file: String,
    content: Option<String>,
    content_en: Option<String>,
}

fn parse(target: &Target, bytes: &[u8]) -> Result<Report> {
    let catalogue: Catalogue = serde_json::from_slice(bytes)?;
    ensure!(catalogue.status == 200, "ATK: {}", catalogue.status);
    let (latest, entry) = catalogue
        .data
        .into_iter()
        .filter_map(|entry| {
            let number = version(&entry.version)?;
            entry
                .file
                .starts_with("https://bpcdn.atkgear.com/")
                .then_some((number, entry))
        })
        .max_by_key(|(number, _)| *number)
        .context(tr("Aucune version publique pour ce matériel."))?;
    let comparison = match target.installed.as_deref().and_then(version) {
        None => Comparison::Unknown,
        Some(local) if local == latest => Comparison::Current,
        Some(local) if local > latest => Comparison::Ahead,
        _ => Comparison::Newer,
    };
    let notes = entry
        .content_en
        .filter(|s| !s.trim().is_empty())
        .or(entry.content)
        .unwrap_or_default();
    Ok(Report {
        version: entry.version,
        comparison,
        notes: notes.trim().chars().take(4000).collect(),
        #[cfg(target_os = "linux")]
        install: None,
    })
}

pub fn check(targets: &[Target]) -> Vec<Result<Report>> {
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(10)))
        .user_agent(concat!("Glisse/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    targets
        .iter()
        .map(|target| {
            let bytes = agent
                .get(target.endpoint())
                .call()?
                .body_mut()
                .with_config()
                .limit(512 * 1024)
                .read_to_vec()?;
            let report = parse(target, &bytes)?;
            #[cfg(target_os = "linux")]
            if report.comparison == Comparison::Newer
                && !target.coupled
                && !target.standalone
                && (target.receiver || targets.len() == 1)
            {
                let install = lvfs_upgrade(target, &report.version);
                return Ok(Report { install, ..report });
            }
            Ok(report)
        })
        .collect()
}

// ATK's public feed has no signature. Never pass its binary or URL to a flasher.
#[cfg(target_os = "linux")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upgrade {
    target: Target,
    id: String,
    pub version: String,
}

#[cfg(target_os = "linux")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FwDevice {
    device_id: String,
    version: Option<String>,
    #[serde(default)]
    instance_ids: Vec<String>,
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    releases: Vec<FwRelease>,
}

#[cfg(target_os = "linux")]
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FwRelease {
    remote_id: Option<String>,
    version: String,
    #[serde(default)]
    flags: Vec<String>,
}

#[cfg(target_os = "linux")]
fn trusted_upgrade(target: &Target, latest: &str, bytes: &[u8]) -> Option<Upgrade> {
    #[derive(Deserialize)]
    struct List {
        #[serde(rename = "Devices")]
        devices: Vec<FwDevice>,
    }
    let list: List = serde_json::from_slice(bytes).ok()?;
    let usb = format!(
        "USB\\VID_{:04X}&PID_{:04X}",
        target.usb >> 16,
        target.usb & 0xffff
    );
    let mut matched = list
        .devices
        .into_iter()
        .filter(|d| d.instance_ids.contains(&usb));
    let d = matched.next()?;
    if matched.next().is_some()
        || target.coupled
        || target.standalone
        || target.installed.as_deref()? != d.version.as_deref()?
        || version(latest)? <= version(target.installed.as_deref()?)?
        || d.device_id.len() != 40
        || !d.device_id.bytes().all(|b| b.is_ascii_hexdigit())
        || !["updatable", "signed-payload"]
            .iter()
            .all(|flag| d.flags.iter().any(|f| f == flag))
    {
        return None;
    }
    let mut releases = d.releases.iter().filter(|r| r.version == latest);
    let r = releases.next()?;
    if releases.next().is_some()
        || r.remote_id.as_deref() != Some("lvfs")
        || !r.flags.iter().any(|f| f == "trusted-metadata")
    {
        return None;
    }
    Some(Upgrade {
        target: target.clone(),
        id: d.device_id,
        version: latest.to_string(),
    })
}

#[cfg(target_os = "linux")]
fn fwupd() -> Command {
    let mut cmd = Command::new("/usr/bin/fwupdmgr");
    cmd.env_remove("LD_LIBRARY_PATH")
        .env_remove("GIO_MODULE_DIR")
        .args([
            "--json",
            "--no-remote-check",
            "--no-unreported-check",
            "--no-reboot-check",
        ]);
    cmd
}

#[cfg(target_os = "linux")]
fn lvfs_upgrade(target: &Target, latest: &str) -> Option<Upgrade> {
    let out = fwupd()
        .args(["get-updates", "--no-authenticate"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    trusted_upgrade(target, latest, &out.stdout)
}

#[cfg(target_os = "linux")]
impl Upgrade {
    pub fn install(&self, mouse: &Mouse) -> Result<()> {
        let changed = tr("Connexion modifiée. Actualisez la souris.");
        let current = Mouse::load()?;
        ensure!(
            current.device == mouse.device
                && current.firmware == mouse.firmware
                && current.receiver_firmware == mouse.receiver_firmware
                && current.settings == mouse.settings
                && current.profile == mouse.profile
                && current.device.usb == self.target.usb
                && current.device.wireless == self.target.receiver
                && Device::detect()?.len() == 1
                && Target::from_mouse(&current).contains(&self.target),
            changed
        );
        ensure!(
            current.battery.is_none_or(|b| b >= 50),
            tr("Rechargez la souris à 50 % avant la mise à jour.")
        );
        ensure!(
            lvfs_upgrade(&self.target, &self.version).as_ref() == Some(self),
            tr("Mise à jour signée indisponible.")
        );
        let result = fwupd()
            .args([
                "--filter-release=trusted-metadata",
                "install",
                &self.id,
                &self.version,
            ])
            .output()?;
        ensure!(
            result.status.success(),
            tr("Installation interrompue par fwupd. Vérifiez la connexion et les autorisations.")
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_trip_public_targets_without_serial_numbers() {
        let t = Target::from_mouse(&Mouse::simulated());
        assert_eq!(
            t[0].endpoint(),
            "https://api-hub-cloud.atk.pro/firmware/14139/4375/a9/list"
        );
        assert_eq!(
            t[1].endpoint(),
            "https://api-hub-cloud.atk.pro/firmware/14139/4379/dongle/list"
        );
        let data = br#"{"statusCode":200,"data":[
            {"version":"2.10","content":"original","content_en":"notes","file":"https://bpcdn.atkgear.com/a.bin"},
            {"version":"2.9","file":"https://bpcdn.atkgear.com/b.bin"},
            {"version":"9.00","file":"https://untrusted.invalid/c"}
        ]}"#;
        let r = parse(&t[0], data).unwrap();
        assert_eq!(r.comparison, Comparison::Newer);
        assert_eq!(r.version, "2.10");
        assert_eq!(r.notes, "notes");
        #[cfg(target_os = "linux")]
        assert!(r.install.is_none());
        let mut mouse = t[0].clone();
        for (installed, comparison) in [
            (Some("2.10"), Comparison::Current),
            (Some("2.11"), Comparison::Ahead),
            (Some("ff.ff"), Comparison::Unknown),
            (None, Comparison::Unknown),
        ] {
            mouse.installed = installed.map(str::to_owned);
            assert_eq!(parse(&mouse, data).unwrap().comparison, comparison);
        }
        assert!(parse(&t[0], br#"{"statusCode":200,"data":[]}"#).is_err());
        assert_eq!(version("3.00-beta"), None);
        assert_eq!(version("3.00.1"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_single_matching_signed_lvfs_release_can_be_offered() {
        let target = Target::from_mouse(&Mouse::simulated()).remove(1);
        let device = serde_json::json!({"DeviceId":"a".repeat(40),"InstanceIds":["USB\\VID_373B&PID_111B"],"Version":"2.00","Flags":["updatable","signed-payload"],"Releases":[{"Version":"2.02","RemoteId":"lvfs","Flags":["trusted-metadata"]}]});
        let accepts = |devices| {
            trusted_upgrade(
                &target,
                "2.02",
                &serde_json::to_vec(&serde_json::json!({"Devices":devices})).unwrap(),
            )
            .is_some()
        };
        assert!(accepts(vec![device.clone()]));
        let data = serde_json::to_vec(&serde_json::json!({"Devices":[device]})).unwrap();
        let coupled = Target {
            coupled: true,
            ..target.clone()
        };
        assert!(trusted_upgrade(&coupled, "2.02", &data).is_none());
        assert!(trusted_upgrade(&Target::simulated_receiver(), "2.02", &data).is_none());
        assert!(!accepts(vec![device.clone(), device.clone()]));
        for path in [
            "/DeviceId",
            "/Version",
            "/Flags/1",
            "/InstanceIds/0",
            "/Releases/0/Flags/0",
            "/Releases/0/RemoteId",
            "/Releases/0/Version",
        ] {
            let mut d = device.clone();
            *d.pointer_mut(path).unwrap() = "invalid".into();
            assert!(!accepts(vec![d]), "{path}");
        }
    }

    #[test]
    #[ignore = "Requires one ATK receiver, reads its installed firmware without starting pairing"]
    fn connected_receiver() {
        let target = Target::standalone_receiver(None).unwrap();
        println!(
            "USB {:04X}:{:04X} · {}",
            target.usb >> 16,
            target.usb & 0xffff,
            target.installed.as_deref().unwrap()
        );
        assert!(target.receiver && target.standalone);
    }

    #[test]
    #[ignore = "Read-only requests to ATK's public firmware catalogue"]
    fn public_catalogue() {
        for report in check(&Target::from_mouse(&Mouse::simulated())) {
            let report = report.unwrap();
            println!("ATK {} {:?}", report.version, report.comparison);
        }
    }
}
