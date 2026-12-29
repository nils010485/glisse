#[cfg(unix)]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use linux::Tray;
#[cfg(windows)]
pub use windows::{Tray, notify};

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Open,
    Refresh,
    Quit,
    Unavailable,
}

#[derive(Clone, Debug)]
pub struct Status {
    pub model: &'static str,
    pub battery: Option<u8>,
    pub charging: bool,
    pub wireless: bool,
    pub dpi: String,
    pub rate: u16,
    pub profile: u8,
}

const ICON_SIZE: usize = 32;

fn status_lines(status: Option<&Status>) -> Vec<String> {
    let Some(s) = status else {
        return vec![tr("Souris indisponible").into()];
    };
    let mut lines = vec![format!("ATK {}", s.model)];
    if let Some(level) = s.battery {
        let mut battery = crate::tf!("Batterie : {} %", level);
        if s.charging {
            battery.push_str(" · ");
            battery.push_str(tr("En charge"));
        }
        lines.push(battery);
    }
    let profile = crate::tf!("Profil {}", s.profile);
    let connection = if s.wireless {
        tr("Sans fil 2,4 GHz")
    } else {
        tr("USB filaire")
    };
    lines.push(format!("{} DPI · {} Hz", s.dpi, s.rate));
    lines.push(format!("{profile} · {connection}"));
    lines
}

fn battery_argb(status: Option<&Status>) -> Vec<[u8; 4]> {
    const DARK: [u8; 4] = [255, 25, 26, 28];
    const LIGHT: [u8; 4] = [255, 250, 250, 250];
    let mut pixels = vec![[0; 4]; ICON_SIZE * ICON_SIZE];
    let (rows, _) = pixels.as_chunks_mut::<ICON_SIZE>();
    let mut rect = |x: usize, y: usize, w: usize, h: usize, color| {
        for row in &mut rows[y..y + h] {
            row[x..x + w].fill(color);
        }
    };
    rect(0, 6, 29, 20, DARK);
    rect(29, 12, 3, 8, DARK);
    rect(1, 7, 27, 18, LIGHT);
    rect(29, 13, 2, 6, LIGHT);
    rect(3, 9, 23, 14, DARK);
    if let Some(s) = status
        && let Some(level) = s.battery
    {
        let width = (usize::from(level.min(100)) * 19).div_ceil(100);
        rect(5, 11, width, 10, LIGHT);
        if s.charging {
            let bolt = [
                (15, 5),
                (13, 6),
                (11, 6),
                (9, 12),
                (8, 12),
                (12, 6),
                (11, 5),
                (10, 4),
            ];
            for (border, color) in [(1, DARK), (0, [255, 255, 196, 48])] {
                for (i, (x, w)) in bolt.into_iter().enumerate() {
                    rect(
                        x - border,
                        8 + 2 * i - border,
                        w + 2 * border,
                        2 + 2 * border,
                        color,
                    );
                }
            }
        }
    } else {
        rect(9, 14, 11, 4, LIGHT);
    }
    pixels
}
