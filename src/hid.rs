use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};

use crate::i18n::tr;
use crate::mouse::{Bus, Frame, READ, WRITE, checksum};

mod collection;
#[cfg(unix)]
#[path = "hid/linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "hid/windows.rs"]
mod platform;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub path: PathBuf,
    pub wireless: bool,
    pub usb: u32,
    identity: platform::Identity,
}

impl Device {
    #[cfg(test)]
    pub fn mock() -> Self {
        Self {
            path: PathBuf::new(),
            wireless: true,
            usb: 0x373b_111b,
            identity: Default::default(),
        }
    }

    pub fn detect() -> Result<Vec<Self>> {
        let mut devices = platform::detect()?;
        devices.sort_by(|a, b| (a.wireless, &a.path).cmp(&(b.wireless, &b.path)));
        ensure!(
            !devices.is_empty(),
            tr("Branchez votre souris ATK ou son récepteur USB.")
        );
        Ok(devices)
    }

    fn verify(&self, current: Option<&Self>) -> Result<()> {
        ensure!(
            current == Some(self),
            tr("Connexion modifiée. Actualisez la souris.")
        );
        Ok(())
    }

    pub fn holtek(&self) -> bool {
        use crate::mouse::models::{X1, X1_RECEIVER};
        self.usb == X1.usb || self.usb == X1_RECEIVER
    }

    #[cfg(unix)]
    pub(crate) fn open_holtek(&self) -> Result<std::fs::File> {
        ensure!(
            self.holtek(),
            tr("La souris ne correspond pas à l’identifiant USB.")
        );
        platform::open(self)
    }

    pub fn open(&self) -> Result<impl Bus> {
        ensure!(
            !self.holtek(),
            tr("La souris ne correspond pas à l’identifiant USB.")
        );
        Ok(Port(platform::open(self)?))
    }
}

type Buffer = [u8; 64];

trait Reports {
    fn send(&mut self, request: &Frame) -> io::Result<usize>;
    fn receive(&mut self, buf: &mut Buffer, timeout: Duration) -> Result<Option<usize>>;
}

struct Port<R>(R);

impl<R: Reports> Bus for Port<R> {
    fn exchange(&mut self, request: Frame) -> Result<Option<Frame>> {
        let written = self
            .0
            .send(&request)
            .with_context(|| tr("Échec de l’envoi USB"))?;
        ensure!(written == request.len(), tr("Envoi USB incomplet"));

        let writing = request[1] == WRITE;
        let deadline = Instant::now() + Duration::from_millis(if writing { 50 } else { 600 });
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            let mut buf = [0; 64];
            let Some(len) = self.0.receive(&mut buf, remaining)? else {
                break;
            };
            ensure!(len != 0, tr("Souris déconnectée"));
            let Ok(reply) = Frame::try_from(&buf[..len]) else {
                continue;
            };
            if reply[..2] != request[..2] {
                continue;
            }
            if request[1] == READ && reply[3..5] != request[3..5] {
                continue;
            }
            ensure!(checksum(&reply) == 0, tr("Réponse HID corrompue"));
            ensure!(
                reply[2] == 0,
                crate::tf!(
                    "Commande {} refusée (code {})",
                    format!("{:02x}", request[1]),
                    reply[2]
                )
            );
            return Ok(Some(reply));
        }
        if writing {
            return Ok(None);
        }
        bail!(tr("Pas de réponse. Bougez la souris ou vérifiez le câble."))
    }
}
