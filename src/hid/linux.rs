use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};

use super::{Buffer, Device, Frame, Reports, collection};
use crate::i18n::tr;
use crate::mouse::holtek::Transport;
use crate::mouse::models::{X1, X1_RECEIVER};
use crate::tf;

pub(super) type Identity = PathBuf;

fn configuration_port(entry: &Path) -> Result<Option<Device>> {
    let sys_device = fs::canonicalize(entry.join("device"))?;
    let event = fs::read_to_string(sys_device.join("uevent"))?;
    let Some((vid, pid)) = event
        .lines()
        .find_map(|s| s.strip_prefix("HID_ID="))
        .and_then(collection::usb_ids)
    else {
        return Ok(None);
    };
    let id = format!("{vid:04x}:{pid:04x}");
    let usb = (u32::from(vid) << 16) | u32::from(pid);
    let holtek = usb == X1.usb || usb == X1_RECEIVER;
    let wireless = if holtek {
        usb == X1_RECEIVER
    } else if let Some((_, wireless)) = collection::identify_usb(vid, pid) {
        wireless
    } else {
        if matches!(vid, 0x373b | 0x3554) {
            anyhow::bail!(tf!("Périphérique USB {} non pris en charge.", id));
        }
        return Ok(None);
    };
    let descriptor = fs::read(sys_device.join("report_descriptor"))
        .with_context(|| tf!("Impossible de lire le descripteur USB {}.", id))?;
    let compatible = if holtek {
        descriptor == collection::X1_DESCRIPTOR
            && fs::read_to_string(sys_device.join("../bInterfaceNumber"))?.trim() == "02"
    } else {
        collection::hidraw_descriptor(&descriptor)
    };
    ensure!(
        compatible,
        tf!(
            "USB {} détecté, mais aucune interface de configuration compatible. Essayez l’autre mode de connexion (câble ou récepteur).",
            id
        )
    );
    Ok(Some(Device {
        path: Path::new("/dev").join(entry.file_name().unwrap()),
        wireless,
        usb,
        identity: sys_device,
    }))
}

fn usb_access_hint(app_image: bool) -> &'static str {
    if app_image {
        tr(
            "Accès USB refusé. Installez 70-atk-a9.rules dans /etc/udev/rules.d/, rechargez les règles puis rebranchez la souris ou le récepteur.",
        )
    } else {
        tr(
            "Accès USB refusé. Rebranchez la souris ou le récepteur. Si le problème persiste, vérifiez la règle 70-atk-a9.rules.",
        )
    }
}

pub(super) fn detect() -> Result<Vec<Device>> {
    scan(Path::new("/sys/class/hidraw"))
}

fn scan(root: &Path) -> Result<Vec<Device>> {
    let mut devices = Vec::new();
    let mut issues = Vec::new();
    for entry in fs::read_dir(root).context(tr("Interfaces HID Linux indisponibles"))? {
        match entry
            .map_err(anyhow::Error::from)
            .and_then(|e| configuration_port(&e.path()))
        {
            Ok(Some(device)) => devices.push(device),
            Ok(None) => (),
            Err(e) => issues.push(format!("{e:#}")),
        }
    }
    // A composite USB device also exposes pointer and keyboard interfaces.
    if devices.is_empty() && !issues.is_empty() {
        issues.sort();
        issues.dedup();
        anyhow::bail!(issues.join("\n"));
    }
    Ok(devices)
}

pub(super) fn open(device: &Device) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(nix::libc::O_NONBLOCK)
        .open(&device.path)
        .map_err(|e| match e.kind() {
            ErrorKind::PermissionDenied => {
                anyhow::anyhow!(usb_access_hint(std::env::var_os("APPDIR").is_some()))
            }
            _ => anyhow::Error::new(e).context(tr("Impossible d’ouvrir le périphérique USB")),
        })?;
    let entry = Path::new("/sys/class/hidraw").join(device.path.file_name().unwrap());
    device.verify(configuration_port(&entry)?.as_ref())?;
    file.try_lock()
        .context(tr("Souris déjà utilisée par une autre instance"))?;
    Ok(file)
}

nix::ioctl_readwrite_buf!(set_feature, b'H', 0x06, u8);
nix::ioctl_readwrite_buf!(get_feature, b'H', 0x07, u8);

fn send_feature(file: &File, data: [u8; 8]) -> Result<()> {
    // hidraw requires a leading zero for unnumbered feature reports.
    let mut report = [0; 9];
    report[1..].copy_from_slice(&data);
    // SAFETY: the ioctl takes this slice's length and a live, writable buffer.
    let sent = unsafe { set_feature(file.as_raw_fd(), &mut report) }?;
    ensure!(sent == 9, tr("Envoi USB incomplet"));
    Ok(())
}

impl Transport for File {
    fn request(&mut self, data: [u8; 8]) -> Result<Buffer> {
        send_feature(self, data)?;
        let deadline = Instant::now() + Duration::from_millis(650);
        let mut reply = [0; 64];
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let Some(len) = self.receive(&mut reply, remaining)? else {
                break;
            };
            ensure!(len == reply.len(), tr("Réponse HID incomplète"));
            if reply[0] == data[0] {
                return Ok(reply);
            }
        }
        anyhow::bail!(tr("Pas de réponse. Bougez la souris ou vérifiez le câble."))
    }

    fn feature(&mut self, data: [u8; 8]) -> Result<[u8; 8]> {
        send_feature(self, data)?;
        let mut reply = [0; 9];
        // SAFETY: hidraw receives the size of the writable buffer, including the report ID.
        let len = unsafe { get_feature(self.as_raw_fd(), &mut reply) }?;
        ensure!(len == 9 && reply[0] == 0, tr("Réponse HID incomplète"));
        Ok(reply[1..].try_into()?)
    }
}

impl Reports for File {
    fn send(&mut self, request: &Frame) -> io::Result<usize> {
        self.write(request)
    }

    fn receive(&mut self, buf: &mut Buffer, timeout: Duration) -> Result<Option<usize>> {
        let mut fd = [PollFd::new(self.as_fd(), PollFlags::POLLIN)];
        if poll(&mut fd, PollTimeout::try_from(timeout)?)
            .with_context(|| tr("Erreur lors de l’attente de la réponse USB"))?
            == 0
        {
            return Ok(None);
        }
        ensure!(
            fd[0]
                .revents()
                .is_some_and(|ev| ev.contains(PollFlags::POLLIN)),
            tr("Souris déconnectée")
        );
        self.read(buf)
            .map(Some)
            .with_context(|| tr("Échec de la lecture USB"))
    }
}

#[test]
fn scan_only_selects_x1_configuration_endpoints() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let add = |name: &str, pid: &str, interface: &str, descriptor: &[u8]| -> Result<()> {
        let port = dir.path().join(name);
        let device = port.join("device");
        fs::create_dir_all(&device)?;
        fs::write(port.join("bInterfaceNumber"), interface)?;
        fs::write(
            device.join("uevent"),
            format!("HID_ID=0003:0000373B:0000{pid}\n"),
        )?;
        fs::write(device.join("report_descriptor"), descriptor)?;
        Ok(())
    };
    let x1 = collection::X1_DESCRIPTOR;
    add("hidraw1", "10D8", "00", &[5, 1, 9, 2])?;
    add("hidraw2", "10D8", "01", x1)?;
    add("hidraw3", "1178", "02", &x1[..x1.len() - 1])?;
    assert!(scan(dir.path()).is_err());
    add("hidraw4", "10D8", "02\n", x1)?;
    add("hidraw5", "1178", "02\n", x1)?;
    let devices = scan(dir.path())?;
    assert_eq!(devices.len(), 2);
    for device in devices {
        assert!(device.holtek());
        assert!(device.open().is_err());
        assert_eq!(
            device.path,
            if device.wireless {
                Path::new("/dev/hidraw5")
            } else {
                Path::new("/dev/hidraw4")
            }
        );
    }
    Ok(())
}

#[test]
fn only_appimage_needs_manual_rule_installation() {
    assert!(usb_access_hint(true).contains("/etc/udev/rules.d/"));
    assert!(!usb_access_hint(false).contains("/etc/udev/rules.d/"));
}
