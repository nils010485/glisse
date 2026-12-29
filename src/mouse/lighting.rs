use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::{
    Bus, Device, INFO, MAX_STAGES, Model, READ, WRITE, checked_values, checksum, frame, pair,
    record,
};
use crate::i18n::tr;

const COLORS: u16 = 44;
const EFFECT: u16 = 76;
const GET_INDICATOR: u8 = 0x15;
const SET_INDICATOR: u8 = 0x14;
const GET_RGB: u8 = 0x19;
const SET_RGB: u8 = 0x18;

// The profile's color table exists independently of the optional DPI light.
// Only opt in catalogued CID/MID pairs with the Compx DPI RGB feature.
fn has_dpi_light(model: Model) -> bool {
    matches!(model.id,
        [1, 2 | 9..=11 | 16..=19 | 22..=26 | 30 | 32 | 42 | 45 | 46 | 48..=51 | 61 | 67 | 76 | 87]
        | [2, 1..=6 | 19 | 20 | 33 | 36..=41 | 43 | 44 | 46 | 48 | 52 | 53 | 56 | 64..=66 | 70
            | 76..=79 | 89 | 90 | 92 | 96..=98 | 100 | 104..=107 | 109 | 124 | 128 | 132]
    )
}

fn receiver_commands(usb: u32) -> Option<(u8, u8)> {
    match usb {
        0x373b_11cd | 0x373b_11d8 | 0x373b_11d9 | 0x373b_11fd | 0x373b_1278 | 0x373b_1279
        | 0x373b_12cc | 0x373b_12e9 | 0x373b_1303 => Some((GET_INDICATOR, SET_INDICATOR)),
        0x373b_101b | 0x373b_1031 | 0x373b_1159 | 0x373b_115e | 0x373b_11a7 | 0x373b_11c8
        | 0x373b_11ce | 0x373b_11f4 | 0x373b_12da | 0x373b_1342 => Some((GET_RGB, SET_RGB)),
        _ => None,
    }
}

fn read_exact<const N: usize>(bus: &mut impl Bus, command: u8, address: u16) -> Result<[u8; N]> {
    let size = if matches!(command, READ | INFO) { N } else { 0 };
    let request = frame(command, address, size, &[]);
    let reply = bus
        .exchange(request)?
        .context(tr("Aucune réponse de la souris"))?;
    ensure!(
        reply[..5] == request[..5] && usize::from(reply[5]) == N && checksum(&reply) == 0,
        tr("Réponse d’éclairage invalide.")
    );
    Ok(reply[6..6 + N].try_into().unwrap())
}

fn write_exact<const N: usize>(bus: &mut impl Bus, address: u16, data: [u8; N]) -> Result<()> {
    bus.exchange(frame(WRITE, address, N, &data))?;
    ensure!(
        read_exact::<N>(bus, READ, address)? == data,
        crate::tf!(
            "La souris n’a pas confirmé le réglage {}.",
            format!("{address:02x}")
        )
    );
    Ok(())
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(transparent)]
struct Swatch {
    rgb: [u8; 3],
    // Undo an edit if this physical slot becomes unused before Apply.
    #[serde(skip)]
    original: Option<[u8; 3]>,
}

impl PartialEq for Swatch {
    fn eq(&self, other: &Self) -> bool {
        self.rgb == other.rgb
    }
}
impl Eq for Swatch {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DpiLight {
    pub enabled: bool,
    pub mode: u8,
    pub brightness: u8,
    pub speed: u8,
}

impl DpiLight {
    fn read(bus: &mut impl Bus) -> Result<Self> {
        let data = read_exact::<8>(bus, READ, EFFECT)?;
        checked_values(&data, 2, EFFECT)?;
        ensure!(data[6] <= 1, tr("Éclairage DPI invalide."));
        let light = Self {
            mode: data[0],
            brightness: data[2],
            speed: data[4],
            enabled: data[6] == 1,
        };
        light.validate()?;
        Ok(light)
    }

    fn validate(self) -> Result<()> {
        ensure!(
            matches!(self.mode, 1 | 2)
                && matches!(self.brightness, 16 | 128 | 255)
                && matches!(self.speed, 1 | 3 | 5),
            tr("Éclairage DPI invalide.")
        );
        Ok(())
    }

    fn bytes(self) -> [u8; 8] {
        [
            self.mode,
            self.brightness,
            self.speed,
            u8::from(self.enabled),
        ]
        .map(pair)
        .as_flattened()
        .try_into()
        .unwrap()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Receiver {
    usb: u32,
    pub mode: u8,
    pub color: [u8; 3],
    pub speed: u8,
    pub brightness: u8,
    pub sleep: u8,
    reserved: [u8; 3],
}

impl Receiver {
    pub fn indicator(self) -> bool {
        receiver_commands(self.usb) == Some((GET_INDICATOR, SET_INDICATOR))
    }

    pub fn has_sleep(self) -> bool {
        !self.indicator() && self.usb != 0x373b_1342
    }

    fn read(bus: &mut impl Bus, device: &Device) -> Option<Self> {
        let usb = device.usb;
        let (get, _) = receiver_commands(usb)?;
        if !device.wireless || read_exact::<8>(bus, INFO, 0).ok()?[6] != 5 {
            return None;
        }
        let [mode, r, g, b, speed, brightness, sleep, x, y, z] = read_exact(bus, get, 0).ok()?;
        let light = Self {
            usb,
            mode,
            color: [r, g, b],
            speed,
            brightness,
            sleep,
            reserved: [x, y, z],
        };
        light.validate().ok()?;
        Some(light)
    }

    fn bytes(self) -> [u8; 10] {
        let [r, g, b] = self.color;
        let [x, y, z] = self.reserved;
        [
            self.mode,
            r,
            g,
            b,
            self.speed,
            self.brightness,
            self.sleep,
            x,
            y,
            z,
        ]
    }

    fn validate(self) -> Result<()> {
        let valid = if self.indicator() {
            self.mode <= 3
        } else {
            self.mode <= 6
                && matches!(self.speed, 0 | 5 | 9)
                && matches!(self.brightness, 0 | 5 | 9)
                && (!self.has_sleep() || matches!(self.sleep, 1 | 5 | 10))
        };
        ensure!(
            receiver_commands(self.usb).is_some() && valid,
            tr("Éclairage du récepteur invalide.")
        );
        Ok(())
    }

    fn compatible(self, new: Self) -> bool {
        self.usb == new.usb
            && self.reserved == new.reserved
            && (self.has_sleep() || self.sleep == new.sleep)
            && (!self.indicator() || self.bytes()[1..] == new.bytes()[1..])
    }

    fn write(self, bus: &mut impl Bus) -> Result<()> {
        let (get, set) =
            receiver_commands(self.usb).context(tr("Éclairage du récepteur invalide."))?;
        let data = self.bytes();
        bus.exchange(frame(set, 0, 10, &data))?;
        ensure!(
            read_exact::<10>(bus, get, 0)? == data,
            tr("Éclairage du récepteur non confirmé.")
        );
        Ok(())
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lighting {
    colors: [Option<Swatch>; MAX_STAGES],
    pub(crate) dpi: Option<DpiLight>,
    // Receiver commands affect the entire device, not a mouse profile.
    #[serde(skip)]
    pub(crate) receiver: Option<Receiver>,
}

impl Lighting {
    pub fn read(bus: &mut impl Bus, model: Model, device: &Device) -> Result<Self> {
        model.check_usb(device.usb, device.wireless)?;
        let mut colors = [None; MAX_STAGES];
        for (i, slots) in colors.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let Ok(block) = read_exact::<8>(bus, READ, COLORS + 8 * i as u16) else {
                continue;
            };
            for (slot, bytes) in slots.iter_mut().zip(block.as_chunks::<4>().0) {
                if checksum(bytes) == 0 {
                    *slot = Some(Swatch {
                        rgb: [bytes[0], bytes[1], bytes[2]],
                        original: None,
                    });
                }
            }
        }
        let dpi = if has_dpi_light(model) {
            DpiLight::read(bus).ok()
        } else {
            None
        };
        Ok(Self {
            colors,
            dpi,
            receiver: Receiver::read(bus, device),
        })
    }

    pub fn available(&self) -> bool {
        self.dpi.is_some() || self.receiver.is_some() || self.colors.iter().any(Option::is_some)
    }

    pub fn color(&self, index: usize) -> Option<[u8; 3]> {
        self.colors.get(index)?.map(|swatch| swatch.rgb)
    }

    pub(crate) fn set_color(&mut self, index: usize, color: [u8; 3]) {
        if let Some(Some(slot)) = self.colors.get_mut(index) {
            slot.original.get_or_insert(slot.rgb);
            slot.rgb = color;
        }
    }

    pub fn duplicate_stage(&mut self, from: usize, to: usize) {
        if let Some(color) = self.color(from) {
            self.set_color(to, color);
        }
    }

    pub fn remove_stage(&mut self, index: usize, count: usize) {
        if !(2..=MAX_STAGES).contains(&count) || index >= count {
            return;
        }
        self.move_stage(index, count - 1);
        if let Some(last) = &mut self.colors[count - 1]
            && let Some(original) = last.original.take()
        {
            last.rgb = original;
        }
    }

    pub fn move_stage(&mut self, from: usize, to: usize) {
        if from >= MAX_STAGES || to >= MAX_STAGES || from == to {
            return;
        }
        let saved = self.color(from);
        if from < to {
            for i in from..to {
                self.duplicate_stage(i + 1, i);
            }
        } else {
            for i in (to..from).rev() {
                self.duplicate_stage(i, i + 1);
            }
        }
        if let Some(rgb) = saved {
            self.set_color(to, rgb);
        }
    }

    pub fn prepare_preset(&self, new: &mut Self, count: usize) {
        let imported = std::mem::replace(new, self.clone());
        for i in 0..count.min(MAX_STAGES) {
            if let Some(color) = imported.color(i) {
                new.set_color(i, color);
            }
        }
        if self.dpi.is_some() && imported.dpi.is_some() {
            new.dpi = imported.dpi;
        }
    }

    pub fn validate(&self) -> Result<()> {
        if let Some(light) = self.dpi {
            light.validate()?;
        }
        if let Some(receiver) = self.receiver {
            receiver.validate()?;
        }
        Ok(())
    }

    pub fn validate_changes(&self, new: &Self) -> Result<()> {
        new.validate()?;
        let compatible = match (self.receiver, new.receiver) {
            (None, None) => true,
            (Some(old), Some(next)) => old.compatible(next),
            _ => false,
        };
        ensure!(
            compatible
                && self.dpi.is_some() == new.dpi.is_some()
                && self
                    .colors
                    .iter()
                    .zip(&new.colors)
                    .all(|(a, b)| a.is_some() == b.is_some()),
            tr("Éclairage incompatible avec le périphérique lu.")
        );
        Ok(())
    }

    pub fn write_changes(&self, bus: &mut impl Bus, new: &Self) -> Result<()> {
        self.validate_changes(new)?;
        for i in 0..MAX_STAGES {
            if self.color(i) != new.color(i)
                && let Some(rgb) = new.color(i)
            {
                write_exact(bus, COLORS + 4 * i as u16, record(rgb))?;
            }
        }
        if self.dpi != new.dpi
            && let Some(light) = new.dpi
        {
            write_exact(bus, EFFECT, light.bytes())?;
        }
        if self.receiver != new.receiver
            && let Some(receiver) = new.receiver
        {
            receiver.write(bus)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::Frame;
    use super::*;

    struct Sim {
        memory: [u8; 84],
        link: u8,
        receiver: [u8; 10],
        requests: Vec<Frame>,
        ignore: bool,
        fault: Option<usize>,
    }

    impl Sim {
        fn new() -> Self {
            let mut memory = [0xff; 84];
            let (colors, _) = memory[44..76].as_chunks_mut::<4>();
            for (i, slot) in colors.iter_mut().enumerate() {
                *slot = record([i as u8, 77, 255]);
            }
            memory[76..].copy_from_slice(&[1, 84, 128, 213, 3, 82, 1, 84]);
            Self {
                memory,
                link: 5,
                receiver: [2, 7, 8, 9, 0, 5, 10, 0xaa, 0xbb, 0xcd],
                requests: vec![],
                ignore: false,
                fault: None,
            }
        }

        fn read_light(&mut self, id: [u8; 2], usb: u32) -> Lighting {
            let mut device = Device::mock();
            device.usb = usb;
            Lighting::read(self, Model::try_from(id).unwrap(), &device).unwrap()
        }

        fn writes(&self) -> Vec<Frame> {
            self.requests
                .iter()
                .copied()
                .filter(|p| matches!(p[1], WRITE | SET_RGB | SET_INDICATOR))
                .collect()
        }
    }

    impl Bus for Sim {
        fn exchange(&mut self, p: Frame) -> Result<Option<Frame>> {
            assert_eq!(p[0], 8);
            assert_eq!(checksum(&p), 0);
            self.requests.push(p);
            let addr = u16::from_be_bytes([p[3], p[4]]);
            let start = usize::from(addr);
            let size = usize::from(p[5]);
            let data: &[u8] = match p[1] {
                READ => &self.memory[start..start + size],
                WRITE => {
                    if !self.ignore {
                        self.memory[start..start + size].copy_from_slice(&p[6..6 + size]);
                    }
                    return Ok(None);
                }
                INFO => {
                    assert_eq!(size, 8);
                    &[0, 0, 0, 0, 2, 85, self.link, 0]
                }
                GET_RGB | GET_INDICATOR => {
                    assert_eq!((addr, size), (0, 0));
                    &self.receiver
                }
                SET_RGB | SET_INDICATOR => {
                    assert_eq!((addr, size), (0, 10));
                    if !self.ignore {
                        self.receiver.copy_from_slice(&p[6..16]);
                    }
                    &[]
                }
                _ => panic!("unexpected command"),
            };
            let mut reply = frame(p[1], addr, data.len(), data);
            if let Some(byte) = self.fault {
                reply[byte] ^= 1;
                if byte != 16 {
                    reply[16] = checksum(&reply[..16]);
                }
            }
            Ok(Some(reply))
        }
    }

    #[test]
    fn legacy_a9_has_colors_but_neither_rgb_command() {
        let mut sim = Sim::new();
        let old = sim.read_light([2, 85], 0x373b_111b);
        assert!(old.available() && old.dpi.is_none() && old.receiver.is_none());
        assert_eq!(
            sim.requests,
            [44, 52, 60, 68].map(|a| frame(READ, a, 8, &[]))
        );
        let mut next = old.clone();
        next.set_color(7, [255, 113, 0]);
        old.write_changes(&mut sim, &next).unwrap();
        assert_eq!(sim.writes(), [frame(WRITE, 72, 4, &[255, 113, 0, 229])]);
        assert_eq!(sim.read_light([2, 85], 0x373b_111b), next);
    }

    #[test]
    fn stages_follow_edits_without_touching_unused_or_corrupt_slots() {
        let mut sim = Sim::new();
        sim.memory[60] ^= 1;
        let old = sim.read_light([2, 85], 0x373b_111b);
        assert_eq!(old.color(4), None);
        let mut next = old.clone();
        next.duplicate_stage(0, 4);
        next.duplicate_stage(0, 3);
        assert_eq!(next.color(3), old.color(0));
        next.remove_stage(3, 4);
        next.remove_stage(0, 0);
        next.remove_stage(2, 9);
        assert_eq!(old, next);
        next.move_stage(2, 0);
        assert_eq!(next.color(0), old.color(2));
        next.remove_stage(1, 3);
        assert_eq!(next.color(1), old.color(1));
        assert_eq!(next.color(2), old.color(2));
        old.write_changes(&mut sim, &next).unwrap();
        assert_eq!(sim.writes(), [frame(WRITE, 44, 4, &record([2, 77, 255]))]);
    }

    #[test]
    fn effects_require_valid_pairs_and_exact_readback() {
        let mut sim = Sim::new();
        let old = sim.read_light([2, 36], 0x373b_111b);
        let mut next = old.clone();
        let light = next.dpi.as_mut().unwrap();
        light.mode = 2;
        light.speed = 5;
        light.brightness = 255;
        old.write_changes(&mut sim, &next).unwrap();
        assert_eq!(
            sim.writes(),
            [frame(WRITE, 76, 8, &[2, 83, 255, 86, 5, 80, 1, 84])]
        );
        let mut off = next.clone();
        off.dpi.as_mut().unwrap().enabled = false;
        next.write_changes(&mut sim, &off).unwrap();
        assert_eq!(&sim.memory[76..], &[2, 83, 255, 86, 5, 80, 0, 85]);
        sim.ignore = true;
        assert!(off.write_changes(&mut sim, &old).is_err());
        for byte in [0, 1, 2, 3, 4, 5, 16] {
            sim.fault = Some(byte);
            assert!(!sim.read_light([2, 36], 0x373b_111b).available());
            assert!(next.write_changes(&mut sim, &off).is_err());
        }
        for (i, bad) in [(76, 3), (78, 127), (80, 4), (82, 2)] {
            let mut sim = Sim::new();
            sim.memory[i..i + 2].copy_from_slice(&pair(bad));
            assert!(sim.read_light([2, 36], 0x373b_111b).dpi.is_none());
        }
        let mut sim = Sim::new();
        sim.memory[79] ^= 1;
        assert!(sim.read_light([2, 36], 0x373b_111b).dpi.is_none());
    }

    #[test]
    fn no_receiver_probe_when_disallowed_or_on_the_wrong_link() {
        for usb in [
            0x373b_111a,
            0x373b_111b,
            0x373b_11fe,
            0x373b_127a,
            0x373b_11a9,
            0x3554_f505,
            0x373b_1246,
        ] {
            let mut sim = Sim::new();
            assert!(sim.read_light([2, 85], usb).receiver.is_none());
            assert!(sim.requests.iter().all(|p| p[1] == READ));
        }
        let mut sim = Sim::new();
        sim.link = 1;
        assert!(sim.read_light([2, 85], 0x373b_101b).receiver.is_none());
        assert_eq!(sim.requests.last().unwrap()[1], INFO);
    }

    #[test]
    fn receiver_protocols_preserve_unknown_bytes_and_verify_writes() {
        for (usb, get, set) in [(0x373b_11cd, 0x15, 0x14), (0x373b_101b, 0x19, 0x18)] {
            let mut sim = Sim::new();
            let old = sim.read_light([2, 85], usb);
            let mut next = old.clone();
            next.receiver.as_mut().unwrap().mode = 3;
            old.write_changes(&mut sim, &next).unwrap();
            let expected = [3, 7, 8, 9, 0, 5, 10, 0xaa, 0xbb, 0xcd];
            assert_eq!(sim.writes(), [frame(set, 0, 10, &expected)]);
            assert_eq!(sim.requests.last(), Some(&frame(get, 0, 0, &[])));
            sim.ignore = true;
            assert!(next.write_changes(&mut sim, &old).is_err());
        }
    }

    #[test]
    fn presets_never_change_receiver_or_invent_capabilities() {
        let mut sim = Sim::new();
        let old = sim.read_light([2, 85], 0x373b_101b);
        let mut foreign = sim.read_light([2, 85], 0x373b_11cd);
        foreign.set_color(0, [0; 3]);
        foreign.set_color(7, [0; 3]);
        assert!(old.write_changes(&mut sim, &foreign).is_err());
        assert!(sim.writes().is_empty());
        let mut json = serde_json::to_value(&foreign).unwrap();
        assert!(json.get("receiver").is_none());
        json["receiver"] = serde_json::json!({"mode":1});
        assert!(serde_json::from_value::<Lighting>(json).is_err());
        old.prepare_preset(&mut foreign, 2);
        assert_eq!(foreign.receiver, old.receiver);
        assert_eq!(foreign.color(0), Some([0; 3]));
        assert_eq!(foreign.color(7), old.color(7));
        let mut legacy = Lighting::default();
        old.prepare_preset(&mut legacy, 2);
        assert_eq!(old, legacy);
        foreign.dpi = sim.read_light([2, 36], 0x373b_111b).dpi;
        assert!(old.write_changes(&mut sim, &foreign).is_err());
        assert!(sim.writes().is_empty());
    }
}
