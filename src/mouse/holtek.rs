use std::time::Duration;

use anyhow::{Context, Result, ensure};

use super::{Advanced, Device, Dpi, MAX_STAGES, Mouse, PROFILE_COUNT, Settings, models::X1};
use crate::i18n::tr;
use crate::tf;

pub(crate) trait Transport {
    fn request(&mut self, data: [u8; 8]) -> Result<[u8; 64]>;
    fn feature(&mut self, data: [u8; 8]) -> Result<[u8; 8]>;
}

const RATES: [(u16, u8); 7] = [
    (125, 8),
    (250, 4),
    (500, 2),
    (1000, 1),
    (2000, 0x21),
    (4000, 0x41),
    (8000, 0x81),
];
const OPTIONS: u8 = 0x27;

fn query(bus: &mut impl Transport, command: u8) -> Result<[u8; 64]> {
    let mut packet = [0; 8];
    packet[0] = command;
    if matches!(command, 0xa6 | 0xae) {
        packet[2] = 0xff;
    }
    let reply = bus
        .request(packet)
        .with_context(|| format!("X1 · {command:02X}"))?;
    ensure!(reply[0] == command, tr("Réponse HID incomplète"));
    Ok(reply)
}

fn version(reply: &[u8]) -> String {
    format!("{:x}.{:02x}", reply[2], reply[1])
}

fn stages(bus: &mut impl Transport, count: usize, xy: bool) -> Result<Vec<Dpi>> {
    let data = query(bus, if xy { 0xae } else { 0xa6 })?;
    Ok(data[1..]
        .chunks_exact(if xy { 4 } else { 2 })
        .take(count)
        .map(|p| {
            let x = u16::from_le_bytes([p[0], p[1]]);
            let y = if xy {
                u16::from_le_bytes([p[2], p[3]])
            } else {
                x
            };
            Dpi { x, y }
        })
        .collect())
}

fn snapshot(bus: &mut impl Transport, device: &Device) -> Result<(Mouse, u8)> {
    let info = query(bus, 0x81)?;
    let config = query(bus, 0x82)?;
    ensure!(
        !device.wireless || config[9] != 0,
        tr("Récepteur détecté. Réveillez la souris ou vérifiez son interrupteur.")
    );
    // The 8K Nano receiver also pairs with other Holtek models.
    ensure!(
        info[4..6] == X1.id,
        tf!(
            "Modèle non pris en charge (CID {}, MID {}).",
            info[4],
            info[5]
        )
    );
    ensure!(info[3] < PROFILE_COUNT, tr("Numéro de profil invalide."));
    let firmware = bus.feature([0x80, 0, 0, 0, 0, 0, 0, 0])?;
    ensure!(
        firmware[0] == 0x80 && firmware[3] == if device.wireless { 1 } else { 2 },
        tr("La souris ne correspond pas à l’identifiant USB.")
    );
    let count = usize::from(query(bus, 0xa5)?[1]);
    ensure!(
        (1..=MAX_STAGES).contains(&count),
        tr("Nombre de paliers invalide")
    );
    let rate = RATES
        .iter()
        .find(|r| r.1 == config[1])
        .context(tr("Fréquence inconnue"))?
        .0;
    let flags = query(bus, 0xaa)?[1];
    let level = config[8] & 0x7f;
    let mut mouse = Mouse {
        device: device.clone(),
        profile: info[3],
        max_rate: if device.wireless { 8000 } else { 1000 },
        firmware: version(&firmware),
        receiver_firmware: device.wireless.then(|| version(&info)),
        battery: (level <= 100).then_some(level),
        charging: config[8] & 0x80 != 0,
        settings: Settings {
            model: X1,
            stages: Vec::new(),
            active: usize::from(config[2]),
            rate,
            lift: query(bus, 0xa8)?[1],
            sleep: u16::from(query(bus, 0xab)?[1]) * 10,
            debounce: query(bus, 0xac)?[1],
            motion_sync: flags & 1 != 0,
            straight: flags & 2 != 0,
            ripple: flags & 4 != 0,
            advanced: Advanced {
                long_range: Some(flags & 0x20 != 0),
                ..Advanced::default()
            },
            buttons: [[0; 3]; 6],
            bindings: Default::default(),
            lighting: Default::default(),
            tracking: Default::default(),
            tuning: Default::default(),
            turn: None,
        },
    };
    mouse.settings.stages = stages(bus, count, mouse.supports_xy())?;
    mouse.settings.validate_values()?;
    ensure!(
        query(bus, 0x81)?[1..6] == info[1..6],
        tr("Profil modifié pendant la lecture.")
    );
    Ok((mouse, flags))
}

pub(super) fn read(bus: &mut impl Transport, device: &Device) -> Result<Mouse> {
    snapshot(bus, device).map(|(mouse, _)| mouse)
}

fn options(s: &Settings) -> u8 {
    u8::from(s.motion_sync)
        | (u8::from(s.straight) << 1)
        | (u8::from(s.ripple) << 2)
        | (u8::from(s.advanced.long_range == Some(true)) << 5)
}

fn set(bus: &mut impl Transport, command: u8, value: u8) -> Result<()> {
    bus.feature([command, 0, 0, value, 0, 0, 0, 0])?;
    Ok(())
}

fn write_changes(
    bus: &mut impl Transport,
    before: &Mouse,
    next: &Settings,
    flags: u8,
) -> Result<()> {
    let old = &before.settings;
    for (i, dpi) in next.stages.iter().enumerate() {
        if old.stages.get(i) == Some(dpi) {
            continue;
        }
        let [xl, xh] = dpi.x.to_le_bytes();
        let [yl, yh] = dpi.y.to_le_bytes();
        let packet = if before.supports_xy() {
            [0x2e, 0, i as u8, xl, xh, yl, yh, 0]
        } else {
            [0x26, 0, i as u8, xl, xh, 0, 0, 0]
        };
        bus.feature(packet)?;
        std::thread::sleep(Duration::from_millis(25));
    }
    if old.stages.len() != next.stages.len() {
        set(bus, 0x25, next.stages.len() as u8)?;
    }
    if old.active != next.active || old.stages.len() != next.stages.len() {
        set(bus, 0x21, next.active as u8)?;
    }
    if old.lift != next.lift {
        set(bus, 0x28, next.lift)?;
    }
    if old.debounce != next.debounce {
        set(bus, 0x2c, next.debounce)?;
    }
    if old.sleep != next.sleep {
        set(bus, 0x2b, (next.sleep / 10) as u8)?;
    }
    if options(old) != options(next) {
        set(bus, 0x2a, (flags & !OPTIONS) | options(next))?;
    }
    if old.rate != next.rate {
        let code = RATES
            .iter()
            .find(|r| r.0 == next.rate)
            .context(tr("Fréquence invalide"))?
            .1;
        set(bus, 0x20, code)?;
    }
    Ok(())
}

fn same_profile(a: &Mouse, b: &Mouse) -> bool {
    a.profile == b.profile && a.firmware == b.firmware && a.receiver_firmware == b.receiver_firmware
}

pub(super) fn apply(bus: &mut impl Transport, original: &Mouse, next: &Settings) -> Result<Mouse> {
    original.validate_changes(next)?;
    ensure!(
        original.supports_xy() || next.stages.iter().all(|d| d.x == d.y),
        tr("DPI invalides")
    );
    let (before, flags) = snapshot(bus, &original.device)?;
    ensure!(
        same_profile(original, &before) && before.settings == original.settings,
        tr("Le profil ou les réglages ont changé depuis la lecture.")
    );
    write_changes(bus, &before, next, flags)?;
    let after = read(bus, &original.device)?;
    ensure!(
        same_profile(&after, &before) && after.settings == *next,
        tr("Réglages non confirmés. Actualisez pour vérifier.")
    );
    Ok(after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::models::X1_RECEIVER;

    struct Sim {
        info: [u8; 6],
        config: [u8; 10],
        wireless: bool,
        xy: [u8; 16],
        flags: u8,
        writes: Vec<[u8; 8]>,
    }

    impl Sim {
        fn wired() -> Self {
            Self {
                info: [0x81, 0x22, 1, 0, 1, 1],
                config: [0x82, 1, 1, 0, 0xff, 3, 0, 0, 0xe3, 1],
                wireless: false,
                xy: [
                    0x90, 1, 0x90, 1, 0x20, 3, 0x20, 3, 0x40, 6, 0x40, 6, 0x80, 12, 0x80, 12,
                ],
                flags: 0x41,
                writes: Vec::new(),
            }
        }

        fn device(&self) -> Device {
            let mut device = Device::mock();
            device.wireless = self.wireless;
            device.usb = if self.wireless { X1_RECEIVER } else { X1.usb };
            device
        }
    }

    impl Transport for Sim {
        fn request(&mut self, data: [u8; 8]) -> Result<[u8; 64]> {
            let mut reply = [0; 64];
            reply[0] = data[0];
            match data[0] {
                0x81 => reply[..6].copy_from_slice(&self.info),
                0x82 => reply[..10].copy_from_slice(&self.config),
                0xa5 => reply[1..3].copy_from_slice(&[4, 0xff]),
                0xa8 => reply[1] = 2,
                0xaa => reply[1] = self.flags,
                0xab => reply[1] = 6,
                0xac => reply[1] = 8,
                0xae => {
                    assert_eq!(data, [0xae, 0, 0xff, 0, 0, 0, 0, 0]);
                    reply[1..17].copy_from_slice(&self.xy);
                }
                0xa6 => {
                    assert_eq!(data[2], 0xff);
                    reply[1..9].copy_from_slice(&[0x90, 1, 0x20, 3, 0x40, 6, 0x80, 12]);
                }
                cmd => panic!("unexpected query {cmd:02x}"),
            }
            Ok(reply)
        }

        fn feature(&mut self, packet: [u8; 8]) -> Result<[u8; 8]> {
            if packet[0] == 0x80 {
                return Ok([0x80, 0x22, 1, if self.wireless { 1 } else { 2 }, 0, 0, 0, 0]);
            }
            self.writes.push(packet);
            match packet[0] {
                0x2e => self.xy[4..8].copy_from_slice(&packet[3..7]),
                0x20 => self.config[1] = packet[3],
                0x2a => self.flags = packet[3],
                0x2c => (), // Simulate an ignored change.
                cmd => panic!("unexpected write {cmd:02x}"),
            }
            Ok(packet)
        }
    }

    impl Mouse {
        pub(crate) fn simulated_x1() -> Self {
            let mut bus = Sim::wired();
            let device = bus.device();
            read(&mut bus, &device).unwrap()
        }
    }

    #[test]
    fn wired_x1_capture_and_verified_edits() -> Result<()> {
        let mut bus = Sim::wired();
        let device = bus.device();
        let mouse = read(&mut bus, &device)?;
        let s = &mouse.settings;
        assert_eq!(s.model, X1);
        assert_eq!(mouse.firmware, "1.22");
        assert_eq!((mouse.battery, mouse.charging), (Some(99), true));
        assert_eq!(
            (mouse.profile, s.active, s.rate, s.lift, s.sleep, s.debounce),
            (0, 1, 1000, 2, 60, 8)
        );
        assert!(s.motion_sync && !s.ripple && !s.straight);
        assert_eq!(s.stages, [400, 800, 1600, 3200].map(|d| Dpi { x: d, y: d }));
        assert!(!mouse.can_cycle_profile());
        assert!(bus.writes.is_empty());
        let mut next = s.clone();
        next.stages[1] = Dpi { x: 1000, y: 1200 };
        next.straight = true;
        apply(&mut bus, &mouse, &next)?;
        assert_eq!(
            bus.writes,
            [
                [0x2e, 0, 1, 0xe8, 3, 0xb0, 4, 0],
                [0x2a, 0, 0, 0x43, 0, 0, 0, 0]
            ]
        );
        Ok(())
    }

    #[test]
    fn receiver_checks_link_and_identity_before_writing() -> Result<()> {
        let mut bus = Sim::wired();
        bus.wireless = true;
        bus.info[1] = 0x04;
        let device = bus.device();
        let mouse = read(&mut bus, &device)?;
        assert!(!mouse.supports_xy());
        let mut next = mouse.settings.clone();
        next.rate = 8000;
        bus.config[9] = 0;
        assert!(apply(&mut bus, &mouse, &next).is_err());
        bus.config[9] = 1;
        bus.info[4] = 2;
        assert!(apply(&mut bus, &mouse, &next).is_err());
        bus.info[4] = 1;
        bus.info[3] = 1;
        assert!(apply(&mut bus, &mouse, &next).is_err());
        assert!(bus.writes.is_empty());
        bus.info[3] = 0;
        let after = apply(&mut bus, &mouse, &next)?;
        assert_eq!(bus.writes, [[0x20, 0, 0, 0x81, 0, 0, 0, 0]]);
        next.debounce = 4;
        assert!(apply(&mut bus, &after, &next).is_err());
        Ok(())
    }
}
