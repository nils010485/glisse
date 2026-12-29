use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::mouse::models::Model;
use crate::preferences::directory;

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Color {
    #[default]
    Black,
    White,
    Rose,
}

impl Color {
    const ALL: [Self; 3] = [Self::Black, Self::White, Self::Rose];

    pub fn name(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::White => "white",
            Self::Rose => "rose",
        }
    }

    fn label(self) -> &'static str {
        tr(match self {
            Self::Black => "Noir",
            Self::White => "Blanc",
            Self::Rose => "Rose",
        })
    }

    fn option(self) -> gtk::ToggleButton {
        let pick = gtk::ToggleButton::new();
        pick.add_css_class("shell-option");
        pick.set_cursor_from_name(Some("pointer"));
        pick.update_property(&[gtk::accessible::Property::Label(self.label())]);
        let content = column(5);
        let swatch = gtk::Image::from_icon_name("object-select-symbolic");
        swatch.add_css_class("shell-dot");
        swatch.add_css_class(self.name());
        swatch.set_halign(Align::Center);
        content.append(&swatch);
        content.append(&Label::new(Some(self.label())));
        pick.set_child(Some(&content));
        pick
    }

    fn path(model: Model) -> PathBuf {
        let [cid, mid] = model.id;
        directory().join("shells").join(format!("{cid}-{mid}.json"))
    }

    fn load(model: Model) -> anyhow::Result<Self> {
        let bytes = match fs::read(Self::path(model)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            other => other?,
        };
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn save(self, model: Model) -> anyhow::Result<()> {
        let file = Self::path(model);
        fs::create_dir_all(file.parent().unwrap())?;
        glib::file_set_contents(file, &serde_json::to_vec(&self)?)?;
        Ok(())
    }
}

pub(super) fn picker() -> gtk::MenuButton {
    let preview = row(0);
    preview.set_valign(Align::Center);
    for color in Color::ALL {
        let dot = row(0);
        dot.add_css_class("shell-dot");
        dot.add_css_class(color.name());
        preview.append(&dot);
    }
    let picker = gtk::MenuButton::builder()
        .child(&preview)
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
        let model = self.draft.borrow().as_ref().map(|d| d.settings.model);
        let Some(model) = model else {
            self.illustration.set_shell(None, Color::Black);
            self.shell.set_popover(None::<&gtk::Popover>);
            return;
        };
        let current = Color::load(model).unwrap_or_else(|e| {
            self.toast(&tf!("Couleur de coque illisible : {e}", e = e));
            Color::default()
        });
        self.illustration.set_shell(Some(model), current);
        self.shell_label();
        let menu = column(10);
        menu.add_css_class("shell-menu");
        menu.append(&label(tr("Couleur de la coque"), "heading"));
        let choices = row(6);
        choices.set_homogeneous(true);
        let mut group = None;
        for color in Color::ALL {
            let pick = color.option();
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
            choices.append(&pick);
        }
        menu.append(&choices);
        let note = label(
            tr(
                "Illustration uniquement. Glisse mémorise ce choix pour ce modèle sans modifier l’éclairage RVB.",
            ),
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
        self.shell.set_tooltip_text(Some(&title));
        self.shell
            .update_property(&[gtk::accessible::Property::Label(&title)]);
    }
}
