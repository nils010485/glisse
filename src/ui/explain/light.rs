use std::f64::consts::TAU;

use super::*;

pub(in crate::ui) const STAGES: Tip = Tip::new(
    "Sélectionnez un palier puis une couleur. Cela ne change ni sa sensibilité ni le palier actif. Sans voyant réglable, la couleur sert de repère dans Glisse.",
    |d| {
        let step = (d.w * 0.3).min(180.);
        for (i, label) in ["400 DPI", "800 DPI", "1 600 DPI"].into_iter().enumerate() {
            let x = d.w / 2. + step * (i as f64 - 1.);
            let t = (3. * d.t - i as f64).clamp(0., 1.);
            d.line((x - 42., 48.), (x + 42., 48.), GRID, 6.);
            d.line(
                (x - 42., 48.),
                (x - 42. + 84. * t, 48.),
                [BLUE, MINT, VIOLET][i],
                6.,
            );
            d.text((x, 78.), label, TEXT);
        }
    },
);

pub(in crate::ui) const HEX: Tip = Tip::new(
    "Après le #, chaque paire de caractères règle une composante : rouge, vert, puis bleu. 00 l’éteint et FF la pousse au maximum. Vous pouvez aussi coller un code à six chiffres.",
    |d| {
        let left = d.w / 2. - 164.;
        d.text((left, 53.), "#", TEXT);
        for (i, (code, label, ink)) in [
            ("2A", tr("Rouge"), (1., 0.47, 0.48)),
            ("71", tr("Vert"), MINT),
            ("FF", tr("Bleu"), BLUE),
        ]
        .into_iter()
        .enumerate()
        {
            let x = left + 36. + 60. * i as f64;
            d.chip((x, 53.), code, ink);
            d.text((x, 88.), label, MUTED);
        }
        d.arrow((left + 196., 53.), (left + 235., 53.), MUTED);
        d.line((left + 255., 53.), (left + 325., 53.), GRID, 9.);
        d.line(
            (left + 255., 53.),
            (left + 255. + 70. * d.t, 53.),
            (0.165, 0.443, 1.),
            9.,
        );
        d.text((left + 290., 88.), "#2A71FF", TEXT);
    },
);

pub(in crate::ui) const DPI: Tip = Tip::new(
    "En mode fixe, le voyant garde la même intensité. En respiration, il s’éclaire puis s’atténue en boucle. Éteindre le voyant conserve les couleurs des paliers.",
    |d| pulse(d, [(tr("Fixe"), 0.), (tr("Respiration"), 3.)]),
);

pub(in crate::ui) const INDICATOR: Tip = Tip::new(
    "Choisissez l’information à afficher sur le récepteur : fréquence à la connexion, niveau de charge ou alerte de batterie faible. Ce voyant est indépendant des notifications du bureau.",
    |d| d.flow(&[tr("Batterie"), tr("Récepteur USB"), tr("Voyant")]),
);

pub(in crate::ui) const RECEIVER: Tip = Tip::new(
    "L’effet lumineux appartient au récepteur. Changer de profil sur la souris ne le modifie pas. Pour choisir une couleur unique, utilisez Fixe ou Respiration.",
    |d| {
        for (i, ink) in [BLUE, MINT, VIOLET].into_iter().enumerate() {
            let y = 27. + i as f64 * 37.;
            d.chip((d.w * 0.23, y), &tf!("Profil {}", i + 1), ink);
            let a = d.w * 0.23 + 48.;
            let b = d.w * 0.73 - 74.;
            d.line((a, y), (b, 64.), GRID, 1.5);
            d.dot((a + (b - a) * d.t, y + (64. - y) * d.t), 3., ink);
        }
        d.chip((d.w * 0.73, 64.), tr("Récepteur USB"), TEXT);
        d.line((d.w * 0.73 - 25., 90.), (d.w * 0.73 + 25., 90.), GOLD, 4.);
    },
);

pub(in crate::ui) const SLEEP: Tip = Tip::new(
    "Après le délai choisi sans activité, seule la lumière du récepteur s’éteint. La veille de la souris se règle séparément dans Batterie.",
    |d| d.flow(&[tr("Voyant allumé"), "1 min", tr("Éteint")]),
);

pub(in crate::ui) const BRIGHTNESS: Tip = Tip::new(
    "La luminosité règle la quantité de lumière émise, pas la teinte. Une intensité douce reste plus discrète dans une pièce sombre.",
    |d| {
        for (i, name) in [tr("Douce"), tr("Moyenne"), tr("Intense")]
            .into_iter()
            .enumerate()
        {
            let x = d.w * (i as f64 + 0.5) / 3.;
            let intensity = (i + 1) as f64 / 3.;
            d.line((x - 37., 46.), (x + 37., 46.), GRID, 8.);
            d.ink(MINT, intensity * d.t);
            d.c.move_to(x - 37., 46.);
            d.c.line_to(x + 37., 46.);
            d.c.stroke().unwrap();
            d.text((x, 84.), name, TEXT);
        }
    },
);

pub(in crate::ui) const SPEED: Tip = Tip::new(
    "La vitesse règle le nombre de cycles dans un même intervalle. Un rythme rapide répète l’effet plus souvent, sans augmenter sa luminosité maximale.",
    |d| pulse(d, [(tr("Lente"), 2.), (tr("Rapide"), 5.)]),
);

fn pulse(d: &Chart<'_>, modes: [(&str, f64); 2]) {
    for (i, (name, cycles)) in modes.into_iter().enumerate() {
        let y = 37. + i as f64 * 54.;
        let color = [BLUE, MINT][i];
        d.text((65., y), name, color);
        d.line((128., y), (d.w - 24., y), GRID, 1.);
        for j in 0..=160 {
            let t = d.t * f64::from(j) / 160.;
            d.c.line_to(128. + (d.w - 152.) * t, y - 14. * (t * TAU * cycles).sin());
        }
        d.ink(color, 1.);
        d.c.set_line_width(2.5);
        d.c.stroke().unwrap();
    }
}
