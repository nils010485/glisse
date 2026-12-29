use std::f64::consts::{FRAC_PI_2, PI, TAU};

use gtk::cairo::{Context, FontSlant, FontWeight, LineCap, LineJoin};

use super::art;

pub(super) type Rgb = (f64, f64, f64);
type Point = (f64, f64);

pub(super) const BLUE: Rgb = (0.41, 0.71, 1.);
pub(super) const MINT: Rgb = (0.35, 0.90, 0.77);
pub(super) const GOLD: Rgb = (1., 0.77, 0.43);
pub(super) const VIOLET: Rgb = (0.73, 0.62, 1.);
pub(super) const TEXT: Rgb = (0.93, 0.96, 1.);
pub(super) const MUTED: Rgb = (0.67, 0.75, 0.87);
pub(super) const GRID: Rgb = (0.23, 0.31, 0.43);

pub(super) struct Chart<'a> {
    pub c: &'a Context,
    pub w: f64,
    pub t: f64,
}

impl<'a> Chart<'a> {
    pub fn new(c: &'a Context, width: f64, height: f64, t: f64) -> Self {
        art::dot_grid(c, width as i32, height as i32);
        let scale = (width / 400.).min(height / 128.).min(1.2);
        let w = width / scale;
        c.translate(0., (height - 128. * scale) / 2.);
        c.scale(scale, scale);
        c.set_line_cap(LineCap::Round);
        c.set_line_join(LineJoin::Round);
        let family = if cfg!(windows) {
            "Segoe UI"
        } else {
            "Adwaita Sans"
        };
        c.select_font_face(family, FontSlant::Normal, FontWeight::Normal);
        c.set_font_size(13.);
        Self { c, w, t }
    }

    pub fn ink(&self, (r, g, b): Rgb, alpha: f64) {
        self.c.set_source_rgba(r, g, b, alpha);
    }

    pub fn line(&self, start: Point, end: Point, color: Rgb, thickness: f64) {
        self.ink(color, 1.);
        self.c.set_line_width(thickness);
        self.c.move_to(start.0, start.1);
        self.c.line_to(end.0, end.1);
        self.c.stroke().unwrap();
    }

    pub fn arrow(&self, start: Point, end: Point, color: Rgb) {
        let angle = (end.1 - start.1).atan2(end.0 - start.0);
        self.line(start, end, color, 1.8);
        for a in [angle - 0.63, angle + 0.63] {
            let tip = (end.0 - 6. * a.cos(), end.1 - 6. * a.sin());
            self.line(end, tip, color, 1.8);
        }
    }

    pub fn dot(&self, (x, y): Point, radius: f64, color: Rgb) {
        self.ink(color, 1.);
        self.c.arc(x, y, radius, 0., TAU);
        self.c.fill().unwrap();
    }

    pub fn ring(&self, (x, y): Point, radius: f64, color: Rgb) {
        self.ink(color, 1.);
        self.c.set_line_width(1.5);
        self.c.arc(x, y, radius, 0., TAU);
        self.c.stroke().unwrap();
    }

    pub fn text(&self, (x, y): Point, text: &str, color: Rgb) {
        let extents = self.c.text_extents(text).unwrap();
        self.ink(color, 1.);
        self.c
            .move_to((x - extents.x_advance() / 2.).round(), (y + 4.5).round());
        self.c.show_text(text).unwrap();
        self.c.new_sub_path();
    }

    fn chip_width(&self, text: &str) -> f64 {
        self.c.text_extents(text).unwrap().x_advance() + 24.
    }

    pub fn chip(&self, (x, y): Point, text: &str, color: Rgb) {
        let dx = self.chip_width(text) / 2. - 8.;
        for (cx, cy, a) in [
            (dx, -7., -FRAC_PI_2),
            (dx, 7., 0.),
            (-dx, 7., FRAC_PI_2),
            (-dx, -7., PI),
        ] {
            self.c.arc(x + cx, y + cy, 8., a, a + FRAC_PI_2);
        }
        self.c.close_path();
        self.ink(color, 0.1);
        self.c.fill_preserve().unwrap();
        self.ink(color, 0.32);
        self.c.set_line_width(1.);
        self.c.stroke().unwrap();
        self.text((x, y), text, color);
    }

    pub fn flow(&self, labels: &[&str]) {
        let count = labels.len() - 1;
        let total: f64 = labels.iter().map(|name| self.chip_width(name)).sum();
        let gap = ((self.w - total - 32.) / count as f64).clamp(36., 100.);
        let width = total + gap * count as f64;
        let scale = ((self.w - 24.) / width).min(1.);
        self.c.save().unwrap();
        self.c.translate((self.w - width * scale) / 2., 64.);
        self.c.scale(scale, scale);
        let mut x = 0.;
        for (i, label) in labels.iter().enumerate() {
            let size = self.chip_width(label);
            let color = if i == 0 {
                BLUE
            } else if i == count {
                MINT
            } else {
                VIOLET
            };
            self.chip((x + size / 2., 0.), label, color);
            x += size;
            if i < count {
                let a = x + 8.;
                let b = x + gap - 8.;
                self.arrow((a, 0.), (b, 0.), GRID);
                let progress = (self.t * count as f64 - i as f64).clamp(0., 1.);
                if progress > 0. {
                    self.arrow((a, 0.), (a + progress * (b - a), 0.), MUTED);
                }
                x += gap;
            }
        }
        self.c.restore().unwrap();
    }
}
