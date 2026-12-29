use super::*;

// Positions and hit tests use the same 380 × 720 coordinate system as mouse.svg.
const SCALE: f64 = 0.295;

fn hit(shape: Shape, dx: f64, dy: f64, count: usize) -> Option<usize> {
    let scale = SCALE * shape.scale;
    let (x, y) = (dx / scale + 190., dy / scale + 360.);
    let [_, _, wheel, rear, front, bottom] = shape.buttons();
    let side = |(sx, sy): (f64, f64)| (x - sx).abs() <= 45. && (y - sy).abs() <= 51.;
    let index = if side(front) {
        4
    } else if side(rear) {
        3
    } else if (x - wheel.0).abs() <= 45. && (y - wheel.1).abs() <= 80. {
        2
    } else if (20. ..360.).contains(&x) && (12. ..307.).contains(&y) {
        usize::from(x >= wheel.0)
    } else if (x - bottom.0).hypot(y - bottom.1) < 70. {
        5
    } else {
        return None;
    };
    (index < count).then_some(index)
}

pub(super) fn button_map(mouse: MouseArt, buttons: &[gtk::ToggleButton]) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(464)
        .content_height(244)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    area.add_css_class("diagram");
    let shape = mouse.shape;
    let scale = SCALE * shape.scale;
    let target_at = move |area: &gtk::DrawingArea, x, y, count| {
        let dx = x - f64::from(area.width()) / 2.;
        let dy = y - f64::from(area.height()) / 2.;
        hit(shape, dx, dy, count)
    };
    let buttons = Rc::new(buttons.to_vec());
    let click = gtk::GestureClick::new();
    click.connect_released(glib::clone!(
        #[weak]
        area,
        #[strong]
        buttons,
        move |_, _, x, y| {
            if let Some(i) = target_at(&area, x, y, buttons.len()) {
                buttons[i].set_active(true);
            }
        }
    ));
    area.add_controller(click);
    let motion = gtk::EventControllerMotion::new();
    motion.connect_motion(glib::clone!(
        #[weak]
        area,
        #[strong]
        buttons,
        move |_, x, y| {
            let target = target_at(&area, x, y, buttons.len());
            area.set_cursor_from_name(target.map(|_| "pointer"));
            for (i, button) in buttons.iter().enumerate() {
                if target == Some(i) {
                    button.add_css_class("pointed");
                } else {
                    button.remove_css_class("pointed");
                }
            }
        }
    ));
    motion.connect_leave(glib::clone!(
        #[strong]
        buttons,
        move |_| {
            for button in buttons.iter() {
                button.remove_css_class("pointed");
            }
        }
    ));
    area.add_controller(motion);
    for button in buttons.iter() {
        button.connect_state_flags_changed(glib::clone!(
            #[weak]
            area,
            move |_, _| area.queue_draw()
        ));
    }
    area.set_draw_func(move |area, c, w, h| {
        let (cx, cy) = (f64::from(w) / 2., f64::from(h) / 2.);
        glow(c, (cx, cy), (218., 183.), BLUE, 0.25);
        dot_grid(c, w, h);
        c.save().unwrap();
        c.translate(cx, cy);
        c.scale(SCALE, SCALE);
        draw_mouse(c, &mouse, Pose::default(), None);
        c.restore().unwrap();
        c.set_line_cap(LineCap::Round);
        c.set_line_join(LineJoin::Round);
        for (i, button) in buttons.iter().enumerate() {
            let Some(bounds) = button.compute_bounds(area) else {
                continue;
            };
            let left = matches!(i, 0 | 3 | 4);
            let edge = if left {
                bounds.x() + bounds.width() + 6.
            } else {
                bounds.x() - 6.
            };
            let row = f64::from(bounds.y() + bounds.height() / 2.);
            let (bx, by) = shape.buttons()[i];
            let x = cx + (bx - 190.) * scale;
            let y = cy + (by - 360.) * scale;
            let active = button.is_active();
            let hover = button.state_flags().contains(gtk::StateFlags::PRELIGHT);
            c.move_to(x, y);
            if i == 2 {
                c.line_to(x, row - 22.);
                c.line_to(x + 22., row);
            } else {
                let sign = if left { -1. } else { 1. };
                let elbow = cx + 76. * sign;
                c.line_to(elbow, y);
                c.line_to(elbow + sign * (row - y).abs().min(30.), row);
            }
            c.line_to(edge.into(), row);
            if i == 5 {
                c.set_dash(&[4., 4.], 0.);
            }
            c.set_source_rgba(0.02, 0.07, 0.15, 0.44);
            c.set_line_width(2.6);
            c.stroke_preserve().unwrap();
            if active || hover {
                c.set_source_rgb(0.46, 0.75, 1.);
                c.set_line_width(1.7);
            } else {
                c.set_source_rgba(0.65, 0.78, 0.95, 0.7);
                c.set_line_width(1.1);
            }
            c.stroke().unwrap();
            c.set_dash(&[], 0.);
            if active {
                c.save().unwrap();
                c.translate(cx, cy);
                c.scale(scale, scale);
                c.translate(-190., -360.);
                marker(c, shape, i);
                c.restore().unwrap();
            } else {
                c.arc(x, y, if hover { 5. } else { 3.5 }, 0., TAU);
                c.set_source_rgb(0.84, 0.91, 1.);
                c.fill_preserve().unwrap();
                c.set_source_rgba(0.08, 0.13, 0.25, 0.7);
                c.set_line_width(1.3);
                c.stroke().unwrap();
            }
        }
    });
    area
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::models::MODELS;

    #[test]
    fn every_marker_hits_its_own_button_and_respects_the_model_count() {
        for &model in MODELS {
            let shape = Shape::for_model(Some(model));
            let count = model.button_count();
            let scale = SCALE * shape.scale;
            for (i, (x, y)) in shape.buttons().into_iter().enumerate() {
                let target = hit(shape, (x - 190.) * scale, (y - 360.) * scale, count);
                assert_eq!(target, (i < count).then_some(i), "{}: {i}", model.name);
            }
            assert_eq!(hit(shape, 0., 80., count), None);
        }
    }
}
