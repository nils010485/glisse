use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};

use super::{Buffer, Device, Frame, Reports, collection};
use crate::i18n::tr;

pub(super) type Identity = PathBuf;

fn configuration_port(entry: &Path) -> Option<Device> {
    let sys_device = fs::canonicalize(entry.join("device")).ok()?;
    let event = fs::read_to_string(sys_device.join("uevent")).ok()?;
    let id = event.lines().find_map(|s| s.strip_prefix("HID_ID="))?;
    let (usb, wireless) = collection::hidraw_usb(id)?;
    let descriptor = fs::read(sys_device.join("report_descriptor")).ok()?;
    collection::hidraw_descriptor(&descriptor).then(|| Device {
        path: Path::new("/dev").join(entry.file_name().unwrap()),
        wireless,
        usb,
        identity: sys_device,
    })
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
    Ok(fs::read_dir("/sys/class/hidraw")
        .context(tr("Interfaces HID Linux indisponibles"))?
        .flatten()
        .filter_map(|entry| configuration_port(&entry.path()))
        .collect())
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
    device.verify(configuration_port(&entry).as_ref())?;
    file.try_lock()
        .context(tr("Souris déjà utilisée par une autre instance"))?;
    Ok(file)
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
fn only_appimage_needs_manual_rule_installation() {
    assert!(usb_access_hint(true).contains("/etc/udev/rules.d/"));
    assert!(!usb_access_hint(false).contains("/etc/udev/rules.d/"));
}
