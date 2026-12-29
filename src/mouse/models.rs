use anyhow::{Context, Result};
use serde::{Deserialize, Deserializer, Serialize};

use super::Sensor::{self, *};
use crate::i18n::tr;

const NO_BOTTOM: u8 = 1;
const NO_XY: u8 = 2;
const NO_ZERO: u8 = 4;
const NO_WIRED_POWER: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(into = "[u8; 2]")]
pub struct Model {
    pub id: [u8; 2],
    pub usb: u32,
    pub name: &'static str,
    pub sensor: Sensor,
    pub firmware_tag: &'static str,
    flags: u8,
}

impl From<Model> for [u8; 2] {
    fn from(model: Model) -> Self {
        model.id
    }
}

impl<'de> Deserialize<'de> for Model {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(<[u8; 2]>::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<[u8; 2]> for Model {
    type Error = anyhow::Error;

    fn try_from(id: [u8; 2]) -> Result<Self> {
        MODELS
            .iter()
            .find(|m| m.id == id)
            .copied()
            .with_context(|| {
                crate::tf!("Modèle non pris en charge (CID {}, MID {}).", id[0], id[1])
            })
    }
}

pub(crate) fn version(value: &str) -> Option<(u8, u8)> {
    let (a, b) = value.split_once('.')?;
    if !(1..=2).contains(&a.len())
        || !(1..=2).contains(&b.len())
        || !a.bytes().chain(b.bytes()).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some((a.parse().ok()?, b.parse().ok()?))
}

impl Model {
    pub fn legacy() -> Self {
        Self::try_from([2, 85]).expect("A9 Pro Max")
    }

    pub fn xy(self) -> bool {
        self.flags & NO_XY == 0 && !matches!(self.sensor, Paw3311 | Paw3395Se)
    }

    pub fn button_count(self) -> usize {
        if self.flags & NO_BOTTOM == 0 { 6 } else { 5 }
    }

    pub fn min_debounce(self) -> u8 {
        u8::from(self.flags & NO_ZERO != 0)
    }

    pub fn reports_battery(self, wireless: bool) -> bool {
        wireless || self.flags & NO_WIRED_POWER == 0
    }

    pub fn advanced(self, firmware: &str) -> bool {
        let minimum = match self.id {
            [1, _] | [2, 114 | 115 | 124..=129 | 131 | 133..=135] => (1, 0),
            [2, 85 | 100 | 110] => (1, 77),
            [
                2,
                36..=43 | 46 | 47 | 49 | 50 | 53..=56 | 64..=66 | 74 | 75 | 86..=89 | 108,
            ] => (3, 0),
            _ => return false,
        };
        version(firmware).is_some_and(|v| v >= minimum)
    }

    pub fn sensor_angle(self, firmware: &str, performance: bool) -> bool {
        match self.id {
            [2, 128 | 137] => false,
            [2, 78 | 83] => version(firmware).is_some_and(|v| v >= (1, 30)),
            _ => performance,
        }
    }

    pub fn long_range(self) -> bool {
        !matches!(
            self.id,
            [
                2,
                57 | 67 | 72 | 73 | 76..=79 | 83 | 84 | 88 | 89 | 92..=98 | 117 | 124 | 130 | 132,
            ]
        )
    }

    pub fn check_usb(self, usb: u32, wireless: bool) -> Result<()> {
        anyhow::ensure!(
            if wireless {
                RECEIVERS.contains(&usb)
            } else {
                self.usb == usb
            },
            tr("La souris ne correspond pas à l’identifiant USB.")
        );
        Ok(())
    }
}

const fn mouse(
    id: [u8; 2],
    usb: u32,
    name: &'static str,
    sensor: Sensor,
    firmware_tag: &'static str,
    flags: u8,
) -> Model {
    Model {
        id,
        usb,
        name,
        sensor,
        firmware_tag,
        flags,
    }
}

// Holtek IDs are a separate namespace from Compx CID/MID pairs.
pub const X1: Model = mouse([1, 1], 0x373b_10d8, "X1", Paw3395, "x1", NO_ZERO);
pub const X1_RECEIVER: u32 = 0x373b_1178;

#[rustfmt::skip]
pub const MODELS: &[Model] = &[
    mouse([2, 99], 0x373b_1157, "A9", Paw3395Se, "a9", 0),
    mouse([1, 21], 0x373b_120a, "A9 Air", Paw3950Ultra, "a9", 0),
    mouse([1, 40], 0x373b_127f, "A9 Air +", Paw3955Master, "a9", 0),
    mouse([1, 54], 0x373b_1293, "A9 Air +", Paw3955Master, "a9", 0),
    mouse([2, 134], 0x373b_1340, "A9 MAG", Paw3955Master, "a9", 0),
    mouse([1, 27], 0x373b_1256, "A9 Mini", Paw3950Ultra, "a9", 0),
    mouse([1, 28], 0x373b_125a, "A9 Mini", Paw3950Ultra, "a9", 0),
    mouse([1, 31], 0x373b_1269, "A9 Mini +", Paw3955Master, "a9", 0),
    mouse([1, 52], 0x373b_128e, "A9 Mini +", Paw3955Master, "a9", 0),
    mouse([1, 91], 0x373b_133b, "A9 Mini Sprigatito Edition", Paw3955Master, "a9", 0),
    mouse([2, 120], 0x373b_1245, "A9 NB", Paw3395Se, "a9", 0),
    mouse([2, 115], 0x373b_11f3, "A9 NB Ultra", Paw3950Ultra, "a9", 0),
    mouse([2, 129], 0x373b_12ab, "A9 NB Ultra +", Paw3955Master, "a9", 0),
    mouse([2, 84], 0x373b_1116, "A9 NK", Paw3395Se, "a9", 0),
    mouse([2, 83], 0x373b_1115, "A9 Plus NK", Paw3395, "a9", 0),
    mouse([2, 85], 0x373b_1117, "A9 Pro Max", Paw3395Ultra, "a9", 0),
    mouse([2, 88], 0x373b_1135, "A9 SE NK", Paw3311, "a9", 0),
    mouse([1, 3], 0x373b_11b6, "A9 Ultimate", Paw3950Ultra, "a9", 0),
    mouse([1, 39], 0x373b_127e, "A9 Ultimate +", Paw3955Master, "a9", 0),
    mouse([1, 53], 0x373b_1292, "A9 Ultimate +", Paw3955Master, "a9", 0),
    mouse([1, 75], 0x373b_12b3, "A9 Ultimate Silent", Paw3955Master, "a9", 0),
    mouse([2, 87], 0x373b_1119, "A9 Ultra", Paw3950Ultra, "a9", 0),
    mouse([1, 6], 0x373b_11dd, "A9 Ultra Max 2.0", Paw3395Ultra, "a9", NO_ZERO),
    mouse([1, 38], 0x373b_126f, "A9 Ultra Max 2.0", Paw3950Ultra, "a9", NO_ZERO),
    mouse([1, 15], 0x373b_11f2, "A9 Ultra Max 2.0 Tri-Mode", Paw3395Ultra, "a9", NO_ZERO),
    mouse([1, 37], 0x373b_1270, "A9 Ultra Max 2.0 Tri-Mode", Paw3950Ultra, "a9", NO_ZERO),
    mouse([1, 71], 0x373b_12c6, "A9 Wireless Charging", Paw3955Master, "a9", 0),
    mouse([2, 107], 0x373b_11a0, "A9 X", Paw3395Se, "a9", 0),
    mouse([1, 80], 0x373b_12f7, "Arc 01 Ultimate+", Paw3955Master, "mouse", 0),
    mouse([2, 5], 0x3554_f506, "Dragonfly F1 MOBA", Paw3395, "f1-moba", 0),
    mouse([2, 6], 0x3554_f506, "Dragonfly F1 MOBA", Paw3395, "f1-moba", 0),
    mouse([2, 33], 0x3554_f506, "Dragonfly F1 MOBA", Paw3395, "f1-moba", 0),
    mouse([2, 106], 0x3554_f506, "Dragonfly F1 MOBA", Paw3395, "f1-moba", 0),
    mouse([2, 1], 0x3554_f502, "Dragonfly F1 Pro", Paw3395, "f1-pro", 0),
    mouse([2, 2], 0x3554_f502, "Dragonfly F1 Pro", Paw3395, "f1-pro", 0),
    mouse([2, 104], 0x3554_f502, "Dragonfly F1 Pro", Paw3395, "f1-pro", 0),
    mouse([2, 3], 0x3554_f506, "Dragonfly F1 Pro Max", Paw3395, "f1-pro-max", 0),
    mouse([2, 4], 0x3554_f506, "Dragonfly F1 Pro Max", Paw3395, "f1-pro-max", 0),
    mouse([2, 105], 0x3554_f506, "Dragonfly F1 Pro Max", Paw3395, "f1-pro-max", 0),
    mouse([2, 48], 0x3554_f506, "Dragonfly F1 Pro Max Elden", Paw3395, "f1-pro-max-elden", 0),
    mouse([2, 52], 0x3554_f506, "Dragonfly F1 Pro Max JOJO", Paw3395, "f1-pro-max-jojo", 0),
    mouse([2, 19], 0x3554_f50a, "Dragonfly F1S", Paw3395, "f1-s", 0),
    mouse([2, 20], 0x3554_f50a, "Dragonfly F1S", Paw3395, "f1-s", 0),
    mouse([1, 25], 0x373b_1230, "Duckbill Extreme", Paw3950Ultra, "duckbill", 0),
    mouse([1, 2], 0x373b_11a6, "Duckbill Ultra", Paw3950Ultra, "duckbill", 0),
    mouse([2, 50], 0x373b_1045, "F1 Extreme", Paw3950Ultra, "f1", NO_BOTTOM),
    mouse([1, 7], 0x373b_11e3, "F1 Extreme 2.0", Paw3950Ultra, "f1", NO_BOTTOM),
    mouse([2, 56], 0x373b_105b, "F1 Leviatan", Paw3950Ultra, "f1", NO_BOTTOM),
    mouse([1, 13], 0x373b_11f0, "F1 Leviatan 2.0", Paw3950Ultra, "f1", NO_BOTTOM),
    mouse([2, 36], 0x373b_1014, "F1 Pro", Paw3950, "f1", 0),
    mouse([2, 37], 0x373b_1015, "F1 Pro Max", Paw3950, "f1", 0),
    mouse([2, 42], 0x373b_102e, "F1 Ultimate", Paw3950Ultra, "f1", NO_BOTTOM),
    mouse([1, 8], 0x373b_11e4, "F1 Ultimate 2.0", Paw3950Ultra, "f1", NO_BOTTOM),
    mouse([1, 59], 0x373b_129c, "F1 Ultimate 2.0 +", Paw3955Master, "f1", NO_BOTTOM),
    mouse([2, 45], 0x373b_103c, "F1 Ultra", Paw3950Ultra, "f1", NO_BOTTOM),
    mouse([1, 12], 0x373b_11ed, "F1 Ultra Max 2.0", Paw3395Ultra, "f1", 0),
    mouse([1, 33], 0x373b_126e, "F1 Ultra Max 2.0", Paw3950Ultra, "f1", 0),
    mouse([1, 58], 0x373b_129b, "F1 V3 Extreme +", Paw3955Master, "f1", NO_BOTTOM | NO_WIRED_POWER),
    mouse([1, 60], 0x373b_129d, "F1 V3 Leviatan +", Paw3955Master, "f1", NO_BOTTOM | NO_WIRED_POWER),
    mouse([1, 90], 0x373b_132a, "F1 V3 Pikachu Edition", Paw3955Master, "f1", NO_BOTTOM),
    mouse([1, 85], 0x373b_12fa, "F1 V3 Ultimate", Paw3950Ultra, "f1", NO_BOTTOM),
    mouse([1, 62], 0x373b_12a7, "F1 V3 Ultimate +", Paw3955Master, "f1", NO_BOTTOM),
    mouse([1, 63], 0x373b_12a8, "F1 V3 Ultimate +", Paw3955Master, "f1", NO_BOTTOM),
    mouse([1, 64], 0x373b_12a9, "F1 V3 Ultimate +", Paw3955Master, "f1", NO_BOTTOM),
    mouse([2, 44], 0x373b_1030, "Fierce X", Paw3950Ultra, "fierce-x", 0),
    mouse([1, 23], 0x373b_120d, "Ghost Extreme", Paw3950Ultra, "ghost", 0),
    mouse([1, 48], 0x373b_128a, "Ghost Extreme +", Paw3955Master, "ghost", 0),
    mouse([1, 24], 0x373b_120e, "Ghost Ultimate", Paw3950Ultra, "ghost", 0),
    mouse([1, 49], 0x373b_128b, "Ghost Ultimate +", Paw3955Master, "ghost", 0),
    mouse([1, 30], 0x373b_1266, "Phantom Extreme", Paw3955Master, "phantom", NO_BOTTOM),
    mouse([1, 55], 0x373b_1296, "Phantom Ultimate", Paw3955Master, "phantom", NO_BOTTOM),
    mouse([2, 109], 0x373b_11aa, "U2", Paw3395Se, "u2", 0),
    mouse([2, 64], 0x373b_1086, "U2 Mini", Paw3950, "u2", 0),
    mouse([1, 17], 0x373b_11f6, "U2 Mini 2.0", Paw3950Ultra, "u2", 0),
    mouse([1, 51], 0x373b_128d, "U2 Mini 2.0 +", Paw3955Master, "u2", 0),
    mouse([2, 79], 0x373b_110e, "U2 NK", Paw3395Se, "u2", 0),
    mouse([2, 78], 0x373b_110d, "U2 Plus NK", Paw3395, "u2", 0),
    mouse([2, 124], 0x373b_126c, "U2 Plus NK", Paw3950Ultra, "u2", 0),
    mouse([2, 100], 0x373b_1158, "U2 Pro Max", Paw3395Ultra, "u2", 0),
    mouse([2, 128], 0x373b_126d, "U2 Pro Max", Paw3950Ultra, "u2", NO_XY),
    mouse([2, 92], 0x373b_1149, "U2 SE NK", Paw3311, "u2", 0),
    mouse([2, 65], 0x373b_1087, "U2 Ultimate", Paw3950Ultra, "u2", 0),
    mouse([1, 16], 0x373b_11f5, "U2 Ultimate 2.0", Paw3950Ultra, "u2", 0),
    mouse([1, 50], 0x373b_128c, "U2 Ultimate 2.0 +", Paw3955Master, "u2", 0),
    mouse([2, 66], 0x373b_10ac, "U2 Ultra", Paw3950, "u2", 0),
    mouse([1, 18], 0x373b_11f7, "U2 Ultra Max 2.0", Paw3395Ultra, "u2", 0),
    mouse([1, 42], 0x373b_127c, "X1 Air +", Paw3955Master, "x1", NO_BOTTOM),
    mouse([1, 61], 0x373b_12a2, "X1 Air +", Paw3955Master, "x1", NO_BOTTOM),
    mouse([2, 70], 0x373b_10e9, "X1 Extreme", Paw3950Ultra, "x1", 0),
    mouse([1, 9], 0x373b_11e5, "X1 Extreme 2.0", Paw3950Ultra, "x1", NO_BOTTOM),
    mouse([1, 45], 0x373b_1285, "X1 Extreme 2.0 +", Paw3955Master, "x1", NO_BOTTOM),
    mouse([1, 22], 0x373b_120b, "X1 Extreme GT", Paw3950Ultra, "x1", NO_BOTTOM),
    mouse([2, 89], 0x373b_113e, "X1 Lite", Paw3395, "x1", 0),
    mouse([2, 135], 0x373b_1341, "X1 MAG", Paw3955Master, "x1", 0),
    mouse([2, 38], 0x373b_1016, "X1 Pro", Paw3950, "x1", 0),
    mouse([2, 39], 0x373b_1017, "X1 Pro Max", Paw3950, "x1", 0),
    mouse([2, 76], 0x373b_1106, "X1 S NK", Paw3395, "x1", 0),
    mouse([2, 132], 0x373b_131a, "X1 S NK", Paw3950Ultra, "x1", NO_ZERO),
    mouse([2, 77], 0x373b_1107, "X1 SE NK", Paw3395Se, "x1", 0),
    mouse([2, 46], 0x373b_103d, "X1 Ultimate", Paw3950Ultra, "x1", NO_BOTTOM),
    mouse([1, 10], 0x373b_11e7, "X1 Ultimate 2.0", Paw3950Ultra, "x1", NO_BOTTOM),
    mouse([1, 46], 0x373b_1286, "X1 Ultimate 2.0 +", Paw3955Master, "x1", NO_BOTTOM),
    mouse([1, 76], 0x373b_12b4, "X1 Ultimate 2.0 Silent", Paw3955Master, "x1", NO_BOTTOM),
    mouse([2, 43], 0x373b_102f, "X1 Ultra", Paw3950Ultra, "x1", 0),
    mouse([1, 11], 0x373b_11ec, "X1 Ultra Max 2.0", Paw3395Ultra, "x1", 0),
    mouse([1, 32], 0x373b_1274, "X1 Ultra Max 2.0", Paw3950Ultra, "x1", 0),
    mouse([1, 87], 0x373b_12ff, "X1 Ultra Max 2.0", Paw3950Dm, "x1", 0),
    mouse([2, 90], 0x373b_113f, "X1E", Paw3395Se, "x1", 0),
    mouse([2, 97], 0x373b_115c, "Y9 NK", Paw3395Se, "y9", 0),
    mouse([2, 96], 0x373b_115b, "Y9 Plus NK", Paw3395, "y9", 0),
    mouse([2, 108], 0x373b_10fd, "Y9 Pro Max", Paw3950, "y9", 0),
    mouse([2, 98], 0x373b_115d, "Y9 SE NK", Paw3311, "y9", 0),
    mouse([1, 5], 0x373b_11cf, "Y9 Ultimate", Paw3950Ultra, "y9", 0),
    mouse([1, 66], 0x373b_12af, "Y9 Ultimate +", Paw3955Master, "y9", 0),
    mouse([2, 40], 0x373b_1018, "Z1 Pro", Paw3950, "z1", 0),
    mouse([2, 41], 0x373b_1019, "Z1 Pro Max", Paw3950, "z1", 0),
    mouse([1, 19], 0x373b_1201, "Z1 Ultimate 2.0", Paw3950Ultra, "z1", 0),
    mouse([1, 67], 0x373b_12b0, "Z1 Ultimate 2.0 +", Paw3955Master, "z1", 0),
    mouse([2, 53], 0x373b_104a, "Z1 Ultra", Paw3950Ultra, "z1", 0),
    mouse([1, 26], 0x373b_124e, "Zero", Paw3950Ultra, "zero", NO_BOTTOM),
    mouse([1, 4], 0x373b_11cc, "Zero EX", Paw3950Ultra, "duckbill", NO_BOTTOM),
    mouse([1, 47], 0x373b_1289, "Zero EX +", Paw3955Master, "zero", NO_BOTTOM),
];

pub const RECEIVERS: &[u32] = &[
    0x3554_f503,
    0x3554_f505,
    0x3554_f50b,
    0x3554_f58a,
    0x3554_f58d,
    0x3554_f58e,
    0x373b_101a,
    0x373b_101b,
    0x373b_1031,
    0x373b_1085,
    0x373b_10c9,
    0x373b_111a,
    0x373b_111b,
    0x373b_1159,
    0x373b_115e,
    0x373b_11a7,
    0x373b_11a9,
    0x373b_11c8,
    0x373b_11cd,
    0x373b_11ce,
    0x373b_11d8,
    0x373b_11d9,
    0x373b_11f4,
    0x373b_11fd,
    0x373b_11fe,
    0x373b_1246,
    0x373b_1278,
    0x373b_1279,
    0x373b_127a,
    0x373b_12cc,
    0x373b_12da,
    0x373b_12e9,
    0x373b_1303,
    0x373b_1342,
];
