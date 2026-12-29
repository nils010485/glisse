use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::hid::Device;
use crate::i18n::tr;

pub mod actions;
mod advanced;
mod dpi;
#[cfg(unix)]
pub(crate) mod holtek;
pub mod lighting;
pub mod models;
pub mod pairing;
pub mod tracking;
pub mod tuning;

pub use advanced::{Advanced, Turn};
pub use dpi::{Dpi, Sensor};
use models::Model;

#[cfg(test)]
mod tests;

pub type Frame = [u8; 17];
pub const WRITE: u8 = 0x07;
pub const READ: u8 = 0x08;
const INFO: u8 = 0x01;
const ONLINE: u8 = 0x03;
const BATTERY: u8 = 0x04;
const PROFILE: u8 = 0x0e;
const SET_PROFILE: u8 = 0x0f;
const MODEL: u8 = 0x10;
const FIRMWARE: u8 = 0x12;
const RECEIVER_VERSION: u8 = 0x1d;

pub const PROFILE_COUNT: u8 = 4;
pub const SENSOR_SLEEP_TIMES: [u16; 8] = [30, 60, 120, 180, 300, 1200, 1500, 1800];

pub const RATES: [(u16, u8); 7] = [
    (125, 8),
    (250, 4),
    (500, 2),
    (1000, 1),
    (2000, 16),
    (4000, 32),
    (8000, 64),
];
pub const MAX_STAGES: usize = 8;

pub type Action = [u8; 3];
pub const ACTIONS: &[(Action, &str)] = &[
    ([1, 1, 0], "Clic gauche"),
    ([1, 2, 0], "Clic droit"),
    ([1, 4, 0], "Clic central"),
    ([1, 8, 0], "Précédent"),
    ([1, 16, 0], "Suivant"),
    ([2, 1, 0], "Cycle des DPI"),
    ([2, 2, 0], "Augmenter les DPI"),
    ([2, 3, 0], "Réduire les DPI"),
    ([7, 0, 0], "Changer la fréquence"),
    ([12, 0, 0], "Rotation rapide"),
    ([11, 1, 0], "Défiler vers le haut"),
    ([11, 2, 0], "Défiler vers le bas"),
    ([3, 1, 0], "Défiler à gauche"),
    ([3, 2, 0], "Défiler à droite"),
    ([0, 0, 0], "Désactivé"),
];

pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0x55u8, |sum, b| sum.wrapping_sub(*b))
}

fn frame(command: u8, address: u16, size: usize, data: &[u8]) -> Frame {
    let mut packet = [0; 17];
    let [hi, lo] = address.to_be_bytes();
    packet[..6].copy_from_slice(&[8, command, 0, hi, lo, size as u8]);
    packet[6..6 + data.len()].copy_from_slice(data);
    packet[16] = checksum(&packet[..16]);
    packet
}

pub trait Bus {
    fn exchange(&mut self, request: Frame) -> Result<Option<Frame>>;

    fn read<const N: usize>(&mut self, command: u8, addr: u16) -> Result<[u8; N]> {
        ensure!((1..=10).contains(&N), tr("Taille de lecture HID invalide"));
        let len = match command {
            READ => N,
            INFO => 8,
            _ => 0,
        };
        let reply = self
            .exchange(frame(command, addr, len, &[]))?
            .with_context(|| tr("Aucune réponse de la souris"))?;
        ensure!(
            (N..=10).contains(&(reply[5] as usize)),
            "{} ({command:02x}/{addr:02x})",
            tr("Réponse HID incomplète")
        );
        Ok(reply[6..6 + N].try_into().unwrap())
    }

    fn write_checked<const N: usize>(&mut self, addr: u16, data: [u8; N]) -> Result<()> {
        ensure!((1..=10).contains(&N), tr("Taille d’écriture HID invalide"));
        self.exchange(frame(WRITE, addr, N, &data))?;
        ensure!(
            self.read::<N>(READ, addr)? == data,
            crate::tf!(
                "La souris n’a pas confirmé le réglage {}.",
                format!("{addr:02x}")
            )
        );
        Ok(())
    }
}

fn pair(value: u8) -> [u8; 2] {
    [value, 0x55u8.wrapping_sub(value)]
}

fn record(bytes: [u8; 3]) -> [u8; 4] {
    [bytes[0], bytes[1], bytes[2], checksum(&bytes)]
}

fn checked_values(data: &[u8], size: usize, addr: u16) -> Result<()> {
    ensure!(
        data.chunks_exact(size).all(|c| checksum(c) == 0),
        crate::tf!("Réglage invalide à l’adresse {}.", format!("{addr:02x}"))
    );
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default = "Model::legacy")]
    pub model: Model,
    pub stages: Vec<Dpi>,
    pub active: usize,
    pub rate: u16,
    pub lift: u8,
    pub debounce: u8,
    pub motion_sync: bool,
    pub sleep: u16,
    pub straight: bool,
    pub ripple: bool,
    pub buttons: [Action; 6],
    pub bindings: actions::Bindings,
    pub advanced: Advanced,
    #[serde(default)]
    pub lighting: lighting::Lighting,
    #[serde(default)]
    pub tracking: tracking::Tracking,
    #[serde(default)]
    pub tuning: tuning::Tuning,
    #[serde(default)]
    pub turn: Option<Turn>,
}

#[derive(Clone, Debug)]
pub struct Mouse {
    pub device: Device,
    pub battery: Option<u8>,
    pub max_rate: u16,
    pub charging: bool,
    pub firmware: String,
    pub receiver_firmware: Option<String>,
    pub profile: u8,
    pub settings: Settings,
}

pub(crate) fn receiver_version(bus: &mut impl Bus) -> Option<String> {
    let [a, b] = bus.read::<2>(RECEIVER_VERSION, 0).ok()?;
    if matches!([a, b], [0, 0] | [255, 255]) {
        return None;
    }
    Some(format!("{a:x}.{b:02x}"))
}

struct Status {
    model: Model,
    battery: Option<u8>,
    charging: bool,
    profile: u8,
}

impl Mouse {
    pub fn load() -> Result<Self> {
        let mut first_error = None;
        for device in Device::detect()? {
            match Self::read_device(&device) {
                Ok(mouse) => return Ok(mouse),
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        Err(first_error.expect("detect returns at least one device"))
    }

    fn read_device(device: &Device) -> Result<Self> {
        #[cfg(unix)]
        if device.holtek() {
            return holtek::read(&mut device.open_holtek()?, device);
        }
        Self::read(&mut device.open()?, device)
    }

    pub fn supports_xy(&self) -> bool {
        if self.device.holtek() {
            let link = self.receiver_firmware.as_deref().unwrap_or(&self.firmware);
            let minimum = if self.device.wireless {
                (1, 5)
            } else {
                (1, 20)
            };
            return models::version(link).is_some_and(|v| v >= minimum);
        }
        self.settings.model.xy()
    }

    fn status(bus: &mut impl Bus, device: &Device) -> Result<Status> {
        if device.wireless {
            ensure!(
                bus.read::<1>(ONLINE, 0)? == [1],
                tr("Récepteur détecté. Réveillez la souris ou vérifiez son interrupteur.")
            );
        }
        let model = Model::try_from(bus.read::<2>(MODEL, 0)?)?;
        model.check_usb(device.usb, device.wireless)?;
        let (battery, charging) = if model.reports_battery(device.wireless) {
            let [level, charge] = bus.read(BATTERY, 0)?;
            ensure!(level <= 100, tr("État de la souris invalide"));
            (Some(level), charge == 1)
        } else {
            (None, false)
        };
        let [profile] = bus.read(PROFILE, 0)?;
        ensure!(profile < PROFILE_COUNT, tr("État de la souris invalide"));
        Ok(Status {
            model,
            battery,
            charging,
            profile,
        })
    }

    fn read_rate_limit(bus: &mut impl Bus, wireless: bool) -> Result<u16> {
        let info = bus.read::<7>(INFO, 0)?;
        match (wireless, info[6]) {
            (true, 0) | (false, 2) => Ok(1000),
            (true, 4) | (false, 6) => Ok(2000),
            (true, 1) | (false, 7) => Ok(4000),
            (true, 5) | (false, 3) => Ok(8000),
            _ => anyhow::bail!(tr("Type de connexion non pris en charge.")),
        }
    }

    pub fn live(&self) -> Result<Option<Self>> {
        if self.device.wireless && Device::detect()?.iter().any(|d| !d.wireless) {
            return Ok(None);
        }
        if self.device.holtek() {
            return Self::read_device(&self.device).map(Some);
        }
        let mut bus = self.device.open()?;
        self.read_live(&mut bus)
    }

    fn read_live(&self, bus: &mut impl Bus) -> Result<Option<Self>> {
        let Status {
            model,
            battery,
            charging,
            profile,
        } = Self::status(bus, &self.device)?;
        let (rate, count, active) = Settings::header(bus)?;
        if model != self.settings.model
            || profile != self.profile
            || rate != self.settings.rate
            || count != self.settings.stages.len()
            || active != self.settings.active
        {
            return Ok(None);
        }
        Ok(Some(Self {
            battery,
            charging,
            ..self.clone()
        }))
    }

    fn read(bus: &mut impl Bus, device: &Device) -> Result<Self> {
        let Status {
            model,
            battery,
            charging,
            profile,
        } = Self::status(bus, device)?;
        let max_rate = Self::read_rate_limit(bus, device.wireless)?;
        let version = bus
            .exchange(frame(FIRMWARE, 0, 0, &[]))?
            .context(tr("Aucune réponse de la souris"))?;
        ensure!((2..=10).contains(&version[5]), tr("Réponse HID incomplète"));
        let firmware = format!("{:x}.{:02x}", version[6], version[7]);
        let extended = version[5] >= 3 && version[8] & 1 != 0;
        let receiver_firmware = if device.wireless {
            receiver_version(bus)
        } else {
            None
        };
        let settings = Settings::read(bus, model, device, &firmware, extended)?;
        ensure!(
            bus.read::<1>(PROFILE, 0)? == [profile] && bus.read::<2>(MODEL, 0)? == model.id,
            tr("Profil modifié pendant la lecture.")
        );
        Ok(Self {
            device: device.clone(),
            max_rate,
            battery,
            charging,
            firmware,
            receiver_firmware,
            profile,
            settings,
        })
    }

    pub fn apply(&self, desired: &Settings) -> Result<Self> {
        #[cfg(unix)]
        if self.device.holtek() {
            return holtek::apply(&mut self.device.open_holtek()?, self, desired);
        }
        let mut bus = self.device.open()?;
        self.update(&mut bus, desired)
    }

    pub fn can_cycle_profile(&self) -> bool {
        !self.device.holtek()
            && self.settings.model.advanced(&self.firmware)
            && self.profile < PROFILE_COUNT
    }

    pub fn select_profile(&self, index: u8) -> Result<Self> {
        let mut bus = self.device.open()?;
        self.select(&mut bus, index)
    }

    fn select(&self, bus: &mut impl Bus, index: u8) -> Result<Self> {
        ensure!(index < PROFILE_COUNT, tr("Numéro de profil invalide."));
        ensure!(
            self.can_cycle_profile(),
            tr("Changement de profil indisponible.")
        );
        let current = self.guard(bus)?;
        if index == current.profile {
            return Ok(current);
        }
        bus.exchange(frame(SET_PROFILE, 0, 1, &[index]))?;
        std::thread::sleep(std::time::Duration::from_secs(1));
        let after = Self::read(bus, &self.device)?;
        ensure!(
            after.profile == index
                && after.firmware == self.firmware
                && after.receiver_firmware == self.receiver_firmware
                && after.settings.model == self.settings.model,
            tr("Changement de profil non confirmé. Actualisez la souris.")
        );
        Ok(after)
    }

    fn guard(&self, bus: &mut impl Bus) -> Result<Self> {
        let before = Self::read(bus, &self.device)?;
        ensure!(
            before.profile == self.profile
                && before.max_rate == self.max_rate
                && before.firmware == self.firmware
                && before.receiver_firmware == self.receiver_firmware
                && before.settings == self.settings,
            tr("Le profil ou les réglages ont changé depuis la lecture.")
        );
        Ok(before)
    }

    pub fn prepare_preset(&self, mut preset: Settings) -> Result<Settings> {
        preset.validate()?;
        let live = &self.settings;
        live.lighting
            .prepare_preset(&mut preset.lighting, preset.stages.len());
        if preset.advanced == Advanced::default() {
            preset.advanced = live.advanced;
        }
        if preset.tuning == tuning::Tuning::default() {
            preset.tuning = live.tuning.clone();
        }
        if preset.tracking == tracking::Tracking::default() {
            preset.tracking = live.tracking.clone();
        }
        preset.turn = preset.turn.or(live.turn);
        for (i, slot) in preset.bindings.shortcuts.iter_mut().enumerate() {
            if preset.buttons[i] != actions::SHORTCUT {
                *slot = self.settings.bindings.shortcuts[i].clone();
            }
        }
        for (i, slot) in preset.bindings.macros.iter_mut().enumerate() {
            if matches!(slot, actions::Slot::Empty) {
                *slot = self.settings.bindings.macros[i].clone();
            }
        }
        self.validate_changes(&preset)?;
        Ok(preset)
    }

    fn validate_changes(&self, new: &Settings) -> Result<()> {
        let old = &self.settings;
        ensure!(
            old.model == new.model,
            tr("Ce profil appartient à un autre modèle de souris.")
        );
        ensure!(
            new.rate == old.rate || new.rate <= self.max_rate,
            tr("Fréquence invalide")
        );
        if !self.can_cycle_profile() {
            for (current, next) in old.buttons.iter().zip(&new.buttons) {
                ensure!(
                    current == next || next[0] != 9,
                    tr("Changement de profil indisponible.")
                );
            }
        }
        new.validate_values()?;
        if old.buttons != new.buttons {
            new.validate_turn_binding()?;
        }
        ensure!(
            old.turn.is_some() == new.turn.is_some(),
            tr("Rotation rapide indisponible.")
        );
        old.lighting.validate_changes(&new.lighting)?;
        old.tracking.validate_changes(&new.tracking)?;
        old.tuning.validate_changes(&new.tuning)?;
        ensure!(
            old.model.id != [1, 63] || old.debounce == new.debounce,
            tr("Options de clic ou de molette incompatibles avec la souris.")
        );
        old.advanced.validate_changes(&new.advanced)?;
        actions::validate_changes(&old.buttons, &old.bindings, &new.buttons, &new.bindings)
    }

    fn update(&self, bus: &mut impl Bus, desired: &Settings) -> Result<Self> {
        self.validate_changes(desired)?;
        self.guard(bus)?;
        self.settings.write_changes(bus, desired)?;
        let after = Self::read(bus, &self.device)?;
        ensure!(
            after.profile == self.profile
                && after.firmware == self.firmware
                && after.receiver_firmware == self.receiver_firmware
                && after.settings == *desired,
            tr("Réglages non confirmés. Actualisez pour vérifier.")
        );
        Ok(after)
    }
}

impl Settings {
    fn header(bus: &mut impl Bus) -> Result<(u16, usize, usize)> {
        let header = bus.read::<6>(READ, 0)?;
        checked_values(&header, 2, 0)?;
        let rate = RATES
            .iter()
            .find(|r| r.1 == header[0])
            .context(tr("Fréquence inconnue"))?
            .0;
        let count = usize::from(header[2]);
        ensure!(
            (1..=MAX_STAGES).contains(&count),
            tr("Nombre de paliers invalide")
        );
        let active = usize::from(header[4]);
        ensure!(active < count, tr("Palier actif invalide"));
        Ok((rate, count, active))
    }

    fn read(
        bus: &mut impl Bus,
        model: Model,
        device: &Device,
        firmware: &str,
        extended: bool,
    ) -> Result<Self> {
        let (rate, count, active) = Self::header(bus)?;
        let stages = (0..count)
            .map(|i| Dpi::read(bus, model.sensor, i))
            .collect::<Result<Vec<_>>>()?;
        let lift = if model.sensor.lift_count() == 0 {
            0
        } else {
            let value = bus.read::<2>(READ, 10)?;
            checked_values(&value, 2, 10)?;
            value[0]
        };
        let sensor = bus.read::<10>(READ, 169)?;
        checked_values(&sensor, 2, 169)?;
        ensure!(
            [sensor[2], sensor[6], sensor[8]].iter().all(|v| *v <= 1),
            tr("État du capteur invalide")
        );
        let mut buttons = [[0; 3]; 6];
        for (i, button) in buttons[..model.button_count()].iter_mut().enumerate() {
            let addr = 96 + 4 * i as u16;
            let bytes = bus.read::<4>(READ, addr)?;
            checked_values(&bytes, 4, addr)?;
            button.copy_from_slice(&bytes[..3]);
        }
        let settings = Self {
            model,
            stages,
            active,
            rate,
            lift,
            debounce: sensor[0],
            motion_sync: sensor[2] == 1,
            sleep: u16::from(sensor[4]) * 10,
            straight: sensor[6] == 1,
            ripple: sensor[8] == 1,
            buttons,
            lighting: lighting::Lighting::read(bus, model, device)?,
            tracking: tracking::Tracking::read(bus, model)?,
            tuning: tuning::Tuning::read(bus, model, firmware)?,
            turn: if extended { Turn::read(bus)? } else { None },
            advanced: Advanced::read(bus, model, firmware, extended)?,
            bindings: actions::Bindings::read(bus, model.button_count())?,
        };
        settings.validate_values()?;
        Ok(settings)
    }

    pub fn validate(&self) -> Result<()> {
        self.validate_values()?;
        self.validate_turn_binding()?;
        let mut buttons = [[0; 3]; 6];
        buttons[0] = [1, 1, 0];
        let mut baseline = actions::Bindings::default();
        for (i, slot) in self.bindings.shortcuts.iter().enumerate() {
            if self.buttons[i] != actions::SHORTCUT
                && let actions::Slot::Known(shortcut) = slot
            {
                shortcut.encode()?;
                baseline.shortcuts[i] = slot.clone();
            }
        }
        actions::validate_changes(&buttons, &baseline, &self.buttons, &self.bindings)
    }

    fn validate_values(&self) -> Result<()> {
        ensure!(
            self.active < self.stages.len() && self.stages.len() <= MAX_STAGES,
            tr("Palier actif invalide")
        );
        for dpi in &self.stages {
            ensure!(
                self.model.sensor.valid(dpi.x)
                    && self.model.sensor.valid(dpi.y)
                    && (self.model.xy() || dpi.x == dpi.y),
                tr("DPI invalides")
            );
        }
        ensure!(
            RATES.iter().any(|r| r.0 == self.rate),
            tr("Fréquence invalide")
        );
        let lift_count = self.model.sensor.lift_count();
        ensure!(
            (u8::from(lift_count > 0)..=lift_count).contains(&self.lift)
                && (self.model.min_debounce()..=20).contains(&self.debounce),
            tr("Valeurs du capteur non reconnues")
        );
        ensure!(
            self.sleep <= 2550 && self.sleep.is_multiple_of(10),
            tr("Délai de veille invalide")
        );
        if self.model.button_count() == 5 {
            ensure!(
                self.buttons[5] == [0; 3] && self.bindings.shortcuts[5] == actions::Slot::Empty,
                tr("Cette souris n’a pas de bouton inférieur.")
            );
        }
        self.lighting.validate()?;
        self.tracking.validate()?;
        self.tuning.validate()?;
        if let Some(turn) = self.turn {
            turn.validate()?;
        }
        self.advanced.validate()
    }

    fn validate_turn_binding(&self) -> Result<()> {
        let assigned = self.buttons.iter().filter(|a| a[0] == 12).count();
        ensure!(
            assigned <= 1,
            tr("Une seule touche peut déclencher une rotation rapide.")
        );
        ensure!(
            assigned == 0 || self.turn.is_some(),
            tr("Rotation rapide indisponible.")
        );
        Ok(())
    }

    fn sensor(&self) -> [u8; 5] {
        [
            self.debounce,
            self.motion_sync as u8,
            (self.sleep / 10) as u8,
            self.straight as u8,
            self.ripple as u8,
        ]
    }

    fn write_changes(&self, bus: &mut impl Bus, new: &Self) -> Result<()> {
        let count = self.model.button_count();
        if self.turn != new.turn
            && let Some(turn) = new.turn
        {
            turn.write(bus)?;
        }
        actions::write_changes(
            bus,
            &self.buttons[..count],
            &self.bindings,
            &new.buttons[..count],
            &new.bindings,
        )?;
        for (i, stage) in new.stages.iter().enumerate() {
            if self.stages.get(i) != Some(stage) {
                stage.write(bus, self.model.sensor, i)?;
            }
        }
        if self.lift != new.lift {
            bus.write_checked(10, pair(new.lift))?;
        }
        for (i, (old, value)) in self.sensor().into_iter().zip(new.sensor()).enumerate() {
            if old != value {
                bus.write_checked(169 + 2 * i as u16, pair(value))?;
            }
        }
        self.advanced.write_changes(bus, &new.advanced)?;
        self.tuning.write_changes(bus, &new.tuning)?;
        self.tracking.write_changes(bus, &new.tracking)?;
        self.lighting.write_changes(bus, &new.lighting)?;
        if self.stages.len() != new.stages.len() || self.active != new.active {
            let [n, nc] = pair(new.stages.len() as u8);
            let [a, ac] = pair(new.active as u8);
            bus.write_checked(2, [n, nc, a, ac])?;
        }
        if self.rate != new.rate {
            let code = RATES
                .iter()
                .find(|r| r.0 == new.rate)
                .context(tr("Fréquence invalide"))?
                .1;
            bus.write_checked(0, pair(code))?;
        }
        Ok(())
    }
}
