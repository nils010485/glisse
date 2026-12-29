use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Bus, MAX_STAGES, READ, checked_values, checksum, record};
use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensor {
    Paw3311,
    Paw3395Se,
    Paw3395,
    Paw3395Ultra,
    Paw3950,
    Paw3950Dm,
    Paw3950Ultra,
    Paw3955Master,
}

impl Sensor {
    pub fn name(self) -> &'static str {
        match self {
            Self::Paw3311 => "PAW3311",
            Self::Paw3395Se => "PAW3395SE",
            Self::Paw3395 => "PAW3395",
            Self::Paw3395Ultra => "PAW3395 Ultra",
            Self::Paw3950 => "PAW3950",
            Self::Paw3950Dm => "PAW3950DM",
            Self::Paw3950Ultra => "PAW3950 Ultra",
            Self::Paw3955Master => "PAW3955 Master",
        }
    }

    pub fn min_dpi(self) -> u16 {
        match self {
            Self::Paw3311 | Self::Paw3395Se => 200,
            Self::Paw3395 | Self::Paw3395Ultra => 100,
            Self::Paw3950 | Self::Paw3950Dm => 50,
            Self::Paw3950Ultra => 10,
            Self::Paw3955Master => 1,
        }
    }

    pub fn max_dpi(self) -> u16 {
        match self {
            Self::Paw3311 => 15_000,
            Self::Paw3395Se => 18_000,
            Self::Paw3395 | Self::Paw3395Ultra => 30_000,
            Self::Paw3950 | Self::Paw3950Dm => 36_000,
            Self::Paw3950Ultra => 42_000,
            Self::Paw3955Master => 50_000,
        }
    }

    pub fn lift_count(self) -> u8 {
        match self {
            Self::Paw3311 => 0,
            Self::Paw3395Se | Self::Paw3395 | Self::Paw3395Ultra => 2,
            Self::Paw3950 | Self::Paw3950Dm => 3,
            Self::Paw3950Ultra | Self::Paw3955Master => 11,
        }
    }

    fn step_above(self, dpi: u16) -> u16 {
        match self {
            Self::Paw3311 => 100,
            Self::Paw3395Se if dpi >= 10_000 => 100,
            Self::Paw3950Ultra if dpi < 10_000 => 10,
            Self::Paw3955Master if dpi < 40_000 => 1,
            Self::Paw3955Master => 2,
            _ if dpi >= 30_000 => 100,
            _ => 50,
        }
    }

    pub fn snap(self, dpi: u16) -> u16 {
        let dpi = dpi.clamp(self.min_dpi(), self.max_dpi());
        let step = self.step_above(dpi);
        (dpi + step / 2) / step * step
    }

    pub fn next(self, dpi: u16, steps: i32) -> u16 {
        let mut dpi = self.snap(dpi);
        let limit = if steps < 0 {
            self.min_dpi()
        } else {
            self.max_dpi()
        };
        for _ in 0..steps.unsigned_abs() {
            if dpi == limit {
                break;
            }
            if steps < 0 {
                dpi -= self.step_above(dpi - 1);
            } else {
                dpi += self.step_above(dpi);
            }
        }
        dpi
    }

    pub fn valid(self, dpi: u16) -> bool {
        self.snap(dpi) == dpi
    }

    fn address(self, index: usize) -> Result<u16> {
        ensure!(index < MAX_STAGES, tr("Palier actif invalide"));
        Ok(match self {
            Self::Paw3955Master => 6912 + 6 * index as u16,
            _ => 12 + 4 * index as u16,
        })
    }

    fn encode_axis(self, dpi: u16) -> (u16, u8) {
        let double = match self {
            Self::Paw3311 | Self::Paw3395Se => dpi > 10_000,
            Self::Paw3955Master => dpi >= 40_000,
            _ => dpi > 30_000,
        };
        let base = if double { dpi / 2 } else { dpi };
        let flag = u8::from(double);
        match self {
            Self::Paw3311 | Self::Paw3395Se => {
                let n = base / 50;
                let code = if n == 6 { 6 } else { (20 * n - 1) / 17 };
                (code, flag << 1)
            }
            Self::Paw3950Ultra if base <= 10_000 => (base / 10 - 1, 0),
            Self::Paw3950Ultra => ((base - 10_050) / 50, 2 | flag),
            Self::Paw3955Master => (base - 1, flag),
            _ => (base / 50 - 1, flag),
        }
    }

    fn decode_axis(self, raw: u16, flags: u8) -> Result<u16> {
        let code = u32::from(raw);
        let factor = 1 + u32::from(flags & 1);
        let value = match self {
            Self::Paw3311 | Self::Paw3395Se => {
                (17 * code / 20 + 1) * if flags == 2 { 100 } else { 50 }
            }
            Self::Paw3950Ultra if flags & 2 == 0 => (code + 1) * 10,
            Self::Paw3950Ultra => (10_050 + 50 * code) * factor,
            Self::Paw3955Master => (code + 1) * factor,
            _ => (code + 1) * 50 * factor,
        };
        let dpi = u16::try_from(value).context(tr("DPI hors limites"))?;
        ensure!(self.valid(dpi), tr("DPI hors limites"));
        ensure!(self.encode_axis(dpi) == (raw, flags), tr("DPI invalides"));
        Ok(dpi)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dpi {
    pub x: u16,
    pub y: u16,
}

impl Dpi {
    pub fn read(bus: &mut impl Bus, sensor: Sensor, index: usize) -> Result<Self> {
        let addr = sensor.address(index)?;
        let (x, y, flags) = if sensor == Sensor::Paw3955Master {
            let data = bus.read::<6>(READ, addr)?;
            checked_values(&data, 6, addr)?;
            let [xl, xh, yl, yh, flags, _] = data;
            ([xl, xh], [yl, yh], flags)
        } else {
            let data = bus.read::<4>(READ, addr)?;
            checked_values(&data, 4, addr)?;
            let [xl, yl, flags, _] = data;
            ([xl, (flags >> 2) & 3], [yl, flags >> 6], flags & 0x33)
        };
        Ok(Self {
            x: sensor.decode_axis(u16::from_le_bytes(x), flags & 0x0f)?,
            y: sensor.decode_axis(u16::from_le_bytes(y), flags >> 4)?,
        })
    }

    pub fn write(self, bus: &mut impl Bus, sensor: Sensor, index: usize) -> Result<()> {
        let addr = sensor.address(index)?;
        ensure!(
            sensor.valid(self.x) && sensor.valid(self.y),
            tr("DPI invalides")
        );
        let (x, xf) = sensor.encode_axis(self.x);
        let (y, yf) = sensor.encode_axis(self.y);
        let [xl, xh] = x.to_le_bytes();
        let [yl, yh] = y.to_le_bytes();
        let flags = xf | (yf << 4);
        if sensor == Sensor::Paw3955Master {
            let mut data = [xl, xh, yl, yh, flags, 0];
            data[5] = checksum(&data[..5]);
            bus.write_checked(addr, data)
        } else {
            bus.write_checked(addr, record([xl, yl, flags | (xh << 2) | (yh << 6)]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Frame, WRITE, frame};
    use super::Sensor::*;
    use super::*;

    const SENSORS: [(Sensor, &str, u8); 8] = [
        (Paw3311, "PAW3311", 0),
        (Paw3395Se, "PAW3395SE", 2),
        (Paw3395, "PAW3395", 2),
        (Paw3395Ultra, "PAW3395 Ultra", 2),
        (Paw3950, "PAW3950", 3),
        (Paw3950Dm, "PAW3950DM", 3),
        (Paw3950Ultra, "PAW3950 Ultra", 11),
        (Paw3955Master, "PAW3955 Master", 11),
    ];

    fn grid(sensor: Sensor) -> Vec<u16> {
        let ranges: &[(u16, u16, usize)] = match sensor {
            Paw3311 => &[(200, 15_000, 100)],
            Paw3395Se => &[(200, 10_000, 50), (10_100, 18_000, 100)],
            Paw3395 | Paw3395Ultra => &[(100, 30_000, 50)],
            Paw3950 | Paw3950Dm => &[(50, 30_000, 50), (30_100, 36_000, 100)],
            Paw3950Ultra => &[
                (10, 10_000, 10),
                (10_050, 30_000, 50),
                (30_100, 42_000, 100),
            ],
            Paw3955Master => &[(1, 39_999, 1), (40_000, 50_000, 2)],
        };
        ranges
            .iter()
            .flat_map(|&(min, max, step)| (min..=max).step_by(step))
            .collect()
    }

    #[derive(Default)]
    struct Stage {
        bytes: [u8; 6],
        requests: Vec<Frame>,
        ignore_writes: bool,
    }

    impl Bus for Stage {
        fn exchange(&mut self, mut p: Frame) -> Result<Option<Frame>> {
            self.requests.push(p);
            let len = usize::from(p[5]);
            match p[1] {
                READ => {
                    p[6..6 + len].copy_from_slice(&self.bytes[..len]);
                    p[16] = checksum(&p[..16]);
                    Ok(Some(p))
                }
                WRITE => {
                    if !self.ignore_writes {
                        self.bytes[..len].copy_from_slice(&p[6..6 + len]);
                    }
                    Ok(None)
                }
                _ => panic!(),
            }
        }
    }

    #[test]
    fn ranges_and_nearest_dpi_for_every_input() {
        for (sensor, name, lift) in SENSORS {
            let values = grid(sensor);
            let last = values.len() - 1;
            assert_eq!(sensor.name(), name);
            assert_eq!(sensor.lift_count(), lift);
            assert_eq!(sensor.min_dpi(), values[0]);
            assert_eq!(sensor.max_dpi(), values[last]);
            for dpi in 0..=u16::MAX {
                let i = values.partition_point(|&v| v < dpi);
                let lo = values[i.saturating_sub(1)];
                let hi = values[i.min(last)];
                let nearest = if dpi.abs_diff(lo) < dpi.abs_diff(hi) {
                    lo
                } else {
                    hi
                };
                assert_eq!(sensor.snap(dpi), nearest, "{name} {dpi}");
                assert_eq!(sensor.valid(dpi), nearest == dpi, "{name} {dpi}");
            }
        }
    }

    #[test]
    fn stepping_crosses_each_boundary_in_both_directions() {
        for (sensor, name, _) in SENSORS {
            let values = grid(sensor);
            let last = values.len() - 1;
            for (i, &dpi) in values.iter().enumerate() {
                for steps in -10..=10 {
                    let j = i.saturating_add_signed(steps as isize).min(last);
                    assert_eq!(sensor.next(dpi, steps), values[j], "{name} {dpi} {steps}");
                }
            }
            assert_eq!(sensor.next(u16::MAX, i32::MIN), values[0]);
            assert_eq!(sensor.next(0, i32::MAX), values[last]);
            assert_eq!(sensor.next(values[last] - 1, 0), values[last]);
        }
    }

    #[test]
    fn known_records_at_every_stage_and_corrupt_checksums() {
        fn check(sensor: Sensor, x: u16, y: u16, bytes: &[u8]) {
            for index in 0..MAX_STAGES {
                let addr = match sensor {
                    Paw3955Master => 6912 + 6 * index as u16,
                    _ => 12 + 4 * index as u16,
                };
                let mut bus = Stage::default();
                let dpi = Dpi { x, y };
                dpi.write(&mut bus, sensor, index).unwrap();
                assert_eq!(Dpi::read(&mut bus, sensor, index).unwrap(), dpi);
                let write = frame(WRITE, addr, bytes.len(), bytes);
                let read = frame(READ, addr, bytes.len(), &[]);
                assert_eq!(bus.requests, [write, read, read]);
                bus.bytes[bytes.len() - 1] ^= 1;
                assert!(Dpi::read(&mut bus, sensor, index).is_err());
                assert_eq!(bus.requests[3..], [read]);
            }
        }

        check(Paw3311, 200, 15_000, &[4, 176, 0x20, 129]);
        check(Paw3311, 10_100, 300, &[118, 6, 0x02, 215]);
        check(Paw3395Se, 300, 350, &[6, 8, 0, 71]);
        check(Paw3395Se, 10_000, 10_100, &[235, 118, 0x20, 212]);
        check(Paw3395Se, 18_000, 250, &[211, 5, 0x02, 123]);
        check(Paw3395, 100, 30_000, &[1, 87, 0x80, 125]);
        check(Paw3395Ultra, 400, 400, &[7, 7, 0, 71]);
        check(Paw3395Ultra, 30_000, 12_850, &[87, 0, 0x48, 182]);
        check(Paw3950, 50, 36_000, &[0, 103, 0x50, 158]);
        check(Paw3950Dm, 30_100, 30_000, &[44, 87, 0x85, 77]);
        check(Paw3950Ultra, 10_000, 10_050, &[231, 0, 0x2c, 66]);
        check(Paw3950Ultra, 30_000, 30_100, &[143, 100, 0x36, 44]);
        check(Paw3950Ultra, 42_000, 10, &[219, 0, 0x03, 119]);
        check(Paw3955Master, 39_999, 40_000, &[62, 156, 31, 78, 0x10, 254]);
        check(Paw3955Master, 50_000, 1, &[167, 97, 0, 0, 0x01, 76]);
        check(Paw3955Master, 40_000, 50_000, &[31, 78, 167, 97, 0x11, 207]);
    }

    #[test]
    fn every_valid_value_round_trips_on_both_axes() {
        for (sensor, name, _) in SENSORS {
            let mut bus = Stage::default();
            let values = grid(sensor);
            for (&x, &y) in values.iter().zip(values.iter().rev()) {
                let dpi = Dpi { x, y };
                dpi.write(&mut bus, sensor, 0).unwrap();
                assert_eq!(Dpi::read(&mut bus, sensor, 0).unwrap(), dpi, "{name}");
                bus.requests.clear();
            }
        }
    }

    #[test]
    fn malformed_records_with_valid_checksums_are_rejected() {
        fn reject(sensor: Sensor, data: &[u8]) {
            let mut bus = Stage::default();
            bus.bytes[..data.len()].copy_from_slice(data);
            bus.bytes[data.len()] = checksum(data);
            assert!(
                Dpi::read(&mut bus, sensor, 0).is_err(),
                "{sensor:?} {data:?}"
            );
            assert_eq!(bus.requests.len(), 1);
            assert_eq!(bus.requests[0][1], READ);
        }

        reject(Paw3311, &[5, 4, 0]);
        reject(Paw3311, &[118, 6, 1]);
        reject(Paw3395Se, &[4, 7, 0]);
        reject(Paw3395, &[0, 1, 0]);
        reject(Paw3395Ultra, &[1, 88, 0x80]);
        reject(Paw3950, &[104, 0, 5]);
        reject(Paw3950Dm, &[0, 0, 0x20]);
        reject(Paw3950Ultra, &[232, 0, 0x0c]);
        reject(Paw3950Ultra, &[220, 0, 3]);
        reject(Paw3955Master, &[255, 255, 0, 0, 1]);
        reject(Paw3955Master, &[0, 0, 0, 0, 0x20]);
        reject(Paw3955Master, &[0, 0, 63, 156, 0]);
    }

    #[test]
    fn invalid_indices_and_axes_never_touch_the_bus() {
        for (sensor, _, _) in SENSORS {
            let mut bus = Stage::default();
            let min = sensor.min_dpi();
            let max = sensor.max_dpi();
            let dpi = Dpi { x: min, y: max };
            for index in [MAX_STAGES, usize::MAX] {
                assert!(Dpi::read(&mut bus, sensor, index).is_err());
                assert!(dpi.write(&mut bus, sensor, index).is_err());
            }
            for bad in [0, min - 1, max - 1, max + 1, u16::MAX] {
                assert!(Dpi { x: bad, ..dpi }.write(&mut bus, sensor, 0).is_err());
                assert!(Dpi { y: bad, ..dpi }.write(&mut bus, sensor, 0).is_err());
            }
            assert!(bus.requests.is_empty());
        }
    }

    #[test]
    fn unconfirmed_writes_fail_without_retrying() {
        for (sensor, _, _) in SENSORS {
            let mut bus = Stage {
                ignore_writes: true,
                ..Stage::default()
            };
            let dpi = Dpi { x: 400, y: 800 };
            assert!(dpi.write(&mut bus, sensor, 0).is_err());
            assert_eq!(bus.requests.len(), 2);
            assert_eq!(bus.requests[0][1], WRITE);
            assert_eq!(bus.requests[1][1], READ);
        }
    }
}
