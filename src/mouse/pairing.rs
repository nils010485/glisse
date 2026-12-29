use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use async_channel::Sender;

use super::{Bus, Device, Frame, Mouse, ONLINE, checksum, frame, models::RECEIVERS};
use crate::i18n::tr;

const START: u8 = 0x05;
const STATUS: u8 = 0x06;
pub(crate) const TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) enum Progress {
    Waiting(Duration),
    Verifying,
}

fn select(devices: &[Device]) -> Result<Device> {
    ensure!(
        devices.iter().all(|d| d.wireless),
        tr("Débranchez le câble USB de toutes les souris ATK.")
    );
    let [device] = devices else {
        bail!(tr("Branchez un seul récepteur USB compatible."));
    };
    ensure!(
        RECEIVERS.contains(&device.usb),
        tr("Récepteur USB non reconnu.")
    );
    Ok(device.clone())
}

pub(crate) fn receiver() -> Result<Device> {
    let devices = Device::detect().context(tr("Branchez un seul récepteur USB compatible."))?;
    select(&devices)
}

pub(crate) fn pair(device: Device, progress: Sender<Progress>) -> Result<Mouse> {
    let deadline = Instant::now() + TIMEOUT;
    ensure!(!progress.is_closed(), tr("Suivi de l’appairage arrêté."));
    let mut bus = device.open()?;
    Session {
        bus: &mut bus,
        progress: &progress,
        deadline,
    }
    .run(&device, receiver)
}

struct Session<'a, B> {
    bus: &'a mut B,
    progress: &'a Sender<Progress>,
    deadline: Instant,
}

// Also bound each transfer in Mouse::read, not just the status polls.
impl<B: Bus> Bus for Session<'_, B> {
    fn exchange(&mut self, request: Frame) -> Result<Option<Frame>> {
        self.check()?;
        let response = self.bus.exchange(request);
        self.check()?;
        let reply = response?;
        if matches!(request[1], START | STATUS) {
            let ack = reply.context(tr("Le récepteur n’a pas répondu."))?;
            ensure!(
                ack[..3] == request[..3] && ack[5] <= 10 && checksum(&ack[..16]) == ack[16],
                tr("Réponse d’appairage invalide.")
            );
        }
        Ok(reply)
    }
}

impl<B: Bus> Session<'_, B> {
    fn check(&self) -> Result<()> {
        // Compx has no stop command. Closing the progress channel stops all further I/O.
        ensure!(
            !self.progress.is_closed(),
            tr("Suivi de l’appairage arrêté.")
        );
        ensure!(
            Instant::now() < self.deadline,
            tr("Délai d’appairage écoulé.")
        );
        Ok(())
    }

    fn run(
        &mut self,
        device: &Device,
        mut detect: impl FnMut() -> Result<Device>,
    ) -> Result<Mouse> {
        let mut same_receiver = || -> Result<()> {
            ensure!(
                detect()? == *device,
                tr("Le récepteur USB a changé. Vérifiez la connexion.")
            );
            Ok(())
        };
        same_receiver()?;
        // Keep the receiver's model selection unchanged (CID/MID = 0/0).
        self.exchange(frame(START, 0, 2, &[0, 0]))?;
        let mut countdown = self.deadline;
        loop {
            self.check()?;
            same_receiver()?;
            let [status, seconds] = self.read::<2>(STATUS, 0)?;
            match status {
                0 | 1 => {
                    let now = Instant::now();
                    if seconds > 0 {
                        countdown = countdown.min(now + Duration::from_secs(seconds.into()));
                    }
                    let _ = self
                        .progress
                        .try_send(Progress::Waiting(countdown.saturating_duration_since(now)));
                    let left = self.deadline.saturating_duration_since(now);
                    std::thread::sleep(left.min(Duration::from_millis(500)));
                }
                2 => bail!(tr("Délai d’appairage écoulé.")),
                3 => break,
                _ => bail!(crate::tf!("État d’appairage inconnu ({}).", status)),
            }
        }
        same_receiver()?;
        let _ = self.progress.try_send(Progress::Verifying);
        let mouse = Mouse::read(self, device);
        self.check()?;
        let mouse = mouse.context(tr(
            "Appairage non confirmé. Impossible de relire la souris.",
        ))?;
        ensure!(
            self.read::<1>(ONLINE, 0)? == [1],
            tr("Appairage non confirmé. Impossible de relire la souris.")
        );
        same_receiver()?;
        self.check()?;
        Ok(mouse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::{BATTERY, FIRMWARE, INFO, MODEL, PROFILE, READ, RECEIVER_VERSION};

    #[test]
    fn requires_one_known_receiver_and_no_wired_mouse() {
        let d = Device::mock();
        let mut wired = d.clone();
        wired.wireless = false;
        let mut unknown = d.clone();
        unknown.usb = 0;
        assert_eq!(select(std::slice::from_ref(&d)).unwrap(), d);
        assert!(select(&[]).is_err());
        assert!(select(&[unknown]).is_err());
        assert!(select(&[d.clone(), d.clone()]).is_err());
        assert!(select(&[d, wired]).is_err());
    }

    struct Sim {
        requests: Vec<Frame>,
        ack: Option<u8>,
        status: Vec<u8>,
        online: u8,
        model: [u8; 2],
    }

    impl Default for Sim {
        fn default() -> Self {
            Self {
                requests: vec![],
                ack: Some(0),
                status: vec![3, 0],
                online: 1,
                model: [2, 85],
            }
        }
    }

    impl Bus for Sim {
        fn exchange(&mut self, mut p: Frame) -> Result<Option<Frame>> {
            self.requests.push(p);
            let data: &[u8] = match p[1] {
                START => {
                    let Some(code) = self.ack else {
                        return Ok(None);
                    };
                    p[2] = code;
                    &[]
                }
                STATUS => &self.status,
                ONLINE => &[self.online],
                MODEL => &self.model,
                BATTERY => &[80, 0],
                PROFILE => &[0],
                INFO => &[0, 0, 0, 0, 2, 85, 5],
                FIRMWARE | RECEIVER_VERSION => &[1, 0],
                READ => match u16::from_be_bytes([p[3], p[4]]) {
                    0 => &[1, 84, 1, 84, 0, 85],
                    10 => &[1, 84],
                    12 => &[7, 7, 0, 71],
                    96..=116 => &[1, 1, 0, 83],
                    169 => &[4, 81, 0, 85, 6, 79, 0, 85, 0, 85],
                    _ => &[0; 10],
                },
                cmd => panic!("unexpected command {cmd}"),
            };
            p[5] = data.len() as u8;
            p[6..6 + data.len()].copy_from_slice(data);
            p[16] = checksum(&p[..16]);
            Ok(Some(p))
        }
    }

    fn simulate(bus: &mut Sim) -> Result<Mouse> {
        let (progress, _rx) = async_channel::unbounded();
        Session {
            bus,
            progress: &progress,
            deadline: Instant::now() + TIMEOUT,
        }
        .run(&Device::mock(), || Ok(Device::mock()))
    }

    #[test]
    fn sends_keep_as_is_once_and_requires_known_online_readback() {
        let mut bus = Sim::default();
        let mouse = simulate(&mut bus).unwrap();
        assert_eq!(mouse.settings.model.id, bus.model);
        assert_eq!(
            bus.requests[0],
            [8, 5, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 70]
        );
        assert_eq!(
            bus.requests[1],
            [8, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 71]
        );
        assert_eq!(bus.requests[2][1], ONLINE);
        assert_eq!(bus.requests.iter().filter(|p| p[1] == START).count(), 1);
        bus.online = 0;
        assert!(simulate(&mut bus).is_err());
        bus.online = 1;
        bus.model = [255, 255];
        assert!(simulate(&mut bus).is_err());
    }

    #[test]
    fn rejects_missing_or_negative_ack_and_stops_on_bad_status() {
        for ack in [None, Some(1)] {
            let mut bus = Sim {
                ack,
                ..Sim::default()
            };
            assert!(simulate(&mut bus).is_err());
            assert_eq!(bus.requests.len(), 1);
        }
        for status in [vec![2, 0], vec![3], vec![4, 10]] {
            let mut bus = Sim {
                status,
                ..Sim::default()
            };
            assert!(simulate(&mut bus).is_err());
            assert_eq!(bus.requests.len(), 2);
        }
    }

    #[test]
    fn waiting_reports_the_receiver_countdown_without_restarting() {
        for status in [0, 1] {
            let mut bus = Sim {
                status: vec![status, 18],
                ..Sim::default()
            };
            let (progress, events) = async_channel::unbounded();
            let mut session = Session {
                bus: &mut bus,
                progress: &progress,
                deadline: Instant::now() + TIMEOUT,
            };
            let result = session.run(&Device::mock(), || {
                if let Ok(Progress::Waiting(left)) = events.try_recv() {
                    assert_eq!(left, Duration::from_secs(18));
                    events.close();
                }
                Ok(Device::mock())
            });
            assert!(result.is_err());
            assert_eq!(bus.requests.len(), 2);
        }
    }

    #[test]
    fn cancellation_expiry_and_replacement_gate_every_stage() {
        for stop_at in 1..=4 {
            for cancel in [false, true] {
                let mut bus = Sim::default();
                let (progress, rx) = async_channel::unbounded();
                let mut scans = 0;
                let result = Session {
                    bus: &mut bus,
                    progress: &progress,
                    deadline: Instant::now() + TIMEOUT,
                }
                .run(&Device::mock(), || {
                    scans += 1;
                    let mut device = Device::mock();
                    if scans == stop_at {
                        if cancel {
                            rx.close();
                        } else {
                            device.path.push("other");
                        }
                    }
                    Ok(device)
                });
                assert!(result.is_err());
                if stop_at < 4 {
                    assert_eq!(bus.requests.len(), stop_at - 1);
                }
            }
        }
        let (progress, _rx) = async_channel::unbounded();
        let mut bus = Sim::default();
        let mut session = Session {
            bus: &mut bus,
            progress: &progress,
            deadline: Instant::now(),
        };
        assert!(session.run(&Device::mock(), || Ok(Device::mock())).is_err());
        assert!(bus.requests.is_empty());
    }
}
