mod bindings;

use super::explain::{Guide, Tip, actions, sensor, system};
use super::*;

fn title(page: Page) -> &'static str {
    tr(match page {
        Page::Dpi => "Guide de la sensibilité",
        Page::Performance => "Guide des performances",
        Page::Buttons => "Guide des boutons",
        Page::Macros => "Guide des macros",
        Page::Profiles => "Guide des profils",
        Page::Power => "Guide de la batterie",
        Page::Lighting => "Guide de l’éclairage",
        Page::Updates => "Guide des mises à jour",
        Page::Preferences => "Guide des préférences",
    })
}

fn header(page: Page) -> gtk::WindowHandle {
    let bar = row(10);
    bar.add_css_class("guide-header");
    let icon = art::icon(page);
    icon.add_css_class("guide-symbol");
    bar.append(&icon);
    let name = label(title(page), "guide-title");
    name.set_hexpand(true);
    bar.append(&name);
    let close = gtk::WindowControls::new(gtk::PackType::End);
    close.set_decoration_layout(Some(":close"));
    bar.append(&close);
    handle(&bar)
}

fn selector(stack: &gtk::Stack, names: &[&str]) -> Box {
    let select = glib::clone!(
        #[weak]
        stack,
        move |i: usize| stack.set_visible_child_name(&i.to_string())
    );
    if names.len() <= 3 {
        return segments(names, 0, select);
    }
    let nav = row(8);
    nav.add_css_class("guide-picker");
    let count = names.len() as u32;
    let position = label(&format!("1 / {count}"), "detail");
    let prev = icon_button("go-previous-symbolic", tr("Rubrique précédente"));
    let next = icon_button("go-next-symbolic", tr("Rubrique suivante"));
    prev.set_sensitive(false);
    let menu = choices(
        names,
        0,
        glib::clone!(
            #[strong]
            position,
            #[strong]
            prev,
            #[strong]
            next,
            move |index| {
                select(index);
                let current = index as u32 + 1;
                position.set_label(&format!("{current} / {count}"));
                prev.set_sensitive(current > 1);
                next.set_sensitive(current < count);
            }
        ),
    );
    menu.set_hexpand(true);
    menu.update_property(&[gtk::accessible::Property::Label(tr("Rubrique"))]);
    nav.append(&menu);
    nav.append(&position);
    nav.append(&prev);
    nav.append(&next);
    for (button, step) in [(&prev, -1), (&next, 1)] {
        button.connect_clicked(glib::clone!(
            #[weak]
            menu,
            move |_| menu.set_selected(menu.selected().saturating_add_signed(step).min(count - 1))
        ));
    }
    nav
}

impl Studio {
    pub(super) fn guide_label(&self) {
        let line = row(6);
        line.append(&gtk::Image::from_icon_name("help-about-symbolic"));
        line.append(&Label::new(Some(tr("Guide"))));
        self.guide.set_child(Some(&line));
        self.guide
            .set_tooltip_text(Some(tr("Comprendre cette page")));
    }

    fn guide_topics(&self) -> Vec<(String, Tip)> {
        let page = self.page.get();
        if page != Page::Macros
            && let Some(root) = self.body.visible_child()
        {
            let topics = explain::topics(&root);
            if !topics.is_empty() {
                return topics;
            }
        }
        // The macro editor lives in a separate window. Device pages can also be read offline.
        let topics = match page {
            Page::Macros => vec![
                ("Mémoire de la souris", actions::SLOTS),
                ("Séquence", actions::SEQUENCE),
                ("Lecture", actions::PLAYBACK),
            ],
            Page::Dpi => vec![
                ("DPI", sensor::DPI),
                ("Lier X et Y", sensor::AXES),
                ("Paliers DPI", sensor::STAGES),
                ("Fréquence de rapport", sensor::RATE),
                ("Distance de décrochage", sensor::LIFT),
            ],
            Page::Performance => vec![
                ("Mode du capteur", sensor::MODE),
                ("Motion Sync", sensor::SYNC),
                ("Correction des angles", sensor::SNAP),
                ("Filtre anti-tremblement", sensor::RIPPLE),
                ("Rotation du capteur", sensor::ROTATION),
            ],
            Page::Buttons => vec![
                (
                    "Affectations",
                    actions::MOUSE_ACTION.with_guide(Guide::Bindings),
                ),
                ("Anti-rebond", actions::DEBOUNCE),
                (
                    "Test des boutons",
                    actions::CLICK_TEST.with_guide(Guide::ClickTest),
                ),
            ],
            Page::Profiles => vec![
                ("Mémoire de la souris", system::ONBOARD),
                ("Bibliothèque locale", system::LIBRARY),
            ],
            _ => Vec::new(),
        };
        topics
            .into_iter()
            .map(|(name, tip)| (tr(name).to_owned(), tip))
            .collect()
    }

    pub(super) fn open_guide(self: &Rc<Self>) {
        let page = self.page.get();
        let topics = self.guide_topics();
        if topics.is_empty() {
            return;
        }
        let dialog = self.sheet(title(page), 560);
        dialog.add_css_class("illustrated");
        dialog.set_titlebar(Some(&row(0)));
        let body = column(0);
        body.append(&header(page));
        let content = column(16);
        content.add_css_class("guide-content");
        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(if self.motion() { 160 } else { 0 })
            .build();
        let names = topics
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>();
        if names.len() > 1 {
            content.append(&selector(&stack, &names));
        } else {
            content.append(&label(names[0], "heading"));
        }
        for (i, (_, tip)) in topics.iter().enumerate() {
            let panel = match tip.guide {
                Guide::Bindings => bindings::panel(self, &dialog),
                Guide::ClickTest => {
                    let panel = tip.panel(self.motion(), 192);
                    let test = button(tr("Lancer le test"));
                    test.add_css_class("guide-link");
                    test.set_halign(Align::End);
                    test.connect_clicked(glib::clone!(
                        #[weak(rename_to = ui)]
                        self,
                        #[weak]
                        dialog,
                        move |_| {
                            dialog.close();
                            ui.click_test();
                        }
                    ));
                    panel.append(&test);
                    panel
                }
                _ => tip.panel(self.motion(), 192),
            };
            stack.add_named(&panel, Some(&i.to_string()));
        }
        content.append(&stack);
        body.append(&content);
        dialog.set_child(Some(&body));
        dialog.present();
    }
}
