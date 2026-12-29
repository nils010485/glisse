use super::*;
use crate::hid::Device;
use crate::mouse::pairing::{self, Progress, TIMEOUT};

fn close_button(window: &gtk::Window, title: &str) -> Button {
    let close = button(title);
    close.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| window.close()
    ));
    close
}

fn receiver_id(device: &Device) -> String {
    format!("{:04X}:{:04X}", device.usb >> 16, device.usb & 0xffff)
}

impl Studio {
    pub(super) fn pairing_button(self: &Rc<Self>) -> Button {
        let open = button(tr("Appairer une souris…"));
        open.add_css_class("pair");
        open.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| {
                if ui.maintenance_busy.get() || !ui.pairing_available() {
                    return;
                }
                ui.maintenance_busy.set(true);
                ui.controls();
                glib::spawn_future_local(async move {
                    ui.pairing_wizard().await;
                    ui.maintenance_busy.set(false);
                    ui.controls();
                });
            }
        ));
        open
    }

    fn pairing_available(&self) -> bool {
        if self.window.upgrade().is_none() {
            return false;
        }
        if self.dirty() {
            self.error(tr(
                "Appliquez ou annulez vos modifications avant l’appairage.",
            ));
            return false;
        }
        if self.busy.get() || self.checking.get() || self.updates.installing() {
            self.toast(tr("Attendez la fin de l’opération avant l’appairage."));
            return false;
        }
        true
    }

    async fn pairing_wizard(self: &Rc<Self>) {
        if self.window.upgrade().is_none() {
            return;
        }
        let Some(device) = self.prepare_pairing().await else {
            return;
        };
        if !self.pairing_available() {
            return;
        }
        let confirmed = self.confirm(
            &tf!("Appairer avec le récepteur {} ?", receiver_id(&device)),
            tr("La souris précédente risque de ne plus fonctionner avec ce récepteur. Le modèle ne sera pas modifié.\n\nLa recherche dure jusqu’à 60 secondes. Arrêter le suivi ne l’interrompt pas sur le récepteur."),
            tr("Démarrer l’appairage"),
        ).await;
        if confirmed && self.pairing_available() {
            self.follow_pairing(device).await;
        }
    }

    async fn prepare_pairing(&self) -> Option<Device> {
        let window = self.sheet(tr("Appairage sans fil"), 512);
        let body = padded(16);
        let scene = art::radio_scene(true, false, self.motion());
        scene.add_css_class("pairing-scene");
        body.append(&scene);
        body.append(&label(tr("Préparez la connexion"), "heading"));
        let steps = group();
        steps.append(&option(
            tr("Un seul récepteur USB"),
            tr("Branchez le récepteur à utiliser et débranchez les autres."),
            &art::artwork(include_bytes!("../../assets/receiver.svg"), 32),
        ));
        steps.append(&separator());
        steps.append(&option(
            tr("Souris en mode 2,4 GHz"),
            tr("Débranchez le câble de la souris. Allumez-la près du récepteur et attendez le signal pour appuyer sur les trois boutons."),
            &art::icon(Page::Buttons),
        ));
        body.append(&steps);
        let status = label("", "detail");
        status.set_wrap(true);
        body.append(&status);
        let actions = row(10);
        actions.set_halign(Align::End);
        actions.append(&close_button(&window, tr("Annuler")));
        let next = button(tr("Continuer"));
        next.add_css_class("primary");
        actions.append(&next);
        body.append(&actions);
        window.set_child(Some(&body));

        let (clicked, clicks) = async_channel::bounded(1);
        next.connect_clicked(move |b| {
            b.set_sensitive(false);
            let _ = clicked.try_send(());
        });
        window.connect_unmap(glib::clone!(
            #[strong]
            clicks,
            move |_| {
                clicks.close();
            }
        ));
        window.present();
        loop {
            next.set_sensitive(false);
            status.set_label(tr("Recherche du récepteur…"));
            let scan = gio::spawn_blocking(pairing::receiver)
                .await
                .unwrap_or_else(|_| {
                    Err(anyhow::anyhow!(tr("Recherche du récepteur interrompue.")))
                });
            if clicks.is_closed() {
                return None;
            }
            match &scan {
                Ok(device) => {
                    status.set_label(&tf!("Récepteur détecté · {}", receiver_id(device)));
                    next.set_label(tr("Continuer"));
                }
                Err(error) => {
                    status.set_label(&error.to_string());
                    next.set_label(tr("Actualiser"));
                }
            }
            next.set_sensitive(true);
            if clicks.recv().await.is_err() || clicks.is_closed() {
                return None;
            }
            if let Ok(device) = scan {
                window.destroy();
                return Some(device);
            }
        }
    }

    async fn follow_pairing(self: &Rc<Self>, device: Device) {
        let window = self.sheet(tr("Appairage sans fil"), 512);
        let body = padded(16);
        let heading = label(tr("Activation du récepteur…"), "heading");
        heading.set_wrap(true);
        let scene = art::radio_scene(true, true, self.motion());
        scene.add_css_class("pairing-scene");
        body.append(&scene);
        body.append(&heading);
        let card = padded(12);
        card.add_css_class("group");
        let chord = row(8);
        chord.set_halign(Align::Center);
        let keys = [
            tr("Clic gauche"),
            tr("Clic de la molette"),
            tr("Clic droit"),
        ]
        .map(|name| label(name, "test-key"));
        for (i, key) in keys.iter().enumerate() {
            if i != 0 {
                chord.append(&label("+", "detail"));
            }
            chord.append(key);
        }
        card.append(&chord);
        let hint = label(
            tr(
                "Maintenez les trois boutons enfoncés ensemble jusqu’à ce que le voyant de la souris clignote, puis relâchez-les.",
            ),
            "detail",
        );
        hint.set_wrap(true);
        card.append(&hint);
        body.append(&card);
        let bar = gtk::ProgressBar::new();
        bar.set_fraction(1.0);
        body.append(&bar);
        let footer = row(10);
        let spinner = gtk::Spinner::builder().spinning(true).build();
        footer.append(&spinner);
        let status = label(&receiver_id(&device), "detail");
        status.set_hexpand(true);
        footer.append(&status);
        footer.append(&close_button(&window, tr("Arrêter le suivi")));
        body.append(&footer);
        window.set_child(Some(&body));

        let (progress, events) = async_channel::unbounded();
        let stopped = Rc::new(Cell::new(false));
        window.connect_unmap(glib::clone!(
            #[strong]
            events,
            #[strong]
            stopped,
            move |_| {
                stopped.set(true);
                events.close();
            }
        ));
        window.present();
        let task = gio::spawn_blocking(move || pairing::pair(device, progress));
        while let Ok(event) = events.recv().await {
            if stopped.get() {
                break;
            }
            match event {
                Progress::Waiting(left) => {
                    heading.set_label(tr("Appuyez maintenant sur les trois boutons"));
                    for key in &keys {
                        key.add_css_class("pressed");
                    }
                    bar.set_fraction(left.as_secs_f64() / TIMEOUT.as_secs_f64());
                    if left.is_zero() {
                        status.set_label(tr("En attente du récepteur…"));
                    } else {
                        status.set_label(&tf!("Temps restant : {} s", left.as_secs_f64().ceil()));
                    }
                }
                Progress::Verifying => {
                    for key in &keys {
                        key.remove_css_class("pressed");
                    }
                    heading.set_label(tr("Relâchez les boutons"));
                    hint.set_label(tr("Gardez la souris allumée et le récepteur branché."));
                    status.set_label(tr("Vérification de la souris…"));
                    bar.set_visible(false);
                }
            }
        }
        // Keep maintenance exclusive until the worker has released its HID handle.
        let result = task.await;
        let stopped = stopped.get();
        if !stopped {
            window.destroy();
        }
        if self.window.upgrade().is_none() || self.dirty() {
            return;
        }
        let result = if stopped {
            Err(anyhow::anyhow!(tr("Suivi de l’appairage arrêté.")))
        } else {
            result.unwrap_or_else(|_| Err(anyhow::anyhow!(tr("Appairage interrompu."))))
        };
        match &result {
            Ok(mouse) => self.toast(&tf!("Souris appairée : {}", mouse.settings.model.name)),
            Err(_) if stopped => {
                self.toast(tr("Suivi arrêté. Le récepteur peut encore s’appairer."))
            }
            Err(error) => self.error(&format!("{error:#}")),
        }
        self.finish(result);
    }
}
