use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Bus, Model, READ, SENSOR_SLEEP_TIMES, checked_values, checksum, frame, pair};
use crate::i18n::tr;

const PERFORMANCE: u16 = 181;
const ANGLE: u16 = 189;
const SET_LONG_RANGE: u8 = 0x16;
const GET_LONG_RANGE: u8 = 0x17;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Advanced {
    pub angle: Option<i8>,
    pub angle_enabled: Option<bool>,
    pub sensor_mode: Option<u8>,
    pub sensor_sleep: Option<u16>,
    pub sensor_sleep_enabled: Option<bool>,
    pub long_range: Option<bool>,
    #[serde(default)]
    pub fps13k: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub left: bool,
    pub count: u16,
    pub duration: u16,
}

impl Turn {
    const ADDRESS: u16 = 195;

    pub(super) fn read(bus: &mut impl Bus) -> Result<Option<Self>> {
        let data = bus.read::<5>(READ, Self::ADDRESS)?;
        let raw = u16::from_le_bytes([data[0], data[1]]);
        let turn = Self {
            left: raw & 0x8000 != 0,
            count: raw & 0x7fff,
            duration: u16::from_le_bytes([data[2], data[3]]),
        };
        Ok((checksum(&data) == 0 && turn.validate().is_ok()).then_some(turn))
    }

    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            (100..=6000).contains(&self.count) && (100..=1000).contains(&self.duration),
            tr("Paramètres de rotation rapide invalides.")
        );
        Ok(())
    }

    pub(super) fn write(self, bus: &mut impl Bus) -> Result<()> {
        self.validate()?;
        let [a, b] = (self.count | (u16::from(self.left) << 15)).to_le_bytes();
        let [c, d] = self.duration.to_le_bytes();
        bus.write_checked(Self::ADDRESS, [a, b, c, d, checksum(&[a, b, c, d])])
    }
}

impl Advanced {
    pub(super) fn read(
        bus: &mut impl Bus,
        model: Model,
        firmware: &str,
        fps13k: bool,
    ) -> Result<Self> {
        let performance = model.advanced(firmware) || fps13k;
        let mut settings = Self {
            fps13k,
            ..Self::default()
        };
        if performance {
            let sensor = bus.read::<6>(READ, PERFORMANCE)?;
            let seconds = u16::from(sensor[2]) * 10;
            if checked_values(&sensor, 2, PERFORMANCE).is_ok()
                && sensor[0] <= 1
                && SENSOR_SLEEP_TIMES.contains(&seconds)
                && sensor[4] <= 2 + u8::from(fps13k)
            {
                settings.sensor_sleep_enabled = Some(sensor[0] == 1);
                settings.sensor_sleep = Some(seconds);
                settings.sensor_mode = Some(sensor[4]);
            }
        }
        if model.sensor_angle(firmware, performance) {
            let rotation = bus.read::<4>(READ, ANGLE)?;
            let angle = rotation[0] as i8;
            if checked_values(&rotation, 2, ANGLE).is_ok()
                && (-30..=30).contains(&angle)
                && rotation[2] <= 1
            {
                settings.angle = Some(angle);
                settings.angle_enabled = Some(rotation[2] == 1);
            }
        }
        if performance
            && model.long_range()
            && let Ok(range) = bus.read::<10>(GET_LONG_RANGE, 0)
            && range[0] <= 1
            && range[1..] == [0; 9]
        {
            settings.long_range = Some(range[0] == 1);
        }
        Ok(settings)
    }

    pub(super) fn validate_changes(&self, new: &Self) -> Result<()> {
        ensure!(
            self.fps13k == new.fps13k
                && self.angle.is_some() == new.angle.is_some()
                && self.sensor_mode.is_some() == new.sensor_mode.is_some()
                && self.long_range.is_some() == new.long_range.is_some(),
            tr("Options avancées incompatibles avec le profil lu.")
        );
        Ok(())
    }

    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.angle.is_some() == self.angle_enabled.is_some()
                && self.sensor_mode.is_some() == self.sensor_sleep.is_some()
                && self.sensor_mode.is_some() == self.sensor_sleep_enabled.is_some(),
            tr("Bloc de réglages avancés incomplet.")
        );
        ensure!(
            self.angle.is_none_or(|v| (-30..=30).contains(&v)),
            tr("Rotation du capteur hors limites (−30° à 30°).")
        );
        ensure!(
            self.sensor_mode
                .is_none_or(|v| v <= 2 + u8::from(self.fps13k)),
            tr("Mode du capteur invalide")
        );
        ensure!(
            self.sensor_sleep
                .is_none_or(|v| SENSOR_SLEEP_TIMES.contains(&v)),
            tr("Délai de veille du capteur invalide.")
        );
        Ok(())
    }

    pub(super) fn write_changes(&self, bus: &mut impl Bus, new: &Self) -> Result<()> {
        if let (Some(enabled), Some(seconds), Some(mode)) = new.performance()
            && self.performance() != new.performance()
        {
            let [e, ec] = pair(enabled as u8);
            let [t, tc] = pair((seconds / 10) as u8);
            let [m, mc] = pair(mode);
            bus.write_checked(PERFORMANCE, [e, ec, t, tc, m, mc])?;
        }
        if let (Some(angle), Some(enabled)) = (new.angle, new.angle_enabled)
            && (self.angle != new.angle || self.angle_enabled != new.angle_enabled)
        {
            let [a, ac] = pair(angle as u8);
            let [e, ec] = pair(enabled as u8);
            bus.write_checked(ANGLE, [a, ac, e, ec])?;
        }
        if let Some(enabled) = new.long_range
            && self.long_range != new.long_range
        {
            let mut data = [0; 10];
            data[0] = enabled as u8;
            bus.exchange(frame(SET_LONG_RANGE, 0, data.len(), &data))?;
            ensure!(
                bus.read::<10>(GET_LONG_RANGE, 0)? == data,
                tr("Mode longue portée non confirmé.")
            );
        }
        Ok(())
    }

    fn performance(&self) -> (Option<bool>, Option<u16>, Option<u8>) {
        (
            self.sensor_sleep_enabled,
            self.sensor_sleep,
            self.sensor_mode,
        )
    }
}
