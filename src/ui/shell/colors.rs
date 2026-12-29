use serde::{Deserialize, Serialize};

use crate::i18n::tr;
use crate::mouse::models::Model;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Color {
    Black,
    White,
    Rose,
    MetalPurple,
    MetalRed,
    Silver,
    Orange,
    Red,
    Shadow,
    Blaze,
    Sunset,
    Pearl,
    Coral,
    Petal,
    Lake,
    Blue,
    Lime,
    Gray,
    Sand,
    Slate,
    Bordeaux,
    Night,
    Yellow,
    FrostWhite,
    FrostBlack,
    FrostPurple,
    FrostRed,
    FrostGreen,
    FrostIce,
    FrostOrange,
    BlackGold,
    WhiteGold,
}

use Color::*;

impl Color {
    // ATK HUB 3.2.38 and ATK Store variants. IDs distinguish revisions sold under the same name.
    pub(super) fn for_model(model: Model) -> &'static [Self] {
        match model.id {
            // Blazing Sky X1 (Holtek), X1 Ultimate, then the 2.0 and Air revisions.
            [1, 1] | [2, 46] => &[Black, White, MetalPurple, MetalRed],
            [1, 10 | 46] => &[Black, White, MetalRed, Silver],
            [1, 9 | 22 | 45] => &[MetalRed, MetalPurple],
            [1, 42 | 61] => &[Shadow, Blaze, Sunset],
            [2, 135] => &[Silver],

            [2, 83 | 85 | 87 | 108] => &[Black, White, Rose],
            [2, 115 | 120 | 129] | [1, 3 | 39 | 53] => &[Black, White, Rose, Red],
            [1, 21 | 40] => &[Black, White, Sunset, Shadow],
            [1, 54] => &[Black, White, Sunset, Shadow, Blue],
            [1, 31] => &[Black, White, Rose, Petal, Lake, Lime],
            [1, 52] => &[Black, White, Rose, Petal, Lake],
            [1, 71] => &[BlackGold, WhiteGold],
            [1, 91] => &[Lake],
            [2, 134] => &[Shadow, Rose],
            [2, 3 | 19 | 79 | 84 | 88 | 92] => &[White],
            [2, 1 | 2 | 4 | 20] => &[Black],

            [1, 7] => &[Coral, Blue],
            [1, 8 | 59] => &[Black, White, Pearl, Coral],
            [1, 58] => &[Black, White, Coral, Blue],
            [1, 62 | 85] => &[Black, White, Pearl, Coral, Lake, Blue],
            [1, 63 | 64] => &[FrostWhite, FrostRed, FrostGreen],
            [1, 13 | 60] | [2, 56] => &[Blue],
            [1, 90] => &[Yellow],
            [1, 16 | 50] => &[Black, White, Lake, Rose],
            [1, 17 | 51] => &[White, Lake],
            [2, 64] | [1, 5 | 66] => &[White, Rose],
            [2, 53] | [1, 19 | 67] => &[Black, White, Orange],
            [1, 26] => &[Black, White, Coral, Pearl, FrostWhite, FrostPurple],
            [1, 4 | 47] => &[FrostIce, FrostBlack, FrostOrange],

            [1, 2 | 25] => &[Black, White, MetalPurple],
            [1, 23 | 48] => &[Black, Silver, MetalPurple],
            [1, 24 | 49] => &[Black, Silver, Red],
            [1, 30 | 55] => &[Black, White, Slate, Sand],
            [1, 80] => &[Bordeaux, Pearl, Night, Silver, Petal],
            [2, 44] => &[Black, White, Gray],
            _ => &[Black, White],
        }
    }

    pub(super) fn label(self) -> &'static str {
        tr(match self {
            Black => "Noir",
            White => "Blanc",
            Rose => "Rose",
            MetalPurple => "Violet métallisé",
            MetalRed => "Rouge métallisé",
            Silver => "Argent métallisé",
            Orange => "Orange",
            Red => "Rouge",
            Shadow => "Blanc ombré",
            Blaze => "Argent flamboyant",
            Sunset => "Orange couchant",
            Pearl => "Bleu perlé",
            Coral => "Rose corail",
            Petal => "Rose pétale",
            Lake => "Vert lac",
            Blue => "Bleu",
            Lime => "Vert citron",
            Gray => "Gris",
            Sand => "Sable",
            Slate => "Bleu ardoise",
            Bordeaux => "Bordeaux",
            Night => "Violet nuit",
            Yellow => "Jaune",
            FrostWhite => "Blanc givré",
            FrostBlack => "Noir givré",
            FrostPurple => "Violet givré",
            FrostRed => "Rouge givré",
            FrostGreen => "Vert givré",
            FrostIce => "Bleu glacier",
            FrostOrange => "Orange givré",
            BlackGold => "Noir et or",
            WhiteGold => "Blanc et or",
        })
    }

    // Highlight, base, shadow and rim, shared by the picker and the SVG.
    #[rustfmt::skip]
    pub(crate) fn tones(self) -> [&'static str; 4] {
        match self {
            Black => ["67718a", "333b4e", "191f30", "080e19"],
            White => ["ffffff", "edf1f9", "c6d0e0", "8292ac"],
            Rose => ["ffdaea", "f98bb8", "d94b8a", "923768"],
            MetalPurple => ["bc55df", "791398", "48085c", "21052f"],
            MetalRed => ["ff7564", "d03228", "8a1b18", "4d0b10"],
            Silver => ["fcfdff", "c2c7d0", "838894", "454855"],
            Orange => ["ffc082", "ff813a", "d54a19", "8d2915"],
            Red => ["ff8882", "e74942", "b12e2d", "821920"],
            Shadow => ["ffffff", "e3e4eb", "b2b3c1", "535560"],
            Blaze => ["ffffff", "dad6d2", "98918e", "594c4a"],
            Sunset => ["ffcd99", "ff9850", "d95829", "962a16"],
            Pearl => ["eff8ff", "b6ceee", "89a0d4", "5a6899"],
            Coral => ["ffe2da", "f7baaf", "de867b", "994f55"],
            Petal => ["fff2ed", "f9d0ce", "eba6ae", "a96781"],
            Lake => ["ebfff6", "b6e1ca", "78b9a2", "46786c"],
            Blue => ["95d3ff", "448dea", "234ab2", "152667"],
            Lime => ["e6faaa", "a7de72", "6ba845", "35623d"],
            Gray => ["bdc3cf", "8a909a", "585f69", "323745"],
            Sand => ["fcf9eb", "e1d7c6", "b8aa96", "87705b"],
            Slate => ["889fb0", "425a6a", "2b3945", "192128"],
            Bordeaux => ["d79ab1", "a05d76", "753c52", "3b192d"],
            Night => ["a792ca", "56406e", "372347", "20152b"],
            Yellow => ["fff9ad", "ffdf36", "e9ab19", "9a5d15"],
            FrostWhite => ["fafbfb", "d8dedc", "a4b0b3", "606e76"],
            FrostBlack => ["8893a4", "465064", "283140", "121824"],
            FrostPurple => ["eedcff", "b491e1", "8958b9", "52327d"],
            FrostRed => ["ec737c", "a42f3c", "741e28", "420d17"],
            FrostGreen => ["82c894", "38794b", "1c512b", "0b2a1c"],
            FrostIce => ["effdff", "c7e7f2", "8bb4ca", "53748c"],
            FrostOrange => ["ffcea2", "ff9459", "e76537", "9a3e26"],
            BlackGold => ["6a6b75", "35333b", "1b1922", "110e16"],
            WhiteGold => ["fffefa", "f8f4eb", "d8cbb5", "96876f"],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::models::{MODELS, X1};

    #[test]
    fn x1_finishes_depend_on_revision() {
        let palette = |id| Color::for_model(Model::try_from(id).unwrap());
        assert_eq!(Color::for_model(X1), &[Black, White, MetalPurple, MetalRed]);
        assert_eq!(palette([2, 46]), Color::for_model(X1));
        assert_eq!(palette([2, 38]), &[Black, White]);
        assert_eq!(palette([1, 10]), &[Black, White, MetalRed, Silver]);
        assert_eq!(palette([1, 45]), &[MetalRed, MetalPurple]);
        assert_eq!(palette([1, 61]), &[Shadow, Blaze, Sunset]);
    }

    #[test]
    fn catalog_has_distinct_persistent_finishes() {
        for model in MODELS.iter().copied().chain([X1]) {
            let colors = Color::for_model(model);
            assert!(!colors.is_empty());
            for (i, &color) in colors.iter().enumerate() {
                assert!(!colors[..i].contains(&color), "{}: {color:?}", model.name);
                let saved = serde_json::to_string(&color).unwrap();
                assert_eq!(serde_json::from_str::<Color>(&saved).unwrap(), color);
                for tone in color.tones() {
                    assert_eq!(tone.len(), 6);
                    assert!(tone.bytes().all(|c| c.is_ascii_hexdigit()));
                }
            }
        }
    }
}
