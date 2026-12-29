use super::explain::actions;
use super::*;
use gtk::accessible::Property;

impl Studio {
    pub(super) fn tuning_controls(self: &Rc<Self>, page: &gtk::Box, s: &Settings) {
        let tuning = &s.tuning;
        if tuning.fast_trigger.iter().any(Option::is_some) {
            let clicks = section(tr("Déclenchement rapide (Fast Trigger)"));
            let hint = label(
                tr("Activez un bouton pour régler son anti-rebond séparément."),
                "subtitle",
            );
            hint.set_wrap(true);
            clicks.append(&hint);
            let panel = group();
            for (i, side) in tuning.fast_trigger.iter().enumerate() {
                if let Some(trigger) = side {
                    if panel.first_child().is_some() {
                        panel.append(&separator());
                    }
                    panel.append(&self.trigger_row(i, trigger.enabled, trigger.delay_ms));
                }
            }
            clicks.append(&panel);
            page.append(&clicks);
        }
        if tuning.dpi_toggle.is_none() && tuning.bhop_ms.is_none() {
            return;
        }
        let gestures = section(tr("Gestes de la souris"));
        let panel = group();
        if let Some(on) = tuning.dpi_toggle {
            let toggle = switch(
                on,
                glib::clone!(
                    #[weak(rename_to = ui)]
                    self,
                    move |on| ui.edit(|s| s.tuning.dpi_toggle = Some(on))
                ),
            );
            panel.append(&actions::DPI_SHORTCUT.option(
                tr("Raccourci DPI"),
                tr("Maintenez les deux boutons latéraux pendant 3 s pour changer de palier DPI."),
                &toggle,
            ));
        }
        if let Some(ms) = tuning.bhop_ms {
            if panel.first_child().is_some() {
                panel.append(&separator());
            }
            self.wheel_filter(&panel, ms);
        }
        gestures.append(&panel);
        page.append(&gestures);
    }

    fn trigger_row(self: &Rc<Self>, i: usize, enabled: bool, delay_ms: u8) -> Box {
        let name = tr(["Clic gauche", "Clic droit"][i]);
        let ticks = gtk::DrawingArea::builder()
            .content_width(80)
            .content_height(20)
            .valign(Align::Center)
            .visible(enabled)
            .accessible_role(gtk::AccessibleRole::Presentation)
            .build();
        draw_delay(&ticks, delay_ms);
        let mut delays = vec![0, 1, 2, 4, 8, 15, 20];
        if !delays.contains(&delay_ms) {
            delays.push(delay_ms);
            delays.sort_unstable();
        }
        let names = delays.iter().map(|n| format!("{n} ms")).collect::<Vec<_>>();
        let selected = delays.iter().position(|&n| n == delay_ms).unwrap();
        let delay = choices(
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
            selected,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                ticks,
                move |index| ui.edit(|s| {
                    if let Some(t) = &mut s.tuning.fast_trigger[i]
                        && t.enabled
                    {
                        t.delay_ms = delays[index];
                        draw_delay(&ticks, t.delay_ms);
                    }
                })
            ),
        );
        delay.set_sensitive(enabled);
        delay.update_property(&[Property::Label(&tf!("{} : délai de déclenchement", name))]);
        let toggle = switch(
            enabled,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                delay,
                #[weak]
                ticks,
                move |on| {
                    delay.set_sensitive(on);
                    ticks.set_visible(on);
                    ui.edit(|s| {
                        if let Some(t) = &mut s.tuning.fast_trigger[i] {
                            t.enabled = on;
                        }
                    });
                }
            ),
        );
        toggle.update_property(&[Property::Label(&tf!("{} : Fast Trigger", name))]);
        let controls = row(14);
        controls.append(&ticks);
        controls.append(&delay);
        controls.append(&toggle);
        actions::FAST_TRIGGER
            .with_guide(explain::Guide::Title("Déclenchement rapide (Fast Trigger)"))
            .leading_option(name, "", &controls, &art::binding(i))
    }

    fn wheel_filter(self: &Rc<Self>, panel: &Box, ms: u16) {
        let enabled = ms != 0;
        let scale = gtk::Scale::with_range(Orientation::Horizontal, 100., 1000., 10.);
        scale.set_draw_value(false);
        scale.set_sensitive(enabled);
        scale.set_value(ms.max(100).into());
        scale.set_hexpand(true);
        scale.set_margin_bottom(12);
        for mark in [100, 500, 1000] {
            scale.add_mark(
                mark.into(),
                gtk::PositionType::Bottom,
                Some(&format!("{mark} ms")),
            );
        }
        let timing = row(14);
        timing.add_css_class("option");
        let value = label(&format!("{} ms", ms.max(100)), "option-name");
        value.set_width_chars(8);
        value.set_xalign(1.);
        scale.update_property(&[
            Property::Label(tr("Délai de confirmation de la molette")),
            Property::ValueText(&value.label()),
        ]);
        timing.append(&scale);
        timing.append(&value);
        let reveal = gtk::Revealer::builder()
            .child(&timing)
            .reveal_child(enabled)
            .transition_duration(if self.motion() { 160 } else { 0 })
            .build();
        let toggle = switch(
            enabled,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                reveal,
                #[weak]
                scale,
                move |on| {
                    scale.set_sensitive(on);
                    reveal.set_reveal_child(on);
                    let ms = if on { scale.value() as u16 } else { 0 };
                    ui.edit(|s| s.tuning.bhop_ms = Some(ms));
                }
            ),
        );
        scale.connect_value_changed(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[weak]
            value,
            #[weak]
            toggle,
            move |scale| {
                // Dragging a GTK scale can land between keyboard steps.
                let ms = (scale.value() / 10.).round() as u16 * 10;
                if scale.value() != f64::from(ms) {
                    scale.set_value(ms.into());
                    return;
                }
                value.set_label(&format!("{ms} ms"));
                scale.update_property(&[Property::ValueText(&value.label())]);
                if toggle.is_active() {
                    ui.edit(|s| s.tuning.bhop_ms = Some(ms));
                }
            }
        ));
        panel.append(&actions::BHOP.option(
            tr("Filtre de la molette (BHop)"),
            tr("Le premier cran est ignoré. Un second cran dans le délai choisi lance le défilement."),
            &toggle,
        ));
        panel.append(&reveal);
    }
}

fn draw_delay(ticks: &gtk::DrawingArea, ms: u8) {
    ticks.set_draw_func(move |widget, c, _, _| {
        let ink = widget.color();
        c.set_line_width(2.);
        c.set_line_cap(gtk::cairo::LineCap::Round);
        for i in 1..=20 {
            if i <= ms {
                c.set_source_rgb(0.18, 0.49, 1.);
            } else {
                c.set_source_rgba(
                    ink.red().into(),
                    ink.green().into(),
                    ink.blue().into(),
                    0.22,
                );
            }
            let x = f64::from(i) * 4. - 2.;
            let half = if i % 5 == 0 { 7. } else { 4. };
            c.move_to(x, 10. - half);
            c.line_to(x, 10. + half);
            let _ = c.stroke();
        }
    });
}
