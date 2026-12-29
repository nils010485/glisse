use super::*;

use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(in crate::ui) const BINDINGS: [Tip; 6] = [
    Tip::new(
        "Glisse protège le clic gauche pour que vous puissiez toujours sélectionner un élément.",
        |d| binding(d, 0, tr("Clic gauche")),
    ),
    Tip::new(
        "« Clic droit » ouvre le menu de l’élément sous le pointeur.",
        |d| binding(d, 1, tr("Clic droit")),
    ),
    Tip::new(
        "« Clic central » ouvre un lien dans un nouvel onglet. Modifier ce clic ne change pas le défilement.",
        |d| binding(d, 2, tr("Clic central")),
    ),
    Tip::new(
        "Sous le pouce, côté paume. Avec « Précédent », ce bouton permet de revenir d’une page.",
        |d| binding(d, 3, tr("Précédent")),
    ),
    Tip::new(
        "Sous le pouce, côté molette. « Suivant » rouvre la page que vous avez quittée avec « Précédent ».",
        |d| binding(d, 4, tr("Suivant")),
    ),
    Tip::new(
        "Ce bouton sous la souris convient aux actions occasionnelles, comme changer de palier DPI.",
        |d| binding(d, 5, tr("Cycle des DPI")),
    ),
];

fn mouse(d: &Chart<'_>, x: f64, buttons: &[usize]) {
    d.c.arc(x, 46., 26., PI, TAU);
    d.c.arc(x, 82., 26., 0., PI);
    d.c.close_path();
    d.ink(BLUE, 0.08);
    d.c.fill_preserve().unwrap();
    d.ink(MUTED, 1.);
    d.c.set_line_width(1.7);
    d.c.stroke().unwrap();
    if buttons.contains(&5) {
        for y in [32., 96.] {
            d.line((x - 11., y), (x + 11., y), GRID, 6.);
        }
        d.ring((x, 57.), 7., MUTED);
    } else {
        d.line((x - 26., 61.), (x + 26., 61.), MUTED, 1.5);
        d.line((x, 20.), (x, 61.), MUTED, 1.5);
        d.line((x, 37.), (x, 47.), MUTED, 6.);
        for y in [54., 75.] {
            d.line((x - 32., y - 5.), (x - 32., y + 5.), MUTED, 3.);
        }
    }
    let spots = [
        (x - 13., 44.),
        (x + 13., 44.),
        (x, 42.),
        (x - 32., 75.),
        (x - 32., 54.),
        (x, 79.),
    ];
    for &i in buttons {
        d.ring(spots[i], 9., BLUE);
        d.dot(spots[i], 3. + 2. * d.t, BLUE);
    }
}

fn link(d: &Chart<'_>, start: (f64, f64), end: (f64, f64)) {
    d.arrow(start, end, GRID);
    if d.t > 0. {
        let x = start.0 + (end.0 - start.0) * d.t;
        let y = start.1 + (end.1 - start.1) * d.t;
        d.arrow(start, (x, y), BLUE);
    }
}

fn binding(d: &Chart<'_>, i: usize, action: &str) {
    let x = 0.17 * d.w;
    mouse(d, x, &[i]);
    let target = 0.76 * d.w;
    let start = x + 44.;
    let end = target - d.c.text_extents(action).unwrap().x_advance() / 2. - 25.;
    let caption = if i == 0 {
        tr("Protégé")
    } else {
        tr("Exemple")
    };
    d.text(((start + end) / 2., 43.), caption, MUTED);
    link(d, (start, 64.), (end, 64.));
    d.chip((target, 64.), action, MINT);
}

// Rising and falling edges are fractions of the same time axis.
fn trace(d: &Chart<'_>, left: f64, y: f64, edges: &[f64], color: Rgb) {
    let width = d.w - left - 24.;
    let mut point = (left, y + 11.);
    for &edge in edges {
        if edge > d.t {
            break;
        }
        let x = left + edge * width;
        let next = (x, 2. * y - point.1);
        d.line(point, (x, point.1), color, 2.);
        d.line((x, point.1), next, color, 2.);
        point = next;
    }
    let head = (left + width * d.t, point.1);
    d.line(point, head, color, 2.);
    d.dot(head, 3., color);
}

pub(in crate::ui) const DEBOUNCE: Tip = Tip::new(
    "L’anti-rebond ignore les contacts parasites après l’appui. Si un clic en produit deux, allongez le délai d’un cran puis refaites le test.",
    |d| {
        let left = 102.;
        let width = d.w - left - 24.;
        let start = left + 0.15 * width;
        d.ink(GOLD, 0.1);
        d.c.rectangle(start, 15., 0.4 * width, 98.);
        d.c.fill().unwrap();
        d.text((start + 0.2 * width, 64.), "8 ms", GOLD);
        d.text((49., 35.), tr("Contact"), BLUE);
        d.text((49., 93.), tr("Un clic"), MINT);
        trace(d, left, 35., &[0.15, 0.2, 0.25, 0.31, 0.37, 0.85], BLUE);
        trace(d, left, 93., &[0.15, 0.85], MINT);
    },
);

pub(in crate::ui) const CLICK_TEST: Tip = Tip::new(
    "Appliquez vos réglages, puis cliquez lentement. Le seuil sert à repérer les appuis rapprochés sur un même bouton, pas à les filtrer.",
    |d| {
        let x = |p: f64| 24. + (d.w - 48.) * p;
        for (p, time) in [(0.1, "0 ms"), (0.49, "30 ms"), (0.75, "50 ms")] {
            d.text((x(p), 23.), time, TEXT);
        }
        d.line((x(0.75), 38.), (x(0.75), 83.), GOLD, 1.5);
        d.text((x(0.75), 99.), tr("Seuil"), GOLD);
        trace(d, 24., 58., &[0.1, 0.2, 0.49, 0.59], BLUE);
        d.chip(
            (x(0.295), 99.),
            tr("Clics rapprochés"),
            if d.t < 0.49 { MUTED } else { MINT },
        );
    },
);

pub(in crate::ui) const FAST_TRIGGER: Tip = Tip::new(
    "Si un bouton produit des doubles clics involontaires, activez son réglage et allongez son délai sans toucher à l’autre bouton.",
    |d| {
        let step = (d.w - 204.) / 8.;
        for (y, name, ms, color) in [
            (37., tr("Clic gauche"), 2, BLUE),
            (91., tr("Clic droit"), 8, MINT),
        ] {
            d.text((58., y), name, TEXT);
            for i in 0..=8 {
                let x = 118. + step * f64::from(i);
                d.line((x, y - 7.), (x, y + 7.), GRID, 2.);
            }
            let end = 118. + step * (8. * d.t).min(f64::from(ms));
            d.line((118., y), (end, y), color, 3.);
            d.dot((end, y), 5., color);
            d.chip((d.w - 43., y), &format!("{ms} ms"), color);
        }
    },
);

pub(in crate::ui) const DPI_SHORTCUT: Tip = Tip::new(
    "Maintenez les deux boutons latéraux ensemble pendant 3 s. Désactivez ce geste si vous changez de palier par erreur.",
    |d| {
        let x = 0.17 * d.w;
        mouse(d, x, &[3, 4]);
        let start = x + 45.;
        let width = d.w - 140. - start;
        for y in [54., 75.] {
            d.line((start, y), (start + width, y), GRID, 3.);
            d.line((start, y), (start + width * d.t, y), BLUE, 3.);
            d.dot((start + width * d.t, y), 4., BLUE);
        }
        for i in 0..=3 {
            d.text(
                (start + width * f64::from(i) / 3., 30.),
                &format!("{i} s"),
                MUTED,
            );
        }
        let target = d.w - 65.;
        d.chip((target, 34.), "400 DPI", MUTED);
        d.arrow((target, 55.), (target, 73.), BLUE);
        d.chip(
            (target, 94.),
            "800 DPI",
            if d.t < 1. { MUTED } else { MINT },
        );
    },
);

pub(in crate::ui) const BHOP: Tip = Tip::new(
    "Un cran isolé ne fait rien. Si le défilement démarre mal, allongez le délai pour avoir le temps de passer le second cran.",
    |d| {
        let start = 106.;
        let end = d.w - 151.;
        d.text(((start + end) / 2., 22.), "300 ms", GOLD);
        d.line((end, 21.), (end, 108.), GOLD, 1.5);
        for (y, name, result, color) in [
            (48., tr("Un cran"), tr("Ignoré"), MUTED),
            (94., tr("Deux crans"), tr("Défilement"), MINT),
        ] {
            d.text((52., y), name, TEXT);
            d.line((start, y), (end, y), GRID, 2.);
            d.line((start, y), (start + (end - start) * d.t, y), BLUE, 2.);
            d.ring((start, y), 5., BLUE);
            d.chip((d.w - 74., y), result, color);
        }
        d.dot(
            (start + 0.65 * (end - start), 94.),
            6.,
            if d.t < 0.65 { GRID } else { MINT },
        );
    },
);

fn turn(d: &Chart<'_>, center: f64, angle: f64, progress: f64, label: &str, color: Rgb) {
    let x = center - 27. * angle.sin();
    let y = 75.;
    let a = -FRAC_PI_2;
    let b = a + angle * progress;
    d.c.move_to(x, y);
    d.c.arc(x, y, 54., a.min(b), a.max(b));
    d.c.close_path();
    d.ink(color, 0.15);
    d.c.fill().unwrap();
    d.line((x, y), (x, y - 54.), MUTED, 1.5);
    d.arrow((x, y), (x + 54. * b.cos(), y + 54. * b.sin()), color);
    d.dot((x, y), 3.5, color);
    d.text((center, 103.), label, TEXT);
}

pub(in crate::ui) const TURN_DIRECTION: Tip = Tip::new(
    "Un seul bouton peut lancer « Rotation rapide ». Le sens choisi ne dépend pas du côté où se trouve ce bouton.",
    |d| {
        turn(d, d.w * 0.25, -1.3, d.t, tr("Vers la gauche"), BLUE);
        turn(d, d.w * 0.75, 1.3, d.t, tr("Vers la droite"), MINT);
    },
);

pub(in crate::ui) const TURN_AMOUNT: Tip = Tip::new(
    "Les pas ne sont pas des degrés. Gardez la même sensibilité dans le jeu et ajoutez des pas si la rotation est trop courte.",
    |d| {
        turn(d, d.w * 0.25, 0.65, d.t, tr("600 pas"), BLUE);
        turn(d, d.w * 0.75, 1.3, d.t, tr("1 200 pas"), MINT);
    },
);

pub(in crate::ui) const TURN_DURATION: Tip = Tip::new(
    "À amplitude égale, passer de 600 à 200 ms triple la vitesse. Allongez la durée si la rotation est trop brusque.",
    |d| {
        turn(d, d.w * 0.25, 1.3, (3. * d.t).min(1.), "200 ms", BLUE);
        turn(d, d.w * 0.75, 1.3, d.t, "600 ms", MINT);
    },
);

pub(in crate::ui) const MOUSE_ACTION: Tip = Tip::new(
    "Choisissez « Cycle des DPI » pour changer de palier à chaque appui. Après le dernier palier, la souris revient au premier.",
    |d| {
        d.text((d.w / 2., 24.), tr("Cycle des DPI"), TEXT);
        d.flow(&["400 DPI", "800 DPI", "400 DPI"]);
    },
);

pub(in crate::ui) const KEY: Tip = Tip::new(
    "Pour obtenir un Z sur un clavier AZERTY français, choisissez W : c’est la touche à la même place sur le clavier US.",
    |d| {
        let step = ((d.w - 120.) / 6.).min(64.);
        let left = d.w / 2. + 44. - 2.5 * step;
        for (y, layout, keys, color) in [
            (36., "US", ["Q", "W", "E", "R", "T", "Y"], BLUE),
            (92., "AZERTY", ["A", "Z", "E", "R", "T", "Y"], MINT),
        ] {
            d.text((left - 70., y), layout, TEXT);
            for (i, key) in keys.iter().enumerate() {
                d.chip(
                    (left + i as f64 * step, y),
                    key,
                    if i == 1 { color } else { MUTED },
                );
            }
        }
        let x = left + step;
        d.line((x, 52.), (x, 76.), GRID, 2.);
        d.dot((x, 54. + 20. * d.t), 3.5, MINT);
    },
);

pub(in crate::ui) const MODIFIERS: Tip = Tip::new(
    "Ajoutez jusqu’à deux modificateurs à une touche ordinaire. Dans un navigateur, Ctrl + Maj + T rouvre le dernier onglet fermé.",
    |d| {
        let mid = d.w / 2.;
        let step = (0.28 * d.w).min(148.);
        for (x, key) in [(mid - step, "Ctrl"), (mid, tr("Maj")), (mid + step, "T")] {
            d.chip((x, 37.), key, BLUE);
            d.line((x, 56.), (x, 56. + 18. * d.t), BLUE, 1.5);
            d.line((x, 74.), (x + (mid - x) * d.t, 74.), BLUE, 1.5);
        }
        for x in [mid - step / 2., mid + step / 2.] {
            d.text((x, 37.), "+", MUTED);
        }
        d.text((mid, 100.), tr("Rouvrir un onglet"), MINT);
    },
);

pub(in crate::ui) const MEDIA: Tip = Tip::new(
    "Avec « Lecture / pause », un appui suspend la lecture et le suivant la reprend si le lecteur accepte les commandes multimédias.",
    |d| {
        d.chip((d.w / 2., 34.), tr("Lecture / pause"), TEXT);
        d.c.move_to(32., 74.);
        d.c.line_to(49., 85.);
        d.c.line_to(32., 96.);
        d.ink(BLUE, 1.);
        d.c.fill().unwrap();
        let x = 70. + (d.w - 140.) * (0.7 * d.t).min(0.5);
        d.line((70., 85.), (d.w - 70., 85.), GRID, 3.);
        d.line((70., 85.), (x, 85.), BLUE, 3.);
        d.dot((x, 85.), 5., TEXT);
        for x in [d.w - 46., d.w - 36.] {
            d.line((x, 76.), (x, 94.), if d.t < 0.72 { GRID } else { MINT }, 5.);
        }
    },
);

fn clicks(d: &Chart<'_>, y: f64, label: &str, times: &[f64], color: Rgb) {
    d.text((60., y), label, TEXT);
    let start = 125.;
    let width = d.w - start - 30.;
    d.line((start, y), (start + width, y), GRID, 2.);
    if d.t < 1. {
        let cursor = start + width * d.t;
        d.line((cursor, y - 16.), (cursor, y + 16.), MUTED, 1.);
    }
    for &t in times {
        let x = start + width * t;
        let ink = if t <= d.t { color } else { GRID };
        d.line((x, y - 10.), (x, y + 10.), ink, 3.);
        d.dot((x, y), 5., ink);
    }
}

pub(in crate::ui) const BURST: Tip = Tip::new(
    "Un appui envoie un, deux ou trois clics gauches. Pour répéter les clics jusqu’au relâchement, choisissez « Pendant le maintien ».",
    |d| {
        clicks(d, 37., tr("Double clic"), &[0., 0.5], BLUE);
        clicks(d, 91., tr("Triple clic"), &[0., 0.5, 1.], MINT);
    },
);

pub(in crate::ui) const INTERVAL: Tip = Tip::new(
    "L’intervalle sépare deux clics, pas deux rafales. À 50 ms, le troisième clic arrive 100 ms après le premier.",
    |d| {
        clicks(d, 32., "50 ms", &[0., 0.25, 0.5], BLUE);
        clicks(d, 78., "100 ms", &[0., 0.5, 1.], MINT);
        for (p, label) in [(0., "0 ms"), (0.5, "100 ms"), (1., "200 ms")] {
            d.text((125. + p * (d.w - 155.), 107.), label, MUTED);
        }
    },
);

pub(in crate::ui) const MACRO_CHOICE: Tip = Tip::new(
    "Seules les macros programmées et reconnues figurent ici. Modifier la macro choisie change aussi ce que joue le bouton.",
    |d| d.flow(&[tr("Bouton"), "M6", tr("A puis B")]),
);

pub(in crate::ui) const PLAYBACK: Tip = Tip::new(
    "« Pendant le maintien » s’arrête au relâchement. En boucle, choisissez si ce bouton ou n’importe quel bouton arrête la lecture.",
    |d| {
        let step = (d.w - 120.) / 3.;
        for (y, name, count) in [(32., tr("Une fois"), 1), (84., tr("Maintien"), 3)] {
            d.text((56., y), name, TEXT);
            for i in 0..count {
                let x = 120. + (f64::from(i) + 0.5) * step;
                let color = if d.t * 3. >= f64::from(i) { MINT } else { GRID };
                d.chip((x, y), "M6", color);
            }
        }
        d.line((120., 110.), (120. + (d.w - 131.) * d.t, 110.), BLUE, 3.);
    },
);

pub(in crate::ui) const LOOPS: Tip = Tip::new(
    "Choisissez le nombre total de lectures, de 2 à 249. Avec 3, la souris joue toute la séquence trois fois, puis s’arrête.",
    |d| {
        d.text((d.w / 2., 24.), "3 × M6", TEXT);
        d.flow(&["A → B", "A → B", "A → B"]);
    },
);

pub(in crate::ui) const SLOTS: Tip = Tip::new(
    "Créez une séquence dans un emplacement libre de M1 à M12. Dans Boutons, choisissez un bouton, puis Macro et le même numéro.",
    |d| {
        let step = ((d.w - 166.) / 6.).min(67.);
        let left = d.w * 0.32 - 2.5 * step;
        for i in 0..12 {
            let x = left + f64::from(i % 6) * step;
            let y = 43. + f64::from(i / 6) * 42.;
            if i == 5 {
                d.chip((x, y), "M6", MINT);
            } else {
                d.text((x, y), &format!("M{}", i + 1), MUTED);
            }
        }
        let x = d.w * 0.84;
        mouse(d, x, &[3]);
        link(d, (x - 50., 75.), (left + 5. * step + 30., 43.));
    },
);

pub(in crate::ui) const SEQUENCE: Tip = Tip::new(
    "Pour une touche, « Appui complet » ajoute deux étapes. Le délai après « Enfoncer » règle le maintien, celui après « Relâcher » la pause.",
    |d| {
        let x = |p: f64| 24. + (d.w - 48.) * p;
        d.chip((x(0.12), 32.), tr("Enfoncer"), BLUE);
        d.chip((x(0.5), 32.), tr("Relâcher"), MINT);
        d.text((x(0.88), 32.), tr("Suite"), MUTED);
        trace(d, 24., 73., &[0.12, 0.5, 0.88], BLUE);
        for p in [0.12, 0.5, 0.88] {
            d.line((x(p), 99.), (x(p), 111.), GRID, 1.5);
        }
        for p in [0.31, 0.69] {
            d.line((x(p - 0.19), 105.), (x(p) - 25., 105.), GRID, 1.5);
            d.line((x(p) + 25., 105.), (x(p + 0.19), 105.), GRID, 1.5);
            d.text((x(p), 105.), "50 ms", GOLD);
        }
    },
);
