use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Language {
    #[default]
    Fr,
    En,
    Es,
}

pub const LANGUAGES: [Language; 3] = [Language::Fr, Language::En, Language::Es];
pub const NAMES: [&str; 3] = ["Français", "English", "Español"];

static CURRENT: AtomicU8 = AtomicU8::new(Language::Fr as u8);
static MESSAGES: LazyLock<HashMap<String, [String; 2]>> = LazyLock::new(|| {
    let mut messages = HashMap::new();
    for file in [
        include_str!("locale/device.tsv"),
        include_str!("locale/ui.tsv"),
        include_str!("locale/endurance.tsv"),
        include_str!("locale/maintenance.tsv"),
        include_str!("locale/diagrams.tsv"),
        include_str!("locale/explain-actions.tsv"),
        include_str!("locale/explain-system.tsv"),
        include_str!("locale/updates.tsv"),
        include_str!("locale/tuning.tsv"),
        include_str!("locale/lighting.tsv"),
        include_str!("locale/tracking.tsv"),
        include_str!("locale/pairing.tsv"),
    ] {
        for line in file.lines().filter(|l| !l.is_empty()) {
            let (fr, rest) = line.split_once('\t').expect("Missing English translation");
            let (en, es) = rest.split_once('\t').expect("Missing Spanish translation");
            let translations = [en, es].map(|s| s.replace("\\n", "\n"));
            let previous = messages.insert(fr.replace("\\n", "\n"), translations);
            assert!(previous.is_none(), "Duplicate translation: {fr}");
        }
    }
    messages
});

impl Language {
    pub fn system() -> Self {
        let names = gtk::glib::language_names();
        for name in names {
            match name.split(['_', '-', '.', '@']).next() {
                Some("fr") => return Self::Fr,
                Some("es") => return Self::Es,
                Some("en") => return Self::En,
                _ => (),
            }
        }
        Self::En
    }

    pub fn activate(self) {
        CURRENT.store(self as u8, Ordering::Relaxed);
    }
}

pub fn tr(source: &str) -> &str {
    let index = CURRENT.load(Ordering::Relaxed) as usize;
    if index == 0 {
        return source;
    }
    MESSAGES.get(source).map_or(source, |msg| &msg[index - 1])
}

pub fn interpolate(template: &str, values: &[(&str, String)]) -> String {
    let mut text = String::new();
    let mut positional = values.iter().filter(|(k, _)| k.is_empty());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else {
            break;
        };
        text.push_str(before);
        let value = if name.is_empty() {
            positional.next()
        } else {
            values
                .iter()
                .find(|(k, _)| *k == name.trim_end_matches(":#"))
        };
        if let Some((_, value)) = value {
            text.push_str(value);
        } else {
            text.push('{');
            text.push_str(name);
            text.push('}');
        }
        rest = tail;
    }
    text.push_str(rest);
    text
}

#[macro_export]
macro_rules! tf {
    ($source:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::interpolate($crate::i18n::tr($source), &[$((stringify!($name), ($value).to_string())),+])
    };
    ($source:literal, $($value:expr),+ $(,)?) => {
        $crate::i18n::interpolate($crate::i18n::tr($source), &[$(("", ($value).to_string())),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_preserve_user_values() {
        assert_eq!(crate::tf!("{} / {}", "{a}", 2), "{a} / 2");
        assert_eq!(crate::tf!("{b} {a}", a = 2, b = 1), "1 2");
    }

    #[test]
    fn catalogue_fields_match() {
        fn fields(value: &str) -> Vec<&str> {
            let mut names: Vec<_> = value
                .split('{')
                .skip(1)
                .map(|s| s.split_once('}').unwrap().0)
                .collect();
            names.sort_unstable();
            names
        }
        for (source, translations) in MESSAGES.iter() {
            for text in translations {
                assert!(!text.is_empty() && !text.contains('\t'), "{source}");
                assert_eq!(fields(source), fields(text), "{source}");
            }
        }
    }
}
