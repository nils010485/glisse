use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hours {
    Ranges(u16, u16, u16, u16), // 1 kHz min/max, 8 kHz min/max
    Limits(u16, u16),           // Only 1 kHz max and 8 kHz min
}

// ATK HUB 3.2.38, Compx CID/MID. Sensor modes in device order:
// Standard (lowPerformance), Competition (highPerformance), Max (corded), 13K (corded13k).
#[rustfmt::skip]
fn hours(id: [u8; 2], mode: u8) -> Option<Hours> {
    use Hours::{Limits, Ranges as R};
    let modes: &[Hours] = match id {
        [1, 2] => &[R(160, 200, 34, 42), R(152, 190, 33, 40), R(45, 56, 27, 34)],
        [1, 3 | 5 | 10 | 46] =>
            &[R(480, 600, 65, 80), R(456, 570, 62, 76), R(80, 100, 50, 62), R(115, 144, 58, 72)],
        [1, 4] => &[R(130, 150, 23, 30), R(100, 120, 23, 30), R(32, 36, 20, 25)],
        [1, 6 | 12 | 15 | 33 | 37 | 38] =>
            &[R(480, 600, 65, 80), R(456, 570, 62, 76), R(103, 130, 64, 80), R(115, 144, 58, 72)],
        [1, 7 | 13] => &[R(64, 80, 13, 17), R(61, 76, 12, 16), R(19, 23, 11, 14)],
        [1, 8] => &[R(200, 250, 24, 30), R(190, 238, 23, 29), R(30, 38, 19, 23), R(43, 54, 22, 27)],
        [1, 9 | 45] => &[R(265, 320, 53, 67), R(252, 304, 51, 64), R(72, 90, 43, 54)],
        [1, 11 | 32 | 87] =>
            &[R(480, 600, 65, 80), R(320, 400, 65, 80), R(103, 130, 64, 80), R(115, 144, 58, 72)],
        [1, 16 | 19 | 50] =>
            &[R(300, 375, 41, 50), R(285, 356, 39, 48), R(50, 63, 31, 39), R(72, 90, 36, 45)],
        [1, 17 | 21] =>
            &[R(180, 225, 24, 30), R(171, 214, 23, 29), R(30, 38, 19, 23), R(43, 54, 22, 27)],
        [1, 23] => &[R(80, 100, 16, 20), R(70, 80, 15, 16), R(24, 30, 12, 15)],
        [1, 24] => &[R(180, 210, 24, 30), R(120, 150, 22, 28), R(32, 40, 20, 25)],
        [1, 27 | 28 | 31 | 52 | 91] =>
            &[R(160, 200, 16, 20), R(114, 142, 15, 20), R(20, 25, 13, 15), R(29, 36, 16, 18)],
        [1, 39 | 53] =>
            &[R(640, 800, 65, 80), R(456, 570, 62, 76), R(80, 100, 50, 62), R(115, 144, 58, 72)],
        [1, 42 | 54 | 58 | 60 | 61 | 62 | 63 | 64 | 80 | 90] =>
            &[R(240, 300, 24, 30), R(170, 214, 23, 29), R(30, 38, 19, 23), R(45, 54, 22, 27)],
        [1, 55] => &[R(180, 200, 25, 30), R(100, 120, 25, 30), R(35, 40, 21, 25)],
        [2, 42] => &[Limits(78, 14), Limits(50, 13), Limits(23, 12)],
        [2, 43 | 46 | 53 | 56] => &[Limits(150, 28), Limits(96, 26), Limits(43, 24)],
        [2, 50] => &[Limits(62, 12), Limits(40, 11), Limits(18, 10)],
        [2, 65 | 99 | 100 | 109] => &[Limits(250, 44), Limits(163, 42), Limits(76, 40)],
        _ => return None,
    };
    modes.get(usize::from(mode)).copied()
}

pub(super) fn estimate(settings: &crate::mouse::Settings, motion: bool) -> Option<gtk::Box> {
    let mode = settings.advanced.sensor_mode?;
    let range = |lo, hi| (lo, hi, format!("{lo}–{hi} h"));
    let (one, eight) = match hours(settings.model.id, mode)? {
        Hours::Ranges(lo1, hi1, lo8, hi8) => (range(lo1, hi1), range(lo8, hi8)),
        Hours::Limits(max, min) => (
            (max, max, tf!("Maximum : {} h", max)),
            (min, min, tf!("Minimum : {} h", min)),
        ),
    };
    let grid = gtk::Grid::builder()
        .column_spacing(14)
        .row_spacing(10)
        .build();
    let scale = one.1;
    for (row, rate, (lo, hi, text)) in [(0, "1 000 Hz", one), (1, "8 000 Hz", eight)] {
        let value = label(&text, "option-name");
        value.set_xalign(1.);
        grid.attach(&label(rate, "detail"), 0, row, 1, 1);
        grid.attach(&bar(lo, hi, scale, motion), 1, row, 1, 1);
        grid.attach(&value, 2, row, 1, 1);
    }

    let name = [tr("Standard"), tr("Compétition"), tr("Max"), "13K"][usize::from(mode)];
    let note = label(
        &tf!(
            "Mode du capteur : {} · Références ATK HUB, pas le temps restant.",
            name
        ),
        "subtitle",
    );
    note.set_wrap(true);
    let panel = section(tr("Autonomie à pleine charge"));
    let card = group();
    let body = padded(10);
    body.append(&grid);
    body.append(&note);
    card.append(&body);
    panel.append(&card);
    Some(panel)
}

fn bar(lo: u16, hi: u16, scale: u16, motion: bool) -> gtk::DrawingArea {
    let bar = gtk::DrawingArea::builder()
        .content_height(10)
        .hexpand(true)
        .valign(Align::Center)
        .build();
    bar.add_css_class("charge-symbol");
    bar.set_draw_func(move |area, c, w, h| {
        let y = f64::from(h) / 2.;
        let x = |v| y + f64::from((w - h).max(0)) * f64::from(v) / f64::from(scale);
        c.set_line_cap(gtk::cairo::LineCap::Round);
        c.set_line_width(f64::from(h));
        let mut ink = area.color();
        // Round caps turn a single published limit into a dot rather than a range.
        for (start, end, alpha) in [(0, scale, 0.12), (0, hi, 0.3), (lo, hi, 1.)] {
            ink.set_alpha(alpha);
            c.set_source_color(&ink);
            c.move_to(x(start), y);
            c.line_to(x(end), y);
            let _ = c.stroke();
        }
    });
    if motion {
        let start = std::cell::OnceCell::new();
        bar.add_tick_callback(move |bar, clock| {
            let now = clock.frame_time();
            let t = ((now - *start.get_or_init(|| now)) as f64 / 240_000.).min(1.);
            bar.set_opacity(0.35 + 0.65 * t);
            (t < 1.).into()
        });
    }
    bar
}

#[cfg(test)]
mod tests {
    use super::{Hours::*, hours};
    use crate::mouse::models::MODELS;

    #[test]
    fn exact_id_and_sensor_mode() {
        assert_eq!(hours([1, 58], 0), Some(Ranges(240, 300, 24, 30)));
        assert_eq!(hours([1, 11], 1), Some(Ranges(320, 400, 65, 80)));
        assert_eq!(hours([1, 11], 2), Some(Ranges(103, 130, 64, 80)));
        assert_eq!(hours([1, 11], 3), Some(Ranges(115, 144, 58, 72)));
        assert_eq!(hours([2, 42], 0), Some(Limits(78, 14)));
        assert_eq!(hours([1, 2], 3), None);
        assert_eq!(hours([1, 58], 4), None);
        assert_eq!(hours([1, 40], 0), None); // Same name as [1, 54], different MID.
        assert_eq!(hours([2, 85], 0), None);
    }

    #[test]
    fn catalogue_coverage_by_mode() {
        let mut ranges = [0; 4];
        let mut limits = [0; 4];
        for model in MODELS {
            for mode in 0..4 {
                match hours(model.id, mode) {
                    Some(Ranges(lo1, hi1, lo8, hi8)) => {
                        assert!(0 < lo1 && lo1 <= hi1 && 0 < lo8 && lo8 <= hi8 && hi8 <= hi1);
                        ranges[usize::from(mode)] += 1;
                    }
                    Some(Limits(max, min)) => {
                        assert!(0 < min && min <= max);
                        limits[usize::from(mode)] += 1;
                    }
                    None => (),
                }
            }
        }
        assert_eq!(ranges, [45, 45, 45, 36]);
        assert_eq!(limits, [10, 10, 10, 0]);
    }
}
