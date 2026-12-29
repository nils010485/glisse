#![cfg_attr(windows, windows_subsystem = "windows")]

mod firmware;
mod hid;
mod i18n;
mod mouse;
mod preferences;
mod tray;
mod ui;
mod updates;
#[cfg(windows)]
mod windows;

use std::io::{self, Write};

use i18n::tr;
use mouse::Mouse;

fn main() -> anyhow::Result<()> {
    #[cfg(windows)]
    windows::attach_cli();
    let language = preferences::Preferences::load()
        .unwrap_or_default()
        .language;
    language.activate();
    match std::env::args().nth(1).as_deref() {
        None => ui::run(false),
        Some("--background") => ui::run(true),
        Some("--status") => {
            let mouse = Mouse::load().inspect_err(|_| {
                if let Some(receiver) = firmware::Target::standalone_receiver(None)
                    && let Some(version) = receiver.installed
                {
                    eprintln!(
                        "{} · {}",
                        tr("Récepteur USB"),
                        tf!("Micrologiciel {}", version)
                    );
                }
            })?;
            let s = &mouse.settings;
            let dpi = s.stages[s.active];
            let connection = if mouse.device.wireless {
                tr("2,4 GHz")
            } else {
                "USB"
            };
            let power = mouse
                .battery
                .map(|level| {
                    let mut line = tf!("Batterie : {} %", level);
                    if mouse.charging {
                        line.push_str(tr(" (en charge)"));
                    }
                    line.push('\n');
                    line
                })
                .unwrap_or_default();
            writeln!(
                io::stdout(),
                "{}",
                tf!(
                    "ATK {model} — {connection} ({path}) — firmware {firmware}\n{power}Profil {profile} : palier {active}/{count} — {x} × {y} DPI — {rate} Hz",
                    connection = connection,
                    model = s.model.name,
                    power = power,
                    path = mouse.device.path.display(),
                    firmware = mouse.firmware,
                    profile = mouse.profile + 1,
                    active = s.active + 1,
                    count = s.stages.len(),
                    x = dpi.x,
                    y = dpi.y,
                    rate = s.rate
                )
            )?;
            if let Some(version) = mouse.receiver_firmware {
                writeln!(
                    io::stdout(),
                    "{} · {}",
                    tr("Récepteur USB"),
                    tf!("Micrologiciel {}", version)
                )?;
            }
        }
        Some("--help" | "-h") => println!(
            "{}",
            tr(
                "glisse [--status | --background]\n  --status       Lire les réglages sans ouvrir l’interface\n  --background   Démarrer dans la zone de notification"
            )
        ),
        Some(other) => anyhow::bail!(tf!("Option inconnue : {other}", other = other)),
    }
    Ok(())
}
