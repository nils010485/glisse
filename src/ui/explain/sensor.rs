use std::f64::consts::{PI, TAU};

use super::*;

pub(in crate::ui) const DPI: Tip = Tip::new(
    "Pour le même geste, doubler les DPI double la distance parcourue à l’écran, à réglages du pointeur identiques. Diminuez-les si vous dépassez souvent votre cible.",
    |d| {
        for (name, y, factor, ink) in [("800 DPI", 38., 0.5, BLUE), ("1 600 DPI", 90., 1., MINT)] {
            lane(d, name, y, ink);
            let step = (d.w - 154.) / 20.;
            for i in 0..=20 {
                let x = 124. + step * i as f64;
                d.line((x, y - 5.), (x, y + 5.), GRID, 1.);
            }
            let end = 124. + step * 20. * factor * d.t;
            d.line((124., y), (end, y), ink, 3.);
            d.dot((end, y), 5., ink);
        }
    },
);

pub(in crate::ui) const AXES: Tip = Tip::new(
    "X règle la vitesse horizontale, Y la verticale. Avec des valeurs différentes, un même geste en diagonale change de direction à l’écran. Relier les axes copie X sur Y.",
    |d| {
        for (x, dx, caption, ink) in [
            (d.w * 0.25, 58., "X = Y", BLUE),
            (d.w * 0.75, 96., "X > Y", MINT),
        ] {
            let origin = (x - 48., 83.);
            d.line(origin, (x + 60., 83.), GRID, 1.5);
            d.line(origin, (origin.0, 15.), GRID, 1.5);
            d.line(origin, (origin.0 + 58., 25.), GRID, 2.);
            let to = (origin.0 + dx * d.t, 83. - 58. * d.t);
            d.arrow(origin, to, ink);
            d.dot(origin, 3., ink);
            d.text((x, 106.), caption, TEXT);
        }
    },
);

pub(in crate::ui) const STAGES: Tip = Tip::new(
    "Chaque palier mémorise une sensibilité. Dupliquez le palier actif avec +, ajustez sa valeur puis associez « Cycle des DPI » à un bouton pour passer de l’un à l’autre.",
    |d| {
        let step = (d.w * 0.32).min(186.);
        let left = d.w / 2. - step;
        let right = left + 2. * step;
        for (i, label) in ["400 DPI", "800 DPI", "1 600 DPI"].into_iter().enumerate() {
            let x = left + step * i as f64;
            d.chip((x, 49.), label, [BLUE, MINT, VIOLET][i]);
            if i < 2 {
                d.arrow((x + 47., 49.), (x + step - 49., 49.), MUTED);
            }
        }
        d.line((right, 72.), (right, 94.), GRID, 1.5);
        d.line((right, 94.), (left, 94.), GRID, 1.5);
        d.arrow((left, 94.), (left, 73.), MUTED);
        d.dot((left + (right - left) * (1. - d.t), 94.), 4., BLUE);
    },
);

pub(in crate::ui) const RATE: Tip = Tip::new(
    "Chaque point représente un envoi USB. À 1 000 Hz, ils sont espacés de 1 ms au lieu de 2 ms à 500 Hz. Monter en fréquence sollicite davantage le processeur et la batterie.",
    |d| {
        for (name, y, steps, ink) in [("500 Hz", 32., 4, BLUE), ("1 000 Hz", 79., 8, MINT)] {
            lane(d, name, y, ink);
            for i in 0..=steps {
                let p = f64::from(i) / f64::from(steps);
                let x = 124. + (d.w - 154.) * p;
                d.dot((x, y), 4.5, if p <= d.t { ink } else { GRID });
                if steps == 8 && i % 2 == 0 {
                    d.text((x, 106.), &format!("{i} ms"), MUTED);
                }
            }
        }
    },
);

pub(in crate::ui) const LIFT: Tip = Tip::new(
    "Au-delà de cette hauteur, la souris ne suit plus le tapis. Choisissez une valeur basse si le curseur bouge quand vous la soulevez, ou plus haute si le suivi se coupe trop tôt.",
    |d| {
        for (x, lift, label, ink) in [
            (d.w * 0.25, 8., tr("Suivi"), MINT),
            (d.w * 0.75, 8. + 36. * d.t, tr("Suivi coupé"), GOLD),
        ] {
            let y = 87. - lift;
            d.line((x - 76., 88.), (x + 76., 88.), MUTED, 2.);
            d.c.set_dash(&[4., 5.], 0.);
            d.line((x - 78., 62.), (x + 78., 62.), GRID, 1.5);
            d.c.set_dash(&[], 0.);
            d.c.move_to(x - 43., y);
            d.c.curve_to(x - 38., y - 36., x + 20., y - 39., x + 43., y - 6.);
            d.c.line_to(x + 43., y);
            d.c.close_path();
            d.ink(TEXT, 0.94);
            d.c.set_line_width(2.);
            d.c.stroke().unwrap();
            d.line((x - 7., y + 1.), (x + 7., y + 1.), ink, 3.);
            if lift < 25. {
                d.line((x, y + 3.), (x, 87.), ink, 2.);
            }
            d.text((x, 106.), label, ink);
        }
    },
);

pub(in crate::ui) const MODE: Tip = Tip::new(
    "Le capteur photographie la surface plus souvent dans les modes rapides. Cela peut réduire le délai de suivi, sans modifier les DPI ni la fréquence USB. Standard préserve la batterie.",
    |d| {
        for (name, y, count, ink) in [(tr("Standard"), 37., 6, BLUE), (tr("Max"), 91., 12, MINT)] {
            lane(d, name, y, ink);
            for i in 0..count {
                let p = f64::from(i) / f64::from(count - 1);
                let x = 124. + p * (d.w - 154.);
                let color = if d.t >= p { ink } else { GRID };
                d.ink(color, 0.18);
                d.c.rectangle(x - 8., y - 11., 16., 22.);
                d.c.fill().unwrap();
                d.line((x - 3., y + 5.), (x + 3., y - 5.), color, 2.);
            }
        }
    },
);

pub(in crate::ui) const SYNC: Tip = Tip::new(
    "Motion Sync cale les relevés du capteur juste avant les envois USB. Le suivi devient plus régulier, parfois au prix d’un léger délai. Désactivez-le si vous privilégiez la réactivité.",
    |d| {
        let mid = d.w / 2.;
        d.dot((mid - 136., 20.), 4., BLUE);
        d.text((mid - 60., 20.), tr("Relevé du capteur"), TEXT);
        d.line((mid + 39., 13.), (mid + 39., 27.), MUTED, 1.8);
        d.text((mid + 93., 20.), tr("Envoi USB"), TEXT);
        let left = 112.;
        let offsets = [0.46, 0.16, 0.64, 0.33, 0.2, 0.58, 0.3];
        let step = (d.w - left - 26.) / offsets.len() as f64;
        for (name, y, ink) in [(tr("Sans"), 56., BLUE), (tr("Avec"), 99., MINT)] {
            d.chip((54., y), name, ink);
            d.line((left, y), (d.w - 18., y), GRID, 1.);
        }
        for (i, offset) in offsets.into_iter().enumerate() {
            let x = left + (i + 1) as f64 * step;
            d.c.set_dash(&[2., 4.], 0.);
            d.line((x, 66.), (x, 89.), GRID, 1.);
            d.c.set_dash(&[], 0.);
            for (y, lag, ink) in [(56., offset, BLUE), (99., 0.13, MINT)] {
                let sample = x - step * lag;
                let t = (d.t * 8. - i as f64).clamp(0., 1.);
                d.ink(ink, 0.13 * t);
                d.c.rectangle(sample, y - 8., x - sample, 16.);
                d.c.fill().unwrap();
                d.line((x, y - 11.), (x, y + 11.), MUTED, 1.6);
                if t > 0. {
                    d.line((sample, y), (sample + (x - sample) * t, y), ink, 1.5);
                    d.dot((sample, y), 4.4 * t, ink);
                }
            }
        }
    },
);

pub(in crate::ui) const SNAP: Tip = Tip::new(
    "Une trajectoire presque droite est redressée. C’est pratique pour tracer une ligne, mais la correction peut masquer une petite diagonale volontaire quand vous visez.",
    |d| paths(d, true),
);

pub(in crate::ui) const RIPPLE: Tip = Tip::new(
    "Le filtre atténue les petites oscillations sans redresser toute la courbe. Essayez-le si le pointeur tremble à haute sensibilité. Coupez-le si les gestes fins semblent amortis.",
    |d| paths(d, false),
);

fn paths(d: &Chart<'_>, straight: bool) {
    for (filtered, y, ink) in [(false, 35., BLUE), (true, 93., MINT)] {
        let label = match (straight, filtered) {
            (_, false) => tr("Sans filtre"),
            (true, true) => tr("Redressé"),
            _ => tr("Lissé"),
        };
        lane(d, label, y, ink);
        let mut end = (124., y);
        for i in 0..=200 {
            let p = f64::from(i) * d.t / 200.;
            let delta = if straight {
                if filtered {
                    0.
                } else {
                    10. * (p * 5.).sin() + 4. * (p * 13.).sin()
                }
            } else {
                let noise = if filtered {
                    0.
                } else {
                    4. * (p * 82.).sin() + 3. * (p * 124.).sin()
                };
                12. * (p * TAU).sin() + noise
            };
            end = (124. + (d.w - 154.) * p, y + delta);
            d.c.line_to(end.0, end.1);
        }
        d.ink(ink, 1.);
        d.c.set_line_width(2.5);
        d.c.stroke().unwrap();
        d.dot(end, 4.5, ink);
    }
}

pub(in crate::ui) const RANGE: Tip = Tip::new(
    "Ce mode renforce la liaison radio, pas la vitesse du curseur. Rapprochez d’abord le récepteur. Si les coupures persistent à distance, activez-le en échange d’un peu d’autonomie.",
    |d| {
        for (name, y, n, ink) in [
            (tr("Standard"), 35., 3, BLUE),
            (tr("Longue portée"), 93., 6, MINT),
        ] {
            d.text((76., y), name, TEXT);
            d.dot((156., y), 4., ink);
            for i in 1..=6 {
                let x = 156. + (d.w - 214.) * f64::from(i) / 6.;
                let lit = i <= n && f64::from(i) <= d.t * 6.;
                d.ink(if lit { ink } else { GRID }, 1.);
                d.c.move_to(x - 5., y - 14.);
                d.c.curve_to(x + 2., y - 8., x + 2., y + 8., x - 5., y + 14.);
                d.c.set_line_width(2.2);
                d.c.stroke().unwrap();
            }
            d.ring((d.w - 31., y), 7., MUTED);
            d.dot(
                (d.w - 31., y),
                3.,
                if n == 6 && d.t > 0.9 { MINT } else { GRID },
            );
        }
    },
);

pub(in crate::ui) const ROTATION: Tip = Tip::new(
    "La rotation corrige une inclinaison constante de la main, même dans les courbes. Pour l’étalonner, tracez une ligne horizontale avec votre prise habituelle.",
    |d| {
        let origin = (d.w * 0.16, 84.);
        let x = origin.0 + d.w * 0.68 * d.t;
        d.line(origin, (d.w * 0.84, 84.), GRID, 1.);
        d.arrow(origin, (x, 84. - 56. * d.t), BLUE);
        d.arrow(origin, (x, 84.), MINT);
        d.dot(origin, 4., TEXT);
        d.text((d.w * 0.5, 25.), tr("Geste incliné"), BLUE);
        d.text((d.w * 0.5, 105.), tr("Trajet corrigé"), MINT);
    },
);

pub(in crate::ui) const DYNAMIC: Tip = Tip::new(
    "La vitesse du geste détermine le multiplicateur. À 800 DPI, 1× garde 800 DPI et 1,5× donne 1 200 DPI. En mode personnalisé, déplacez les points pour régler la transition.",
    |d| {
        for (name, y, k, ink) in [("1×", 36., 2. / 3., BLUE), (tr("1,5×"), 92., 1., MINT)] {
            d.chip((52., y), name, ink);
            let x = 106. + (d.w - 226.) * k * d.t;
            d.arrow((106., y), (x, y), ink);
            d.text(
                (d.w - 62., y),
                if k < 1. { "800 DPI" } else { "1 200 DPI" },
                TEXT,
            );
        }
    },
);

pub(in crate::ui) const CENTER: Tip = Tip::new(
    "À rotation du poignet égale, un point de suivi plus éloigné du poignet parcourt un arc plus long. Déplacez le point par petits pas. Zéro rétablit le centre.",
    |d| {
        let pivot = (d.w * 0.33, 109.);
        let a = -PI * 0.72;
        let end = a + d.t * PI * 0.44;
        d.dot(pivot, 4., TEXT);
        d.line(
            pivot,
            (pivot.0 + 98. * end.cos(), pivot.1 + 98. * end.sin()),
            GRID,
            1.8,
        );
        for (radius, name, ink) in [(47., tr("Centré"), BLUE), (89., tr("Avancé"), MINT)] {
            d.ink(ink, 1.);
            d.c.set_line_width(2.5);
            d.c.arc(pivot.0, pivot.1, radius, a, end);
            d.c.stroke().unwrap();
            d.dot(
                (pivot.0 + radius * end.cos(), pivot.1 + radius * end.sin()),
                5.,
                ink,
            );
            d.chip((d.w * 0.72, 131. - radius), name, ink);
        }
    },
);

fn lane(d: &Chart<'_>, name: &str, y: f64, ink: Rgb) {
    d.text((62., y), name, ink);
    d.line((124., y), (d.w - 30., y), GRID, 1.);
}
