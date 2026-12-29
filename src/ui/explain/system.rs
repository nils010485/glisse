use super::*;

use std::f64::consts::{PI, TAU};

fn frame(d: &Chart<'_>, (x, y): (f64, f64), (w, h): (f64, f64), r: f64, color: Rgb) {
    let c = d.c;
    let dx = w / 2. - r;
    let dy = h / 2. - r;
    c.new_sub_path();
    c.arc(x + dx, y - dy, r, -PI / 2., 0.);
    c.arc(x + dx, y + dy, r, 0., PI / 2.);
    c.arc(x - dx, y + dy, r, PI / 2., PI);
    c.arc(x - dx, y - dy, r, PI, 1.5 * PI);
    c.close_path();
    d.ink(color, 0.1);
    c.fill_preserve().unwrap();
    d.ink(color, 1.);
    c.set_line_width(1.8);
    c.stroke().unwrap();
}

fn mouse(d: &Chart<'_>, x: f64, color: Rgb) {
    frame(d, (x, 53.), (44., 66.), 22., color);
    d.line((x - 21., 51.), (x + 21., 51.), color, 1.5);
    d.line((x, 21.), (x, 51.), color, 1.5);
    d.line((x, 31.), (x, 41.), color, 5.);
}

fn receiver(d: &Chart<'_>, x: f64) {
    frame(d, (x, 40.), (26., 26.), 2., MUTED);
    for dx in [-6., 6.] {
        d.line((x + dx, 34.), (x + dx, 38.), TEXT, 3.);
    }
    frame(d, (x, 66.), (38., 26.), 6., MINT);
    d.line((x - 6., 66.), (x + 6., 66.), MINT, 3.);
}

fn battery(d: &Chart<'_>, x: f64, y: f64, level: f64, color: Rgb) {
    frame(d, (x, y), (62., 28.), 5., color);
    d.line((x + 36., y - 4.), (x + 36., y + 4.), color, 3.);
    d.ink(color, 1.);
    d.c.rectangle(x - 25., y - 8., 50. * level, 16.);
    d.c.fill().unwrap();
}

fn bell(d: &Chart<'_>, x: f64, y: f64, color: Rgb) {
    let c = d.c;
    d.ink(color, 1.);
    c.set_line_width(2.);
    c.new_sub_path();
    c.arc(x, y - 2., 7., PI, TAU);
    c.line_to(x + 10., y + 6.);
    c.line_to(x - 10., y + 6.);
    c.close_path();
    c.stroke().unwrap();
    d.dot((x, y + 10.), 2., color);
}

fn transfer(d: &Chart<'_>, start: (f64, f64), end: (f64, f64), color: Rgb) {
    let x = start.0 + (end.0 - start.0) * d.t;
    let y = start.1 + (end.1 - start.1) * d.t;
    d.line(start, end, GRID, 1.8);
    if d.t > 0. {
        d.arrow(start, (x, y), color);
    }
}

pub(in crate::ui) const MOUSE_SLEEP: Tip = Tip::new(
    "Un délai court économise la batterie. Allongez-le si la souris s’endort pendant vos pauses.",
    |d| {
        let x = d.w * 0.17;
        mouse(d, x, BLUE);
        mouse(d, d.w - x, VIOLET);
        d.text((x, 104.), tr("Dernier geste"), TEXT);
        d.text((d.w - x, 104.), tr("En veille"), TEXT);
        let start = x + 40.;
        let span = d.w - 2. * start;
        for i in 0..=12 {
            let tick = start + span * f64::from(i) / 12.;
            d.line((tick, 46.), (tick, 60.), GRID, 2.);
        }
        d.text((d.w / 2., 29.), "2 min", TEXT);
        transfer(d, (start, 53.), (start + span, 53.), BLUE);
        d.text((d.w - x + 26., 40. - 5. * d.t), "z", VIOLET);
        d.text((d.w - x + 38., 32. - 10. * d.t), "Z", VIOLET);
    },
);

pub(in crate::ui) const SENSOR_SLEEP: Tip = Tip::new(
    "Essayez 1 min pour le capteur et 3 min pour la souris : le capteur se met en veille en premier.",
    |d| {
        let start = 92.;
        let minute = (d.w - start - 48.) / 3.;
        for (y, name, delay, time, color) in [
            (44., tr("Capteur"), 1., "1 min", MINT),
            (94., tr("Souris"), 3., "3 min", BLUE),
        ] {
            let stop = start + minute * delay;
            d.text((46., y), name, TEXT);
            d.line((start, y), (d.w - 48., y), GRID, 3.);
            d.line((start, y), (stop, y), color, 3.);
            d.dot((start + minute * (3. * d.t).min(delay), y), 5., color);
            d.ring((stop, y), 8., color);
            d.text((stop, y - 22.), time, color);
            d.text((stop + 25., y - 6.), "Z", MUTED);
        }
    },
);

pub(in crate::ui) const ALERT: Tip = Tip::new(
    "Laissez Glisse ouverte ou réduite. L’alerte se réarme à la recharge ou 5 points au-dessus du seuil.",
    |d| {
        for (position, level, label, color) in [
            (0.17, 0.30, "30 %", MINT),
            (0.50, 0.20, "20 %", GOLD),
            (0.83, 0.10, "10 %", GOLD),
        ] {
            let x = position * d.w;
            battery(d, x, 64., level, color);
            d.text((x, 102.), label, color);
        }
        let x = d.w / 2.;
        bell(d, x, 31. - 6. * d.t, GOLD);
        bell(d, 0.83 * d.w, 26., MUTED);
        d.line((0.83 * d.w - 12., 15.), (0.83 * d.w + 12., 39.), MUTED, 2.);
        transfer(d, (d.w * 0.17 + 48., 64.), (x - 43., 64.), BLUE);
        transfer(d, (x + 48., 64.), (d.w * 0.83 - 43., 64.), GOLD);
    },
);

pub(in crate::ui) const THRESHOLD: Tip = Tip::new(
    "Plus le seuil est élevé, plus l’alerte arrive tôt. Avec un seuil de 20 %, elle se déclenche à 20 % ou moins.",
    |d| {
        let left = 68.;
        let right = d.w - 30.;
        let mid = (left + right) / 2.;
        for (y, label, color) in [
            (24., "40 %", MUTED),
            (64., "20 %", GOLD),
            (104., "0 %", MUTED),
        ] {
            d.text((34., y), label, color);
        }
        d.line((left, 64.), (right, 64.), GOLD, 1.);
        d.line((left, 24.), (mid, 64.), MINT, 3.);
        d.line((mid, 64.), (right, 104.), GOLD, 3.);
        d.ring((mid, 64.), 7., GOLD);
        d.dot((left + (right - left) * d.t, 24. + 80. * d.t), 4.5, TEXT);
        if d.t >= 0.5 {
            bell(d, mid, 29., GOLD);
        }
        d.text(((mid + right) / 2., 36.), tr("Seuil d’alerte"), GOLD);
    },
);

pub(in crate::ui) const TEST_ALERT: Tip = Tip::new(
    "Envoyez une bannière silencieuse sans attendre la décharge. Si elle n’apparaît pas, vérifiez les notifications du bureau.",
    |d| {
        let x = d.w * 0.18;
        d.ring((x, 56.), 15. + 10. * d.t, BLUE);
        bell(d, x, 56., BLUE);
        d.text((x, 103.), tr("Envoyer un test"), TEXT);
        let screen = d.w * 0.68;
        transfer(d, (x + 38., 56.), (screen - 120., 56.), MINT);
        frame(d, (screen, 55.), (212., 76.), 8., MUTED);
        d.line((screen, 94.), (screen, 108.), MUTED, 3.);
        d.line((screen - 26., 108.), (screen + 26., 108.), MUTED, 3.);
        let y = 41. + 12. * d.t;
        frame(d, (screen, y), (188., 36.), 6., MINT);
        bell(d, screen - 74., y, MINT);
        d.text((screen + 14., y), tr("Notification de test"), TEXT);
    },
);

pub(in crate::ui) const LANGUAGE: Tip = Tip::new(
    "La langue change aussitôt dans Glisse, pas sur le bureau. Les noms de vos profils restent intacts.",
    |d| {
        let x = d.w * 0.18;
        mouse(d, x, BLUE);
        // The three sample labels must stay in their respective languages.
        for (i, word) in ["Souris", "Mouse", "Ratón"].iter().enumerate() {
            let y = 28. + 36. * i as f64;
            let color = [BLUE, MINT, VIOLET][i];
            let end = d.w * 0.44;
            transfer(d, (x + 32., 53.), (end, y), color);
            d.text((d.w * 0.59, y), crate::i18n::NAMES[i], color);
            d.text((d.w * 0.83, y), word, TEXT);
        }
    },
);

fn window(d: &Chart<'_>, x: f64, light: bool) {
    let (background, foreground) = if light { (TEXT, GRID) } else { (GRID, TEXT) };
    frame(d, (x, 53.), (96., 64.), 7., MUTED);
    d.ink(background, 1.);
    d.c.rectangle(x - 46., 23., 92., 60.);
    d.c.fill().unwrap();
    d.line((x - 45., 39.), (x + 45., 39.), MUTED, 1.);
    d.line((x + 33., 28.), (x + 39., 34.), foreground, 1.5);
    d.line((x + 39., 28.), (x + 33., 34.), foreground, 1.5);
    d.line((x - 33., 53.), (x + 13., 53.), foreground, 3.);
    d.line((x - 33., 68.), (x + 29., 68.), BLUE, 4.);
}

pub(in crate::ui) const THEME: Tip = Tip::new(
    "« Système » suit le thème du bureau. Choisissez « Clair » ou « Sombre » pour garder le même thème dans Glisse.",
    |d| {
        let x = d.w * 0.2;
        window(d, x, true);
        window(d, d.w - x, false);
        let mid = d.w / 2.;
        frame(d, (mid, 53.), (64., 30.), 15., VIOLET);
        d.dot((mid - 17. + 34. * d.t, 53.), 10., TEXT);
        d.text((x, 104.), tr("Clair"), TEXT);
        d.text((mid, 104.), tr("Système"), VIOLET);
        d.text((d.w - x, 104.), tr("Sombre"), TEXT);
    },
);

pub(in crate::ui) const ANIMATIONS: Tip = Tip::new(
    "Désactivez les animations pour voir directement l’état final des schémas et changer de page sans fondu.",
    |d| {
        let x = 138.;
        let span = d.w - x - 36.;
        for i in 1..5 {
            frame(d, (x + span * f64::from(i) / 5., 36.), (30., 22.), 4., GRID);
        }
        for (y, label, progress, color) in [
            (36., tr("Transition"), d.t, BLUE),
            (92., tr("Instantané"), 1., MINT),
        ] {
            d.text((62., y), label, TEXT);
            d.line((x, y), (x + span, y), GRID, 2.);
            frame(d, (x, y), (30., 22.), 4., MUTED);
            frame(d, (x + span * progress, y), (30., 22.), 4., color);
        }
    },
);

pub(in crate::ui) const TRAY: Tip = Tip::new(
    if cfg!(windows) {
        "Faites un clic droit sur l’icône de Glisse dans la zone de notification pour voir la charge et les DPI."
    } else {
        "Ouvrez le menu de l’icône pour consulter la charge et les DPI. Sous GNOME, l’extension AppIndicator peut être nécessaire."
    },
    |d| {
        let x = d.w * 0.64;
        frame(d, (d.w / 2., 32.), (d.w * 0.86, 38.), 8., MUTED);
        for i in 0..3 {
            d.dot((d.w * 0.14 + 14. * f64::from(i), 32.), 3., MUTED);
        }
        d.text((d.w * 0.82, 32.), "12:45", TEXT);
        battery(d, x, 32., 0.7, MINT);
        let y = 79. + 8. * d.t;
        frame(d, (x, y), (174., 54.), 7., BLUE);
        d.text((x, y - 11.), "70 %   ·   800 DPI", TEXT);
        d.text((x, y + 11.), tr("Ouvrir Glisse"), BLUE);
    },
);

pub(in crate::ui) const HIDE_ON_CLOSE: Tip = Tip::new(
    "Avec l’icône active, la croix masque la fenêtre sans couper les alertes. Pour arrêter Glisse, choisissez « Quitter » dans le menu de l’icône.",
    |d| {
        let x = d.w * 0.22;
        window(d, x, false);
        d.ring((x + 36., 31.), 9., GOLD);
        transfer(d, (x + 60., 53.), (d.w - x - 65., 53.), BLUE);
        battery(d, d.w - x - 20., 53., 0.7, MINT);
        bell(d, d.w - x + 43., 53., GOLD);
        d.text((x, 104.), tr("Fermer"), TEXT);
        d.text((d.w - x, 104.), tr("En arrière-plan"), MINT);
    },
);

pub(in crate::ui) const AUTOSTART: Tip = Tip::new(
    if cfg!(windows) {
        "Glisse démarre avec votre session Windows. Activez aussi la zone de notification pour démarrer sans fenêtre."
    } else {
        "Glisse démarre avec votre session Linux. Activez aussi la zone de notification pour démarrer sans fenêtre."
    },
    |d| {
        let session = d.w * 0.18;
        let app = d.w * 0.55;
        d.ring((session, 37.), 13., BLUE);
        d.ink(BLUE, 1.);
        d.c.set_line_width(2.);
        d.c.arc(session, 82., 24., PI, TAU);
        d.c.stroke().unwrap();
        let login = if cfg!(windows) {
            tr("Session Windows")
        } else {
            tr("Session Linux")
        };
        d.text((session, 104.), login, TEXT);
        transfer(d, (session + 40., 55.), (app - 48., 34.), MINT);
        transfer(d, (session + 40., 55.), (app - 48., 92.), VIOLET);
        battery(d, app, 34., 0.7, MINT);
        frame(d, (app, 92.), (62., 40.), 5., VIOLET);
        d.line((app - 30., 84.), (app + 30., 84.), VIOLET, 1.5);
        d.dot((app + 21., 78.), 2., VIOLET);
        d.text((d.w * 0.82, 34.), tr("En arrière-plan"), MINT);
        d.text((d.w * 0.82, 92.), tr("Fenêtre"), VIOLET);
    },
);

fn pointer(d: &Chart<'_>, x: f64, y: f64, color: Rgb) {
    let c = d.c;
    d.ink(color, 1.);
    c.move_to(x, y);
    c.line_to(x + 17., y + 12.);
    c.line_to(x + 9., y + 13.);
    c.line_to(x + 4., y + 20.);
    c.close_path();
    c.fill().unwrap();
}

pub(in crate::ui) const POINTER_SPEED: Tip = Tip::new(
    "Pour un même geste, le pointeur va plus ou moins loin sur le bureau. Les DPI de la souris restent inchangés.",
    |d| {
        for (y, setting, distance, color) in [(34., 0.25, 0.45, BLUE), (87., 0.75, 1., MINT)] {
            d.text((22., y), "−", MUTED);
            d.text((114., y), "+", MUTED);
            d.line((37., y), (99., y), MUTED, 2.);
            d.dot((37. + 62. * setting, y), 6., color);
            let start = 149.;
            let span = (d.w - start - 36.) * distance;
            d.dot((start, y), 3.5, color);
            d.line((start, y), (start + span, y), color, 2.);
            pointer(d, start + span * d.t, y, TEXT);
        }
    },
);

pub(in crate::ui) const ACCELERATION: Tip = Tip::new(
    "Pour un même trajet de la souris, le mode adaptatif amplifie les gestes rapides. Sans accélération, seule la distance compte.",
    |d| {
        let span = d.w - 166.;
        let curve = |t: f64| (38. + span * t, 82. - 52. * t * t * (3. - 2. * t));
        d.arrow((30., 94.), (30., 17.), MUTED);
        d.arrow((30., 94.), (d.w - 24., 94.), MUTED);
        d.text((d.w / 2., 107.), tr("Vitesse du geste"), MUTED);
        d.text((102., 24.), tr("Trajet à l’écran"), MUTED);
        d.line((38., 66.), (38. + span, 66.), BLUE, 2.5);
        for i in 0..40 {
            let t = f64::from(i) / 40.;
            d.line(curve(t), curve(t + 0.025), MINT, 2.5);
        }
        d.dot(curve(d.t), 5., MINT);
        d.dot((38. + span * d.t, 66.), 4., BLUE);
        d.text((d.w - 67., 30.), tr("Adaptative"), MINT);
        d.text((d.w - 67., 66.), tr("Désactivée"), BLUE);
    },
);

pub(in crate::ui) const NATURAL_SCROLL: Tip = Tip::new(
    "Tournez la molette vers vous. En défilement naturel, le contenu descend avec votre doigt au lieu de monter.",
    |d| {
        let mid = d.w / 2.;
        frame(d, (mid, 53.), (26., 62.), 13., TEXT);
        for i in -2..=2 {
            let y = 49. + 8. * (f64::from(i) + d.t);
            d.line((mid - 6., y), (mid + 6., y), TEXT, 2.);
        }
        d.arrow((mid + 28., 30.), (mid + 28., 76.), TEXT);
        d.text((mid, 104.), tr("Molette"), TEXT);
        for (x, dir, label, color) in [
            (0.18 * d.w, -1., tr("Standard"), BLUE),
            (0.82 * d.w, 1., tr("Naturel"), MINT),
        ] {
            frame(d, (x, 53.), (88., 68.), 7., MUTED);
            let y = 53. + dir * 16. * d.t;
            for i in -2..=2 {
                let line = y + 15. * f64::from(i);
                if (26.0..=80.).contains(&line) {
                    let ink = if i == 0 { color } else { GRID };
                    d.line((x - 31., line), (x + 6., line), ink, 5.);
                }
            }
            d.arrow(
                (x + 26., 53. - dir * 19.),
                (x + 26., 53. + dir * 19.),
                color,
            );
            d.text((x, 104.), label, color);
        }
    },
);

pub(in crate::ui) const LEFT_HANDED: Tip = Tip::new(
    if cfg!(windows) {
        "Le bouton droit devient le bouton principal. Windows inverse les deux clics sans modifier les profils de la souris."
    } else {
        "Le bouton droit devient le bouton principal. GNOME inverse les deux clics sans modifier les profils de la souris."
    },
    |d| {
        let x = d.w * 0.22;
        mouse(d, x, MUTED);
        mouse(d, d.w - x, MUTED);
        d.dot((x - 11., 38.), 6., MINT);
        d.dot((d.w - x + 11., 38.), 6., MINT);
        transfer(d, (x + 34., 38.), (d.w - x - 34., 38.), MINT);
        d.text((d.w / 2., 64.), tr("Clic principal"), MINT);
        d.text((x, 104.), tr("Par défaut"), TEXT);
        d.text((d.w - x, 104.), tr("Mode gaucher"), TEXT);
    },
);

fn draft(d: &Chart<'_>, x: f64) {
    for (y, offset) in [(36., -12.), (53., 15.), (70., -3.)] {
        d.line((x - 27., y), (x + 27., y), BLUE, 2.);
        d.dot((x + offset, y), 5., BLUE);
    }
}

fn library(d: &Chart<'_>, x: f64) {
    for y in [37., 50., 63.] {
        d.line((x - 37., y), (x, y + 17.), VIOLET, 2.5);
        d.line((x, y + 17.), (x + 37., y), VIOLET, 2.5);
    }
    d.line((x - 37., 37.), (x, 20.), VIOLET, 2.5);
    d.line((x, 20.), (x + 37., 37.), VIOLET, 2.5);
    d.text((x, 104.), tr("Bibliothèque locale"), TEXT);
}

pub(in crate::ui) const ONBOARD: Tip = Tip::new(
    "Un seul des quatre profils est actif. Une fois le changement confirmé, la souris utilise ses réglages même sur un autre ordinateur.",
    |d| {
        let x = d.w * 0.31;
        frame(d, (x, 53.), (180., 50.), 8., MUTED);
        for i in 0..crate::mouse::PROFILE_COUNT {
            let slot = x - 63. + 42. * f64::from(i);
            let color = if i == 1 { MINT } else { MUTED };
            for dx in [-7., 7.] {
                d.line((slot + dx, 21.), (slot + dx, 27.), color, 3.);
                d.line((slot + dx, 79.), (slot + dx, 85.), color, 3.);
            }
            d.text((slot, 50.), &(i + 1).to_string(), color);
            d.line((slot - 11., 66.), (slot + 11., 66.), color, 3.);
        }
        let target = d.w * 0.81;
        transfer(d, (x + 103., 53.), (target - 36., 53.), MINT);
        mouse(d, target, MINT);
        d.text((target, 67.), "2", MINT);
        d.text((x, 104.), tr("Mémoire de la souris"), TEXT);
        d.text((target, 104.), tr("Profil 2"), MINT);
    },
);

pub(in crate::ui) const SAVE_PROFILE: Tip = Tip::new(
    "Enregistrez le brouillon sous un autre nom pour garder deux variantes. Cette copie locale ne modifie pas la souris.",
    |d| {
        let x = d.w * 0.22;
        draft(d, x);
        d.text((x, 104.), tr("Réglages actuels"), TEXT);
        library(d, d.w - x);
        let start = x + 54.;
        let end = d.w - x - 62.;
        transfer(d, (start, 53.), (end, 53.), VIOLET);
        d.text(((start + end) / 2., 30.), tr("Enregistrer"), VIOLET);
    },
);

pub(in crate::ui) const IMPORT_PROFILE: Tip = Tip::new(
    "Importez un fichier JSON exporté par Glisse. Le profil rejoint la bibliothèque sans modifier le brouillon.",
    |d| {
        let x = d.w * 0.2;
        let mid = d.w / 2.;
        frame(d, (x, 53.), (54., 66.), 5., BLUE);
        d.line((x - 16., 33.), (x + 4., 33.), BLUE, 2.);
        d.line((x - 16., 40.), (x + 15., 40.), BLUE, 2.);
        d.text((x, 65.), "JSON", BLUE);
        transfer(d, (x + 40., 53.), (mid - 32., 53.), BLUE);
        d.ring((mid, 53.), 18., MINT);
        d.line((mid - 9., 53.), (mid - 3., 59.), MINT, 3.);
        d.line((mid - 3., 59.), (mid + 10., 46.), MINT, 3.);
        transfer(d, (mid + 32., 53.), (d.w - x - 48., 53.), VIOLET);
        library(d, d.w - x);
        d.text((x, 104.), tr("Profil Glisse"), TEXT);
        d.text((mid, 104.), tr("Vérification"), MINT);
    },
);

pub(in crate::ui) const LIBRARY: Tip = Tip::new(
    "« Charger » prépare un brouillon. « Appliquer » l’envoie à la souris. Exportez un profil pour le copier sur un autre ordinateur.",
    |d| {
        let x = d.w * 0.19;
        let mid = d.w / 2.;
        library(d, x);
        draft(d, mid);
        mouse(d, d.w - x, MINT);
        transfer(d, (x + 47., 53.), (mid - 38., 53.), BLUE);
        transfer(d, (mid + 38., 53.), (d.w - x - 34., 53.), MINT);
        d.text(((x + mid) / 2., 24.), tr("Charger"), BLUE);
        d.text(((d.w - x + mid) / 2., 24.), tr("Appliquer"), MINT);
        d.text((mid, 104.), tr("Brouillon"), TEXT);
        d.text((d.w - x, 104.), tr("Souris"), TEXT);
    },
);

#[cfg(windows)]
pub(in crate::ui) const APP_UPDATE: Tip = Tip::new(
    "« Vérifier » consulte GitHub sans télécharger Glisse. Si vous choisissez « Télécharger », Glisse vérifie la taille et l’empreinte SHA-256 du programme d’installation sans le lancer.",
    |d| d.flow(&[tr("Télécharger"), "SHA-256", tr("Ouvrir le dossier")]),
);

#[cfg(unix)]
pub(in crate::ui) const APP_UPDATE: Tip = Tip::new(
    "Avec un dépôt GitHub associé, « Vérifier » compare les versions sans télécharger Glisse. Lisez les notes avant la mise à jour.",
    |d| d.flow(&["GitHub", tr("Notes"), tr("Télécharger")]),
);

pub(in crate::ui) const AUTO_UPDATE: Tip = Tip::new(
    "Laissez Glisse ouverte ou réduite pour la vérification quotidienne. Elle n’installe rien et ne concerne pas les micrologiciels.",
    |d| {
        let x = d.w * 0.21;
        d.ring((x, 53.), 31., BLUE);
        for i in 0..12 {
            let a = TAU * f64::from(i) / 12.;
            d.dot((x + 25. * a.cos(), 53. + 25. * a.sin()), 1.5, MUTED);
        }
        let angle = TAU * d.t;
        d.line(
            (x, 53.),
            (x + 20. * angle.sin(), 53. - 20. * angle.cos()),
            TEXT,
            2.5,
        );
        d.line((x, 53.), (x + 11., 60.), TEXT, 2.5);
        d.text((x, 104.), "24 h", BLUE);
        transfer(d, (x + 48., 53.), (d.w - x - 44., 53.), MINT);
        d.ring((d.w - x - 5., 48.), 19., MINT);
        d.line((d.w - x + 9., 62.), (d.w - x + 25., 78.), MINT, 5.);
        d.text((d.w - x, 104.), tr("Vérifier"), MINT);
    },
);

pub(in crate::ui) const FIRMWARE: Tip = Tip::new(
    "La souris et le récepteur ont chacun leur version. « Vérifier chez ATK » compare ces versions au catalogue sans rien installer.",
    |d| {
        let x = d.w * 0.17;
        let mid = d.w / 2.;
        mouse(d, x, BLUE);
        receiver(d, d.w - x);
        transfer(d, (x + 35., 53.), (mid - 41., 53.), BLUE);
        transfer(d, (d.w - x - 35., 53.), (mid + 41., 53.), MINT);
        frame(d, (mid, 53.), (58., 54.), 5., VIOLET);
        for y in [39., 53., 67.] {
            d.dot((mid - 16., y), 2., VIOLET);
            d.line((mid - 6., y), (mid + 16., y), VIOLET, 2.5);
        }
        d.text((x, 104.), tr("Souris"), TEXT);
        d.text((mid, 104.), tr("Catalogue ATK"), VIOLET);
        d.text((d.w - x, 104.), tr("Récepteur USB"), TEXT);
    },
);

#[cfg(not(target_os = "linux"))]
pub(in crate::ui) const UPGRADE: Tip = Tip::new(
    "Glisse vérifie les versions, mais n’installe pas de micrologiciel. Sauvegardez vos profils, puis suivez les instructions d’ATK HUB sans débrancher le périphérique.",
    |d| d.flow(&[tr("Catalogue ATK"), "ATK HUB"]),
);

#[cfg(target_os = "linux")]
pub(in crate::ui) const UPGRADE: Tip = Tip::new(
    "Sauvegardez vos profils et ne débranchez rien pendant l’installation. Glisse propose une mise à jour signée via Linux ou vous oriente vers ATK HUB.",
    |d| {
        let x = d.w * 0.2;
        d.chip((x, 64.), tr("Mise à jour"), BLUE);
        for (y, label, color) in [(33., "Linux · fwupd", MINT), (95., "ATK HUB", VIOLET)] {
            transfer(d, (x + 60., 64.), (d.w - x - 70., y), color);
            d.text((d.w - x, y), label, color);
        }
    },
);

pub(in crate::ui) const PAIRING: Tip = Tip::new(
    "Branchez un seul récepteur et débranchez le câble de la souris. Au signal, maintenez les boutons gauche, droit et la molette enfoncés ensemble.",
    |d| {
        let x = d.w * 0.2;
        mouse(d, x, BLUE);
        for dx in [-11., 0., 11.] {
            d.dot((x + dx, 37.), 4., GOLD);
        }
        receiver(d, d.w - x);
        let span = d.w - 2. * x - 100.;
        for i in 0..5 {
            let wave = f64::from(i) / 4.;
            let center = x + 50. + span * wave;
            d.ink(if wave <= d.t { MINT } else { GRID }, 1.);
            d.c.set_line_width(3.);
            d.c.new_sub_path();
            d.c.arc(center - 32., 53., 32., -0.65, 0.65);
            d.c.stroke().unwrap();
        }
        d.text((x, 104.), tr("Souris"), TEXT);
        d.text((d.w / 2., 104.), tr("2,4 GHz"), MINT);
        d.text((d.w - x, 104.), tr("Récepteur USB"), TEXT);
    },
);

pub(in crate::ui) const HUB: Tip = Tip::new(
    "Glisse suspend la connexion. Utilisez un navigateur compatible WebHID et fermez ATK HUB avant de reprendre.",
    |d| d.flow(&[tr("Pause"), "ATK HUB", tr("Reprendre et relire")]),
);
