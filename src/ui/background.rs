use super::explain::system;
use super::*;
use crate::preferences::{self, Theme};
use crate::tray::{Event, Status};

pub(super) struct PowerMeter {
    title: Label,
    level: Label,
    bar: gtk::ProgressBar,
}

impl PowerMeter {
    fn new() -> Self {
        Self {
            title: label("", "option-name"),
            level: label("", "charge-value"),
            bar: gtk::ProgressBar::new(),
        }
    }

    fn widget(&self) -> Box {
        let card = group();
        let body = padded(12);
        let head = row(8);
        self.title.set_hexpand(true);
        let glyph = art::icon(Page::Power);
        glyph.add_css_class("charge-symbol");
        head.append(&glyph);
        head.append(&self.title);
        head.append(&self.level);
        body.append(&head);
        body.append(&self.bar);
        card.append(&body);
        card
    }

    fn update(&self, mouse: Option<&Mouse>, threshold: u8) {
        let Some(m) = mouse else {
            self.title.set_label(tr("Souris déconnectée"));
            self.level.set_label("—");
            self.bar.set_fraction(0.);
            return;
        };
        let Some(level) = m.battery else {
            self.title.set_label(tr("USB filaire"));
            self.level.set_label("—");
            self.bar.set_fraction(0.);
            return;
        };
        let low = level <= threshold && !m.charging;
        self.title.set_label(match (level, m.charging) {
            (100, true) => tr("Charge complète"),
            (_, true) => tr("En charge"),
            _ if low => tr("Batterie faible"),
            _ => tr("Sur batterie"),
        });
        self.level.set_label(&format!("{} %", level));
        self.bar.set_fraction(f64::from(level) / 100.);
        if low {
            self.bar.add_css_class("low");
        } else {
            self.bar.remove_css_class("low");
        }
    }
}

fn desktop_settings(name: &str) -> Option<gio::Settings> {
    if cfg!(windows) {
        return None;
    }
    gio::SettingsSchemaSource::default()?.lookup(name, true)?;
    Some(gio::Settings::new(name))
}

pub(super) fn pointer_settings() -> Option<gio::Settings> {
    if !std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|s| s.contains("GNOME")) {
        return None;
    }
    desktop_settings("org.gnome.desktop.peripherals.mouse")
}

fn banners_muted() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|s| s.contains("GNOME"))
        && desktop_settings("org.gnome.desktop.notifications")
            .is_some_and(|s| !s.boolean("show-banners"))
}

pub(super) fn dark_theme(theme: Theme) -> bool {
    match theme {
        #[cfg(windows)]
        Theme::System => preferences::system_dark(),
        #[cfg(unix)]
        Theme::System => desktop_settings("org.gnome.desktop.interface")
            .is_some_and(|s| s.string("color-scheme") == "prefer-dark"),
        Theme::Dark => true,
        Theme::Light => false,
    }
}

impl Studio {
    pub(super) fn start_background(self: &Rc<Self>) {
        self.configure_tray();
        if let Some(schema) = desktop_settings("org.gnome.desktop.interface") {
            schema.connect_changed(
                Some("color-scheme"),
                glib::clone!(
                    #[weak(rename_to = ui)]
                    self,
                    move |_, _| ui.appearance()
                ),
            );
            self.window().connect_destroy(move |_| {
                let _ = &schema;
            });
        }
        self.auto_update();
        let mut elapsed = 0;
        glib::timeout_add_seconds_local(
            5,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[upgrade_or]
                glib::ControlFlow::Break,
                move || {
                    #[cfg(windows)]
                    if ui.prefs.get().theme == Theme::System
                        && preferences::system_dark() != ui.window().has_css_class("dark")
                    {
                        ui.appearance();
                    }
                    elapsed += 5;
                    let delay = if !ui.window().is_active() {
                        60
                    } else if ui.draft.borrow().is_none() {
                        5
                    } else {
                        15
                    };
                    if elapsed >= delay {
                        ui.check_status();
                        ui.auto_update();
                        elapsed = 0;
                    }
                    glib::ControlFlow::Continue
                }
            ),
        );
    }

    fn configure_tray(self: &Rc<Self>) {
        let epoch = self.tray_epoch.get() + 1;
        self.tray_epoch.set(epoch);
        self.tray.take();
        if !self.prefs.get().tray {
            return;
        }
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            async move {
                let (send, receive) = async_channel::unbounded();
                #[cfg(unix)]
                let result = gio::spawn_blocking(move || Tray::start(send))
                    .await
                    .unwrap();
                if epoch != ui.tray_epoch.get() || ui.window.upgrade().is_none() {
                    return;
                }
                let initial = ui.draft.borrow().as_ref().map(|d| status(&d.original));
                // GDK's Win32 event source dispatches messages for all HWNDs on this thread.
                #[cfg(windows)]
                let result = Tray::start(send, initial);
                let Ok(tray) = result else {
                    ui.window().present();
                    ui.toast(tr("Zone de notification indisponible sur ce bureau"));
                    return;
                };
                #[cfg(unix)]
                tray.update(initial);
                ui.tray.replace(Some(tray));
                let weak = Rc::downgrade(&ui);
                drop(ui);
                while let Ok(event) = receive.recv().await {
                    let Some(ui) = weak.upgrade() else {
                        break;
                    };
                    if ui.tray_epoch.get() != epoch {
                        break;
                    }
                    match event {
                        Event::Open => {
                            ui.window().present();
                            ui.check_status();
                        }
                        Event::Refresh => {
                            if ui.dirty() {
                                ui.check_status();
                            } else {
                                ui.sync();
                            }
                        }
                        Event::Quit => ui.quit(),
                        Event::Unavailable => {
                            ui.tray.take();
                            ui.window().present();
                            ui.toast(tr("La zone de notification a été déconnectée"));
                            break;
                        }
                    }
                }
            }
        ));
    }

    fn check_status(self: &Rc<Self>) {
        if self.busy.get() || self.maintenance_busy.get() || self.checking.replace(true) {
            return;
        }
        self.controls();
        let original = self.draft.borrow().as_ref().map(|d| d.original.clone());
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            async move {
                let updates = ui.page.get() == Page::Updates;
                let (result, extra) = gio::spawn_blocking(move || {
                    let live = original
                        .as_ref()
                        .and_then(|mouse| mouse.live().ok().flatten());
                    let result = match live {
                        Some(mouse) => Ok(mouse),
                        None => Mouse::load(),
                    };
                    let extra = if updates || result.is_err() || original.is_none() {
                        Some(crate::firmware::Target::standalone_receiver(
                            result.as_ref().ok(),
                        ))
                    } else {
                        None
                    };
                    (result, extra)
                })
                .await
                .unwrap();
                ui.checking.set(false);
                if ui.busy.get() {
                    return;
                }
                if gtk::Window::list_toplevels().iter().any(|w| {
                    w.downcast_ref::<gtk::Window>()
                        .is_some_and(|w| w.is_modal() && w.is_visible())
                }) {
                    ui.controls();
                    return;
                }
                let changed = extra.is_some_and(|receiver| {
                    let different = *ui.updates.extra_receiver.borrow() != receiver;
                    ui.updates.extra_receiver.replace(receiver);
                    different
                });
                let same = match (&result, ui.draft.borrow().as_ref()) {
                    (Ok(m), Some(d)) => {
                        m.device == d.original.device
                            && m.max_rate == d.original.max_rate
                            && m.firmware == d.original.firmware
                            && m.receiver_firmware == d.original.receiver_firmware
                            && m.profile == d.original.profile
                            && m.settings == d.original.settings
                    }
                    _ => false,
                };
                let unchanged_error = ui.draft.borrow().is_none()
                    && result
                        .as_ref()
                        .is_err_and(|e| *ui.connection_error.borrow() == format!("{e:#}"));
                if ui.dirty() || same || unchanged_error {
                    let stale = ui.outdated.replace(ui.dirty() && !same);
                    if (changed || stale != ui.outdated.get())
                        && (ui.page.get() == Page::Updates || ui.draft.borrow().is_none())
                    {
                        ui.render();
                    }
                    ui.present_status(result.as_ref().ok());
                    if same && let (Ok(m), Some(d)) = (result, ui.draft.borrow_mut().as_mut()) {
                        d.original.battery = m.battery;
                        d.original.charging = m.charging;
                    }
                    ui.controls();
                } else {
                    ui.finish(result);
                }
            }
        ));
    }

    pub(super) fn present_status(self: &Rc<Self>, mouse: Option<&Mouse>) {
        if let Some(tray) = self.tray.borrow().as_ref() {
            tray.update(mouse.map(status));
        }
        if let Some(power) = self.power.borrow().as_ref() {
            power.update(mouse, self.prefs.get().threshold);
        }
        self.profile.set_visible(mouse.is_some());
        self.product
            .set_label(mouse.map_or("ATK", |m| m.settings.model.name));
        let has_charge = mouse.is_some_and(|m| m.battery.is_some());
        self.charge_icon.set_visible(has_charge);
        self.battery.set_visible(has_charge);
        let Some(m) = mouse else {
            if let Some(version) = self
                .updates
                .extra_receiver
                .borrow()
                .as_ref()
                .and_then(|r| r.installed.as_deref())
            {
                self.connection
                    .set_label(&tf!("Récepteur détecté · {}", version));
            } else {
                self.connection.set_label(tr("Non connectée"));
            }
            return;
        };
        self.profile.set_label(&tf!("Profil {}", m.profile + 1));
        self.connection.set_label(if m.device.wireless {
            tr("2,4 GHz")
        } else {
            tr("USB filaire")
        });
        let Some(level) = m.battery else {
            return;
        };
        self.battery.set_label(&format!("{} %", level));
        let suffix = match (level, m.charging) {
            (100, true) => "-charged",
            (_, true) => "-charging",
            _ => "",
        };
        self.charge_icon.set_icon_name(Some(&format!(
            "battery-level-{}{}-symbolic",
            level / 10 * 10,
            suffix
        )));
        self.charge_icon.set_tooltip_text(Some(if m.charging {
            tr("En charge")
        } else {
            tr("Batterie")
        }));
        let prefs = self.prefs.get();
        let low = !m.charging && level <= prefs.threshold;
        for w in [
            self.battery.upcast_ref::<gtk::Widget>(),
            self.charge_icon.upcast_ref(),
        ] {
            if low {
                w.add_css_class("low");
            } else {
                w.remove_css_class("low");
            }
        }
        if self.alert.borrow_mut().check(prefs, level, m.charging) {
            let ui = self.clone();
            glib::spawn_future_local(async move {
                ui.notify(Some(level)).await;
            });
        }
    }

    async fn notify(&self, level: Option<u8>) {
        if let Err(e) = preferences::notify(level, banners_muted()).await {
            self.toast(tr("Notifications du bureau indisponibles"));
            eprintln!(
                "{}",
                tf!(
                    "Impossible d’envoyer la notification : {e:#}",
                    e = format!("{e:#}")
                )
            );
        }
    }

    pub(super) fn motion(&self) -> bool {
        self.prefs.get().motion()
    }

    pub(super) fn appearance(&self) {
        let dark = dark_theme(self.prefs.get().theme);
        let window = self.window();
        if dark {
            window.add_css_class("dark");
        } else {
            window.remove_css_class("dark");
        }
        let motion = self.motion();
        self.illustration.set_motion(motion);
        if motion {
            window.remove_css_class("still");
        } else {
            window.add_css_class("still");
        }
        self.body.set_transition_type(if motion {
            gtk::StackTransitionType::Crossfade
        } else {
            gtk::StackTransitionType::None
        });
        self.body.set_transition_duration(175);
        for bar in [&self.toolbar, &self.toast.widget] {
            bar.set_transition_type(if motion {
                gtk::RevealerTransitionType::SlideUp
            } else {
                gtk::RevealerTransitionType::None
            });
            bar.set_transition_duration(180);
        }
    }

    pub(super) fn change(self: &Rc<Self>, edit: impl FnOnce(&mut Preferences)) {
        let old = self.prefs.get();
        let mut config = old;
        edit(&mut config);
        if let Err(e) = config.save() {
            self.error(&tf!("Échec de l’enregistrement : {e}", e = e));
            self.render();
            return;
        }
        self.prefs.set(config);
        if old.language != config.language {
            config.language.activate();
            self.relabel();
        }
        if old.tray != config.tray || old.language != config.language {
            self.configure_tray();
        }
        if old.theme != config.theme || old.animations != config.animations {
            self.appearance();
        }
        if old.threshold != config.threshold || old.low_battery != config.low_battery {
            self.alert.replace(BatteryAlert::default());
            if !self.outdated.get()
                && let Some(d) = self.draft.borrow().as_ref()
            {
                self.present_status(Some(&d.original));
            }
        }
    }

    pub(super) fn power_page(self: &Rc<Self>, draft: Option<&Draft>) -> Box {
        let page = column(24);
        if let Some(d) = draft {
            let power = PowerMeter::new();
            power.update(
                (!self.outdated.get()).then_some(&d.original),
                self.prefs.get().threshold,
            );
            page.append(&power.widget());
            self.power.replace(Some(power));
            let s = &d.settings;
            let sleep = section(tr("Mise en veille"));
            let box_ = group();
            let timer = time_menu(
                s.sleep,
                glib::clone!(
                    #[weak(rename_to = ui)]
                    self,
                    move |v| ui.edit(|s| s.sleep = v)
                ),
            );
            box_.append(&system::MOUSE_SLEEP.option(
                tr("Veille de la souris"),
                tr("Après une période d’inactivité."),
                &timer,
            ));
            if let (Some(delay), Some(enabled)) =
                (s.advanced.sensor_sleep, s.advanced.sensor_sleep_enabled)
            {
                let custom = time_menu(
                    delay,
                    glib::clone!(
                        #[weak(rename_to = ui)]
                        self,
                        move |v| ui.edit(|s| s.advanced.sensor_sleep = Some(v))
                    ),
                );
                custom.set_sensitive(enabled);
                let toggle = switch(
                    enabled,
                    glib::clone!(
                        #[weak(rename_to = ui)]
                        self,
                        #[weak]
                        custom,
                        move |on| {
                            custom.set_sensitive(on);
                            ui.edit(|s| s.advanced.sensor_sleep_enabled = Some(on));
                        }
                    ),
                );
                let control = row(12);
                control.append(&custom);
                control.append(&toggle);
                box_.append(&separator());
                box_.append(&system::SENSOR_SLEEP.option(
                    tr("Veille du capteur"),
                    tr("Utiliser un délai indépendant."),
                    &control,
                ));
            }
            sleep.append(&box_);
            page.append(&sleep);
            if let Some(panel) = super::endurance::estimate(s, self.motion()) {
                page.append(&panel);
            }
        }
        let prefs = self.prefs.get();
        let alerts = section(tr("Notifications de batterie"));
        let settings = group();
        let threshold = choices(
            &[
                "5 %", "10 %", "15 %", "20 %", "25 %", "30 %", "35 %", "40 %", "45 %", "50 %",
            ],
            (prefs.threshold / 5 - 1) as usize,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |i| ui.change(|p| p.threshold = 5 * (i as u8 + 1))
            ),
        );
        threshold.set_sensitive(prefs.low_battery);
        let toggle = switch(
            prefs.low_battery,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                threshold,
                move |on| {
                    threshold.set_sensitive(on);
                    ui.change(|p| p.low_battery = on);
                }
            ),
        );
        settings.append(&system::ALERT.option(
            tr("Batterie faible"),
            tr("Une alerte par décharge, jamais pendant la charge."),
            &toggle,
        ));
        settings.append(&separator());
        settings.append(&system::THRESHOLD.option(tr("Seuil d’alerte"), "", &threshold));
        settings.append(&separator());
        let test = button(tr("Envoyer un test"));
        test.add_css_class("test-alert");
        test.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |test| {
                test.set_sensitive(false);
                let test = test.clone();
                glib::spawn_future_local(async move {
                    ui.notify(None).await;
                    test.set_sensitive(true);
                });
            }
        ));
        settings.append(&system::TEST_ALERT.option(
            tr("Bannière du bureau"),
            if banners_muted() {
                tr("Prioritaire et silencieuse en mode « Ne pas déranger ».")
            } else {
                tr("Sur votre écran, même quand Glisse est réduite.")
            },
            &test,
        ));
        alerts.append(&settings);
        let note = label(
            if prefs.tray && prefs.hide_on_close && self.tray.borrow().is_some() {
                tr("Les alertes restent actives après la fermeture de la fenêtre.")
            } else {
                tr(
                    "Pour garder les alertes en arrière-plan, activez la zone de notification et la réduction à la fermeture dans Préférences.",
                )
            },
            "subtitle",
        );
        note.set_wrap(true);
        alerts.append(&note);
        page.append(&alerts);
        page
    }

    pub(super) fn preferences_page(self: &Rc<Self>) -> Box {
        let prefs = self.prefs.get();
        let page = column(22);
        let appearance = section(tr("Apparence"));
        let look = group();
        let language = choices(
            &NAMES,
            prefs.language as usize,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |i| ui.change(|p| p.language = LANGUAGES[i])
            ),
        );
        look.append(&system::LANGUAGE.option(tr("Langue"), "", &language));
        look.append(&separator());
        let themes = [Theme::System, Theme::Light, Theme::Dark];
        let theme = illustrated_segments(
            &[tr("Système"), tr("Clair"), tr("Sombre")],
            themes.iter().position(|v| *v == prefs.theme).unwrap(),
            |i| {
                Some(
                    gtk::Image::from_icon_name(
                        [
                            "video-display-symbolic",
                            "display-brightness-symbolic",
                            "weather-clear-night-symbolic",
                        ][i],
                    )
                    .upcast(),
                )
            },
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |i| ui.change(|p| p.theme = themes[i])
            ),
        );
        theme.add_css_class("themes");
        look.append(&system::THEME.option(tr("Thème"), "", &theme));
        look.append(&separator());
        let animations = switch(
            prefs.animations,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |on| ui.change(|p| p.animations = on)
            ),
        );
        look.append(&system::ANIMATIONS.option(
            tr("Animations"),
            tr("Respecte la réduction des animations du système."),
            &animations,
        ));
        appearance.append(&look);
        page.append(&appearance);
        let background = section(tr("En arrière-plan"));
        let actions = group();
        let hide = switch(
            prefs.hide_on_close,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |on| ui.change(|p| p.hide_on_close = on)
            ),
        );
        hide.set_sensitive(prefs.tray);
        let tray = switch(
            prefs.tray,
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                #[weak]
                hide,
                move |on| {
                    hide.set_sensitive(on);
                    ui.change(|p| p.tray = on);
                }
            ),
        );
        actions.append(&system::TRAY.option(
            tr("Zone de notification"),
            tr("Afficher la batterie et les réglages dans la barre système."),
            &tray,
        ));
        actions.append(&separator());
        actions.append(&system::HIDE_ON_CLOSE.option(
            tr("Réduire à la fermeture"),
            tr("Gardez les alertes actives. Quittez depuis l’icône."),
            &hide,
        ));
        actions.append(&separator());
        let autostart = switch(
            preferences::autostart(),
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |enabled| {
                    if let Err(error) = preferences::set_autostart(enabled) {
                        ui.error(&error.to_string());
                        ui.render();
                    }
                }
            ),
        );
        actions.append(&system::AUTOSTART.option(
            tr("Ouvrir à la connexion"),
            tr("Démarrage discret si la zone de notification est active."),
            &autostart,
        ));
        background.append(&actions);
        page.append(&background);
        if let Some(settings) = pointer_settings() {
            page.append(&gnome(&settings));
        }
        let info = section(tr("À propos"));
        let about = group();
        if let Some(d) = self.draft.borrow().as_ref() {
            let model = d.original.settings.model;
            about.append(&option(
                model.name,
                model.sensor.name(),
                &label(&tf!("Micrologiciel {}", d.original.firmware), "subtitle"),
            ));
            about.append(&separator());
        }
        let quit = button(tr("Quitter"));
        quit.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.quit()
        ));
        about.append(&option(
            "Glisse",
            &tf!(
                "Version {version} pour {os}",
                version = env!("CARGO_PKG_VERSION"),
                os = if cfg!(windows) { "Windows" } else { "Linux" },
            ),
            &quit,
        ));
        info.append(&about);
        page.append(&info);
        page
    }
}

fn status(m: &Mouse) -> Status {
    Status {
        model: m.settings.model.name,
        battery: m.battery,
        charging: m.charging,
        wireless: m.device.wireless,
        dpi: pages::stage_name(m.settings.stages[m.settings.active]),
        rate: m.settings.rate,
        profile: m.profile + 1,
    }
}

fn time_menu(value: u16, update: impl Fn(u16) + 'static) -> gtk::DropDown {
    let mut times = crate::mouse::SENSOR_SLEEP_TIMES.to_vec();
    if !times.contains(&value) {
        times.push(value);
        times.sort();
    }
    let labels: Vec<_> = times
        .iter()
        .map(|t| {
            if *t >= 60 && t % 60 == 0 {
                format!("{} min", t / 60)
            } else {
                format!("{t} s")
            }
        })
        .collect();
    choices(
        &labels.iter().map(String::as_str).collect::<Vec<_>>(),
        times.iter().position(|t| *t == value).unwrap(),
        move |i| update(times[i]),
    )
}

fn gnome(settings: &gio::Settings) -> Box {
    let section = section(tr("Pointeur GNOME"));
    let group = group();
    let speed = gtk::Scale::with_range(Orientation::Horizontal, -1., 1., 0.05);
    speed.set_draw_value(false);
    speed.set_width_request(210);
    speed.add_mark(0., gtk::PositionType::Bottom, None);
    settings.bind("speed", &speed.adjustment(), "value").build();
    group.append(&system::POINTER_SPEED.option(tr("Vitesse du pointeur"), "", &speed));
    if settings
        .settings_schema()
        .is_some_and(|s| s.has_key("accel-profile"))
    {
        let mut values = vec!["default", "flat", "adaptive"];
        let mut labels = vec![tr("Par défaut"), tr("Désactivée"), tr("Adaptative")];
        let current = settings.string("accel-profile");
        let selected = values
            .iter()
            .position(|v| *v == current.as_str())
            .unwrap_or_else(|| {
                labels.push(tr("Personnalisée"));
                values.push("custom");
                values.len() - 1
            });
        let config = settings.clone();
        let accel = choices(&labels, selected, move |i| {
            if let Err(e) = config.set_string("accel-profile", values[i]) {
                eprintln!(
                    "{}",
                    tf!("Impossible de régler l’accélération : {e}", e = e)
                );
            }
        });
        accel.set_sensitive(settings.is_writable("accel-profile"));
        group.append(&separator());
        group.append(&system::ACCELERATION.option(tr("Accélération du pointeur"), "", &accel));
    }
    for (name, key, tip) in [
        (
            tr("Défilement naturel"),
            "natural-scroll",
            system::NATURAL_SCROLL,
        ),
        (tr("Mode gaucher"), "left-handed", system::LEFT_HANDED),
    ] {
        let toggle = gtk::Switch::new();
        settings.bind(key, &toggle, "active").build();
        group.append(&separator());
        group.append(&tip.option(name, "", &toggle));
    }
    section.append(&group);
    section.append(&label(
        tr("Ces réglages s’appliquent immédiatement à toutes les souris."),
        "subtitle",
    ));
    section
}
