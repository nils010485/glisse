mod colors;

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::mouse::models::Model;
use crate::preferences::directory;

use super::*;
pub(super) use colors::Color;

impl Color {
    fn dot(self, size: i32) -> gtk::DrawingArea {
        let dot = gtk::DrawingArea::builder()
            .content_width(size)
            .content_height(size)
            .halign(Align::Center)
            .valign(Align::Center)
            .build();
        dot.add_css_class("shell-dot");
        let gradient = gtk::cairo::LinearGradient::new(0., 0., size.into(), size.into());
        let [light, base, shade, _] = self.tones();
        for (offset, hex) in [(0., light), (0.55, base), (1., shade)] {
            let c = gdk::RGBA::parse(format!("#{hex}")).unwrap();
            gradient.add_color_stop_rgb(offset, c.red().into(), c.green().into(), c.blue().into());
        }
        dot.set_draw_func(move |_, cr, w, h| {
            let r = f64::from(w.min(h)) / 2.;
            cr.arc(r, r, r - 0.5, 0., std::f64::consts::TAU);
            cr.set_source(&gradient).unwrap();
            cr.fill_preserve().unwrap();
            cr.set_source_rgba(0.2, 0.26, 0.38, 0.35);
            cr.set_line_width(1.);
            cr.stroke().unwrap();
        });
        dot
    }

    fn option(self, wide: bool) -> gtk::ToggleButton {
        let pick = gtk::ToggleButton::new();
        pick.add_css_class("shell-option");
        pick.set_cursor_from_name(Some("pointer"));
        pick.update_property(&[gtk::accessible::Property::Label(self.label())]);
        let content = if wide { row(8) } else { column(5) };
        let swatch = gtk::Overlay::new();
        swatch.set_halign(Align::Center);
        swatch.set_valign(Align::Center);
        swatch.set_child(Some(&self.dot(30)));
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.add_css_class("shell-check");
        swatch.add_overlay(&check);
        content.append(&swatch);
        content.append(&Label::new(Some(self.label())));
        pick.set_child(Some(&content));
        pick
    }

    fn path(model: Model) -> PathBuf {
        let [cid, mid] = model.id;
        directory().join("shells").join(format!("{cid}-{mid}.json"))
    }

    fn load(model: Model) -> anyhow::Result<Option<Self>> {
        let bytes = match fs::read(Self::path(model)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        Ok(Some(serde_json::from_slice(&bytes)?))
    }

    fn save(self, model: Model) -> anyhow::Result<()> {
        let file = Self::path(model);
        fs::create_dir_all(file.parent().unwrap())?;
        glib::file_set_contents(file, &serde_json::to_vec(&self)?)?;
        Ok(())
    }
}

pub(super) fn picker() -> gtk::MenuButton {
    let picker = gtk::MenuButton::builder()
        .always_show_arrow(true)
        .halign(Align::End)
        .valign(Align::End)
        .visible(false)
        .build();
    picker.add_css_class("shell-picker");
    picker.set_cursor_from_name(Some("pointer"));
    picker
}

impl Studio {
    pub(super) fn update_shell(self: &Rc<Self>) {
        self.shell.popdown();
        self.shell.set_popover(None::<&gtk::Popover>);
        let model = self.draft.borrow().as_ref().map(|d| d.settings.model);
        let Some(model) = model else {
            self.illustration.set_shell(None, Color::Black);
            return;
        };
        let colors = Color::for_model(model);
        let current = Color::load(model)
            .unwrap_or_else(|e| {
                self.toast(&tf!("Couleur de coque illisible : {e}", e = e));
                None
            })
            .filter(|color| colors.contains(color))
            .unwrap_or(colors[0]);
        self.illustration.set_shell(Some(model), current);
        if colors.len() == 1 {
            return;
        }
        self.shell_label();
        let preview = row(0);
        preview.set_valign(Align::Center);
        let menu = column(10);
        menu.add_css_class("shell-menu");
        menu.append(&label(tr("Couleur de la coque"), "heading"));
        let choices = gtk::Grid::builder()
            .column_spacing(6)
            .row_spacing(4)
            .column_homogeneous(true)
            .build();
        let wide = colors.len() > 3 || colors.iter().any(|c| c.label().chars().count() > 10);
        let columns = if wide { 2 } else { colors.len() as i32 };
        let mut group = None;
        for (i, &color) in colors.iter().enumerate() {
            preview.append(&color.dot(16));
            let pick = color.option(wide);
            if let Some(first) = &group {
                pick.set_group(Some(first));
            } else {
                group = Some(pick.clone());
            }
            pick.set_active(color == current);
            pick.connect_clicked(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| ui.choose_shell(model, color)
            ));
            choices.attach(&pick, i as i32 % columns, i as i32 / columns, 1, 1);
        }
        self.shell.set_child(Some(&preview));
        menu.append(&choices);
        let note = label(
            tr("Illustration uniquement. L’éclairage reste inchangé."),
            "subtitle",
        );
        note.set_wrap(true);
        note.set_max_width_chars(34);
        menu.append(&note);
        let popover = gtk::Popover::builder()
            .has_arrow(false)
            .child(&menu)
            .build();
        self.shell.set_popover(Some(&popover));
    }

    fn choose_shell(self: &Rc<Self>, model: Model, color: Color) {
        self.shell.popdown();
        if let Err(e) = color.save(model) {
            self.update_shell();
            self.error(&tf!("Échec de l’enregistrement : {e}", e = e));
            return;
        }
        self.illustration.set_shell(Some(model), color);
        self.shell_label();
    }

    fn shell_label(&self) {
        let title = tf!(
            "Couleur de la coque : {}",
            self.illustration.color().label()
        );
        self.shell
            .update_property(&[gtk::accessible::Property::Label(&title)]);
    }
}
