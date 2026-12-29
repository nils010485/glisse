use super::explain::{Tip, sensor};
use super::*;
use crate::mouse::{Dpi, MAX_STAGES, RATES, Sensor};

pub(super) fn stage_name(dpi: Dpi) -> String {
    if dpi.x == dpi.y {
        dpi.x.to_string()
    } else {
        format!("{} × {}", dpi.x, dpi.y)
    }
}

impl Studio {
    fn select_stage(self: &Rc<Self>, change: impl FnOnce(&mut Settings)) {
        self.edit(change);
        if let Some(d) = self.draft.borrow_mut().as_mut() {
            d.linked = axes_match(&d.settings);
        }
        self.render();
    }

    pub(super) fn dpi_page(self: &Rc<Self>, draft: &Draft) -> Box {
        let s = &draft.settings;
        let sensor = s.model.sensor;
        let count = s.stages.len();
        let page = column(22);
        if count > 4 {
            page.add_css_class("two-rows");
        }
        let panel = group();
        let body = padded(10);
        let current = Label::new(None);
        let top = row(10);
        let intro = column(0);
        let (title, dpi_tip) = sensor::DPI
            .with_guide(explain::Guide::Title("DPI"))
            .disclosure(&tf!("Palier {}", s.active + 1), "", "option-name");
        intro.append(&top);
        intro.append(&dpi_tip);
        title.set_hexpand(true);
        top.append(&title);
        if draft.original.supports_xy() {
            let link = switch(
                draft.linked,
                glib::clone!(
                    #[weak(rename_to = ui)]
                    self,
                    move |linked| {
                        if let Some(d) = ui.draft.borrow_mut().as_mut() {
                            d.linked = linked;
                        }
                        if linked {
                            ui.edit(|s| s.stages[s.active].y = s.stages[s.active].x);
                        }
                        ui.render();
                    }
                ),
            );
            let controls = row(10);
            let (link_label, axes_tip) = sensor::AXES.disclosure(tr("Lier X et Y"), "", "detail");
            link.update_property(&[gtk::accessible::Property::Label(tr("Lier X et Y"))]);
            intro.append(&axes_tip);
            controls.append(&link_label);
            controls.append(&link);

            top.append(&controls);
        }
        body.append(&intro);
        let dpi = s.stages[s.active];
        body.append(&self.axis(
            sensor,
            dpi.x,
            if draft.linked { "DPI" } else { tr("DPI X") },
            true,
            &current,
        ));
        if !draft.linked {
            body.append(&separator());
            body.append(&self.axis(sensor, dpi.y, tr("DPI Y"), false, &current));
        }
        panel.append(&body);
        panel.append(&separator());
        let dock = padded(12);
        let toolbar = row(6);
        let (heading, stages_tip) = sensor::STAGES.disclosure(tr("Paliers DPI"), "", "option-name");
        heading.set_hexpand(true);
        toolbar.append(&heading);
        let add = icon_button("list-add-symbolic", tr("Dupliquer le palier actif"));
        let remove = icon_button("user-trash-symbolic", tr("Retirer le palier actif"));
        add.set_sensitive(count < MAX_STAGES);
        remove.set_sensitive(count > 1);
        add.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| {
                ui.select_stage(|s| {
                    s.lighting.duplicate_stage(s.active, s.stages.len());
                    s.stages.push(s.stages[s.active]);
                    s.active = s.stages.len() - 1;
                });
            }
        ));
        remove.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| {
                ui.select_stage(|s| {
                    s.lighting.remove_stage(s.active, s.stages.len());
                    s.stages.remove(s.active);
                    s.active = s.active.min(s.stages.len() - 1);
                });
            }
        ));

        remove.add_css_class("flat");
        remove.add_css_class("remove-stage");
        add.add_css_class("add-stage");
        toolbar.append(&remove);
        toolbar.append(&add);
        let rack = column(0);
        rack.append(&toolbar);
        rack.append(&stages_tip);
        dock.append(&rack);
        let stages = gtk::Grid::builder()
            .column_spacing(10)
            .row_spacing(8)
            .column_homogeneous(true)
            .build();
        if count < 4 {
            stages.set_halign(Align::Start);
        }
        for (i, &dpi) in s.stages.iter().enumerate() {
            let active = s.active == i;
            let b = Button::new();
            b.add_css_class("stage");
            let body = row(10);
            body.set_halign(Align::Center);
            let number = label(&(i + 1).to_string(), "stage-index");
            number.set_xalign(0.5);
            number.set_valign(Align::Center);
            body.append(&number);
            if let Some([r, g, b]) = s.lighting.color(i) {
                let dot = gtk::DrawingArea::builder()
                    .content_width(11)
                    .content_height(11)
                    .valign(Align::Center)
                    .build();
                dot.set_draw_func(move |_, c, _, _| {
                    c.arc(5.5, 5.5, 4.5, 0., std::f64::consts::TAU);
                    c.set_source_rgb(r as f64 / 255., g as f64 / 255., b as f64 / 255.);
                    let _ = c.fill_preserve();
                    c.set_source_rgba(0.5, 0.5, 0.5, 0.45);
                    c.set_line_width(1.);
                    let _ = c.stroke();
                });
                body.append(&dot);
            }
            let value = if active {
                b.add_css_class("selected");
                current.clone()
            } else {
                Label::new(None)
            };
            value.add_css_class("stage-value");
            value.set_label(&stage_name(dpi));
            value.set_xalign(0.);
            value.set_max_width_chars(14);
            value.set_ellipsize(gtk::pango::EllipsizeMode::End);
            body.append(&value);
            b.set_child(Some(&body));
            value
                .bind_property("label", &b, "tooltip-text")
                .transform_to(move |_, name: String| Some(tf!("Palier {} : {} DPI", i + 1, name)))
                .sync_create()
                .build();
            b.connect_clicked(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| if !active {
                    ui.select_stage(|s| s.active = i);
                }
            ));
            stages.attach(&b, i as i32 % 4, i as i32 / 4, 1, 1);
        }
        dock.append(&stages);
        panel.append(&dock);
        page.append(&panel);

        let group = group();
        let frequency = padded(14);
        let head = row(10);
        let (title, rate_tip) =
            sensor::RATE.disclosure(tr("Fréquence de rapport"), "", "option-name");
        title.set_hexpand(true);
        head.append(&title);
        let delay = label(&period(s.rate), "detail");
        head.append(&delay);
        let reporting = column(0);
        reporting.append(&head);
        reporting.append(&rate_tip);
        frequency.append(&reporting);
        let max_rate = draft.original.max_rate;
        let values: Vec<_> = RATES
            .into_iter()
            .map(|(hz, _)| hz)
            .filter(|&hz| hz <= max_rate || hz == s.rate)
            .collect();
        let labels: Vec<_> = values.iter().copied().map(grouped).collect();
        let selected = values.iter().position(|&hz| hz == s.rate).unwrap();
        let rates = segments(
            &labels.iter().map(String::as_str).collect::<Vec<_>>(),
            selected,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                delay,
                move |i| {
                    let rate = values[i];
                    if rate <= max_rate {
                        ui.edit(|s| s.rate = rate);
                        delay.set_label(&period(rate));
                    }
                }
            ),
        );
        if s.rate > max_rate {
            rates.last_child().unwrap().set_sensitive(false);
        }
        rates.add_css_class("rate");
        frequency.append(&rates);
        group.append(&frequency);
        let lift_count = usize::from(sensor.lift_count());
        if lift_count > 0 {
            let selected = usize::from(s.lift - 1);
            let update = glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |i: usize| ui.edit(|s| s.lift = i as u8 + 1)
            );
            let mm = |n: u8| format!("{}{}{} mm", n / 10, tr(","), n % 10);
            let lift: gtk::Widget = if lift_count == 11 {
                let labels: Vec<_> = (7..=17).map(mm).collect();
                choices(
                    &labels.iter().map(String::as_str).collect::<Vec<_>>(),
                    selected,
                    update,
                )
                .upcast()
            } else {
                segments(&["1 mm", "2 mm", &mm(7)][..lift_count], selected, update).upcast()
            };
            group.append(&separator());
            group.append(&sensor::LIFT.option(
                tr("Distance de décrochage"),
                tr("Hauteur à laquelle le capteur cesse le suivi."),
                &lift,
            ));
        }
        page.append(&group);
        page
    }

    fn axis(
        self: &Rc<Self>,
        sensor: Sensor,
        dpi: u16,
        title: &str,
        horizontal: bool,
        current: &Label,
    ) -> Box {
        let axis = column(0);
        let values = row(22);
        values.set_halign(Align::Center);
        let min = sensor.min_dpi();
        let max = sensor.max_dpi();
        let input = gtk::SpinButton::with_range(min.into(), max.into(), 1.);
        input.set_numeric(true);
        input.set_value(dpi.into());
        input.set_tooltip_text(Some(&format!("{} – {} DPI", grouped(min), grouped(max))));
        input.connect_input(move |spin| {
            let value = spin.text().parse::<f64>().ok()?.round() as u16;
            Some(Ok(sensor.snap(value).into()))
        });
        input.connect_change_value(move |spin, action| {
            if change_dpi(spin, sensor, action).is_stop() {
                spin.stop_signal_emission_by_name("change-value");
            }
        });
        input.add_css_class("dpi");
        let resize = |spin: &gtk::SpinButton| {
            let digits = (spin.text().len() as i32).clamp(3, 5);
            spin.set_width_chars(digits);
            spin.set_max_width_chars(digits);
        };
        resize(&input);
        input.connect_changed(resize);
        let mut child = input.first_child();
        while let Some(w) = child {
            if w.is::<Button>() {
                w.set_visible(false);
            }
            child = w.next_sibling();
        }
        let number = row(9);
        number.append(&input);
        let unit = label(title, "unit");
        unit.set_mnemonic_widget(Some(&input));
        unit.set_valign(Align::End);
        number.append(&unit);
        let less = icon_button("list-remove-symbolic", tr("Réduire les DPI"));
        let more = icon_button("list-add-symbolic", tr("Augmenter les DPI"));
        for (widget, direction) in [
            (&less, gtk::ScrollType::StepBackward),
            (&more, gtk::ScrollType::StepForward),
        ] {
            widget.add_css_class("stepper");
            widget.connect_clicked(glib::clone!(
                #[weak]
                input,
                move |_| input.emit_change_value(direction)
            ));
        }
        values.append(&less);
        values.append(&number);
        values.append(&more);
        axis.append(&values);
        let scale =
            gtk::Scale::with_range(Orientation::Horizontal, position(min), position(max), 0.001);
        scale.add_css_class("precision");
        scale.set_draw_value(false);
        scale.set_round_digits(-1);
        scale.set_value(position(dpi));
        scale.update_property(&[
            gtk::accessible::Property::Label(title),
            gtk::accessible::Property::ValueText(&format!("{dpi} DPI")),
        ]);
        scale.connect_change_value(glib::clone!(
            #[strong]
            input,
            move |_, action, _| change_dpi(&input, sensor, action)
        ));
        let ticks = ruler(&scale, min, max);
        scale.connect_value_changed(glib::clone!(
            #[weak]
            input,
            move |scale| {
                let v = sensor.snap(scale.value().exp2().round() as u16);
                scale.update_property(&[gtk::accessible::Property::ValueText(&format!("{v} DPI"))]);
                if input.value_as_int() != i32::from(v) {
                    input.set_value(v.into());
                } else {
                    scale.set_value(position(v));
                }
            }
        ));
        let previous = Cell::new(dpi);
        input.connect_value_changed(glib::clone!(
            #[weak]
            scale,
            move |spin| {
                let value = spin.value_as_int() as u16;
                if !sensor.valid(value) {
                    let delta = i32::from(value) - i32::from(previous.get());
                    let adjusted = if delta.abs() == 1 {
                        sensor.next(previous.get(), delta)
                    } else {
                        sensor.snap(value)
                    };
                    spin.set_value(adjusted.into());
                    return;
                }
                previous.set(value);
                scale.set_value(position(value));
            }
        ));
        input.connect_changed(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[weak]
            current,
            move |spin| {
                let Ok(value) = spin.text().parse::<u16>() else {
                    return;
                };
                if !sensor.valid(value) {
                    return;
                }
                let linked = ui.draft.borrow().as_ref().is_some_and(|d| d.linked);
                ui.edit(|s| {
                    let stage = &mut s.stages[s.active];
                    if horizontal {
                        stage.x = value;
                    }
                    if !horizontal || linked {
                        stage.y = value;
                    }
                    current.set_label(&stage_name(*stage));
                });
            }
        ));
        axis.append(&scale);
        axis.append(&ticks);
        axis
    }

    pub(super) fn performance_page(self: &Rc<Self>, s: &Settings) -> Box {
        let page = column(22);
        if let Some(mode) = s.advanced.sensor_mode {
            let title = sensor::MODE.section(tr("Mode du capteur"));
            let panel = group();
            let body = padded(12);
            let descriptions = [
                tr("Privilégie l’autonomie pour un usage quotidien."),
                tr("Augmente la fréquence de balayage pour plus de réactivité."),
                tr("Réduit la latence au prix d’une autonomie plus courte."),
                tr("Lecture du capteur à 13 000 images/s, sans changer la fréquence USB."),
            ];
            let hint = label(descriptions[mode as usize], "subtitle");
            hint.set_wrap(true);
            let names = [tr("Standard"), tr("Compétition"), tr("Max"), "13K"];
            let modes = illustrated_segments(
                &names[..if s.advanced.fps13k { 4 } else { 3 }],
                mode as usize,
                |i| Some(art::mode(i).upcast()),
                glib::clone!(
                    #[weak(rename_to = ui)]
                    self,
                    #[weak]
                    hint,
                    move |i| {
                        ui.edit(|s| s.advanced.sensor_mode = Some(i as u8));
                        hint.set_label(descriptions[i]);
                    }
                ),
            );
            modes.add_css_class("modes");
            body.append(&modes);
            body.append(&hint);
            panel.append(&body);
            title.append(&panel);
            page.append(&title);
        }
        let title = section(tr("Précision et liaison"));
        let panel = group();
        self.toggle(
            &panel,
            sensor::SYNC,
            tr("Motion Sync"),
            tr("Synchroniser le capteur avec les rapports USB."),
            s.motion_sync,
            |s, v| s.motion_sync = v,
        );
        self.toggle(
            &panel,
            sensor::SNAP,
            tr("Correction des angles"),
            tr("Redresser les mouvements presque rectilignes."),
            s.straight,
            |s, v| s.straight = v,
        );
        self.toggle(
            &panel,
            sensor::RIPPLE,
            tr("Filtre anti-tremblement"),
            tr("Lisser les petits mouvements à haute sensibilité."),
            s.ripple,
            |s, v| s.ripple = v,
        );
        if let Some(enabled) = s.advanced.long_range {
            self.toggle(
                &panel,
                sensor::RANGE,
                tr("Longue portée"),
                tr("Renforcer la liaison sans fil. Consomme plus de batterie."),
                enabled,
                |s, v| s.advanced.long_range = Some(v),
            );
        }
        title.append(&panel);
        page.append(&title);
        if let (Some(angle), Some(enabled)) = (s.advanced.angle, s.advanced.angle_enabled) {
            let title = section(tr("Orientation"));
            let panel = group();
            let angle_control = row(8);
            let spin = gtk::SpinButton::with_range(-30., 30., 1.);
            spin.set_value(angle.into());
            spin.set_width_chars(3);
            spin.set_numeric(true);
            spin.connect_value_changed(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |spin| ui.edit(|s| s.advanced.angle = Some(spin.value_as_int() as i8))
            ));
            let calibrate = button(tr("Étalonner…"));
            calibrate.connect_clicked(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| ui.calibrate()
            ));
            angle_control.append(&calibrate);
            angle_control.append(&spin);
            angle_control.append(&label("°", "detail"));
            angle_control.set_sensitive(enabled);
            let toggle = switch(
                enabled,
                glib::clone!(
                    #[weak(rename_to = ui)]
                    self,
                    #[weak]
                    angle_control,
                    move |on| {
                        ui.edit(|s| s.advanced.angle_enabled = Some(on));
                        angle_control.set_sensitive(on);
                    }
                ),
            );
            let controls = row(14);
            controls.append(&angle_control);
            controls.append(&toggle);
            panel.append(&sensor::ROTATION.option(
                tr("Rotation du capteur"),
                tr("Compenser l’inclinaison de la main."),
                &controls,
            ));
            title.append(&panel);
            page.append(&title);
        }
        self.tracking_controls(&page, s);
        page
    }

    fn toggle(
        self: &Rc<Self>,
        panel: &Box,
        tip: Tip,
        name: &str,
        description: &str,
        active: bool,
        update: fn(&mut Settings, bool),
    ) {
        if panel.first_child().is_some() {
            panel.append(&separator());
        }
        let toggle = switch(
            active,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |v| ui.edit(|s| update(s, v))
            ),
        );
        panel.append(&tip.option(name, description, &toggle));
    }

    pub(super) fn calibrate(self: &Rc<Self>) {
        let original = self
            .draft
            .borrow()
            .as_ref()
            .unwrap()
            .original
            .settings
            .advanced;
        let offset = if original.angle_enabled == Some(true) {
            original.angle.unwrap_or(0)
        } else {
            0
        };
        let window = self.sheet(tr("Étalonner le capteur"), 546);
        let content = padded(18);
        let hint = label(
            tr(
                "Maintenez le clic et tracez une ligne horizontale d’au moins 180 pixels dans la zone, avec votre prise habituelle.",
            ),
            "subtitle",
        );
        hint.set_wrap(true);
        content.append(&hint);
        let pad = gtk::DrawingArea::builder().content_height(180).build();
        pad.set_cursor_from_name(Some("crosshair"));
        pad.add_css_class("group");
        let drag = gtk::GestureDrag::new();
        let paths = Rc::new(RefCell::new(Vec::<(f64, f64)>::new()));
        pad.set_draw_func(glib::clone!(
            #[strong]
            paths,
            move |w, c, width, height| {
                c.set_source_color(&w.color());
                c.set_dash(&[4., 5.], 0.);
                c.set_line_width(1.);
                c.move_to(16., height as f64 / 2.);
                c.line_to(width as f64 - 16., height as f64 / 2.);
                let _ = c.stroke();
                c.set_dash(&[], 0.);
                c.set_source_rgb(0.15, 0.5, 1.);
                c.set_line_width(3.);
                for &(x, y) in paths.borrow().iter() {
                    c.line_to(x, y);
                }
                let _ = c.stroke();
            }
        ));
        let result = label(tr("En attente du tracé"), "detail");
        let use_angle = button(tr("Utiliser cet angle"));
        use_angle.add_css_class("primary");
        use_angle.set_sensitive(false);
        let estimate = Rc::new(Cell::new(None));
        drag.connect_drag_begin(glib::clone!(
            #[strong]
            paths,
            #[weak]
            pad,
            #[weak]
            use_angle,
            move |_, x, y| {
                paths.replace(vec![(x, y)]);
                pad.queue_draw();
                use_angle.set_sensitive(false);
            }
        ));
        drag.connect_drag_update(glib::clone!(
            #[strong]
            estimate,
            #[weak]
            result,
            #[weak]
            use_angle,
            #[weak]
            pad,
            move |_, dx, dy| {
                let mut line = paths.borrow_mut();
                let (x, y) = line[0];
                line.push((x + dx, y + dy));
                pad.queue_draw();
                let angle = calibration(dx, dy, offset);
                estimate.set(angle);
                use_angle.set_sensitive(angle.is_some());
                result.set_label(&angle.map_or_else(
                    || tr("Continuez horizontalement…").into(),
                    |a| tf!("Angle proposé : {a}°", a = a),
                ));
            }
        ));
        pad.add_controller(drag);
        content.append(&pad);
        let footer = row(10);
        result.set_hexpand(true);
        footer.append(&result);
        footer.append(&use_angle);
        use_angle.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[weak]
            window,
            move |_| {
                if let Some(angle) = estimate.get() {
                    ui.edit(|s| s.advanced.angle = Some(angle));
                    ui.render();
                    window.close();
                }
            }
        ));
        content.append(&footer);
        window.set_child(Some(&content));
        window.present();
    }
}

fn calibration(dx: f64, dy: f64, applied: i8) -> Option<i8> {
    if dx.abs() < 180. || dy.abs() > dx.abs() * 0.6 {
        return None;
    }
    let correction = (dy / dx).atan().to_degrees().round() as i8;
    Some((applied - correction).clamp(-30, 30))
}

fn change_dpi(
    input: &gtk::SpinButton,
    sensor: Sensor,
    action: gtk::ScrollType,
) -> glib::Propagation {
    use gtk::ScrollType::*;
    let steps = match action {
        StepBackward | StepLeft | StepDown => -1,
        StepForward | StepRight | StepUp => 1,
        PageBackward | PageLeft | PageDown => -10,
        PageForward | PageRight | PageUp => 10,
        _ => return glib::Propagation::Proceed,
    };
    input.update();
    let next = sensor.next(input.value_as_int() as u16, steps);
    input.set_value(next.into());
    glib::Propagation::Stop
}

fn grouped(value: u16) -> String {
    if value < 1000 {
        value.to_string()
    } else {
        format!("{} {:03}", value / 1000, value % 1000)
    }
}

fn ruler_marks(min: u16, max: u16) -> [u16; 5] {
    let start = position(min);
    let quarter = (position(max) - start) / 4.;
    let mark = |i: f64| {
        let target = (start + i * quarter).exp2().round() as u16;
        [10u16, 20, 50, 100, 200, 400, 800, 1600, 3200, 6400, 12800]
            .into_iter()
            .min_by_key(|v| v.abs_diff(target))
            .unwrap()
    };
    [min, mark(1.), mark(2.), mark(3.), max]
}

fn ruler(scale: &gtk::Scale, min: u16, max: u16) -> gtk::DrawingArea {
    let start = position(min);
    let span = position(max) - start;
    let labels = ruler_marks(min, max).map(|v| (position(v), grouped(v)));
    let ticks = gtk::DrawingArea::builder().content_height(45).build();
    ticks.add_css_class("ruler");
    scale.connect_value_changed(glib::clone!(
        #[weak]
        ticks,
        move |_| ticks.queue_draw()
    ));
    ticks.set_draw_func(glib::clone!(
        #[weak]
        scale,
        move |widget, c, w, _| {
            let width = f64::from(w);
            let x = |v: f64| 13. + (width - 26.) * (v - start) / span;
            let ink = widget.color();
            let selection = x(scale.value());
            c.set_line_width(1.);
            for pair in labels.windows(2) {
                let a = x(pair[0].0);
                let b = x(pair[1].0);
                for i in 1..20 {
                    let px = (a + (b - a) * f64::from(i) / 20.).floor() + 0.5;
                    if px <= selection {
                        c.set_source_rgba(0.18, 0.49, 1., 0.68);
                    } else {
                        c.set_source_rgba(
                            ink.red().into(),
                            ink.green().into(),
                            ink.blue().into(),
                            0.38,
                        );
                    }
                    c.move_to(px, 3.);
                    c.line_to(px, if i % 5 == 0 { 14. } else { 9. });
                    let _ = c.stroke();
                }
            }
            c.select_font_face(
                if cfg!(windows) {
                    "Segoe UI"
                } else {
                    "sans-serif"
                },
                gtk::cairo::FontSlant::Normal,
                gtk::cairo::FontWeight::Normal,
            );
            c.set_font_size(12.);
            for (v, text) in &labels {
                let px = x(*v).floor() + 0.5;
                c.set_source_color(&ink);
                c.move_to(px, 3.);
                c.line_to(px, 17.);
                let _ = c.stroke();
                if let Ok(metrics) = c.text_extents(text) {
                    let tx = (px - metrics.width() / 2.)
                        .min(width - metrics.width() - 1.)
                        .max(0.);
                    c.move_to(tx.round(), 37.);
                    let _ = c.show_text(text);
                }
            }
        }
    ));
    ticks
}

fn position(dpi: u16) -> f64 {
    f64::from(dpi).log2()
}

fn period(rate: u16) -> String {
    let ms = (1000. / f64::from(rate)).to_string().replace('.', tr(","));
    format!("{rate} Hz   /   {ms} ms")
}

#[test]
fn ruler_keeps_a9_marks_and_spaces_labels_across_sensor_ranges() {
    assert_eq!(ruler_marks(100, 30000), [100, 400, 1600, 6400, 30000]);
    for min in [1, 10, 50, 100, 200] {
        for max in [15000, 18000, 30000, 36000, 42000, 50000] {
            let marks = ruler_marks(min, max);
            assert_eq!((marks[0], marks[4]), (min, max));
            let gap = (position(max) - position(min)) / 8.;
            for pair in marks.windows(2) {
                assert!(position(pair[1]) - position(pair[0]) >= gap, "{marks:?}");
            }
        }
    }
}

#[test]
fn calibration_ignores_short_drags_and_accounts_for_previous_angle() {
    assert_eq!(calibration(80., 5., 0), None);
    assert_eq!(calibration(250., 25., 4), Some(-2));
    assert_eq!(calibration(-250., -25., 4), Some(-2));
}
