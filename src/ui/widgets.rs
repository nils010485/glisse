use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{Align, Box, Button, Label, Orientation, glib};

pub(super) struct Popup {
    pub widget: gtk::Revealer,
    timer: RefCell<Option<glib::SourceId>>,
}

impl Popup {
    pub fn new(horizontal: Align, vertical: Align) -> Rc<Self> {
        Rc::new(Self {
            widget: gtk::Revealer::builder()
                .halign(horizontal)
                .valign(vertical)
                .build(),
            timer: RefCell::new(None),
        })
    }

    pub fn show(self: &Rc<Self>, content: &impl IsA<gtk::Widget>, duration: Duration) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        self.widget.set_child(Some(content));
        self.widget.set_reveal_child(true);
        self.timer.replace(Some(glib::timeout_add_local_once(
            duration,
            glib::clone!(
                #[weak(rename_to = popup)]
                self,
                move || {
                    popup.timer.take();
                    popup.widget.set_reveal_child(false);
                }
            ),
        )));
    }
}

pub(super) fn row(gap: i32) -> Box {
    Box::new(Orientation::Horizontal, gap)
}
pub(super) fn column(gap: i32) -> Box {
    Box::new(Orientation::Vertical, gap)
}

pub(super) fn label(text: &str, class: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class(class);
    if class == "option-name" {
        label.set_wrap(true);
        label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    }
    label.set_xalign(0.);
    label
}

pub(super) fn button(title: &str) -> Button {
    let b = Button::with_label(title);
    b.set_valign(Align::Center);
    b
}

pub(super) fn handle(container: &Box) -> gtk::WindowHandle {
    let handle = gtk::WindowHandle::new();
    handle.set_child(Some(container));
    handle
}

pub(super) fn icon_button(icon: &str, tooltip: &str) -> Button {
    let b = Button::from_icon_name(icon);
    b.set_tooltip_text(Some(tooltip));
    b.add_css_class("icon");
    b.set_valign(Align::Center);
    b
}

pub(super) fn separator() -> gtk::Separator {
    gtk::Separator::new(Orientation::Horizontal)
}

pub(super) fn section(title: &str) -> Box {
    let section = column(10);
    section.append(&label(title, "heading"));
    section
}

pub(super) fn group() -> Box {
    let group = column(0);
    group.add_css_class("group");
    group
}

pub(super) fn option(name: &str, description: &str, control: &impl IsA<gtk::Widget>) -> Box {
    let line = row(18);
    line.add_css_class("option");
    let words = column(3);
    words.set_hexpand(true);
    words.set_valign(Align::Center);
    let title = label(name, "option-name");
    title.set_mnemonic_widget(Some(control));
    words.append(&title);
    if !description.is_empty() {
        let explanation = label(description, "subtitle");
        explanation.set_wrap(true);
        words.append(&explanation);
    }
    line.append(&words);
    control.set_valign(Align::Center);
    line.append(control);
    line
}

pub(super) fn switch(active: bool, update: impl Fn(bool) + 'static) -> gtk::Switch {
    let toggle = gtk::Switch::builder()
        .active(active)
        .valign(Align::Center)
        .build();
    toggle.connect_active_notify(move |s| update(s.is_active()));
    toggle
}

pub(super) fn choices(
    items: &[&str],
    selected: usize,
    update: impl Fn(usize) + 'static,
) -> gtk::DropDown {
    let menu = gtk::DropDown::from_strings(items);
    menu.set_selected(selected as u32);
    menu.set_valign(Align::Center);
    menu.connect_selected_notify(move |m| {
        if m.selected() != gtk::INVALID_LIST_POSITION {
            update(m.selected() as usize);
        }
    });
    menu
}

pub(super) fn segments(items: &[&str], selected: usize, update: impl Fn(usize) + 'static) -> Box {
    illustrated_segments(items, selected, |_| None, update)
}

pub(super) fn illustrated_segments(
    items: &[&str],
    selected: usize,
    illustration: impl Fn(usize) -> Option<gtk::Widget>,
    update: impl Fn(usize) + 'static,
) -> Box {
    let container = row(2);
    container.add_css_class("segments");
    container.set_homogeneous(true);
    let mut group = None;
    let update = Rc::new(update);
    for (i, title) in items.iter().enumerate() {
        let b = gtk::ToggleButton::with_label(title);
        if let Some(icon) = illustration(i) {
            let inner = row(9);
            inner.set_halign(Align::Center);
            inner.append(&icon);
            let text = Label::new(Some(title));
            text.set_mnemonic_widget(Some(&b));
            inner.append(&text);
            b.set_child(Some(&inner));
        }
        if let Some(first) = &group {
            b.set_group(Some(first));
        } else {
            group = Some(b.clone());
        }
        b.set_active(i == selected);
        let update = update.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                update(i);
            }
        });
        container.append(&b);
    }
    container
}

pub(super) fn padded(gap: i32) -> Box {
    let body = column(gap);
    body.add_css_class("padded");
    body
}
