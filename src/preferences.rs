#[cfg(unix)]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use linux::{autostart, notify, set_autostart};
#[cfg(windows)]
pub use windows::{autostart, notify, set_autostart, system_dark};

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use anyhow::{Result, ensure};
use gtk::glib;
use serde::{Deserialize, Serialize};

use crate::i18n::{Language, tr};
use crate::tf;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: Language,
    pub onboarded: bool,
    pub theme: Theme,
    pub animations: bool,
    pub tray: bool,
    pub hide_on_close: bool,
    pub low_battery: bool,
    pub auto_updates: bool,
    pub last_update_check: u64,
    pub threshold: u8,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Language::system(),
            onboarded: false,
            theme: Theme::System,
            animations: true,
            tray: true,
            hide_on_close: true,
            low_battery: true,
            auto_updates: true,
            last_update_check: 0,
            threshold: 20,
        }
    }
}

pub fn directory() -> PathBuf {
    glib::user_config_dir().join("glisse")
}

impl Preferences {
    pub fn motion(&self) -> bool {
        self.animations && gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations())
    }

    pub fn load() -> Result<Self> {
        let file = directory().join("preferences.json");
        let bytes = match fs::read(file) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            other => other?,
        };
        let prefs: Self = serde_json::from_slice(&bytes)?;
        ensure!(
            (5..=50).contains(&prefs.threshold) && prefs.threshold.is_multiple_of(5),
            tr("Seuil de batterie invalide")
        );
        Ok(prefs)
    }

    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(directory())?;
        glib::file_set_contents(
            directory().join("preferences.json"),
            &serde_json::to_vec_pretty(self)?,
        )?;
        Ok(())
    }
}

#[derive(Default)]
pub struct BatteryAlert {
    sent: bool,
}

impl BatteryAlert {
    pub fn check(&mut self, prefs: Preferences, level: u8, charging: bool) -> bool {
        if !prefs.low_battery || charging || level >= prefs.threshold + 5 {
            self.sent = false;
        }
        if prefs.low_battery && !charging && level <= prefs.threshold && !self.sent {
            self.sent = true;
            return true;
        }
        false
    }
}

fn notification_text(level: Option<u8>) -> (String, &'static str) {
    match level {
        Some(value) => (
            tf!("Batterie faible · {} %", value),
            tr("Branchez votre souris pour la recharger."),
        ),
        None => (
            tr("Notification de test").to_owned(),
            tr("Les notifications de batterie fonctionnent."),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_crossing_hysteresis_and_recharge() {
        let mut guard = BatteryAlert::default();
        let mut prefs = Preferences::default();
        for (value, charging, alert) in [
            (21, false, false),
            (20, false, true),
            (18, false, false),
            (22, false, false),
            (20, false, false),
            (25, false, false),
            (19, false, true),
            (17, true, false),
            (16, false, true),
        ] {
            assert_eq!(guard.check(prefs, value, charging), alert);
        }
        prefs.low_battery = false;
        assert!(!guard.check(prefs, 5, false));
        prefs.threshold = 30;
        prefs.low_battery = true;
        assert!(guard.check(prefs, 28, false));
    }
}
