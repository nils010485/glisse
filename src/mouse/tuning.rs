use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Bus, Model, READ, checked_values, pair};
use crate::i18n::tr;

const BHOP: u16 = 6;
const BUTTON_MODE: u16 = 8;
const FAST_DELAY: u16 = 6988;
const DPI_TOGGLE: u8 = 0x80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub enabled: bool,
    pub delay_ms: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub dpi_toggle: Option<bool>,
    // Left and right have independent delay records. A bad record disables only its side.
    #[serde(default)]
    pub fast_trigger: [Option<Trigger>; 2],
    pub bhop_ms: Option<u16>,
}

fn supports_bhop(model: Model, firmware: &str) -> bool {
    match model.id {
        [1, 26] | [2, 129] => false,
        [1, _] => true,
        // Both MAG models gained the filter at 1.00. Require a valid version and CRC.
        [2, 134 | 135] => firmware.split_once('.').is_some_and(|(major, minor)| {
            (1..=2).contains(&major.len())
                && !major.starts_with('0')
                && minor.len() == 2
                && major
                    .bytes()
                    .chain(minor.bytes())
                    .all(|b| b.is_ascii_digit())
        }),
        _ => false,
    }
}

impl Tuning {
    pub fn read(bus: &mut impl Bus, model: Model, firmware: &str) -> Result<Self> {
        let mut tuning = Self::default();
        if supports_bhop(model, firmware) {
            let data = bus.read::<2>(READ, BHOP)?;
            if data == pair(data[0]) && matches!(data[0], 0 | 10..=100) {
                tuning.bhop_ms = Some(u16::from(data[0]) * 10);
            }
        }

        // These are opt-ins by CID/MID, not properties of the sensor or button count.
        let dpi = matches!(model.id, [1, 42 | 45..=47 | 55 | 58..=64 | 75 | 76 | 90]);
        let fast = model.id == [1, 63];
        if !dpi && !fast {
            return Ok(tuning);
        }
        let mode = bus.read::<2>(READ, BUTTON_MODE)?;
        if mode != pair(mode[0]) {
            return Ok(tuning);
        }
        if dpi
            && (model.id != [1, 55]
                || super::models::version(firmware).is_some_and(|v| v >= (1, 0)))
        {
            tuning.dpi_toggle = Some(mode[0] & DPI_TOGGLE != 0);
        }
        if fast {
            let delays = bus.read::<4>(READ, FAST_DELAY)?;
            for (i, &data) in delays.as_chunks::<2>().0.iter().enumerate() {
                if data == pair(data[0]) && data[0] <= 20 {
                    tuning.fast_trigger[i] = Some(Trigger {
                        enabled: mode[0] & (1 << i) != 0,
                        delay_ms: data[0],
                    });
                }
            }
        }
        Ok(tuning)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.fast_trigger.iter().flatten().all(|t| t.delay_ms <= 20),
            tr("Délai de déclenchement hors limites (0 à 20 ms).")
        );
        ensure!(
            self.bhop_ms
                .is_none_or(|ms| ms == 0 || ((100..=1000).contains(&ms) && ms.is_multiple_of(10))),
            tr("Délai de confirmation de la molette invalide.")
        );
        Ok(())
    }

    // Only the supported bits belong to a preset. Never serialize the raw mode byte.
    fn mode(&self) -> (u8, u8) {
        let mut mask = 0;
        let mut bits = 0;
        if let Some(on) = self.dpi_toggle {
            mask |= DPI_TOGGLE;
            bits |= u8::from(on) * DPI_TOGGLE;
        }
        for (i, side) in self.fast_trigger.iter().enumerate() {
            if let Some(t) = side {
                mask |= 1 << i;
                bits |= u8::from(t.enabled) << i;
            }
        }
        (mask, bits)
    }

    pub fn validate_changes(&self, new: &Self) -> Result<()> {
        new.validate()?;
        ensure!(
            self.mode().0 == new.mode().0 && self.bhop_ms.is_some() == new.bhop_ms.is_some(),
            tr("Options de clic ou de molette incompatibles avec la souris.")
        );
        Ok(())
    }

    pub fn write_changes(&self, bus: &mut impl Bus, new: &Self) -> Result<()> {
        self.validate_changes(new)?;
        let (mask, before) = self.mode();
        let (_, after) = new.mode();
        let mode = if before != after {
            let data = bus.read::<2>(READ, BUTTON_MODE)?;
            checked_values(&data, 2, BUTTON_MODE)?;
            ensure!(
                data[0] & mask == before,
                tr("Mode des boutons modifié depuis la lecture.")
            );
            Some((data[0] & !mask) | after)
        } else {
            None
        };
        for (i, side) in new.fast_trigger.iter().enumerate() {
            if let (Some(old), Some(next)) = (self.fast_trigger[i], side)
                && old.delay_ms != next.delay_ms
            {
                bus.write_checked(FAST_DELAY + 2 * i as u16, pair(next.delay_ms))?;
            }
        }
        if let Some(value) = mode {
            bus.write_checked(BUTTON_MODE, pair(value))?;
        }
        if let Some(ms) = new.bhop_ms
            && self.bhop_ms != new.bhop_ms
        {
            bus.write_checked(BHOP, pair((ms / 10) as u8))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::{Frame, WRITE, checksum};

    struct Sim {
        memory: [u8; 6992],
        reads: Vec<u16>,
        writes: Vec<u16>,
        ignore_writes: bool,
    }

    impl Sim {
        fn new() -> Self {
            let mut sim = Self {
                memory: [0xff; 6992],
                reads: vec![],
                writes: vec![],
                ignore_writes: false,
            };
            sim.memory[6..10].copy_from_slice(&[0, 85, 0x55, 0]);
            sim.memory[6988..].copy_from_slice(&[0, 85, 20, 65]);
            sim
        }

        fn read_model(&mut self, id: [u8; 2], firmware: &str) -> Tuning {
            Tuning::read(self, Model::try_from(id).unwrap(), firmware).unwrap()
        }
    }

    impl Bus for Sim {
        fn exchange(&mut self, mut p: Frame) -> Result<Option<Frame>> {
            assert_eq!(checksum(&p), 0);
            let addr = u16::from_be_bytes([p[3], p[4]]);
            let start = usize::from(addr);
            let len = usize::from(p[5]);
            let data = &mut self.memory[start..start + len];
            match p[1] {
                READ => {
                    self.reads.push(addr);
                    p[6..6 + len].copy_from_slice(data);
                    p[16] = checksum(&p[..16]);
                    Ok(Some(p))
                }
                WRITE => {
                    assert_eq!(len, 2);
                    assert_eq!(checksum(&p[6..8]), 0);
                    self.writes.push(addr);
                    if !self.ignore_writes {
                        data.copy_from_slice(&p[6..8]);
                    }
                    Ok(None)
                }
                _ => panic!("Unexpected command"),
            }
        }
    }

    #[test]
    fn feature_flags_are_not_inferred_from_valid_bytes() {
        let mut sim = Sim::new();
        for id in [[2, 85], [1, 26], [2, 129]] {
            assert_eq!(sim.read_model(id, "2.01"), Tuning::default());
        }
        for id in [[2, 134], [2, 135]] {
            for fw in ["0.99", "", "bad", "1.xx", "1.00.0"] {
                assert_eq!(sim.read_model(id, fw), Tuning::default());
            }
        }
        assert!(sim.reads.is_empty());
        for id in [[2, 134], [2, 135], [1, 3], [1, 7]] {
            for fw in ["1.00", "2.01"] {
                let t = sim.read_model(id, fw);
                assert_eq!(t.bhop_ms, Some(0));
                assert_eq!(t.dpi_toggle, None);
                assert_eq!(t.fast_trigger, [None; 2]);
            }
        }
        for mid in [42, 45, 46, 47, 55, 58, 59, 60, 61, 62, 64, 75, 76, 90] {
            let t = sim.read_model([1, mid], "1.00");
            assert_eq!(t.dpi_toggle, Some(false));
            assert_eq!(t.fast_trigger, [None; 2]);
        }
        assert!(sim.reads.iter().all(|addr| matches!(addr, 6 | 8)));
        assert!(sim.writes.is_empty());
    }

    #[test]
    fn independent_delays_and_flags_write_only_changed_pairs() {
        let mut sim = Sim::new();
        let old = sim.read_model([1, 63], "1.00");
        assert_eq!(
            old.fast_trigger[0],
            Some(Trigger {
                enabled: true,
                delay_ms: 0
            })
        );
        assert_eq!(
            old.fast_trigger[1],
            Some(Trigger {
                enabled: false,
                delay_ms: 20
            })
        );
        old.write_changes(&mut sim, &old).unwrap();
        assert!(sim.writes.is_empty());
        let mut next = old.clone();
        next.fast_trigger[1] = Some(Trigger {
            enabled: true,
            delay_ms: 4,
        });
        old.write_changes(&mut sim, &next).unwrap();
        assert_eq!(sim.writes, [6990, 8]);
        assert_eq!(sim.memory[8..10], pair(0x57));
        assert_eq!(sim.read_model([1, 63], "1.00"), next);
        let mut last = next.clone();
        last.fast_trigger[0].as_mut().unwrap().delay_ms = 15;
        next.write_changes(&mut sim, &last).unwrap();
        assert_eq!(sim.writes, [6990, 8, 6988]);
        assert_eq!(sim.read_model([1, 63], "1.00"), last);
    }

    #[test]
    fn each_switch_changes_only_its_bit_in_every_mode() {
        let mut sim = Sim::new();
        for raw in 0..=u8::MAX {
            for bit in [1, 2, 0x80] {
                sim.memory[8..10].copy_from_slice(&pair(raw));
                let old = sim.read_model([1, 63], "1.00");
                let mut next = old.clone();
                let on = raw & bit == 0;
                match bit {
                    1 => next.fast_trigger[0].as_mut().unwrap().enabled = on,
                    2 => next.fast_trigger[1].as_mut().unwrap().enabled = on,
                    _ => next.dpi_toggle = Some(on),
                }
                old.write_changes(&mut sim, &next).unwrap();
                assert_eq!(sim.memory[8..10], pair(raw ^ bit));
            }
        }
        assert_eq!(sim.writes, [8; 3 * 256]);
    }

    #[test]
    fn presets_preserve_live_reserved_and_unsupported_bits() {
        let mut sim = Sim::new();
        let old = sim.read_model([1, 62], "1.00");
        let mut json = serde_json::to_value(&old).unwrap();
        json["dpi_toggle"] = true.into();
        let new = serde_json::from_value(json.clone()).unwrap();
        sim.memory[8..10].copy_from_slice(&pair(0x3e));
        old.write_changes(&mut sim, &new).unwrap();
        assert_eq!(sim.memory[8..10], pair(0xbe));
        new.write_changes(&mut sim, &old).unwrap();
        assert_eq!(sim.memory[8..10], pair(0x3e));
        assert_eq!(sim.writes, [8, 8]);
        for key in ["button_mode", "rolling_delay"] {
            let mut invalid = json.clone();
            invalid[key] = 0.into();
            assert!(serde_json::from_value::<Tuning>(invalid).is_err());
        }
    }

    #[test]
    fn invalid_records_do_not_unlock_writes_or_destroy_other_options() {
        let mut sim = Sim::new();
        sim.memory[6989] ^= 1;
        let old = sim.read_model([1, 63], "1.00");
        assert_eq!(old.fast_trigger[0], None);
        assert!(old.fast_trigger[1].is_some());
        let mut next = old.clone();
        next.fast_trigger[0] = next.fast_trigger[1];
        next.dpi_toggle = Some(true);
        assert!(old.write_changes(&mut sim, &next).is_err());
        assert!(sim.writes.is_empty());
        next.fast_trigger[0] = None;
        old.write_changes(&mut sim, &next).unwrap();
        assert_eq!(sim.memory[8..10], pair(0xd5));
        assert_eq!(sim.writes, [8]);
        sim.memory[6990..].copy_from_slice(&pair(21));
        assert_eq!(sim.read_model([1, 63], "1.00").fast_trigger, [None; 2]);
        sim.memory[6988..6990].copy_from_slice(&pair(8));
        sim.memory[9] ^= 1;
        let invalid = sim.read_model([1, 63], "1.00");
        assert_eq!(invalid.dpi_toggle, None);
        assert_eq!(invalid.fast_trigger, [None; 2]);
        assert_eq!(invalid.bhop_ms, Some(0));
    }

    #[test]
    fn wheel_units_boundaries_and_crc_are_checked_even_on_mag() {
        let mut sim = Sim::new();
        for raw in [1, 9, 101, 255] {
            sim.memory[6..8].copy_from_slice(&pair(raw));
            assert_eq!(sim.read_model([2, 134], "1.00").bhop_ms, None);
        }
        sim.memory[6..8].copy_from_slice(&[10, 0]);
        assert_eq!(sim.read_model([2, 134], "1.00").bhop_ms, None);
        sim.memory[6..8].copy_from_slice(&pair(0));
        let mut old = sim.read_model([2, 134], "1.00");
        for ms in [100, 370, 1000, 0] {
            let mut next = old.clone();
            next.bhop_ms = Some(ms);
            old.write_changes(&mut sim, &next).unwrap();
            assert_eq!(sim.memory[6..8], pair((ms / 10) as u8));
            old = sim.read_model([2, 134], "1.00");
            assert_eq!(old, next);
        }
        assert_eq!(sim.writes, [6; 4]);
    }

    #[test]
    fn reject_invalid_or_incompatible_presets_before_any_write() {
        let mut sim = Sim::new();
        let old = sim.read_model([1, 63], "1.00");
        let mut next = old.clone();
        next.dpi_toggle = Some(true);
        for ms in [None, Some(90), Some(101), Some(1010), Some(u16::MAX)] {
            next.bhop_ms = ms;
            assert!(old.write_changes(&mut sim, &next).is_err());
        }
        next.bhop_ms = Some(100);
        next.fast_trigger[0].as_mut().unwrap().delay_ms = 21;
        assert!(old.write_changes(&mut sim, &next).is_err());
        assert!(Tuning::default().write_changes(&mut sim, &old).is_err());
        assert!(sim.writes.is_empty());
    }

    #[test]
    fn stale_mode_and_failed_readback_stop_the_update() {
        let mut sim = Sim::new();
        let old = sim.read_model([1, 63], "1.00");
        let mut next = old.clone();
        next.fast_trigger[0].as_mut().unwrap().delay_ms = 8;
        next.dpi_toggle = Some(true);
        next.bhop_ms = Some(100);
        sim.memory[8..10].copy_from_slice(&pair(0x54));
        assert!(old.write_changes(&mut sim, &next).is_err());
        sim.memory[8] ^= 1;
        assert!(old.write_changes(&mut sim, &next).is_err());
        assert!(sim.writes.is_empty());
        sim.memory[8..10].copy_from_slice(&pair(0x55));
        sim.ignore_writes = true;
        assert!(old.write_changes(&mut sim, &next).is_err());
        assert_eq!(sim.writes, [6988]);
    }
}
