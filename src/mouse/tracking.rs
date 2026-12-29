use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Bus, Model, READ, Sensor, checked_values, checksum, pair, record};
use crate::i18n::tr;

const DYNAMIC: u16 = 6960;
const POINTS: u16 = 6964;
const CENTER: u16 = 6984;
const CENTER_V2: u16 = 6992;

pub const CUSTOM: u8 = 3;
pub const MAX_SPEED: u8 = 250;
pub const MIN_GAIN: u16 = 10;
pub const MAX_GAIN: u16 = 600;

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tracking {
    pub dynamic: Option<Dynamic>,
    pub center: Option<Center>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dynamic {
    pub enabled: bool,
    pub mode: u8,
    // The device retains the custom curve even when a preset is selected.
    pub points: [Point; 5],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub speed: u8,
    pub gain: u16, // hundredths of the base sensitivity
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Center {
    pub enabled: bool,
    pub x: Option<i8>, // v1 has no horizontal axis
    pub y: i8,         // positive towards the front on both versions
}

fn center_address(model: Model) -> Option<u16> {
    if model.sensor != Sensor::Paw3955Master {
        return None;
    }
    // Explicit Compx allowlist: neither MAG (2/134, 2/135) exposes these controls.
    match model.id {
        [1, 80] => Some(CENTER_V2),
        [
            1,
            30 | 31 | 39 | 40 | 42 | 45..=55 | 58..=64 | 66 | 67 | 71 | 75 | 76 | 90 | 91,
        ]
        | [2, 129] => Some(CENTER),
        _ => None,
    }
}

impl Tracking {
    pub fn read(bus: &mut impl Bus, model: Model) -> Result<Self> {
        let Some(address) = center_address(model) else {
            return Ok(Self::default());
        };
        Ok(Self {
            dynamic: Dynamic::read(bus)?,
            center: Center::read(bus, address)?,
        })
    }

    pub(crate) fn matches_model(&self, model: Model) -> bool {
        center_address(model)
            .is_some_and(|address| self.center.is_none_or(|center| center.address() == address))
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.dynamic.is_none_or(Dynamic::valid),
            tr("Courbe de sensibilité dynamique invalide.")
        );
        ensure!(
            self.center.is_none_or(Center::valid),
            tr("Décalage du capteur hors limites (−100 à 100).")
        );
        Ok(())
    }

    pub fn validate_changes(&self, new: &Self) -> Result<()> {
        self.validate()?;
        new.validate()?;
        ensure!(
            self.dynamic.is_some() == new.dynamic.is_some()
                && self.center.map(Center::address) == new.center.map(Center::address),
            tr("Options de suivi incompatibles avec le profil lu.")
        );
        Ok(())
    }

    pub fn write_changes(&self, bus: &mut impl Bus, new: &Self) -> Result<()> {
        self.validate_changes(new)?;
        if let (Some(old), Some(next)) = (self.dynamic, new.dynamic)
            && old != next
        {
            old.write_changes(bus, next)?;
        }
        if let Some(center) = new.center
            && self.center != new.center
        {
            center.write(bus)?;
        }
        Ok(())
    }
}

impl Dynamic {
    pub fn speed_bounds(&self, i: usize) -> (u8, u8) {
        if i == 0 {
            return (0, 0);
        }
        let min = (2 * i as u8).max(self.points[i - 1].speed.saturating_add(1));
        let max = self.points.get(i + 1).map_or(MAX_SPEED, |next| {
            MAX_SPEED.min(next.speed.saturating_sub(1))
        });
        (min, max)
    }

    fn valid(self) -> bool {
        self.mode <= CUSTOM
            && self.points.iter().enumerate().all(|(i, point)| {
                let (min, max) = self.speed_bounds(i);
                (min..=max).contains(&point.speed) && (MIN_GAIN..=MAX_GAIN).contains(&point.gain)
            })
    }

    fn read(bus: &mut impl Bus) -> Result<Option<Self>> {
        let header = bus.read::<4>(READ, DYNAMIC)?;
        if checked_values(&header, 2, DYNAMIC).is_err() || header[0] > 1 || header[2] > CUSTOM {
            return Ok(None);
        }
        let mut points = [Point::default(); 5];
        for (i, point) in points.iter_mut().enumerate() {
            let data = bus.read::<4>(READ, POINTS + 4 * i as u16)?;
            if checksum(&data) != 0 {
                return Ok(None);
            }
            point.speed = data[2];
            point.gain = u16::from_le_bytes([data[0], data[1]]);
        }
        let curve = Self {
            enabled: header[0] == 1,
            mode: header[2],
            points,
        };
        Ok(curve.valid().then_some(curve))
    }

    fn write_changes(self, bus: &mut impl Bus, new: Self) -> Result<()> {
        // Move left from the low end and right from the high end, so the curve
        // stays ordered even between individual confirmed writes.
        let indices = 0..new.points.len();
        let moves_right = |&i: &usize| new.points[i].speed > self.points[i].speed;
        let left = indices.clone().filter(|i| !moves_right(i));
        let right = indices.rev().filter(moves_right);
        for i in left.chain(right) {
            let point = new.points[i];
            if point != self.points[i] {
                let [lo, hi] = point.gain.to_le_bytes();
                bus.write_checked(POINTS + 4 * i as u16, record([lo, hi, point.speed]))?;
            }
        }
        if self.enabled != new.enabled || self.mode != new.mode {
            let [on, check] = pair(new.enabled as u8);
            let [mode, crc] = pair(new.mode);
            bus.write_checked(DYNAMIC, [on, check, mode, crc])?;
        }
        Ok(())
    }
}

impl Center {
    fn address(self) -> u16 {
        if self.x.is_some() { CENTER_V2 } else { CENTER }
    }

    fn valid(self) -> bool {
        (-100..=100).contains(&self.y) && self.x.is_none_or(|x| (-100..=100).contains(&x))
    }

    fn read(bus: &mut impl Bus, address: u16) -> Result<Option<Self>> {
        let center = if address == CENTER_V2 {
            let data = bus.read::<5>(READ, address)?;
            if data[0] > 1 || checksum(&data[..2]) != 0 || checksum(&data[2..]) != 0 {
                return Ok(None);
            }
            let Some(y) = (data[3] as i8).checked_neg() else {
                return Ok(None);
            };
            Self {
                enabled: data[0] == 1,
                x: Some(data[2] as i8),
                y,
            }
        } else {
            let data = bus.read::<4>(READ, address)?;
            if data[0] > 1 || data[2] > 200 || checked_values(&data, 2, address).is_err() {
                return Ok(None);
            }
            let y = if data[2] <= 100 {
                data[2] as i8
            } else {
                -((data[2] - 100) as i8)
            };
            Self {
                enabled: data[0] == 1,
                x: None,
                y,
            }
        };
        Ok(center.valid().then_some(center))
    }

    fn write(self, bus: &mut impl Bus) -> Result<()> {
        let [on, check] = pair(self.enabled as u8);
        if let Some(x) = self.x {
            let xy = [x as u8, (-self.y) as u8];
            bus.write_checked(CENTER_V2, [on, check, xy[0], xy[1], checksum(&xy)])
        } else {
            let position = if self.y < 0 {
                100 + self.y.unsigned_abs()
            } else {
                self.y as u8
            };
            let [value, crc] = pair(position);
            bus.write_checked(CENTER, [on, check, value, crc])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::{Frame, WRITE, models::MODELS};

    const MINI: [u8; 2] = [1, 31];
    const ARC: [u8; 2] = [1, 80];

    struct Sim {
        bytes: [u8; 38],
        requests: Vec<(u8, u16, usize)>,
        ignore_writes: bool,
    }

    impl Sim {
        fn new() -> Self {
            Self {
                bytes: [
                    1, 84, 3, 82, // switch, custom mode
                    100, 0, 0, 241, 150, 0, 10, 181, 200, 0, 20, 121, 44, 1, 30, 10, 88, 2, 40,
                    211, 0, 85, 101, 240, // v1: one step back
                    13, 72, 4, 81, // unrelated debounce settings
                    1, 84, 236, 231, 130, // v2: left 20, forward 25
                    0xa5,
                ],
                requests: Vec::new(),
                ignore_writes: false,
            }
        }

        fn load(&mut self, id: [u8; 2]) -> Tracking {
            Tracking::read(self, Model::try_from(id).unwrap()).unwrap()
        }
    }

    impl Bus for Sim {
        fn exchange(&mut self, mut p: Frame) -> Result<Option<Frame>> {
            let addr = u16::from_be_bytes([p[3], p[4]]);
            let start = usize::from(addr - DYNAMIC);
            let n = usize::from(p[5]);
            self.requests.push((p[1], addr, n));
            let bytes = &mut self.bytes[start..start + n];
            match p[1] {
                READ => {
                    p[6..6 + n].copy_from_slice(bytes);
                    p[16] = checksum(&p[..16]);
                    Ok(Some(p))
                }
                WRITE => {
                    if !self.ignore_writes {
                        bytes.copy_from_slice(&p[6..6 + n]);
                    }
                    Ok(None)
                }
                _ => panic!("unexpected command"),
            }
        }
    }

    #[test]
    fn only_listed_masters_access_their_own_layout() {
        let mut supported = 0;
        for &model in MODELS {
            let mut bus = Sim::new();
            let settings = Tracking::read(&mut bus, model).unwrap();
            if model.sensor != Sensor::Paw3955Master || matches!(model.id, [2, 134 | 135]) {
                assert_eq!(settings, Tracking::default());
                assert!(bus.requests.is_empty());
                continue;
            }
            supported += 1;
            let v2 = model.id == ARC;
            assert_eq!(settings.center.unwrap().x.is_some(), v2);
            assert_eq!(
                settings.dynamic.unwrap().points[4],
                Point {
                    speed: 40,
                    gain: 600
                }
            );
            assert_eq!(bus.requests.len(), 7);
            for i in 0..6 {
                assert_eq!(bus.requests[i], (READ, 6960 + 4 * i as u16, 4));
            }
            assert_eq!(
                bus.requests[6],
                if v2 { (READ, 6992, 5) } else { (READ, 6984, 4) }
            );
        }
        assert_eq!(supported, 32);
        let mut unknown = Model::try_from(MINI).unwrap();
        unknown.id = [1, 92];
        let mut bus = Sim::new();
        assert_eq!(
            Tracking::read(&mut bus, unknown).unwrap(),
            Tracking::default()
        );
        assert!(bus.requests.is_empty());
    }

    #[test]
    fn bad_blocks_disable_only_the_affected_feature() {
        for i in [1, 3, 7, 11, 15, 19, 23, 25, 27, 33, 36] {
            let mut bus = Sim::new();
            bus.bytes[i] ^= 1;
            let settings = bus.load(if i >= 32 { ARC } else { MINI });
            assert_eq!(settings.dynamic.is_none(), i < 24);
            assert_eq!(settings.center.is_none(), i >= 24);
            settings.validate().unwrap();
        }
        for (i, value) in [(0, 2), (2, 4), (24, 2), (26, 201), (32, 2)] {
            let mut bus = Sim::new();
            bus.bytes[i..i + 2].copy_from_slice(&pair(value));
            let settings = bus.load(if i >= 32 { ARC } else { MINI });
            assert_eq!(settings.dynamic.is_none(), i < 24);
            assert_eq!(settings.center.is_none(), i >= 24);
        }
        for [x, y] in [[101, 0], [0, 128], [0, 155]] {
            let mut bus = Sim::new();
            bus.bytes[34..37].copy_from_slice(&[x, y, checksum(&[x, y])]);
            assert!(bus.load(ARC).center.is_none());
        }
        let mut bus = Sim::new();
        bus.bytes.fill(0xff);
        assert_eq!(bus.load(ARC), Tracking::default());
    }

    #[test]
    fn invalid_points_are_not_clamped_or_repaired() {
        for (i, speed, gain) in [
            (0, 1, 100u16),
            (1, 1, 100),
            (1, 20, 100),
            (3, 19, 100),
            (4, 251, 100),
            (0, 0, 9),
            (4, 40, 601),
        ] {
            let mut bus = Sim::new();
            let start = 4 + 4 * i;
            let [lo, hi] = gain.to_le_bytes();
            bus.bytes[start..start + 4].copy_from_slice(&record([lo, hi, speed]));
            assert!(bus.load(MINI).dynamic.is_none());
        }
    }

    #[test]
    fn writes_only_changed_records_and_keeps_custom_points_across_modes() {
        let mut bus = Sim::new();
        let old = bus.load(MINI);
        bus.requests.clear();
        old.write_changes(&mut bus, &old).unwrap();
        assert!(bus.requests.is_empty());
        let mut changed = old.clone();
        changed.dynamic.as_mut().unwrap().points[2].gain = 512;
        old.write_changes(&mut bus, &changed).unwrap();
        assert_eq!(bus.requests, [(WRITE, 6972, 4), (READ, 6972, 4)]);
        assert_eq!(bus.bytes[12..16], [0, 2, 20, 63]);
        assert_eq!(bus.load(MINI), changed);
        for mode in [0, 1, 2, 3] {
            let mut next = changed.clone();
            next.dynamic.as_mut().unwrap().mode = mode;
            bus.requests.clear();
            changed.write_changes(&mut bus, &next).unwrap();
            assert_eq!(bus.requests, [(WRITE, 6960, 4), (READ, 6960, 4)]);
            assert_eq!(bus.load(MINI), next);
            changed = next;
        }
    }

    #[test]
    fn both_center_encodings_round_trip_and_leave_neighbors_alone() {
        for id in [MINI, ARC] {
            let mut bus = Sim::new();
            let mut old = bus.load(id);
            let initial = old.center.unwrap();
            if id == MINI {
                assert_eq!((initial.x, initial.y), (None, -1));
            } else {
                assert_eq!((initial.x, initial.y), (Some(-20), 25));
            }
            for y in -100i8..=100 {
                let mut next = old.clone();
                let center = next.center.as_mut().unwrap();
                center.enabled = true;
                center.y = y;
                center.x = initial.x.map(|_| y);
                old.write_changes(&mut bus, &next).unwrap();
                let mut expected = Sim::new().bytes;
                if id == MINI {
                    let code = if y >= 0 {
                        y as u8
                    } else {
                        (100 - i16::from(y)) as u8
                    };
                    expected[24..28].copy_from_slice(&[1, 84, code, 85u8.wrapping_sub(code)]);
                } else {
                    expected[32..37].copy_from_slice(&[1, 84, y as u8, (-y) as u8, 85]);
                }
                assert_eq!(bus.bytes, expected);
                assert_eq!(bus.load(id), next);
                old = next;
            }
        }
    }

    #[test]
    fn rejects_incompatible_or_invalid_presets_before_any_write() {
        let mut bus = Sim::new();
        let old = bus.load(MINI);
        let arc = bus.load(ARC);
        bus.requests.clear();
        let mut bad = old.clone();
        bad.dynamic.as_mut().unwrap().enabled = false;
        bad.center.as_mut().unwrap().y = -128;
        for next in [Tracking::default(), arc, bad] {
            assert!(old.write_changes(&mut bus, &next).is_err());
            assert!(next.write_changes(&mut bus, &old).is_err());
        }
        let mut json = serde_json::to_value(&old).unwrap();
        assert_eq!(
            serde_json::from_value::<Tracking>(json.clone()).unwrap(),
            old
        );
        json["dynamic"]["points"][0]["extra"] = true.into();
        assert!(serde_json::from_value::<Tracking>(json).is_err());
        assert!(bus.requests.is_empty());
    }

    #[test]
    fn custom_bounds_hold_for_presets_and_edits() {
        let mut bus = Sim::new();
        let mut settings = bus.load(MINI);
        let curve = settings.dynamic.as_mut().unwrap();
        curve.mode = 0;
        for (i, p) in curve.points.iter_mut().enumerate() {
            p.speed = 2 * i as u8;
            p.gain = 10;
        }
        assert!(curve.valid());
        assert_eq!(curve.speed_bounds(0), (0, 0));
        assert_eq!(curve.speed_bounds(2), (4, 5));
        assert_eq!(curve.speed_bounds(4), (8, 250));
        curve.points[2].speed = 3;
        assert!(settings.validate().is_err());
    }

    #[test]
    fn unconfirmed_curve_stops_before_activation() {
        let mut bus = Sim::new();
        bus.bytes[..4].copy_from_slice(&[0, 85, 1, 84]);
        let old = bus.load(MINI);
        let mut new = old.clone();
        let curve = new.dynamic.as_mut().unwrap();
        curve.mode = CUSTOM;
        curve.enabled = true;
        for (point, speed) in curve.points.iter_mut().zip([0, 65, 130, 195, 250]) {
            point.speed = speed;
        }
        bus.requests.clear();
        bus.ignore_writes = true;
        assert!(old.write_changes(&mut bus, &new).is_err());
        assert_eq!(bus.requests, [(WRITE, 6980, 4), (READ, 6980, 4)]);
        bus.ignore_writes = false;
        old.write_changes(&mut bus, &new).unwrap();
        assert_eq!(bus.load(MINI), new);
    }
}
