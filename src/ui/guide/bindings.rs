use super::*;

const LABELS: [&str; 6] = [
    "Clic gauche",
    "Clic droit",
    "Molette",
    "Arrière",
    "Avant",
    "Dessous",
];

pub(super) fn panel(ui: &Rc<Studio>, dialog: &gtk::Window) -> Box {
    let draft = ui.draft.borrow();
    let settings = draft.as_ref().map(|d| &d.settings);
    let count = settings.map_or(LABELS.len(), |s| s.model.button_count());
    let details = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .transition_duration(if ui.motion() { 130 } else { 0 })
        .build();
    let mut keys = Vec::new();
    for (i, title) in LABELS[..count].iter().enumerate() {
        let key = gtk::ToggleButton::with_label(tr(title));
        key.set_valign(Align::Center);
        key.set_cursor_from_name(Some("pointer"));
        key.add_css_class("map-key");
        key.update_property(&[gtk::accessible::Property::Label(tr(buttons::BUTTONS[i]))]);
        if let Some(first) = keys.first() {
            key.set_group(Some(first));
        }
        let caption = caption(ui, dialog, settings, i);
        details.add_named(&caption, Some(&i.to_string()));
        key.connect_toggled(glib::clone!(
            #[weak]
            details,
            move |key| {
                if key.is_active() {
                    details.set_visible_child_name(&i.to_string());
                }
            }
        ));
        keys.push(key);
    }
    keys[3].set_active(true);
    let map = gtk::Overlay::new();
    map.set_child(Some(&ui.illustration.button_map(&keys)));
    for (align, indices) in [(Align::Start, [0, 4, 3]), (Align::End, [1, 2, 5])] {
        let side = column(0);
        side.set_homogeneous(true);
        side.set_halign(align);
        side.add_css_class("map-side");
        for i in indices {
            if let Some(key) = keys.get(i) {
                key.set_halign(if align == Align::Start {
                    Align::End
                } else {
                    Align::Start
                });
                side.append(key);
            } else {
                side.append(&row(0));
            }
        }
        map.add_overlay(&side);
    }
    let panel = column(16);
    panel.append(&map);
    panel.append(&details);
    panel
}

fn caption(
    ui: &Rc<Studio>,
    dialog: &gtk::Window,
    settings: Option<&Settings>,
    index: usize,
) -> Box {
    let caption = row(12);
    let text = column(4);
    text.set_hexpand(true);
    text.set_valign(Align::Center);
    let heading = row(8);
    let name = tr(buttons::BUTTONS[index]);
    heading.append(&label(name, "heading"));
    if let Some(s) = settings {
        let action = s.bindings.label(index, s.buttons[index]);
        if action != name {
            let value = label(&action, "guide-action");
            value.set_ellipsize(gtk::pango::EllipsizeMode::End);
            value.set_tooltip_text(Some(&action));
            heading.append(&label("→", "detail"));
            heading.append(&value);
        }
    }
    text.append(&heading);
    let detail = label(actions::BINDINGS[index].description(), "tip-text");
    detail.set_wrap(true);
    detail.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    text.append(&detail);
    caption.append(&text);
    if settings.is_some_and(|s| buttons::can_assign(s, index)) {
        let configure = button("");
        configure.set_cursor_from_name(Some("pointer"));
        configure.add_css_class("guide-link");
        let line = row(5);
        line.append(&Label::new(Some(tr("Configurer"))));
        line.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        configure.set_child(Some(&line));
        configure.connect_clicked(glib::clone!(
            #[weak]
            ui,
            #[weak]
            dialog,
            move |_| {
                dialog.close();
                ui.assignment(index);
            }
        ));
        caption.append(&configure);
    } else if index == 0 {
        let lock = gtk::Image::from_icon_name("system-lock-screen-symbolic");
        lock.set_tooltip_text(Some(tr("Clic principal protégé")));
        caption.append(&lock);
    }
    caption
}
