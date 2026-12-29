pub(super) mod actions;
mod chart;
mod disclosure;
pub(super) mod light;
pub(super) mod sensor;
pub(super) mod system;

use gtk::accessible::{Property, Relation, State};

use super::*;
use chart::*;
pub(super) use disclosure::topics;

#[derive(Clone, Copy)]
pub(super) enum Guide {
    Setting,
    Title(&'static str),
    Bindings,
    ClickTest,
}

#[derive(Clone, Copy)]
pub(super) struct Tip {
    description: &'static str,
    draw: fn(&Chart<'_>),
    pub guide: Guide,
}

impl Tip {
    const fn new(description: &'static str, draw: fn(&Chart<'_>)) -> Self {
        Self {
            description,
            draw,
            guide: Guide::Setting,
        }
    }

    pub fn with_guide(self, guide: Guide) -> Self {
        Self { guide, ..self }
    }

    pub fn description(self) -> &'static str {
        tr(self.description)
    }

    pub fn option(self, name: &str, detail: &str, control: &impl IsA<gtk::Widget>) -> Box {
        self.row(name, detail, control.as_ref(), None)
    }

    pub fn leading_option(
        self,
        name: &str,
        detail: &str,
        control: &impl IsA<gtk::Widget>,
        icon: &impl IsA<gtk::Widget>,
    ) -> Box {
        self.row(name, detail, control.as_ref(), Some(icon.as_ref()))
    }

    fn row(
        self,
        name: &str,
        detail: &str,
        control: &gtk::Widget,
        icon: Option<&gtk::Widget>,
    ) -> Box {
        let block = column(0);
        let line = row(18);
        line.add_css_class("option");
        if let Some(icon) = icon {
            line.append(icon);
        }
        let (button, reveal) = self.disclosure(name, detail, "option-name");
        button.set_hexpand(true);
        if control.is::<Button>() {
            control.update_property(&[Property::Description(name)]);
        } else {
            control.update_property(&[Property::Label(name)]);
        }
        control.set_valign(Align::Center);
        line.append(&button);
        line.append(control);
        reveal.add_css_class("inset-tip");
        block.append(&line);
        block.append(&reveal);
        block
    }

    pub fn section(self, name: &str) -> Box {
        let section = column(10);
        let header = column(0);
        let (button, reveal) = self.disclosure(name, "", "heading");
        button.set_halign(Align::Start);
        header.append(&button);
        header.append(&reveal);
        section.append(&header);
        section
    }

    pub fn disclosure(self, name: &str, detail: &str, style: &str) -> (Button, gtk::Revealer) {
        let reveal = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideDown)
            .build();
        let button = disclosure::button(name, self);
        button.add_css_class("disclosure");
        button.set_valign(Align::Center);
        button.set_cursor_from_name(Some("pointer"));
        button.update_property(&[Property::Label(name), Property::Description(detail)]);
        button.update_state(&[State::Expanded(Some(false))]);
        button.update_relation(&[Relation::Controls(&[reveal.upcast_ref()])]);
        let words = column(3);
        let line = row(7);
        line.set_halign(Align::Start);
        line.append(&label(name, style));
        line.append(&caret());
        words.append(&line);
        if !detail.is_empty() {
            let description = label(detail, "subtitle");
            description.set_wrap(true);
            description.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            words.append(&description);
        }
        button.set_child(Some(&words));
        button.set_tooltip_text(Some(tr("Afficher le schéma")));
        button.connect_clicked(glib::clone!(
            #[weak]
            reveal,
            move |button| {
                let open = !reveal.reveals_child();
                let motion = animations(button);
                reveal.set_transition_duration(if motion { 210 } else { 0 });
                if open {
                    button.add_css_class("open");
                    button.set_tooltip_text(Some(tr("Masquer le schéma")));
                    reveal.set_child(Some(&self.panel(motion, 128)));
                    follow_expansion(&reveal, button);
                } else {
                    button.remove_css_class("open");
                    button.set_tooltip_text(Some(tr("Afficher le schéma")));
                }
                button.update_state(&[State::Expanded(Some(open))]);
                reveal.set_reveal_child(open);
            }
        ));
        (button, reveal)
    }

    fn diagram(self, motion: bool, replay: Option<&Button>, height: i32) -> gtk::DrawingArea {
        let diagram = gtk::DrawingArea::builder()
            .content_height(height)
            .vexpand(height > 128)
            .hexpand(true)
            .accessible_role(gtk::AccessibleRole::Presentation)
            .build();
        diagram.add_css_class("diagram");
        let progress = Rc::new(Cell::new(1.));
        let frame = progress.clone();
        diagram.set_draw_func(move |_, c, w, h| {
            if w > 0 && h > 0 {
                (self.draw)(&Chart::new(c, w.into(), h.into(), frame.get()));
            }
        });
        if motion {
            animate(&diagram, progress.clone());
            if let Some(replay) = replay {
                replay.connect_clicked(glib::clone!(
                    #[weak]
                    diagram,
                    move |_| animate(&diagram, progress.clone())
                ));
            }
        }
        diagram
    }

    pub fn panel(self, motion: bool, height: i32) -> Box {
        let panel = column(if height > 128 { 15 } else { 9 });
        panel.add_css_class("explanation");
        let replay = motion.then(|| icon_button("view-refresh-symbolic", tr("Rejouer le schéma")));
        panel.append(&self.diagram(motion, replay.as_ref(), height));
        let caption = row(10);
        let text = label(self.description(), "tip-text");
        text.set_hexpand(true);
        text.set_wrap(true);
        text.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        caption.append(&text);
        if let Some(replay) = replay {
            replay.add_css_class("replay");
            replay.update_property(&[Property::Label(tr("Rejouer le schéma"))]);
            caption.append(&replay);
        }
        panel.append(&caption);
        panel
    }
}

fn caret() -> gtk::DrawingArea {
    let arrow = gtk::DrawingArea::builder()
        .content_width(14)
        .content_height(14)
        .valign(Align::Center)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    arrow.add_css_class("caret");
    arrow.set_draw_func(|widget, c, _, _| {
        c.set_source_color(&widget.color());
        c.set_line_width(1.7);
        c.set_line_cap(gtk::cairo::LineCap::Round);
        c.set_line_join(gtk::cairo::LineJoin::Round);
        c.move_to(3., 5.5);
        c.line_to(7., 9.5);
        c.line_to(11., 5.5);
        c.stroke().unwrap();
    });
    arrow
}

fn animations(widget: &impl IsA<gtk::Widget>) -> bool {
    widget.settings().is_gtk_enable_animations()
        && widget
            .root()
            .is_some_and(|root| !root.has_css_class("still"))
}

fn animate(diagram: &gtk::DrawingArea, progress: Rc<Cell<f64>>) {
    if progress.get() < 1. {
        return;
    }
    progress.set(0.);
    let start = std::cell::OnceCell::new();
    diagram.add_tick_callback(move |widget, clock| {
        let now = clock.frame_time();
        let elapsed = now - *start.get_or_init(|| now);
        let t = if animations(widget) {
            (elapsed as f64 / 1_400_000.).min(1.)
        } else {
            1.
        };
        progress.set(t * t * (3. - 2. * t));
        widget.queue_draw();
        (t < 1.).into()
    });
}

// Follow the expanding edge only when the illustration would land below the viewport.
fn follow_expansion(reveal: &gtk::Revealer, button: &Button) {
    let Some(scroll) = reveal
        .ancestor(gtk::ScrolledWindow::static_type())
        .and_downcast::<gtk::ScrolledWindow>()
    else {
        return;
    };
    let finished = Cell::new(false);
    reveal.add_tick_callback(glib::clone!(
        #[weak]
        scroll,
        #[weak]
        button,
        #[upgrade_or]
        glib::ControlFlow::Break,
        move |reveal, _| {
            if !reveal.reveals_child() {
                return glib::ControlFlow::Break;
            }
            if let (Some(bounds), Some(title)) = (
                reveal.compute_bounds(&scroll),
                button.compute_bounds(&scroll),
            ) {
                let overflow = bounds.y() + bounds.height() + 10. - scroll.height() as f32;
                let offset = overflow.min(title.y() - 8.);
                if offset > 0. {
                    let adjustment = scroll.vadjustment();
                    adjustment.set_value(adjustment.value() + f64::from(offset));
                }
            }
            (!finished.replace(reveal.is_child_revealed())).into()
        }
    ));
}
