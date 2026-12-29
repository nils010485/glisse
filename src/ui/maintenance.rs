use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::explain::system;
use super::*;
#[cfg(target_os = "linux")]
use crate::firmware::Upgrade;
use crate::firmware::{self, Comparison, Report, Target};
#[cfg(unix)]
use crate::updates::Kind;
use crate::updates::{self, Release};

#[derive(Default)]
enum AppState {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading,
    #[cfg(unix)]
    Installed(Kind, PathBuf),
    #[cfg(windows)]
    Downloaded(PathBuf),
    Failed(String),
}

struct Inventory {
    targets: Vec<Target>,
    results: Option<Vec<anyhow::Result<Report>>>,
}

#[derive(Default)]
pub(super) struct Updates {
    app: RefCell<AppState>,
    inventory: RefCell<Option<Inventory>>,
    pub(super) extra_receiver: RefCell<Option<Target>>,
    badge: Label,
    percent: Cell<u8>,
    progress: glib::WeakRef<gtk::ProgressBar>,
    last_attempt: Cell<u64>,
}

impl Updates {
    pub fn mark(&self, parent: &Box) {
        self.badge.add_css_class("update-dot");
        self.badge.set_valign(Align::Center);
        self.badge.set_visible(false);
        parent.append(&self.badge);
    }

    #[cfg(test)]
    pub(super) fn showcase(&self) {
        self.app.replace(AppState::Available(updates::simulated()));
        self.badge.set_visible(true);
    }

    #[cfg(test)]
    pub(super) fn verified(&self, mouse: &Mouse) {
        let targets = Target::from_mouse(mouse);
        let results = targets
            .iter()
            .map(|t| {
                Ok(Report {
                    version: t.installed.clone().unwrap(),
                    comparison: Comparison::Current,
                    notes: String::from("Notes"),
                    #[cfg(target_os = "linux")]
                    install: None,
                })
            })
            .collect();
        self.inventory.replace(Some(Inventory {
            targets,
            results: Some(results),
        }));
        self.app.replace(if updates::configured() {
            AppState::Current
        } else {
            AppState::Idle
        });
        self.badge.set_visible(false);
    }

    pub fn installing(&self) -> bool {
        matches!(*self.app.borrow(), AppState::Downloading)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn note_button(ui: &Rc<Studio>, title: String, text: String, link: Option<String>) -> Button {
    let b = button(tr("Notes"));
    b.add_css_class("flat");
    b.connect_clicked(glib::clone!(
        #[weak]
        ui,
        move |_| {
            let dialog = ui.sheet(&title, 480);
            let body = padded(16);
            let notes = label(&text, "release-notes");
            notes.set_wrap(true);
            notes.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            notes.set_selectable(true);
            body.append(
                &gtk::ScrolledWindow::builder()
                    .hscrollbar_policy(gtk::PolicyType::Never)
                    .propagate_natural_height(true)
                    .max_content_height(320)
                    .child(&notes)
                    .build(),
            );
            if let Some(url) = &link {
                body.append(&gtk::LinkButton::with_label(url, tr("Voir sur GitHub ↗")));
            }
            dialog.set_child(Some(&body));
            dialog.present();
        }
    ));
    b
}

impl Studio {
    pub(super) fn updates_page(self: &Rc<Self>, draft: Option<&Draft>) -> Box {
        let page = column(22);
        let mouse = draft.filter(|_| !self.outdated.get()).map(|d| &d.original);
        let mut targets = mouse.map(Target::from_mouse).unwrap_or_default();
        if mouse.is_none_or(|m| !m.device.wireless)
            && let Some(receiver) = self.updates.extra_receiver.borrow().clone()
        {
            targets.push(receiver);
        }
        if !targets.is_empty() {
            let firmware = system::FIRMWARE.section(tr("Micrologiciels"));
            firmware.append(&self.firmware_panel(mouse, targets));
            page.append(&firmware);
        } else {
            let offline = group();
            offline.append(&system::FIRMWARE.option(
                tr("Micrologiciels"),
                tr("Connectez une souris pour consulter les versions installées."),
                &art::icon(Page::Buttons),
            ));
            page.append(&offline);
        }
        page.append(&self.app_panel());
        let tools = section(tr("Outils de connexion"));
        let group = group();
        group.append(&system::PAIRING.option(
            tr("Récepteur 2,4 GHz"),
            tr("Associez une souris à un récepteur USB de remplacement."),
            &self.pairing_button(),
        ));
        group.append(&separator());
        let detail = if cfg!(target_os = "linux") {
            tr(
                "Pour les mises à jour non proposées par Linux, la récupération et la réinitialisation.",
            )
        } else {
            tr(
                "Utilisez ATK HUB pour les mises à jour de micrologiciels, la récupération et la réinitialisation.",
            )
        };
        group.append(&system::HUB.option(tr("Outil officiel ATK"), detail, &self.hub_button()));
        tools.append(&group);
        page.append(&tools);
        page
    }

    fn firmware_panel(self: &Rc<Self>, mouse: Option<&Mouse>, targets: Vec<Target>) -> Box {
        let inventory = self.updates.inventory.borrow();
        let lookup = inventory.as_ref().filter(|v| v.targets == targets);
        let checking = lookup.is_some_and(|v| v.results.is_none());
        let panel = group();
        let hero = row(8);
        hero.add_css_class("firmware-hero");
        let words = column(6);
        words.set_hexpand(true);
        words.set_valign(Align::Center);
        let caption = match mouse {
            Some(m) => format!(
                "ATK {}  ·  {}",
                m.settings.model.name,
                m.settings.model.sensor.name()
            ),
            None => tr("Récepteur 2,4 GHz").to_string(),
        };
        let id = label(&caption, "hero-title");
        id.set_wrap(true);
        words.append(&id);
        let check = button(if checking {
            tr("Recherche…")
        } else {
            tr("Vérifier chez ATK")
        });
        check.add_css_class("primary");
        check.set_halign(Align::Start);
        check.set_sensitive(!checking);
        check.set_margin_top(5);
        check.set_tooltip_text(Some(tr(
            "Seuls les identifiants du modèle sont envoyés à ATK.",
        )));
        check.connect_clicked(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            #[strong]
            targets,
            move |_| ui.check_firmware(targets.clone())
        ));
        words.append(&check);
        hero.append(&words);
        if let Some(m) = mouse {
            hero.append(&art::radio_scene(
                m.device.wireless,
                checking,
                self.motion(),
            ));
        } else {
            hero.append(&art::artwork(
                include_bytes!("../../assets/receiver.svg"),
                104,
            ));
        }
        panel.append(&hero);
        for (i, target) in targets.iter().enumerate() {
            let result = lookup
                .and_then(|v| v.results.as_ref())
                .and_then(|r| r.get(i));
            let actions = row(6);
            let mut device = if target.receiver {
                tr("Récepteur USB").to_owned()
            } else {
                tr("Souris").to_owned()
            };
            if let Some(version) = &target.installed {
                device.push_str(&format!("   {version}"));
            }
            let description = match result {
                Some(Ok(report)) => {
                    if !report.notes.is_empty() {
                        actions.append(&note_button(
                            self,
                            format!("ATK · {}", report.version),
                            report.notes.clone(),
                            None,
                        ));
                    }
                    match report.comparison {
                        Comparison::Current => {
                            let status = label(tr("À jour"), "current-version");
                            actions.append(&status);
                            tr("Dernière version publiée par ATK.").into()
                        }
                        Comparison::Ahead => {
                            tr("Version installée plus récente que le catalogue ATK.").into()
                        }
                        Comparison::Unknown => tf!(
                            "Version ATK : {}. Version installée inconnue.",
                            report.version
                        ),
                        Comparison::Newer => self.firmware_update(target, report, &actions),
                    }
                }
                Some(Err(e)) => {
                    let retry = icon_button("dialog-information-symbolic", &e.to_string());
                    let error = e.to_string();
                    retry.connect_clicked(glib::clone!(
                        #[weak(rename_to=ui)]
                        self,
                        move |_| ui.error(&error)
                    ));
                    actions.append(&retry);
                    tr("Catalogue ATK indisponible. Réessayez plus tard.").into()
                }
                None => format!("USB {:04X}:{:04X}", target.usb >> 16, target.usb & 0xffff),
            };
            if i > 0 {
                panel.append(&separator());
            }
            let icon = art::icon(if target.receiver {
                Page::Updates
            } else {
                Page::Buttons
            });
            let item = if matches!(result, Some(Ok(report)) if report.comparison == Comparison::Newer)
            {
                system::UPGRADE.leading_option(&device, &description, &actions, &icon)
            } else {
                let item = option(&device, &description, &actions);
                item.prepend(&icon);
                item
            };
            panel.append(&item);
        }
        panel
    }

    fn firmware_update(self: &Rc<Self>, target: &Target, report: &Report, actions: &Box) -> String {
        #[cfg(target_os = "linux")]
        if let Some(upgrade) = report.install.clone() {
            let install = button(tr("Installer…"));
            install.add_css_class("primary");
            install.connect_clicked(glib::clone!(
                #[weak(rename_to=ui)]
                self,
                move |_| ui.install_firmware(upgrade.clone())
            ));
            actions.append(&install);
            return tf!("Version {} disponible via fwupd.", report.version);
        }
        actions.append(&self.hub_button());
        if target.coupled {
            tf!(
                "Version {} disponible. Mettez à jour la souris et le récepteur ensemble.",
                report.version
            )
        } else {
            tf!(
                "Version {} disponible dans l’outil officiel.",
                report.version
            )
        }
    }

    fn check_firmware(self: &Rc<Self>, targets: Vec<Target>) {
        self.updates.inventory.replace(Some(Inventory {
            targets: targets.clone(),
            results: None,
        }));
        self.render();
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            async move {
                let (targets, results) = gio::spawn_blocking(move || {
                    let results = firmware::check(&targets);
                    (targets, results)
                })
                .await
                .unwrap();
                if ui
                    .updates
                    .inventory
                    .borrow()
                    .as_ref()
                    .is_some_and(|v| v.targets == targets)
                {
                    ui.updates.inventory.replace(Some(Inventory {
                        targets,
                        results: Some(results),
                    }));
                    ui.refresh_updates();
                }
            }
        ));
    }

    fn ready_for_maintenance(&self) -> bool {
        if self.dirty() {
            self.toast(tr(
                "Appliquez ou annulez les modifications avant d’actualiser",
            ));
            return false;
        }
        if self.busy.get()
            || self.maintenance_busy.get()
            || self.checking.get()
            || self.updates.installing()
        {
            self.toast(tr("Attendez la fin de l’opération."));
            return false;
        }
        true
    }

    fn hub_button(self: &Rc<Self>) -> Button {
        let open = button("ATK HUB ↗");
        open.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.open_hub()
        ));
        open
    }

    fn open_hub(self: &Rc<Self>) {
        if !self.ready_for_maintenance() {
            return;
        }
        self.maintenance_busy.set(true);
        self.controls();
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            async move {
                let window = ui.window();
                match gtk::UriLauncher::new(firmware::HUB)
                    .launch_future(Some(&window))
                    .await
                {
                    Ok(()) => {
                        let detail = tr(
                            "Utilisez ATK HUB dans un navigateur compatible WebHID. Pour la souris, branchez le câble USB. Fermez ATK HUB avant de reprendre.",
                        );
                        let dialog = gtk::AlertDialog::builder()
                            .message(tr("Glisse a mis la connexion en pause"))
                            .detail(detail)
                            .buttons([tr("Reprendre et relire")])
                            .build();
                        let _ = dialog.choose_future(Some(&window)).await;
                    }
                    Err(e) => ui.error(&e.to_string()),
                }
                ui.maintenance_busy.set(false);
                ui.updates.inventory.take();
                ui.sync();
            }
        ));
    }

    #[cfg(target_os = "linux")]
    fn install_firmware(self: &Rc<Self>, upgrade: Upgrade) {
        if !self.ready_for_maintenance() {
            return;
        }
        let Some(mouse) = self.draft.borrow().as_ref().map(|d| d.original.clone()) else {
            return;
        };
        self.maintenance_busy.set(true);
        self.controls();
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            async move {
                let title = tf!("Installer le micrologiciel {} ?", upgrade.version);
                let detail = tr(
                    "Sauvegardez vos profils avant de continuer. Linux vérifiera la mise à jour signée. Ne débranchez pas le périphérique et ne mettez pas l’ordinateur en veille.",
                );
                if !ui.confirm(&title, detail, tr("Installer")).await {
                    ui.maintenance_busy.set(false);
                    ui.controls();
                    return;
                }
                let progress = ui.sheet(tr("Micrologiciels"), 440);
                progress.set_deletable(false);
                let body = padded(14);
                let scene = art::radio_scene(mouse.device.wireless, true, ui.motion());
                scene.add_css_class("pairing-scene");
                body.append(&scene);
                let message = tr("Installation en cours. Ne débranchez rien.");
                let status = label(message, "heading");
                status.set_wrap(true);
                body.append(&status);
                progress.set_child(Some(&body));
                progress.present();
                let app = ui.window().application().unwrap();
                let cookie = app.inhibit(
                    Some(&progress),
                    gtk::ApplicationInhibitFlags::SUSPEND | gtk::ApplicationInhibitFlags::LOGOUT,
                    Some(message),
                );
                let result = gio::spawn_blocking(move || upgrade.install(&mouse))
                    .await
                    .unwrap_or_else(|_| Err(anyhow::anyhow!(tr("Installation non confirmée"))));
                if cookie != 0 {
                    app.uninhibit(cookie);
                }
                progress.destroy();
                ui.updates.inventory.take();
                let recovery = match result {
                    Ok(()) => {
                        ui.toast(tr("Installation terminée. Reconnectez le périphérique."));
                        false
                    }
                    Err(error) => {
                        let guidance = tr(
                            "Si la souris ne répond plus, branchez-la en USB et ouvrez la récupération dans ATK HUB. Pour un récepteur, laissez-le branché seul. N’utilisez jamais le fichier d’un autre modèle.",
                        );
                        let dialog = gtk::AlertDialog::builder()
                            .message(tr("Installation non confirmée"))
                            .detail(format!("{error:#}\n\n{guidance}"))
                            .buttons([tr("Actualiser"), "ATK HUB ↗"])
                            .cancel_button(0)
                            .default_button(0)
                            .build();
                        dialog.choose_future(Some(&ui.window())).await == Ok(1)
                    }
                };
                ui.maintenance_busy.set(false);
                if recovery {
                    ui.open_hub();
                } else {
                    ui.sync();
                }
            }
        ));
    }

    fn app_panel(self: &Rc<Self>) -> Box {
        let panel = group();
        let state = self.updates.app.borrow();
        let controls = row(8);
        let mut detail = tr("Versions stables publiées sur GitHub.").to_string();
        let mut title = format!("Glisse  {}", env!("CARGO_PKG_VERSION"));
        let check = button(tr("Vérifier"));
        check.add_css_class("check-app");
        check.connect_clicked(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |_| ui.check_app()
        ));
        match &*state {
            AppState::Idle if !updates::configured() => {
                if cfg!(windows) {
                    detail =
                        tr("Les mises à jour ne sont pas configurées pour cette version.").into();
                } else {
                    detail = tr("Compilation locale sans dépôt GitHub associé.").into();
                    controls.append(&label(tr("Version locale"), "detail"));
                }
            }
            AppState::Checking => {
                let spin = gtk::Spinner::new();
                spin.start();
                controls.append(&spin);
                controls.append(&label(tr("Recherche…"), "detail"));
            }
            AppState::Available(release) => {
                title.push_str(&format!("  →  {}", release.version));
                detail = tf!(
                    "Mise à jour disponible · {} Mo",
                    format!("{:.1}", release.size as f64 / 1048576.).replace('.', tr(","))
                );
                controls.append(&note_button(
                    self,
                    format!("Glisse {}", release.version),
                    release.notes.clone(),
                    Some(release.url.clone()),
                ));
                #[cfg(unix)]
                let action = button(match release.kind {
                    Kind::User | Kind::AppImage => tr("Mettre à jour"),
                    Kind::Deb | Kind::Rpm => tr("Ouvrir le paquet"),
                    Kind::Portable => tr("Télécharger"),
                });
                #[cfg(windows)]
                let action = button(tr("Télécharger"));
                action.add_css_class("primary");
                let release = release.clone();
                action.connect_clicked(glib::clone!(
                    #[weak(rename_to=ui)]
                    self,
                    move |_| ui.update_app(release.clone())
                ));
                controls.append(&action);
            }
            AppState::Downloading => {
                detail = tr("Téléchargement et vérification SHA-256…").into();
                let progress = gtk::ProgressBar::new();
                progress.set_fraction(f64::from(self.updates.percent.get()) / 100.);
                progress.set_width_request(156);
                self.updates.progress.set(Some(&progress));
                controls.append(&progress);
            }
            #[cfg(windows)]
            AppState::Downloaded(path) => {
                detail = tr(
                    "Fichier vérifié. Ouvrez le dossier, quittez Glisse puis lancez le programme d’installation.",
                )
                .into();
                controls.append(&self.reveal_button(path));
            }
            #[cfg(unix)]
            AppState::Installed(kind, path) => {
                detail = match kind {
                    Kind::AppImage | Kind::User => {
                        tr("Mise à jour installée. Quittez puis rouvrez Glisse.")
                    }
                    Kind::Portable => tr("AppImage vérifiée et prête à utiliser."),
                    Kind::Deb | Kind::Rpm => {
                        tr("Paquet vérifié. Terminez dans l’installateur du système.")
                    }
                }
                .into();
                match kind {
                    Kind::AppImage | Kind::User => {
                        let quit = button(tr("Quitter"));
                        quit.connect_clicked(glib::clone!(
                            #[weak(rename_to=ui)]
                            self,
                            move |_| ui.quit()
                        ));
                        controls.append(&quit);
                    }
                    _ => controls.append(&self.reveal_button(path)),
                }
            }
            AppState::Failed(message) => {
                detail = tr("Échec de la mise à jour. Vérifiez votre connexion.").into();
                let error = message.clone();
                let info = icon_button("dialog-information-symbolic", message);
                info.connect_clicked(glib::clone!(
                    #[weak(rename_to=ui)]
                    self,
                    move |_| ui.error(&error)
                ));
                controls.append(&info);
                controls.append(&check);
            }
            AppState::Current | AppState::Idle => {
                if matches!(*state, AppState::Current) {
                    controls.append(&label(tr("À jour"), "current-version"));
                }
                controls.append(&check);
            }
        }
        panel.append(&system::APP_UPDATE.leading_option(
            &title,
            &detail,
            &controls,
            &art::artwork(include_bytes!("../../assets/mark.svg"), 38),
        ));
        if updates::configured() {
            let auto = switch(
                self.prefs.get().auto_updates,
                glib::clone!(
                    #[weak(rename_to=ui)]
                    self,
                    move |on| {
                        ui.change(|p| p.auto_updates = on);
                        ui.auto_update();
                    }
                ),
            );
            panel.append(&separator());
            panel.append(&system::AUTO_UPDATE.option(
                tr("Vérification automatique"),
                tr("Une fois par jour pour Glisse. Vous décidez quand installer."),
                &auto,
            ));
        }
        panel
    }

    fn refresh_updates(self: &Rc<Self>) {
        self.updates
            .badge
            .set_visible(matches!(*self.updates.app.borrow(), AppState::Available(_)));
        if self.page.get() == Page::Updates && self.window.upgrade().is_some() {
            self.render();
        }
    }

    pub(super) fn auto_update(self: &Rc<Self>) {
        let prefs = self.prefs.get();
        if !updates::configured() || !prefs.auto_updates || self.maintenance_busy.get() {
            return;
        }
        let last = prefs.last_update_check.max(self.updates.last_attempt.get());
        let now = now();
        if last <= now && now - last < 86_400 {
            return;
        }
        if matches!(
            *self.updates.app.borrow(),
            AppState::Idle | AppState::Current | AppState::Failed(_)
        ) {
            self.check_app();
        }
    }

    fn check_app(self: &Rc<Self>) {
        if !updates::configured()
            || !matches!(
                *self.updates.app.borrow(),
                AppState::Idle | AppState::Current | AppState::Available(_) | AppState::Failed(_)
            )
        {
            return;
        }
        let timestamp = now();
        self.updates.last_attempt.set(timestamp);
        self.change(|p| p.last_update_check = timestamp);
        self.updates.app.replace(AppState::Checking);
        self.refresh_updates();
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            async move {
                let result = gio::spawn_blocking(updates::check).await.unwrap();
                if ui.window.upgrade().is_none() {
                    return;
                }
                let state = match result {
                    Ok(Some(release)) => {
                        ui.toast(&tf!("Glisse {} est disponible", release.version));
                        AppState::Available(release)
                    }
                    Ok(None) => AppState::Current,
                    Err(e) => AppState::Failed(e.to_string()),
                };
                ui.updates.app.replace(state);
                ui.refresh_updates();
            }
        ));
    }

    fn update_app(self: &Rc<Self>, release: Release) {
        if !matches!(*self.updates.app.borrow(), AppState::Available(_))
            || self.maintenance_busy.get()
        {
            return;
        }
        self.updates.app.replace(AppState::Downloading);
        self.updates.percent.set(0);
        self.refresh_updates();
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            async move {
                #[cfg(unix)]
                let kind = release.kind;
                let (send, recv) = async_channel::bounded(1);
                let worker = gio::spawn_blocking(move || {
                    updates::update(&release, |value| {
                        let _ = send.force_send(value);
                    })
                });
                while let Ok(percent) = recv.recv().await {
                    ui.updates.percent.set(percent);
                    if let Some(progress) = ui.updates.progress.upgrade() {
                        progress.set_fraction(f64::from(percent) / 100.);
                    }
                }
                let state = match worker.await {
                    #[cfg(windows)]
                    Ok(Ok(path)) => AppState::Downloaded(path),
                    #[cfg(unix)]
                    Ok(Ok(path)) => {
                        match kind {
                            Kind::Deb | Kind::Rpm => ui.open_package(&path),
                            Kind::Portable => ui.show_in_folder(&path),
                            _ => {
                                ui.toast(tr("Mise à jour installée. Quittez puis rouvrez Glisse."))
                            }
                        }
                        AppState::Installed(kind, path)
                    }
                    Ok(Err(e)) => {
                        ui.error(&e.to_string());
                        AppState::Failed(e.to_string())
                    }
                    Err(_) => AppState::Failed(tr("Téléchargement interrompu.").into()),
                };
                ui.updates.app.replace(state);
                ui.refresh_updates();
            }
        ));
    }

    fn reveal_button(self: &Rc<Self>, path: &Path) -> Button {
        let reveal = button(if cfg!(windows) {
            tr("Ouvrir le dossier")
        } else {
            tr("Afficher le fichier")
        });
        #[cfg(windows)]
        reveal.set_tooltip_text(Some(&path.to_string_lossy()));
        let path = path.to_owned();
        reveal.connect_clicked(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |_| ui.show_in_folder(&path)
        ));
        reveal
    }

    fn show_in_folder(self: &Rc<Self>, path: &Path) {
        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
        launcher.open_containing_folder(
            Some(&self.window()),
            gio::Cancellable::NONE,
            glib::clone!(
                #[weak(rename_to=ui)]
                self,
                move |result| {
                    if let Err(e) = result {
                        ui.error(&e.to_string());
                    }
                }
            ),
        );
    }

    #[cfg(unix)]
    fn open_package(self: &Rc<Self>, path: &Path) {
        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
        glib::spawn_future_local(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            async move {
                let parent = ui.window();
                if let Err(e) = launcher.launch_future(Some(&parent)).await {
                    ui.error(&e.to_string());
                }
            }
        ));
    }
}
