use std::f64::consts::{PI, TAU};

use gtk::cairo::{Context, LineCap, LinearGradient, RadialGradient};

use super::explain::light;
use super::*;
use crate::mouse::lighting::{DpiLight, Lighting, Receiver};

type Rgb = [u8; 3];

const PALETTE: [(&str, Rgb); 8] = [
    ("Corail", [255, 75, 79]),
    ("Ambre", [255, 165, 20]),
    ("Menthe", [42, 225, 146]),
    ("Lagon", [0, 210, 230]),
    ("Azur", [42, 113, 255]),
    ("Iris", [142, 80, 255]),
    ("Pivoine", [255, 70, 155]),
    ("Glace", [234, 247, 255]),
];

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn parse_color(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

fn dot(color: impl Fn() -> Rgb + 'static) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(14)
        .content_height(14)
        .valign(Align::Center)
        .build();
    area.set_draw_func(move |_, c, w, h| {
        let [r, g, b] = color().map(|n| f64::from(n) / 255.);
        c.arc(w as f64 / 2., h as f64 / 2., 5.5, 0., TAU);
        c.set_source_rgb(r, g, b);
        c.fill_preserve().unwrap();
        c.set_source_rgba(0.35, 0.45, 0.65, 0.42);
        c.set_line_width(1.);
        c.stroke().unwrap();
    });
    area
}

fn palette(initial: Rgb, change: impl Fn(Rgb) + 'static) -> (Box, gtk::Entry) {
    let body = column(12);
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(8)
        .row_spacing(8)
        .build();
    let entry = gtk::Entry::builder()
        .width_chars(8)
        .max_width_chars(8)
        .text(hex(initial))
        .build();
    let current = Rc::new(Cell::new(initial));
    let swatch = dot(glib::clone!(
        #[strong]
        current,
        move || current.get()
    ));
    let exact = row(9);
    let name = tr("Couleur précise");
    entry.update_property(&[gtk::accessible::Property::Label(name)]);
    let (words, help) = light::HEX.disclosure(
        name,
        tr("Saisissez un code hexadécimal, par exemple #2A71FF."),
        "option-name",
    );
    words.set_hexpand(true);
    exact.append(&words);
    exact.append(&swatch);
    exact.append(&entry);
    let pick = icon_button("color-select-symbolic", tr("Choisir une couleur"));
    pick.connect_clicked(glib::clone!(
        #[weak]
        entry,
        #[strong]
        current,
        move |button| {
            let Some(window) = button.root().and_downcast::<gtk::Window>() else {
                return;
            };
            let [r, g, b] = current.get().map(|n| f32::from(n) / 255.);
            let dialog = gtk::ColorDialog::builder()
                .title(tr("Choisir une couleur"))
                .with_alpha(false)
                .build();
            dialog.choose_rgba(
                Some(&window),
                Some(&gdk::RGBA::new(r, g, b, 1.)),
                gio::Cancellable::NONE,
                glib::clone!(
                    #[weak]
                    entry,
                    move |result| {
                        if let Ok(color) = result {
                            entry.set_text(&hex([color.red(), color.green(), color.blue()]
                                .map(|v| (v * 255.).round() as u8)));
                        }
                    }
                ),
            );
        }
    ));
    exact.append(&pick);
    for (i, (name, rgb)) in PALETTE.into_iter().enumerate() {
        let button = Button::new();
        let content = row(7);
        content.set_halign(Align::Center);
        content.append(&dot(move || rgb));
        let title = Label::new(Some(tr(name)));
        title.set_mnemonic_widget(Some(&button));
        content.append(&title);
        button.set_child(Some(&content));
        button.set_tooltip_text(Some(&hex(rgb)));
        button.connect_clicked(glib::clone!(
            #[weak]
            entry,
            move |_| entry.set_text(&hex(rgb))
        ));
        grid.attach(&button, i as i32 % 4, i as i32 / 4, 1, 1);
    }
    let focus = gtk::EventControllerFocus::new();
    focus.connect_leave(glib::clone!(
        #[weak]
        entry,
        #[strong]
        current,
        move |_| entry.set_text(&hex(current.get()))
    ));
    entry.add_controller(focus);
    entry.connect_changed(move |field| {
        if let Some(rgb) = parse_color(&field.text()) {
            field.remove_css_class("low");
            current.set(rgb);
            swatch.queue_draw();
            change(rgb);
        } else {
            field.add_css_class("low");
        }
    });
    body.append(&grid);
    let field = column(0);
    field.append(&exact);
    field.append(&help);
    body.append(&field);
    (body, entry)
}

impl Studio {
    pub(super) fn lighting_page(self: &Rc<Self>, draft: &Draft) -> gtk::Box {
        let page = column(20);
        let settings = &draft.settings;
        let lighting = &settings.lighting;
        let indices: Vec<_> = (0..settings.stages.len())
            .filter(|&i| lighting.color(i).is_some())
            .collect();
        if !indices.is_empty() {
            let panel = group();
            let body = padded(14);
            let selected = indices
                .iter()
                .copied()
                .find(|&i| i == settings.active)
                .unwrap_or(indices[0]);
            let stage = Rc::new(Cell::new(selected));
            let sample = self.light_sample(Some(stage.clone()));
            let chips = gtk::Grid::builder()
                .column_homogeneous(true)
                .column_spacing(8)
                .row_spacing(8)
                .build();
            let (editor, entry) = palette(
                lighting.color(selected).unwrap(),
                self.light_change(
                    &sample,
                    glib::clone!(
                        #[strong]
                        stage,
                        move |light, rgb| light.set_color(stage.get(), rgb)
                    ),
                ),
            );
            let mut first = None;
            for (n, i) in indices.into_iter().enumerate() {
                let key = gtk::ToggleButton::new();
                key.add_css_class("color-key");
                key.set_group(first.as_ref());
                if first.is_none() {
                    first = Some(key.clone());
                }
                key.set_active(i == selected);
                let name = pages::stage_name(settings.stages[i]);
                let caption = tf!("Palier {} : {} DPI", i + 1, name);
                key.set_tooltip_text(Some(&caption));
                key.update_property(&[gtk::accessible::Property::Label(&caption)]);
                let tile = row(10);
                let mark = self.stage_mark(i);
                entry.connect_changed(glib::clone!(
                    #[weak]
                    mark,
                    #[strong]
                    stage,
                    move |_| {
                        if stage.get() == i {
                            mark.queue_draw();
                        }
                    }
                ));
                tile.append(&mark);
                let words = column(2);
                words.set_hexpand(true);
                words.append(&label(&tf!("Palier {}", i + 1), "color-number"));
                let value = label(&format!("{name} DPI"), "color-value");
                value.set_ellipsize(gtk::pango::EllipsizeMode::End);
                words.append(&value);
                tile.append(&words);
                let check = gtk::Image::from_icon_name("object-select-symbolic");
                check.add_css_class("color-check");
                tile.append(&check);
                key.set_child(Some(&tile));
                key.connect_toggled(glib::clone!(
                    #[weak(rename_to=ui)]
                    self,
                    #[weak]
                    entry,
                    #[strong]
                    stage,
                    move |b| {
                        if !b.is_active() {
                            return;
                        }
                        stage.set(i);
                        let rgb = ui
                            .draft
                            .borrow()
                            .as_ref()
                            .and_then(|d| d.settings.lighting.color(i));
                        if let Some(rgb) = rgb {
                            entry.set_text(&hex(rgb));
                        }
                    }
                ));
                chips.attach(&key, n as i32 % 4, n as i32 / 4, 1, 1);
            }
            let title = column(0);
            let explanation = if lighting.dpi.is_some() {
                tr("Choisissez un palier à colorer sans changer les DPI actifs.")
            } else {
                tr("Repère enregistré dans le profil, sans effet lumineux DPI réglable.")
            };
            let (name, help) =
                light::STAGES.disclosure(tr("Couleurs des paliers"), explanation, "heading");
            title.append(&name);
            title.append(&help);
            body.append(&title);
            body.append(&chips);
            if lighting.dpi.is_some() {
                body.append(&sample);
            }
            body.append(&editor);
            panel.append(&body);
            page.append(&panel);
            if let Some(light) = lighting.dpi {
                page.append(&self.dpi_light(light, &sample));
            }
        } else if let Some(light) = lighting.dpi {
            let sample = self.light_sample(Some(Rc::new(Cell::new(settings.active))));
            page.append(&sample);
            page.append(&self.dpi_light(light, &sample));
        } else if lighting.receiver.is_none() {
            page.append(&label(
                tr("Aucune couleur lisible pour les paliers actifs."),
                "subtitle",
            ));
        }
        if let Some(receiver) = lighting.receiver {
            page.append(&self.receiver_light(receiver));
        }
        page
    }

    fn stage_mark(self: &Rc<Self>, index: usize) -> gtk::DrawingArea {
        let area = gtk::DrawingArea::builder()
            .content_width(7)
            .content_height(34)
            .valign(Align::Center)
            .accessible_role(gtk::AccessibleRole::Presentation)
            .build();
        area.set_draw_func(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |widget, c, _, h| {
                let Some(rgb) = ui
                    .draft
                    .borrow()
                    .as_ref()
                    .and_then(|d| d.settings.lighting.color(index))
                else {
                    return;
                };
                let [r, g, b] = rgb.map(|n| f64::from(n) / 255.);
                c.set_line_cap(LineCap::Round);
                c.move_to(3.5, 3.5);
                c.line_to(3.5, h as f64 - 3.5);
                let edge = widget.color();
                c.set_source_rgba(
                    edge.red().into(),
                    edge.green().into(),
                    edge.blue().into(),
                    0.18,
                );
                c.set_line_width(7.);
                c.stroke_preserve().unwrap();
                c.set_source_rgb(r, g, b);
                c.set_line_width(5.);
                c.stroke().unwrap();
            }
        ));
        area
    }

    fn light_change<T, F: Fn(&mut Lighting, T) + 'static>(
        self: &Rc<Self>,
        sample: &gtk::DrawingArea,
        change: F,
    ) -> impl Fn(T) + 'static + use<T, F> {
        let ui = Rc::downgrade(self);
        let sample = sample.clone();
        move |value| {
            if let Some(ui) = ui.upgrade() {
                ui.edit(|s| change(&mut s.lighting, value));
                sample.queue_draw();
            }
        }
    }

    fn dpi_light(self: &Rc<Self>, light: DpiLight, sample: &gtk::DrawingArea) -> Box {
        let panel = group();
        let brightness = intensity(
            light.brightness,
            [16, 128, 255],
            self.light_change(sample, |l, value| {
                if let Some(dpi) = &mut l.dpi {
                    dpi.brightness = value;
                }
            }),
        );
        let speed = tempo(
            light.speed,
            [1, 3, 5],
            self.light_change(sample, |l, value| {
                if let Some(dpi) = &mut l.dpi {
                    dpi.speed = value;
                }
            }),
        );
        let mode = if light.enabled { light.mode } else { 0 };
        let show = glib::clone!(
            #[weak]
            brightness,
            #[weak]
            speed,
            move |mode| {
                brightness.set_visible(mode == 1);
                speed.set_visible(mode == 2);
            }
        );
        show(mode);
        let modes = segments(
            &[tr("Éteint"), tr("Fixe"), tr("Respiration")],
            mode.into(),
            self.light_change(sample, move |l, i| {
                if let Some(dpi) = &mut l.dpi {
                    dpi.enabled = i != 0;
                    if dpi.enabled {
                        dpi.mode = i as u8;
                    }
                    show(i as u8);
                }
            }),
        );
        panel.append(&light::DPI.option(
            tr("Voyant DPI"),
            tr("La couleur du palier actif reste fixe ou varie en intensité."),
            &modes,
        ));
        panel.append(&brightness);
        panel.append(&speed);
        panel
    }

    fn receiver_light(self: &Rc<Self>, receiver: Receiver) -> Box {
        let panel = group();
        let sample = self.light_sample(None);
        let title = tr("Éclairage du récepteur");
        let detail = tr("Ce réglage est commun à tous les profils et ne s’exporte pas.");
        if receiver.indicator() {
            let menu = choices(
                &[
                    tr("Éteint"),
                    tr("Fréquence de rapport"),
                    tr("Batterie"),
                    tr("Batterie faible"),
                ],
                receiver.mode.into(),
                self.light_change(&sample, |l, i| {
                    if let Some(r) = &mut l.receiver {
                        r.mode = i as u8;
                    }
                }),
            );
            panel.append(&light::INDICATOR.option(title, detail, &menu));
            let note = label(
                tr(
                    "Le voyant indique la fréquence à la connexion, le niveau de charge ou seulement une batterie faible.",
                ),
                "subtitle",
            );
            note.set_wrap(true);
            let body = padded(0);
            body.append(&note);
            panel.append(&body);
            return panel;
        }
        let body = padded(12);
        let (editor, _) = palette(
            receiver.color,
            self.light_change(&sample, |l, color| {
                if let Some(r) = &mut l.receiver {
                    r.color = color;
                }
            }),
        );
        let brightness = intensity(
            receiver.brightness,
            [0, 5, 9],
            self.light_change(&sample, |l, value| {
                if let Some(r) = &mut l.receiver {
                    r.brightness = value;
                }
            }),
        );
        let speed = tempo(
            receiver.speed,
            [0, 5, 9],
            self.light_change(&sample, |l, value| {
                if let Some(r) = &mut l.receiver {
                    r.speed = value;
                }
            }),
        );
        let show = glib::clone!(
            #[weak]
            brightness,
            #[weak]
            speed,
            #[weak]
            editor,
            move |mode| {
                editor.set_visible(matches!(mode, 2 | 3));
                brightness.set_visible(mode != 0);
                speed.set_visible(matches!(mode, 1 | 2 | 4 | 5));
            }
        );
        show(receiver.mode);
        let modes = [
            tr("Éteint"),
            tr("Flux de couleurs"),
            tr("Respiration"),
            tr("Fixe"),
            tr("Néon"),
            tr("Respiration multicolore"),
            tr("Multicolore fixe"),
        ];
        let menu = choices(
            &modes,
            receiver.mode.into(),
            self.light_change(&sample, move |l, i| {
                if let Some(r) = &mut l.receiver {
                    r.mode = i as u8;
                    show(r.mode);
                }
            }),
        );
        panel.append(&light::RECEIVER.option(title, detail, &menu));
        body.append(&sample);
        body.append(&editor);
        panel.append(&body);
        panel.append(&brightness);
        panel.append(&speed);
        if receiver.has_sleep() {
            let sleep = levels(
                &["1 min", "5 min", "10 min"],
                receiver.sleep,
                [1, 5, 10],
                self.light_change(&sample, |l, value| {
                    if let Some(r) = &mut l.receiver {
                        r.sleep = value;
                    }
                }),
            );
            panel.append(&light::SLEEP.option(
                tr("Veille du voyant"),
                tr("Délai avant l’extinction du récepteur au repos."),
                &sleep,
            ));
        }
        panel
    }

    fn light_sample(self: &Rc<Self>, stage: Option<Rc<Cell<usize>>>) -> gtk::DrawingArea {
        let area = gtk::DrawingArea::builder()
            .content_height(112)
            .hexpand(true)
            .build();
        area.update_property(&[gtk::accessible::Property::Label(tr("Aperçu de la couleur"))]);
        let motion = self.motion();
        let tick = RefCell::new(None::<gtk::TickCallbackId>);
        area.set_draw_func(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |widget, c, w, h| {
                let draft = ui.draft.borrow();
                let Some(draft) = draft.as_ref() else { return };
                let lighting = &draft.settings.lighting;
                let time = if motion {
                    widget
                        .frame_clock()
                        .map_or(0., |clock| clock.frame_time() as f64 / 1e6)
                } else {
                    0.
                };
                let mut beam = Beam::default();
                if let Some(stage) = &stage {
                    beam.rgb = lighting.color(stage.get()).unwrap_or([186, 212, 255]);
                    if let Some(light) = lighting.dpi {
                        beam.power = if !light.enabled {
                            0.
                        } else if light.mode == 1 {
                            level(light.brightness)
                        } else {
                            1.
                        };
                        if light.enabled && light.mode == 2 {
                            beam.pulse = true;
                            beam.speed = rate(light.speed);
                        }
                    }
                } else if let Some(r) = lighting.receiver {
                    beam.rgb = r.color;
                    beam.power = if r.mode == 0 { 0. } else { level(r.brightness) };
                    beam.spectrum = matches!(r.mode, 1 | 4 | 5 | 6);
                    beam.pulse = matches!(r.mode, 2 | 5);
                    if matches!(r.mode, 1 | 2 | 4 | 5) {
                        beam.speed = [0.24, 0.45, 0.78][position(r.speed, [0, 5, 9])];
                    }
                }
                if motion && beam.speed > 0. {
                    tick.borrow_mut().get_or_insert_with(|| {
                        widget.add_tick_callback(|area, _| {
                            area.queue_draw();
                            glib::ControlFlow::Continue
                        })
                    });
                } else if let Some(id) = tick.take() {
                    id.remove();
                }
                beam.draw(c, w as f64, h as f64, time);
            }
        ));
        area
    }
}

fn position(value: u8, values: [u8; 3]) -> usize {
    values
        .iter()
        .position(|&v| v == value)
        .expect("validated lighting level")
}

fn levels(names: &[&str], value: u8, values: [u8; 3], change: impl Fn(u8) + 'static) -> Box {
    segments(names, position(value, values), move |i| change(values[i]))
}

fn intensity(value: u8, values: [u8; 3], change: impl Fn(u8) + 'static) -> Box {
    let control = levels(
        &[tr("Douce"), tr("Moyenne"), tr("Intense")],
        value,
        values,
        change,
    );
    light::BRIGHTNESS.option(
        tr("Luminosité"),
        tr("Règle l’intensité du voyant."),
        &control,
    )
}

fn tempo(value: u8, values: [u8; 3], change: impl Fn(u8) + 'static) -> Box {
    let control = levels(
        &[tr("Lente"), tr("Moyenne"), tr("Rapide")],
        value,
        values,
        change,
    );
    light::SPEED.option(
        tr("Vitesse"),
        tr("Règle le rythme de l’effet lumineux."),
        &control,
    )
}

fn level(value: u8) -> f64 {
    match value {
        0 | 16 => 0.32,
        5 | 128 => 0.64,
        _ => 1.,
    }
}

fn rate(value: u8) -> f64 {
    [0.24, 0.45, 0.78][position(value, [1, 3, 5])]
}

struct Beam {
    rgb: Rgb,
    power: f64,
    speed: f64,
    pulse: bool,
    spectrum: bool,
}

impl Default for Beam {
    fn default() -> Self {
        Self {
            rgb: [0; 3],
            power: 1.,
            speed: 0.,
            pulse: false,
            spectrum: false,
        }
    }
}

impl Beam {
    fn draw(&self, c: &Context, w: f64, h: f64, time: f64) {
        let phase = time * self.speed;
        let power = if self.pulse {
            self.power * (0.62 + 0.38 * (TAU * phase).cos())
        } else {
            self.power
        };
        for (x, y, angle) in [
            (w - 15., 15., -0.5),
            (w - 15., h - 15., 0.),
            (15., h - 15., 0.5),
            (15., 15., 1.),
        ] {
            c.arc(x, y, 15., angle * PI, (angle + 0.5) * PI);
        }
        c.clip();
        let sky = LinearGradient::new(0., 0., 0., h);
        sky.add_color_stop_rgb(0., 0.065, 0.122, 0.245);
        sky.add_color_stop_rgb(1., 0.025, 0.048, 0.115);
        c.set_source(&sky).unwrap();
        c.paint().unwrap();
        c.translate(w / 2., h / 2.);
        let half = (w * 0.24).min(162.);
        c.set_line_cap(LineCap::Round);
        for i in -28_i32..=28 {
            let x = w * i as f64 / 60.;
            let length = if i % 4 == 0 { 5. } else { 2. };
            c.set_line_width(1.);
            c.set_source_rgba(0.52, 0.72, 1., 0.22);
            for y in [-39., 39.] {
                c.move_to(x, y);
                c.line_to(x, y.signum() * (39. - length));
            }
            c.stroke().unwrap();
        }
        let strip = LinearGradient::new(-half, 0., half, 0.);
        for i in 0..=8 {
            let t = f64::from(i) / 8.;
            let [r, g, b] = if self.spectrum {
                [0., -1. / 3., 1. / 3.].map(|d| 0.54 + 0.46 * ((t + d - phase * 0.55) * TAU).cos())
            } else {
                self.rgb.map(|n| f64::from(n) / 255.)
            };
            strip.add_color_stop_rgb(t, r * power, g * power, b * power);
            let x = (2. * t - 1.) * half;
            let glow = RadialGradient::new(x, 0., 0., x, 0., 88.);
            glow.add_color_stop_rgba(0., r, g, b, 0.55 * power);
            glow.add_color_stop_rgba(0.5, r, g, b, 0.13 * power);
            glow.add_color_stop_rgba(1., r, g, b, 0.);
            c.set_source(&glow).unwrap();
            c.paint().unwrap();
        }
        c.move_to(-half, 0.);
        c.line_to(half, 0.);
        for (width, alpha) in [(21., 0.24), (18., 0.85)] {
            c.set_line_width(width);
            if width > 20. {
                c.set_source_rgba(0.55, 0.74, 1., alpha);
            } else {
                c.set_source_rgba(0.015, 0.032, 0.085, alpha);
            }
            c.stroke_preserve().unwrap();
        }
        c.set_source(&strip).unwrap();
        c.set_line_width(10.);
        c.stroke().unwrap();
        c.move_to(-half, -3.);
        c.line_to(half, -3.);
        c.set_source_rgba(1., 1., 1., 0.22 * power);
        c.set_line_width(1.);
        c.stroke().unwrap();
    }
}

#[test]
fn exact_hex_color_round_trip() {
    assert_eq!(parse_color(&hex([0, 16, 255])), Some([0, 16, 255]));
    assert_eq!(parse_color("aAcC09"), Some([170, 204, 9]));
    for invalid in ["+12345", "#abc", "#12345678", "é1234"] {
        assert!(parse_color(invalid).is_none());
    }
}
