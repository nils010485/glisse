use std::f64::consts::TAU;

use gtk::accessible::Property;
use gtk::cairo::{Context, LineJoin, LinearGradient};
use gtk::{Adjustment, DrawingArea, SpinButton};

use super::explain::{Tip, sensor};
use super::*;
use crate::mouse::tracking::{CUSTOM, Center, Dynamic, MAX_GAIN, MAX_SPEED, MIN_GAIN, Point};

impl Studio {
    pub(super) fn tracking_controls(self: &Rc<Self>, page: &gtk::Box, s: &Settings) {
        if !s.tracking.matches_model(s.model) || s.tracking.validate().is_err() {
            return;
        }
        if let Some(curve) = s.tracking.dynamic {
            let title = section(tr("Sensibilité dynamique"));
            title.append(&self.tracking_panel(
                sensor::DYNAMIC,
                tr("Adapter les DPI à la vitesse"),
                tr("À 1×, la sensibilité reste celle du palier DPI actif."),
                curve.enabled,
                &self.curve_editor(curve),
                |s, enabled| {
                    if let Some(curve) = &mut s.tracking.dynamic {
                        curve.enabled = enabled;
                    }
                },
            ));
            page.append(&title);
        }
        if let Some(center) = s.tracking.center {
            let title = section(tr("Centre du capteur"));
            title.append(&self.tracking_panel(
                sensor::CENTER,
                tr("Décalage virtuel"),
                tr("Déplacez le point de suivi par rapport à votre prise en main. À zéro, il est centré."),
                center.enabled,
                &self.center_editor(center),
                |s, enabled| {
                    if let Some(center) = &mut s.tracking.center {
                        center.enabled = enabled;
                    }
                },
            ));
            page.append(&title);
        }
    }

    fn tracking_panel(
        self: &Rc<Self>,
        tip: Tip,
        name: &str,
        description: &str,
        active: bool,
        editor: &Box,
        change: fn(&mut Settings, bool),
    ) -> Box {
        let panel = group();
        let reveal = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideDown)
            .transition_duration(if self.motion() { 180 } else { 0 })
            .child(editor)
            .reveal_child(active)
            .build();
        let toggle = switch(
            active,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                reveal,
                move |enabled| {
                    ui.edit(|s| change(s, enabled));
                    reveal.set_reveal_child(enabled);
                }
            ),
        );
        panel.append(&tip.option(name, description, &toggle));
        panel.append(&reveal);
        panel
    }

    fn current_curve(&self) -> Option<Dynamic> {
        self.draft.borrow().as_ref()?.settings.tracking.dynamic
    }

    fn curve_editor(self: &Rc<Self>, curve: Dynamic) -> Box {
        let body = padded(12);
        let plot = DrawingArea::builder()
            .content_height(192)
            .accessible_role(gtk::AccessibleRole::Img)
            .build();
        plot.add_css_class("ruler");
        plot.update_property(&[Property::Label(tr(
            "Multiplicateur en fonction de la vitesse",
        ))]);
        let editor = row(12);
        editor.set_homogeneous(true);
        let speed = number(tr("Vitesse de la souris"), 0);
        let gain = number(tr("Multiplicateur"), 2);
        let names = (1..=5).map(|i| tf!("Point {}", i)).collect::<Vec<_>>();
        let point = choices(
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
            0,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                speed,
                #[weak]
                gain,
                #[weak]
                plot,
                move |i| {
                    if let Some(curve) = ui.current_curve() {
                        ui.bind_point(curve, i, &speed, &gain, &plot);
                    }
                }
            ),
        );
        point.update_property(&[Property::Label(tr("Point de la courbe"))]);
        self.bind_point(curve, 0, &speed, &gain, &plot);
        for (name, control) in [
            (tr("Point de la courbe"), point.upcast_ref::<gtk::Widget>()),
            (tr("Vitesse de la souris"), speed.upcast_ref()),
            (tr("Multiplicateur"), gain.upcast_ref()),
        ] {
            let field = column(6);
            let caption = label(name, "detail");
            caption.set_mnemonic_widget(Some(control));
            field.append(&caption);
            field.append(control);
            editor.append(&field);
        }
        editor.set_visible(curve.mode == CUSTOM);
        self.curve_drag(&plot, &point, &speed, &gain);
        plot.set_draw_func(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[weak]
            point,
            move |area, c, w, h| {
                if let Some(curve) = ui.current_curve() {
                    draw_curve(c, area.color(), w, h, curve, point.selected() as usize);
                }
            }
        ));
        let hints = [
            tr("La sensibilité augmente régulièrement avec la vitesse."),
            tr("Accélération dès le départ, puis palier à 1,5×."),
            tr("Les mouvements lents restent à 1×, puis la sensibilité passe à 1,5×."),
            tr(
                "Faites glisser un point ou ajustez ses valeurs. Vitesse : 0 à 250. Multiplicateur : 0,10× à 6×.",
            ),
        ];
        let hint = label(hints[curve.mode as usize], "subtitle");
        hint.set_wrap(true);
        let modes = segments(
            &[
                tr("Classique"),
                tr("Naturelle"),
                tr("Saut"),
                tr("Personnalisée"),
            ],
            curve.mode as usize,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                editor,
                #[weak]
                plot,
                #[weak]
                hint,
                move |mode| {
                    ui.edit(|s| {
                        if let Some(curve) = &mut s.tracking.dynamic {
                            curve.mode = mode as u8;
                        }
                    });
                    hint.set_label(hints[mode]);
                    editor.set_visible(mode == usize::from(CUSTOM));
                    plot.queue_draw();
                }
            ),
        );
        modes.add_css_class("rate");
        body.append(&modes);
        body.append(&hint);
        let axis = label(tr("Vitesse de la souris"), "subtitle");
        axis.set_xalign(0.5);
        let graph = column(4);
        graph.append(&plot);
        graph.append(&axis);
        body.append(&graph);
        body.append(&editor);
        body
    }

    fn bind_point(
        self: &Rc<Self>,
        curve: Dynamic,
        i: usize,
        speed: &SpinButton,
        gain: &SpinButton,
        plot: &DrawingArea,
    ) {
        let point = curve.points[i];
        let (min, max) = curve.speed_bounds(i);
        let velocity = Adjustment::new(point.speed.into(), min.into(), max.into(), 1., 10., 0.);
        let ratio = Adjustment::new(
            f64::from(point.gain) / 100.,
            f64::from(MIN_GAIN) / 100.,
            f64::from(MAX_GAIN) / 100.,
            0.01,
            0.1,
            0.,
        );
        speed.set_sensitive(min < max);
        speed.set_tooltip_text(Some(&format!("{min} – {max}")));
        speed.set_adjustment(&velocity);
        gain.set_adjustment(&ratio);
        for (input, horizontal) in [(velocity, true), (ratio, false)] {
            input.connect_value_changed(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                plot,
                move |value| {
                    ui.edit(|s| {
                        if let Some(curve) = &mut s.tracking.dynamic {
                            let point = &mut curve.points[i];
                            if horizontal {
                                point.speed = value.value().round() as u8;
                            } else {
                                point.gain = (value.value() * 100.).round() as u16;
                            }
                        }
                    });
                    plot.queue_draw();
                }
            ));
        }
        plot.queue_draw();
    }

    fn curve_drag(
        self: &Rc<Self>,
        plot: &DrawingArea,
        point: &gtk::DropDown,
        speed: &SpinButton,
        gain: &SpinButton,
    ) {
        let drag = gtk::GestureDrag::new();
        let origin = Rc::new(Cell::new(None));
        drag.connect_drag_begin(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[weak]
            plot,
            #[weak]
            point,
            #[strong]
            origin,
            move |drag, x, y| {
                origin.set(None);
                let Some(curve) = ui.current_curve().filter(|v| v.mode == CUSTOM) else {
                    drag.set_state(gtk::EventSequenceState::Denied);
                    return;
                };
                let chart = Chart::new(plot.width(), plot.height(), true);
                let distance = |p: Point| {
                    let (px, py) = chart.position(p);
                    (px - x).hypot(py - y)
                };
                let (i, &p) = curve
                    .points
                    .iter()
                    .enumerate()
                    .min_by(|a, b| distance(*a.1).total_cmp(&distance(*b.1)))
                    .unwrap();
                if distance(p) <= 15. {
                    point.set_selected(i as u32);
                    origin.set(Some((chart, p)));
                    drag.set_state(gtk::EventSequenceState::Claimed);
                } else {
                    drag.set_state(gtk::EventSequenceState::Denied);
                }
            }
        ));
        drag.connect_drag_update(glib::clone!(
            #[weak]
            speed,
            #[weak]
            gain,
            move |_, dx, dy| {
                if let Some((chart, p)) = origin.get() {
                    speed.set_value(f64::from(p.speed) + (dx / chart.dx).round());
                    gain.set_value((f64::from(p.gain) - (dy / chart.dy).round()) / 100.);
                }
            }
        ));
        plot.add_controller(drag);
    }

    fn center_editor(self: &Rc<Self>, center: Center) -> Box {
        let body = padded(0);
        let layout = row(20);
        let controls = column(10);
        controls.set_hexpand(true);
        let view = DrawingArea::builder()
            .content_width(144)
            .content_height(174)
            .accessible_role(gtk::AccessibleRole::Img)
            .build();
        view.update_property(&[Property::Label(tr("Centre du capteur"))]);
        let x = center.x.map(offset);
        let y = offset(center.y);
        for (horizontal, axis, name) in [
            (true, x.as_ref(), tr("X · Gauche → droite")),
            (false, Some(&y), tr("Y · Arrière → avant")),
        ] {
            let Some(axis) = axis else { continue };
            let line = row(8);
            let title = label(name, "option-name");
            title.set_hexpand(true);
            let spin = number(name, 0);
            spin.set_adjustment(axis);
            title.set_mnemonic_widget(Some(&spin));
            line.append(&title);
            line.append(&spin);
            let scale = gtk::Scale::new(Orientation::Horizontal, Some(axis));
            scale.set_draw_value(false);
            scale.set_round_digits(0);
            scale.update_property(&[Property::Label(name)]);
            for (at, tick) in [(-100., "−100"), (0., "0"), (100., "+100")] {
                scale.add_mark(at, gtk::PositionType::Bottom, Some(tick));
            }
            axis.connect_value_changed(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                view,
                move |axis| {
                    let value = axis.value().round() as i8;
                    ui.edit(|s| {
                        if let Some(center) = &mut s.tracking.center {
                            if horizontal {
                                center.x = Some(value);
                            } else {
                                center.y = value;
                            }
                        }
                    });
                    view.queue_draw();
                }
            ));
            controls.append(&line);
            controls.append(&scale);
        }
        let reset = button(tr("Recentrer"));
        reset.set_halign(Align::Start);
        reset.connect_clicked(glib::clone!(
            #[strong]
            x,
            #[strong]
            y,
            move |_| {
                if let Some(x) = &x {
                    x.set_value(0.);
                }
                y.set_value(0.);
            }
        ));
        controls.append(&reset);
        view.set_draw_func(move |area, c, w, h| {
            draw_center(
                c,
                area.color(),
                w,
                h,
                x.as_ref().map(Adjustment::value),
                y.value(),
            );
        });
        layout.append(&view);
        layout.append(&controls);
        body.append(&layout);
        body
    }
}

fn number(name: &str, digits: u32) -> SpinButton {
    let spin = SpinButton::new(None::<&Adjustment>, 0., digits);
    spin.set_numeric(true);
    spin.set_snap_to_ticks(true);
    spin.set_width_chars(4);
    spin.update_property(&[Property::Label(name)]);
    spin
}

fn offset(value: i8) -> Adjustment {
    Adjustment::new(value.into(), -100., 100., 1., 10., 0.)
}

#[derive(Clone, Copy)]
struct Chart {
    bottom: f64,
    dx: f64,
    dy: f64,
}

impl Chart {
    const LEFT: f64 = 44.;

    fn new(w: i32, h: i32, custom: bool) -> Self {
        let (speed, gain) = if custom {
            (f64::from(MAX_SPEED), f64::from(MAX_GAIN))
        } else {
            (60., 200.)
        };
        let bottom = f64::from(h) - 25.;
        Self {
            bottom,
            dx: (f64::from(w) - Self::LEFT - 16.).max(1.) / speed,
            dy: (bottom - 12.).max(1.) / gain,
        }
    }

    fn position(self, p: Point) -> (f64, f64) {
        (
            Self::LEFT + f64::from(p.speed) * self.dx,
            self.bottom - f64::from(p.gain) * self.dy,
        )
    }
}

fn preset(mode: u8) -> [Point; 7] {
    let gains = match mode {
        0 => [100, 110, 120, 130, 140, 150, 160],
        1 => [100, 140, 150, 150, 150, 150, 150],
        2 => [100, 100, 150, 150, 150, 150, 150],
        _ => unreachable!(),
    };
    std::array::from_fn(|i| Point {
        speed: i as u8 * 10,
        gain: gains[i],
    })
}

fn tint(c: &Context, ink: gdk::RGBA, opacity: f64) {
    c.set_source_rgba(
        ink.red().into(),
        ink.green().into(),
        ink.blue().into(),
        opacity,
    );
}

fn marker(c: &Context, x: f64, y: f64, selected: bool) {
    if selected {
        c.set_source_rgba(0.16, 0.47, 1., 0.2);
        c.arc(x, y, 12., 0., TAU);
        let _ = c.fill();
    }
    c.set_source_rgb(0.16, 0.45, 0.98);
    c.arc(x, y, if selected { 7. } else { 4.5 }, 0., TAU);
    let _ = c.fill_preserve();
    c.set_source_rgb(1., 1., 1.);
    c.set_line_width(1.8);
    let _ = c.stroke();
}

fn draw_curve(c: &Context, ink: gdk::RGBA, w: i32, h: i32, curve: Dynamic, selected: usize) {
    let custom = curve.mode == CUSTOM;
    let chart = Chart::new(w, h, custom);
    let right = f64::from(w) - 16.;
    let bottom = chart.bottom;
    let left = Chart::LEFT;
    let (ticks, step) = if custom { (5, 50) } else { (6, 10) };
    c.set_font_size(12.);
    c.set_line_width(1.);
    for i in 0..=ticks {
        let speed = i * step;
        let x = left + f64::from(speed) * chart.dx;
        tint(c, ink, 0.14);
        c.move_to(x.floor() + 0.5, 12.);
        c.line_to(x.floor() + 0.5, bottom);
        let _ = c.stroke();
        c.set_source_color(&ink);
        let text = speed.to_string();
        if let Ok(extent) = c.text_extents(&text) {
            c.move_to((x - extent.width() / 2.).round(), bottom + 20.);
            let _ = c.show_text(&text);
        }
    }
    for i in 0..=if custom { 6 } else { 4 } {
        let gain = i * if custom { 100 } else { 50 };
        let y = (bottom - f64::from(gain) * chart.dy).floor() + 0.5;
        if gain == 100 {
            c.set_dash(&[4., 4.], 0.);
            tint(c, ink, 0.7);
        } else {
            tint(c, ink, 0.18);
        }
        c.move_to(left, y);
        c.line_to(right, y);
        let _ = c.stroke();
        c.set_dash(&[], 0.);
        c.set_source_color(&ink);
        let text = format!("{}×", f64::from(gain) / 100.).replace('.', tr(","));
        if let Ok(extent) = c.text_extents(&text) {
            c.move_to((left - 9. - extent.width()).round(), y + 4.);
            let _ = c.show_text(&text);
        }
    }
    let points: &[Point] = if custom {
        &curve.points
    } else {
        &preset(curve.mode)
    };
    c.new_path();
    let mut end = left;
    for &point in points {
        let (x, y) = chart.position(point);
        c.line_to(x, y);
        end = x;
    }
    c.set_line_width(2.6);
    c.set_line_join(LineJoin::Round);
    c.set_source_rgb(0.16, 0.47, 1.);
    let _ = c.stroke_preserve();
    c.line_to(end, bottom);
    c.line_to(left, bottom);
    c.close_path();
    let wash = LinearGradient::new(0., 12., 0., bottom);
    wash.add_color_stop_rgba(0., 0.16, 0.47, 1., 0.28);
    wash.add_color_stop_rgba(1., 0.16, 0.47, 1., 0.02);
    let _ = c.set_source(&wash);
    let _ = c.fill();
    if custom {
        for (i, &point) in points.iter().enumerate() {
            let (x, y) = chart.position(point);
            marker(c, x, y, i == selected);
        }
    }
}

fn draw_center(c: &Context, ink: gdk::RGBA, w: i32, h: i32, x: Option<f64>, y: f64) {
    c.translate(f64::from(w) / 2., f64::from(h) / 2.);
    let scale = (f64::from(w) / 132.).min(f64::from(h) / 182.);
    c.scale(scale, scale);
    c.move_to(0., -86.);
    c.curve_to(51., -86., 48., -52., 51., 20.);
    c.curve_to(54., 70., 38., 86., 0., 86.);
    c.curve_to(-38., 86., -54., 70., -51., 20.);
    c.curve_to(-48., -52., -51., -86., 0., -86.);
    c.close_path();
    tint(c, ink, 0.045);
    let _ = c.fill_preserve();
    tint(c, ink, 0.44);
    c.set_line_width(1.6);
    let _ = c.stroke();
    c.move_to(-48., -32.);
    c.curve_to(-16., -24., 16., -24., 48., -32.);
    c.move_to(0., -86.);
    c.line_to(0., -27.);
    let _ = c.stroke();
    c.rectangle(-4., -69., 8., 21.);
    let _ = c.fill();
    tint(c, ink, 0.32);
    c.set_dash(&[3., 3.], 0.);
    c.move_to(0., -44.);
    c.line_to(0., 44.);
    if x.is_some() {
        c.move_to(-34., 0.);
        c.line_to(34., 0.);
    }
    let _ = c.stroke();
    c.set_dash(&[], 0.);
    let (px, py) = (0.34 * x.unwrap_or_default(), -0.44 * y);
    c.arc(0., 0., 3., 0., TAU);
    let _ = c.stroke();
    c.set_source_rgb(0.16, 0.47, 1.);
    c.move_to(0., 0.);
    c.line_to(px, py);
    let _ = c.stroke();
    marker(c, px, py, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_coordinates_match_drag_units_at_different_widths() {
        for width in [340, 620, 850] {
            let chart = Chart::new(width, 192, true);
            let (x, y) = chart.position(Point {
                speed: 250,
                gain: 600,
            });
            assert!((x - f64::from(width - 16)).abs() < 0.001);
            assert!((y - 12.).abs() < 0.001);
            let (x2, y2) = chart.position(Point {
                speed: 29,
                gain: 137,
            });
            assert_eq!(((x - x2) / chart.dx).round(), 221.);
            assert_eq!(((y2 - y) / chart.dy).round(), 463.);
        }
        assert_eq!(preset(0)[6].gain, 160);
        assert_eq!(preset(1)[1].gain, 140);
        assert_eq!(preset(2)[1].gain, 100);
        assert_eq!(preset(2)[2].gain, 150);
    }
}
