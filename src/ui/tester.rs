use super::*;

const BUTTONS: [&str; 5] = ["Gauche", "Molette", "Droit", "Arrière", "Avant"];

#[derive(Default, Clone, Copy)]
struct Clicks {
    pressed: bool,
    last: Option<u32>,
    presses: u32,
    releases: u32,
    shortest: Option<u32>,
    closest: Option<u32>,
    rapid: u32,
}

impl Clicks {
    fn update(&mut self, down: bool, time: u32, limit: u32) {
        if down == self.pressed {
            return;
        }
        self.pressed = down;
        let elapsed = self.last.map(|last| time.wrapping_sub(last));
        if down {
            if let Some(dt) = elapsed {
                self.closest = Some(dt.min(self.closest.unwrap_or(dt)));
                self.rapid += u32::from(dt < limit);
            }
            self.presses += 1;
            self.last = Some(time);
        } else if let Some(dt) = elapsed {
            self.shortest = Some(dt.min(self.shortest.unwrap_or(dt)));
            self.releases += 1;
        }
    }

    fn show(&self, labels: &[Label; 6]) {
        let ms = |value: Option<u32>| value.map_or_else(|| "—".into(), |n| format!("{n} ms"));
        if self.pressed {
            labels[0].add_css_class("pressed");
        } else {
            labels[0].remove_css_class("pressed");
        }
        labels[1].set_label(&self.presses.to_string());
        labels[2].set_label(&self.releases.to_string());
        labels[3].set_label(&ms(self.shortest));
        labels[4].set_label(&ms(self.closest));
        labels[5].set_label(&self.rapid.to_string());
        if self.rapid > 0 {
            labels[5].add_css_class("low");
        } else {
            labels[5].remove_css_class("low");
        }
    }
}

impl Studio {
    pub(super) fn click_test(&self) {
        let window = self.sheet(tr("Test des boutons"), 700);
        let content = padded(16);
        let area = group();
        area.set_cursor_from_name(Some("crosshair"));
        let pad = padded(8);
        let hint = label(tr("Cliquez et faites défiler dans cette zone"), "heading");
        hint.set_halign(Align::Center);
        pad.append(&hint);
        let wheel = label(tr("Molette   ↑  0      ↓  0"), "detail");
        wheel.set_halign(Align::Center);
        pad.append(&wheel);
        area.append(&pad);
        area.append(&separator());
        let grid = gtk::Grid::builder()
            .row_spacing(15)
            .column_spacing(6)
            .build();
        grid.add_css_class("padded");
        for (i, title) in [
            tr("Bouton"),
            tr("Appuis"),
            tr("Relâchements"),
            tr("Appui le plus court"),
            tr("Intervalle minimal"),
            tr("Clics rapprochés"),
        ]
        .iter()
        .enumerate()
        {
            grid.attach(&label(title, "subtitle"), 0, i as i32, 1, 1);
        }
        let columns: [[Label; 6]; 5] = std::array::from_fn(|i| {
            let cells = std::array::from_fn(|y| {
                let value = label("", if y == 0 { "test-key" } else { "option-name" });
                value.set_hexpand(true);
                value.set_xalign(0.5);
                grid.attach(&value, i as i32 + 1, y as i32, 1, 1);
                value
            });
            cells[0].set_label(tr(BUTTONS[i]));
            Clicks::default().show(&cells);
            cells
        });
        area.append(&grid);
        content.append(&area);
        let controls = row(10);
        let threshold = gtk::SpinButton::with_range(1., 999., 1.);
        threshold.set_value(50.);
        threshold.set_numeric(true);
        let unit = label("ms", "subtitle");
        unit.set_hexpand(true);
        let reset = button(tr("Effacer les mesures"));
        let (title, help) = explain::actions::CLICK_TEST.disclosure(
            tr("Clics espacés de moins de"),
            "",
            "option-name",
        );
        controls.append(&title);
        controls.append(&threshold);
        controls.append(&unit);
        controls.append(&reset);
        let limits = column(0);
        limits.append(&controls);
        limits.append(&help);
        content.append(&limits);
        let note = label(
            tr(
                "Le test mesure les événements reçus par cette fenêtre, après les réglages du bureau. Il ne modifie pas l’anti-rebond.",
            ),
            "subtitle",
        );
        note.set_wrap(true);
        content.append(&note);

        let state = Rc::new(RefCell::new([Clicks::default(); 5]));
        let events = gtk::EventControllerLegacy::new();
        events.connect_event(glib::clone!(
            #[strong]
            state,
            #[strong]
            columns,
            #[weak]
            threshold,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, event| {
                let Some(click) = event.downcast_ref::<gdk::ButtonEvent>() else {
                    return glib::Propagation::Proceed;
                };
                let index = match click.button() {
                    n @ 1..=3 => n - 1,
                    n @ 8..=9 => n - 5,
                    _ => return glib::Propagation::Proceed,
                } as usize;
                let stats = &mut state.borrow_mut()[index];
                stats.update(
                    event.event_type() == gdk::EventType::ButtonPress,
                    event.time(),
                    threshold.value_as_int() as u32,
                );
                stats.show(&columns[index]);
                glib::Propagation::Stop
            }
        ));
        area.add_controller(events);
        let counts = Rc::new(Cell::new((0u32, 0u32)));
        let scroll = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
        );
        scroll.connect_scroll(glib::clone!(
            #[strong]
            counts,
            #[weak]
            wheel,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, _, dy| {
                let (mut up, mut down) = counts.get();
                up += (-dy) as u32;
                down += dy as u32;
                counts.set((up, down));
                wheel.set_label(&tf!(
                    "Molette   ↑  {up}      ↓  {down}",
                    up = up,
                    down = down
                ));
                glib::Propagation::Stop
            }
        ));
        area.add_controller(scroll);
        window.connect_is_active_notify(glib::clone!(
            #[strong]
            state,
            #[strong]
            columns,
            move |w| {
                if !w.is_active() {
                    for (stats, cells) in state.borrow_mut().iter_mut().zip(&columns) {
                        stats.pressed = false;
                        stats.last = None;
                        stats.show(cells);
                    }
                }
            }
        ));
        reset.connect_clicked(move |_| {
            state.replace([Clicks::default(); 5]);
            counts.set((0, 0));
            wheel.set_label(tr("Molette   ↑  0      ↓  0"));
            for cells in &columns {
                Clicks::default().show(cells);
            }
        });
        threshold.connect_value_changed(move |_| reset.emit_clicked());
        let viewport = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .min_content_height(430)
            .max_content_height(590)
            .child(&content)
            .build();
        window.set_child(Some(&viewport));
        window.present();
    }
}

#[test]
fn measures_intervals_per_button_and_ignores_duplicate_events() {
    let mut button = Clicks::default();
    for (down, at) in [
        (false, 0),
        (true, u32::MAX - 4),
        (true, 0),
        (false, 1),
        (true, 20),
        (false, 35),
        (true, 70),
    ] {
        button.update(down, at, 50);
    }
    assert_eq!((button.presses, button.releases, button.rapid), (3, 2, 1));
    assert_eq!(button.closest, Some(25));
    assert_eq!(button.shortest, Some(6));
}
