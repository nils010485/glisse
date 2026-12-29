mod art;
mod background;
mod buttons;
mod endurance;
mod explain;
mod guide;
mod lighting;
mod maintenance;
mod pages;
mod pairing;
mod profiles;
mod shell;
mod tester;
mod tracking;
mod tuning;
mod widgets;
mod wizard;

#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{Align, Box, Button, Label, Orientation, gdk, gio, glib};

use crate::i18n::{LANGUAGES, NAMES, tr};
use crate::mouse::{Mouse, PROFILE_COUNT, Settings};
use crate::preferences::{BatteryAlert, Preferences};
use crate::tf;
use crate::tray::Tray;
use art::Illustration;
use widgets::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dpi,
    Performance,
    Buttons,
    Macros,
    Profiles,
    Power,
    Lighting,
    Updates,
    Preferences,
}

const PAGES: [(Page, &str); 9] = [
    (Page::Dpi, "Sensibilité"),
    (Page::Performance, "Performances"),
    (Page::Buttons, "Boutons"),
    (Page::Macros, "Macros"),
    (Page::Profiles, "Profils"),
    (Page::Power, "Batterie"),
    (Page::Lighting, "Éclairage"),
    (Page::Updates, "Mises à jour"),
    (Page::Preferences, "Préférences"),
];

struct Draft {
    original: Mouse,
    settings: Settings,
    linked: bool,
}

struct Studio {
    window: glib::WeakRef<gtk::ApplicationWindow>,
    draft: RefCell<Option<Draft>>,
    page: Cell<Page>,
    busy: Cell<bool>,
    maintenance_busy: Cell<bool>,
    updates: maintenance::Updates,
    checking: Cell<bool>,
    outdated: Cell<bool>,
    illustration: Illustration,
    shell: gtk::MenuButton,
    product: Label,
    connection: Label,
    battery: Label,
    charge_icon: gtk::Image,
    power: RefCell<Option<background::PowerMeter>>,
    profile: gtk::MenuButton,
    body: gtk::Stack,
    nav: Box,
    nav_labels: Vec<Label>,
    title: Label,
    toolbar: gtk::Revealer,
    status: Label,
    guide: Button,
    refresh: Button,
    spinner: gtk::Spinner,
    cancel: Button,
    apply: Button,
    toast: Rc<Popup>,
    prefs: Cell<Preferences>,
    tray: RefCell<Option<Tray>>,
    tray_epoch: Cell<u64>,
    alert: RefCell<BatteryAlert>,
    connection_error: RefCell<String>,
    macro_slot: Cell<usize>,
}

pub fn run(background: bool) {
    #[cfg(windows)]
    crate::windows::configure_fonts();
    let app = gtk::Application::builder()
        .application_id("io.github.glisseapp.Glisse")
        .build();
    #[cfg(windows)]
    {
        app.set_flags(gio::ApplicationFlags::NON_UNIQUE);
        if !crate::windows::primary_instance(&app, background) {
            return;
        }
    }
    app.connect_activate(move |app| {
        if let Some(window) = app
            .windows()
            .into_iter()
            .find(|win| win.is::<gtk::ApplicationWindow>())
        {
            window.present();
            return;
        }
        install_style();
        match Preferences::load() {
            Ok(prefs) if !prefs.onboarded => wizard::present(app, prefs),
            Ok(prefs) => {
                launch(app, prefs, background);
            }
            Err(e) => {
                let ui = launch(app, Preferences::default(), false);
                ui.error(&tf!("Préférences illisibles : {e}", e = e));
            }
        };
    });
    app.run_with_args(&["glisse"]);
}

fn launch(app: &gtk::Application, prefs: Preferences, background: bool) -> Rc<Studio> {
    let (window, ui) = build(app, prefs);
    if !background || !prefs.tray {
        window.present();
    }
    ui.start_background();
    ui.sync();
    ui
}

fn install_style() {
    let css = gtk::CssProvider::new();
    css.load_from_string(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn build(app: &gtk::Application, prefs: Preferences) -> (gtk::ApplicationWindow, Rc<Studio>) {
    prefs.language.activate();
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Glisse")
        .default_width(1100)
        .default_height(760)
        .build();
    window.set_titlebar(Some(&row(0)));
    window.add_css_class("studio");
    window.connect_default_height_notify(|window| {
        if window.default_height() < 760 {
            window.add_css_class("compact");
        } else {
            window.remove_css_class("compact");
        }
    });
    let ui = Rc::new(Studio {
        window: window.downgrade(),
        draft: RefCell::new(None),
        page: Cell::new(Page::Dpi),
        busy: Cell::new(false),
        maintenance_busy: Cell::new(false),
        updates: maintenance::Updates::default(),
        checking: Cell::new(false),
        outdated: Cell::new(false),
        illustration: Illustration::new(),
        shell: shell::picker(),
        product: label("ATK", "product"),
        connection: label(tr("Recherche…"), "connection"),
        battery: label("", "charge"),
        charge_icon: gtk::Image::new(),
        power: RefCell::new(None),
        profile: gtk::MenuButton::builder()
            .visible(false)
            .valign(Align::Center)
            .build(),
        nav: column(3),
        nav_labels: PAGES
            .iter()
            .map(|(_, name)| label(tr(name), "tab-name"))
            .collect(),
        body: gtk::Stack::builder()
            .hhomogeneous(false)
            .vhomogeneous(false)
            .vexpand(true)
            .build(),
        title: label(tr(PAGES[0].1), "title"),
        toolbar: gtk::Revealer::new(),
        status: label("", "detail"),
        guide: button(""),
        refresh: icon_button("view-refresh-symbolic", tr("Actualiser les réglages")),
        spinner: gtk::Spinner::new(),
        cancel: button(tr("Annuler")),
        apply: button(tr("Appliquer")),
        toast: Popup::new(Align::Center, Align::End),
        prefs: Cell::new(prefs),
        tray: RefCell::new(None),
        tray_epoch: Cell::new(0),
        alert: RefCell::new(BatteryAlert::default()),
        connection_error: RefCell::new(String::new()),
        macro_slot: Cell::new(0),
    });
    let root = row(0);
    window.set_child(Some(&root));
    root.append(&ui.sidebar());
    let panel = column(0);
    panel.set_hexpand(true);
    panel.add_css_class("panel");
    root.append(&panel);
    panel.append(&ui.header());
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&ui.body));
    ui.toast.widget.set_can_target(false);
    ui.toast.widget.set_margin_bottom(20);
    overlay.add_overlay(&ui.toast.widget);
    panel.append(&overlay);
    ui.body.connect_transition_running_notify(|stack| {
        if !stack.is_transition_running() {
            remove_hidden(stack);
        }
    });
    ui.toolbar.set_child(Some(&ui.footer()));
    panel.append(&ui.toolbar);
    ui.appearance();
    window.connect_close_request(glib::clone!(
        #[strong]
        ui,
        move |window| {
            if ui.maintenance_busy.get() || ui.updates.installing() {
                ui.toast(tr("Attendez la fin de l’opération."));
            } else if ui.tray.borrow().is_some() && ui.prefs.get().hide_on_close {
                window.set_visible(false);
            } else {
                ui.quit();
            }
            glib::Propagation::Stop
        }
    ));
    (window, ui)
}

fn brand() -> Box {
    let brand = row(10);
    brand.add_css_class("brand");
    brand.append(&art::artwork(include_bytes!("../../assets/mark.svg"), 34));
    brand.append(&label("Glisse", "wordmark"));
    brand
}

fn remove_hidden(stack: &gtk::Stack) {
    let current = stack.visible_child();
    let mut child = stack.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if current.as_ref() != Some(&widget) {
            stack.remove(&widget);
        }
    }
}

impl Studio {
    fn window(&self) -> gtk::ApplicationWindow {
        self.window.upgrade().expect("Glisse")
    }

    fn sidebar(self: &Rc<Self>) -> Box {
        let side = column(0);
        side.add_css_class("sidebar");
        side.set_width_request(288);
        side.set_hexpand(false);
        side.append(&handle(&brand()));
        let preview = gtk::Overlay::new();
        preview.set_child(Some(&self.illustration.area));
        preview.add_overlay(&self.shell);
        side.append(&preview);
        self.product.set_halign(Align::Center);
        self.product.set_justify(gtk::Justification::Center);
        self.product.set_wrap(true);
        self.product.set_max_width_chars(20);
        side.append(&self.product);
        let details = row(6);
        details.set_halign(Align::Center);
        details.add_css_class("details");
        details.append(&self.connection);
        self.charge_icon.set_pixel_size(18);
        self.charge_icon.add_css_class("charge");
        self.charge_icon.set_margin_start(6);
        details.append(&self.charge_icon);
        details.append(&self.battery);
        side.append(&details);
        let rule = separator();
        rule.add_css_class("rail-divider");
        side.append(&rule);
        self.nav.add_css_class("nav");
        let mut group = None;
        for ((page, name), caption) in PAGES.into_iter().zip(&self.nav_labels) {
            let tab = gtk::ToggleButton::new();
            let content = row(12);
            content.append(&art::icon(page));
            caption.set_mnemonic_widget(Some(&tab));
            caption.set_hexpand(true);
            content.append(caption);
            if page == Page::Updates {
                self.updates.mark(&content);
            }
            if page == Page::Lighting {
                tab.set_visible(false);
            }
            tab.set_child(Some(&content));
            tab.add_css_class("tab");
            if let Some(ref first) = group {
                tab.set_group(Some(first));
            } else {
                tab.set_active(true);
                group = Some(tab.clone());
            }
            tab.connect_toggled(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |b| {
                    if b.is_active() {
                        ui.title.set_label(tr(name));
                        ui.page.set(page);
                        ui.illustration.turn(page, ui.motion());
                        ui.show_page(true);
                    }
                }
            ));
            if page == Page::Updates {
                let space = column(0);
                space.set_vexpand(true);
                space.set_height_request(12);
                self.nav.append(&space);
            }
            self.nav.append(&tab);
        }
        let navigation = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(190)
            .vexpand(true)
            .child(&self.nav)
            .build();
        side.append(&navigation);
        side
    }

    fn header(self: &Rc<Self>) -> gtk::WindowHandle {
        let header = row(8);
        header.add_css_class("header");
        self.title.set_hexpand(true);
        header.append(&self.title);
        self.profile_menu();
        header.append(&self.profile);
        self.guide.add_css_class("guide");
        self.guide_label();
        self.guide.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.open_guide()
        ));
        header.append(&self.guide);
        self.refresh.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.sync()
        ));
        header.append(&self.refresh);
        self.spinner.set_visible(false);
        self.spinner.set_size_request(34, 20);
        header.append(&self.spinner);
        let controls = gtk::WindowControls::new(gtk::PackType::End);
        controls.set_valign(Align::Center);
        controls.set_decoration_layout(Some(":minimize,maximize,close"));
        header.append(&controls);
        handle(&header)
    }

    fn profile_menu(self: &Rc<Self>) {
        let menu = column(3);
        menu.add_css_class("popup");
        let popover = gtk::Popover::new();
        for i in 0..PROFILE_COUNT {
            let pick = button(&tf!("Profil {}", i + 1));
            pick.add_css_class("flat");
            pick.connect_clicked(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| {
                    ui.profile.popdown();
                    ui.switch_profile(i);
                }
            ));
            menu.append(&pick);
        }
        popover.set_child(Some(&menu));
        self.profile.set_popover(Some(&popover));
        self.profile
            .set_tooltip_text(Some(tr("Changer de profil dans la mémoire de la souris")));
    }

    fn relabel(self: &Rc<Self>) {
        for ((page, name), caption) in PAGES.into_iter().zip(&self.nav_labels) {
            caption.set_label(tr(name));
            if page == self.page.get() {
                self.title.set_label(tr(name));
            }
        }
        self.profile_menu();
        self.update_shell();
        self.guide_label();
        self.cancel.set_label(tr("Annuler"));
        self.apply.set_label(tr("Appliquer"));
        if !self.outdated.get() {
            self.present_status(self.draft.borrow().as_ref().map(|d| &d.original));
        }
        self.controls();
        self.render();
    }

    fn footer(self: &Rc<Self>) -> Box {
        let bar = row(10);
        bar.add_css_class("footer");
        self.status.set_hexpand(true);
        self.status.set_ellipsize(gtk::pango::EllipsizeMode::End);
        self.apply.add_css_class("primary");
        self.apply.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.save()
        ));
        self.cancel.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| {
                if let Some(d) = ui.draft.borrow_mut().as_mut() {
                    d.settings = d.original.settings.clone();
                    d.linked = axes_match(&d.settings);
                }
                if ui.outdated.get() {
                    ui.sync();
                } else {
                    ui.render();
                    ui.controls();
                }
            }
        ));
        bar.append(&self.status);
        bar.append(&self.cancel);
        bar.append(&self.apply);
        bar
    }

    fn dirty(&self) -> bool {
        self.draft
            .borrow()
            .as_ref()
            .is_some_and(|d| d.settings != d.original.settings)
    }

    fn controls(&self) {
        let dirty = self.dirty();
        let busy = self.busy.get() || self.maintenance_busy.get();
        self.refresh.set_visible(!busy);
        self.refresh.set_sensitive(!dirty && !self.checking.get());
        self.refresh.set_tooltip_text(Some(if dirty {
            tr("Appliquez ou annulez les modifications avant d’actualiser")
        } else {
            tr("Actualiser les réglages")
        }));
        self.spinner.set_visible(busy);
        self.spinner.set_spinning(busy);
        self.profile.set_sensitive(
            !busy
                && !dirty
                && !self.checking.get()
                && self
                    .draft
                    .borrow()
                    .as_ref()
                    .is_some_and(|d| d.original.can_cycle_profile()),
        );
        self.body.set_sensitive(!busy);
        self.nav.set_sensitive(!busy);
        self.guide.set_sensitive(!busy);
        self.shell
            .set_visible(!self.outdated.get() && self.shell.popover().is_some());
        self.shell.set_sensitive(!busy);
        self.cancel.set_sensitive(!busy && dirty);
        self.apply
            .set_sensitive(!busy && dirty && !self.checking.get() && !self.outdated.get());
        self.toolbar.set_reveal_child(dirty);
        self.status.set_label(if busy {
            tr("Écriture et vérification…")
        } else if self.outdated.get() {
            tr("Connexion ou profil modifié. Annulez pour relire la souris.")
        } else {
            tr("Modifications en attente")
        });
    }

    fn edit(&self, change: impl FnOnce(&mut Settings)) {
        if let Some(d) = self.draft.borrow_mut().as_mut() {
            change(&mut d.settings);
        }
        self.controls();
    }

    fn load_preset(self: &Rc<Self>, preset: Settings) {
        if let Some(d) = self.draft.borrow_mut().as_mut() {
            match d.original.prepare_preset(preset) {
                Ok(settings) => {
                    d.linked = axes_match(&settings);
                    d.settings = settings;
                }
                Err(e) => {
                    self.error(&tf!(
                        "Configuration incompatible : {e:#}",
                        e = format!("{e:#}")
                    ));
                    return;
                }
            }
        } else {
            return;
        }
        self.controls();
        self.render();
        self.toast(if self.dirty() {
            tr("Configuration chargée, à appliquer")
        } else {
            tr("Cette configuration est déjà active")
        });
    }

    fn sync(self: &Rc<Self>) {
        if self.busy.get() || self.maintenance_busy.get() || self.checking.get() || self.dirty() {
            return;
        }
        self.busy.set(true);
        self.controls();
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            async move {
                let (result, extra) = gio::spawn_blocking(|| {
                    let result = Mouse::load();
                    let extra = crate::firmware::Target::standalone_receiver(result.as_ref().ok());
                    (result, extra)
                })
                .await
                .unwrap();
                ui.updates.extra_receiver.replace(extra);
                ui.busy.set(false);
                ui.finish(result);
            }
        ));
    }

    fn switch_profile(self: &Rc<Self>, index: u8) {
        if self.busy.get() || self.maintenance_busy.get() || self.checking.get() || self.dirty() {
            return;
        }
        let Some(mouse) = self.draft.borrow().as_ref().map(|d| d.original.clone()) else {
            return;
        };
        if index == mouse.profile {
            return;
        }
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            async move {
                if !ui
                    .confirm(
                        tr("Changer de profil embarqué ?"),
                        &tf!(
                            "La souris utilisera immédiatement les réglages du profil {}.",
                            index + 1
                        ),
                        tr("Changer"),
                    )
                    .await
                {
                    return;
                }
                if ui.dirty() || ui.checking.get() || ui.busy.replace(true) {
                    return;
                }
                ui.controls();
                let result = gio::spawn_blocking(move || mouse.select_profile(index))
                    .await
                    .unwrap();
                ui.busy.set(false);
                ui.finish(result);
            }
        ));
    }

    fn save(self: &Rc<Self>) {
        if !self.dirty()
            || self.maintenance_busy.get()
            || self.outdated.get()
            || self.checking.get()
            || self.busy.replace(true)
        {
            return;
        }
        let (original, desired) = {
            let draft = self.draft.borrow();
            let draft = draft.as_ref().unwrap();
            (draft.original.clone(), draft.settings.clone())
        };
        self.controls();
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            async move {
                if desired.debounce < 4
                    && original.settings.debounce != desired.debounce
                    && !ui
                        .confirm(
                            tr("Réduire l’anti-rebond ?"),
                            tr("Sous 4 ms, un seul clic peut être détecté deux fois."),
                            tr("Appliquer"),
                        )
                        .await
                {
                    ui.busy.set(false);
                    ui.controls();
                    return;
                }
                let result = gio::spawn_blocking(move || original.apply(&desired))
                    .await
                    .unwrap();
                ui.busy.set(false);
                match result {
                    Ok(mouse) => {
                        ui.finish(Ok(mouse));
                        ui.toast(tr("Réglages vérifiés sur la souris"));
                    }
                    Err(error) => {
                        ui.controls();
                        ui.error(&tf!("{error:#}\n\nDes réglages peuvent avoir changé. Annulez puis actualisez pour relire la souris.", error = format!("{error:#}")));
                    }
                }
            }
        ));
    }

    fn finish(self: &Rc<Self>, result: anyhow::Result<Mouse>) {
        self.outdated.set(false);
        match result {
            Ok(m) => {
                self.present_status(Some(&m));
                self.connection_error.borrow_mut().clear();
                self.draft.replace(Some(Draft {
                    settings: m.settings.clone(),
                    linked: axes_match(&m.settings),
                    original: m,
                }));
            }
            Err(e) => {
                self.draft.replace(None);
                self.present_status(None);
                self.connection_error.replace(format!("{e:#}"));
            }
        }
        self.update_shell();
        let available = self
            .draft
            .borrow()
            .as_ref()
            .is_some_and(|d| d.settings.lighting.available());
        self.tab(Page::Lighting).set_visible(available);
        let holtek = self
            .draft
            .borrow()
            .as_ref()
            .is_some_and(|d| d.original.device.holtek());
        self.tab(Page::Macros).set_visible(!holtek);
        self.tab(Page::Profiles).set_visible(!holtek);
        if (!available && self.page.get() == Page::Lighting)
            || (holtek && matches!(self.page.get(), Page::Macros | Page::Profiles))
        {
            self.tab(Page::Dpi).set_active(true);
        } else {
            self.render();
        }
        self.controls();
    }

    fn tab(&self, page: Page) -> gtk::ToggleButton {
        let i = PAGES.iter().position(|(id, _)| *id == page).unwrap();
        self.nav_labels[i]
            .mnemonic_widget()
            .unwrap()
            .downcast()
            .unwrap()
    }

    fn render(self: &Rc<Self>) {
        self.show_page(false);
    }

    fn show_page(self: &Rc<Self>, entering: bool) {
        self.illustration.point_to(None);
        self.power.take();
        let page = self.page.get();
        let content = {
            let draft = self.draft.borrow();
            match (page, draft.as_ref()) {
                (Page::Preferences, _) => self.preferences_page(),
                (Page::Power, draft) => self.power_page(draft),
                (Page::Updates, draft) => self.updates_page(draft),
                (Page::Lighting, Some(d)) => self.lighting_page(d),
                (_, None) => self.offline(),
                (Page::Dpi, Some(d)) => self.dpi_page(d),
                (Page::Performance, Some(d)) => self.performance_page(&d.settings),
                (Page::Buttons, Some(d)) => self.buttons_page(&d.settings),
                (Page::Macros, Some(d)) => self.macros_page(&d.settings),
                (Page::Profiles, Some(d)) => self.profiles_page(d),
            }
        };
        content.add_css_class("body");
        if entering && self.motion() {
            content.add_css_class("enter");
        }
        content.set_valign(Align::Start);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(300)
            .vexpand(true)
            .child(&content)
            .build();
        let viewport = scroll.hadjustment();
        viewport.connect_page_size_notify(glib::clone!(
            #[weak]
            content,
            move |a| {
                let inset = ((a.page_size() as i32 - 930) / 2).max(0);
                if content.margin_start() != inset {
                    content.set_margin_start(inset);
                    content.set_margin_end(inset);
                }
            }
        ));
        self.body.add_child(&scroll);
        self.body.set_visible_child(&scroll);
        if !self.body.is_transition_running() {
            remove_hidden(&self.body);
        }
    }

    fn offline(self: &Rc<Self>) -> Box {
        let content = column(12);
        content.set_margin_top(54);
        if self.updates.extra_receiver.borrow().is_some() {
            content.append(&art::artwork(
                include_bytes!("../../assets/receiver.svg"),
                104,
            ));
        }
        content.set_halign(Align::Center);
        let title = label(tr("Souris indisponible"), "heading");
        title.set_halign(Align::Center);
        content.append(&title);
        let detail = label(&self.connection_error.borrow(), "subtitle");
        detail.set_selectable(true);
        detail.set_wrap(true);
        detail.set_max_width_chars(52);
        detail.set_justify(gtk::Justification::Center);
        content.append(&detail);
        let retry = button(tr("Réessayer"));
        retry.add_css_class("primary");
        retry.set_halign(Align::Center);
        retry.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.sync()
        ));
        content.append(&retry);
        if self.updates.extra_receiver.borrow().is_some() {
            let tools = button(tr("Récepteur 2,4 GHz"));
            tools.add_css_class("flat");
            tools.set_halign(Align::Center);
            tools.connect_clicked(glib::clone!(
                #[weak(rename_to=ui)]
                self,
                move |_| ui.tab(Page::Updates).set_active(true)
            ));
            content.append(&tools);
        }
        content
    }

    fn toast(&self, message: &str) {
        self.toast
            .show(&label(message, "toast"), Duration::from_secs(3));
    }

    fn error(&self, message: &str) {
        gtk::AlertDialog::builder()
            .message("Glisse")
            .detail(message)
            .build()
            .show(Some(&self.window()));
    }

    async fn confirm(&self, title: &str, detail: &str, action: &str) -> bool {
        let dialog = gtk::AlertDialog::builder()
            .message(title)
            .detail(detail)
            .cancel_button(0)
            .default_button(0)
            .build();
        dialog.set_buttons(&[tr("Annuler"), action]);
        dialog.choose_future(Some(&self.window())).await == Ok(1)
    }

    fn quit(self: &Rc<Self>) {
        if self.busy.get() || self.maintenance_busy.get() || self.updates.installing() {
            self.window().present();
            return;
        }
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            async move {
                if ui.dirty() {
                    ui.window().present();
                    if !ui
                        .confirm(
                            tr("Quitter sans appliquer ?"),
                            tr("Les modifications en attente seront perdues."),
                            tr("Quitter"),
                        )
                        .await
                    {
                        return;
                    }
                }
                ui.tray.take();
                ui.window().destroy();
            }
        ));
    }
}

fn axes_match(s: &Settings) -> bool {
    let dpi = s.stages[s.active];
    !s.model.xy() || dpi.x == dpi.y
}
