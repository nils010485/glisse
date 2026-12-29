use super::explain::system;
use super::*;

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

const MAX_NAME: i32 = 32;
const MAX_PROFILE: u64 = 256 * 1024;
const MAX_LIBRARY: u64 = 4 * 1024 * 1024;

type Library = BTreeMap<String, Settings>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    name: String,
    settings: Settings,
}

fn check_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name == name.trim()
            && !name.chars().any(char::is_control)
            && name.chars().count() <= MAX_NAME as usize,
        tf!(
            "Choisissez un nom de 1 à {MAX_NAME} caractères, sur une seule ligne.",
            MAX_NAME = MAX_NAME
        )
    );
    Ok(())
}

fn read_json<T: DeserializeOwned>(path: &Path, limit: u64) -> Result<T> {
    let mut options = fs::File::options();
    #[cfg(unix)]
    options.custom_flags(nix::libc::O_NONBLOCK);
    let file = options.read(true).open(path)?;
    ensure!(
        file.metadata()?.is_file(),
        tr("Choisissez un fichier ordinaire.")
    );
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, tr("Fichier trop volumineux."));
    serde_json::from_slice(&bytes).context(tr("Fichier JSON invalide ou incompatible"))
}

fn write_json(path: &Path, value: &impl Serialize, limit: u64) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    ensure!(bytes.len() as u64 <= limit, tr("Fichier trop volumineux."));
    glib::file_set_contents_full(path, &bytes, glib::FileSetContentsFlags::CONSISTENT, 0o600)?;
    Ok(())
}

fn library_path() -> PathBuf {
    crate::preferences::directory().join("profiles.json")
}

fn library() -> Result<Library> {
    let path = library_path();
    if !path.try_exists()? {
        return Ok(Library::new());
    }
    let profiles: Library = read_json(&path, MAX_LIBRARY)?;
    for (name, settings) in &profiles {
        check_name(name)?;
        settings
            .validate()
            .with_context(|| tf!("Profil « {name} » invalide", name = name))?;
    }
    Ok(profiles)
}

fn commit(ui: &Rc<Studio>, profiles: &Library, message: &str) -> Result<()> {
    fs::create_dir_all(crate::preferences::directory())?;
    write_json(&library_path(), profiles, MAX_LIBRARY)
        .context(tr("Échec de l’enregistrement des profils"))?;
    ui.render();
    ui.toast(message);
    Ok(())
}

async fn save(ui: &Rc<Studio>, profile: Profile) -> Result<()> {
    let Profile { name, settings } = profile;
    check_name(&name)?;
    settings.validate()?;
    let mut profiles = library()?;
    if profiles.contains_key(&name) {
        let title = tf!("Remplacer le profil « {name} » ?", name = name);
        let detail = tr("Les réglages enregistrés sous ce nom seront remplacés.");
        if !ui.confirm(&title, detail, tr("Remplacer")).await {
            return Ok(());
        }
        profiles = library()?;
    }
    profiles.insert(name, settings);
    commit(ui, &profiles, tr("Profil enregistré"))
}

async fn choose_json(ui: &Studio, export: bool) -> Result<PathBuf> {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(tr("Profil Glisse (JSON)")));
    filter.add_suffix("json");
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
        .filters(&filters)
        .modal(true)
        .build();
    let parent = ui.window();
    let file = if export {
        dialog.set_title(tr("Exporter le profil"));
        dialog.set_initial_name(Some("glisse.json"));
        dialog.save_future(Some(&parent)).await?
    } else {
        dialog.set_title(tr("Importer un profil"));
        dialog.open_future(Some(&parent)).await?
    };
    let path = file.path().context(tr("Choisissez un fichier local."))?;
    ensure!(
        path != library_path(),
        tr("Choisissez un autre fichier que la bibliothèque.")
    );
    Ok(path)
}

fn on_click(
    ui: &Rc<Studio>,
    button: &gtk::Button,
    action: impl AsyncFn(&Rc<Studio>) -> Result<()> + 'static,
) {
    let action = Rc::new(action);
    button.connect_clicked(glib::clone!(
        #[weak]
        ui,
        move |_| {
            let action = action.clone();
            glib::spawn_future_local(async move {
                if let Err(error) = action(&ui).await {
                    match error
                        .downcast_ref::<glib::Error>()
                        .and_then(glib::Error::kind)
                    {
                        Some(gtk::DialogError::Dismissed | gtk::DialogError::Cancelled) => (),
                        _ => ui.error(&format!("{error:#}")),
                    }
                }
            });
        }
    ));
}

impl Studio {
    pub(super) fn profiles_page(self: &Rc<Self>, draft: &Draft) -> gtk::Box {
        let page = column(24);
        if draft.original.can_cycle_profile() {
            let onboard = system::ONBOARD.section(tr("Mémoire de la souris"));
            let body = group();
            let inner = padded(12);
            let profiles = row(8);
            profiles.set_homogeneous(true);
            for i in 0..PROFILE_COUNT {
                let profile = button(&tf!("Profil {}", i + 1));
                profile.add_css_class("slot");
                if i == draft.original.profile {
                    profile.add_css_class("selected");
                } else {
                    profile.set_sensitive(!self.dirty());
                    profile.connect_clicked(glib::clone!(
                        #[weak(rename_to = ui)]
                        self,
                        move |_| ui.switch_profile(i)
                    ));
                }
                profiles.append(&profile);
            }
            inner.append(&profiles);
            let hint = if self.dirty() {
                tr("Appliquez ou annulez les modifications avant de changer de profil.")
            } else {
                tr("Changer de profil active ses réglages sur la souris après confirmation.")
            };
            let note = label(hint, "subtitle");
            note.set_wrap(true);
            inner.append(&note);
            body.append(&inner);
            onboard.append(&body);
            page.append(&onboard);
        }
        let add = section(tr("Sauvegarder sur cet ordinateur"));
        let sources = group();
        let form = row(8);
        let name = gtk::Entry::builder()
            .placeholder_text(tr("Nom du profil"))
            .max_length(MAX_NAME)
            .width_chars(14)
            .build();
        let store = button(tr("Enregistrer"));
        store.add_css_class("primary");
        store.set_sensitive(false);
        name.connect_changed(glib::clone!(
            #[weak]
            store,
            move |entry| {
                store.set_sensitive(!entry.text().trim().is_empty());
            }
        ));
        name.connect_activate(glib::clone!(
            #[weak]
            store,
            move |_| {
                if store.is_sensitive() {
                    store.emit_clicked();
                }
            }
        ));
        form.append(&name);
        form.append(&store);
        let settings = draft.settings.clone();
        on_click(self, &store, async move |ui| {
            let name = name.text().trim().to_owned();
            let settings = settings.clone();
            save(ui, Profile { name, settings }).await
        });
        sources.append(&system::SAVE_PROFILE.option(
            tr("Réglages actuels"),
            tr("Modifications en attente incluses."),
            &form,
        ));
        sources.append(&separator());
        let import = button(tr("Importer…"));
        import.add_css_class("secondary");
        on_click(self, &import, async |ui| {
            let path = choose_json(ui, false).await?;
            let profile = gio::spawn_blocking(move || read_json(&path, MAX_PROFILE))
                .await
                .map_err(|_| anyhow::anyhow!(tr("Importation interrompue")))??;
            save(ui, profile).await
        });
        sources.append(&system::IMPORT_PROFILE.option(tr("Depuis un fichier JSON"), "", &import));
        add.append(&sources);
        page.append(&add);

        let library_section = system::LIBRARY.section(tr("Bibliothèque locale"));
        let list = group();
        let hint = match library() {
            Ok(profiles) if profiles.is_empty() => {
                let body = padded(6);
                body.append(&art::artwork(
                    include_bytes!("../../assets/library.svg"),
                    90,
                ));
                let heading = label(tr("Vos profils apparaîtront ici"), "option-name");
                heading.set_halign(Align::Center);
                body.append(&heading);
                let desc = label(
                    tr("Enregistrez les réglages actuels ou importez un profil."),
                    "subtitle",
                );
                desc.set_halign(Align::Center);
                desc.set_wrap(true);
                body.append(&desc);
                list.append(&body);
                library_section.append(&list);
                page.append(&library_section);
                return page;
            }
            Ok(profiles) => {
                for (name, settings) in profiles {
                    if list.first_child().is_some() {
                        list.append(&separator());
                    }
                    list.append(&self.profile_row(Profile { name, settings }));
                }
                library_section.append(&list);
                tr("Les réglages restent en brouillon jusqu’à ce que vous cliquiez sur « Appliquer ».")
                    .to_owned()
            }
            Err(error) => tf!(
                "Bibliothèque indisponible : {error:#}",
                error = format!("{error:#}")
            ),
        };
        let hint = label(&hint, "subtitle");
        hint.set_wrap(true);
        library_section.append(&hint);
        page.append(&library_section);
        page
    }

    fn profile_row(self: &Rc<Self>, profile: Profile) -> gtk::Box {
        let actions = row(8);
        let load = button(tr("Charger"));
        load.add_css_class("secondary");
        let export = icon_button("document-save-as-symbolic", tr("Exporter au format JSON"));
        let delete = icon_button("user-trash-symbolic", tr("Supprimer le profil"));
        delete.add_css_class("danger");
        actions.append(&load);
        actions.append(&export);
        actions.append(&delete);
        let s = &profile.settings;
        let info = format!(
            "{} DPI   /   {} Hz",
            pages::stage_name(s.stages[s.active]),
            s.rate
        );
        let line = option(&profile.name, &info, &actions);
        let profile = Rc::new(profile);
        let preset = profile.clone();
        on_click(self, &load, async move |ui| {
            let title = tf!("Charger le profil « {} » ?", preset.name);
            let detail = tr("Les modifications non appliquées seront perdues.");
            if !ui.dirty() || ui.confirm(&title, detail, tr("Charger")).await {
                ui.load_preset(preset.settings.clone());
            }
            Ok(())
        });
        let name = profile.name.clone();
        on_click(self, &delete, async move |ui| {
            let title = tf!("Supprimer le profil « {name} » ?", name = name);
            let detail = tr("Le brouillon et les réglages de la souris resteront inchangés.");
            if !ui.confirm(&title, detail, tr("Supprimer")).await {
                return Ok(());
            }
            let mut profiles = library()?;
            ensure!(profiles.remove(&name).is_some(), tr("Profil introuvable."));
            commit(ui, &profiles, tr("Profil supprimé"))
        });
        on_click(self, &export, async move |ui| {
            let path = choose_json(ui, true).await?;
            let data = (*profile).clone();
            gio::spawn_blocking(move || write_json(&path, &data, MAX_PROFILE))
                .await
                .map_err(|_| anyhow::anyhow!(tr("Exportation interrompue")))??;
            ui.toast(tr("Profil exporté"));
            Ok(())
        });
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_names() {
        assert!(check_name(&"é".repeat(MAX_NAME as usize)).is_ok());
        for name in [
            "",
            "  ",
            "Nom ",
            "a\0b",
            "a\nb",
            &"x".repeat(MAX_NAME as usize + 1),
        ] {
            assert!(check_name(name).is_err());
        }
    }

    #[test]
    fn bounded_json_preserves_previous_file_on_error() -> Result<()> {
        let path = std::env::temp_dir().join(format!("glisse-{}", glib::uuid_string_random()));
        write_json(&path, &123, 3)?;
        assert!(read_json::<u32>(&path, 2).is_err());
        assert!(write_json(&path, &1234, 3).is_err());
        assert_eq!(read_json::<u32>(&path, 3)?, 123);
        assert!(read_json::<Profile>(&path, MAX_PROFILE).is_err());
        // Only Unix guarantees that the replaced file stays readable through an open handle.
        #[cfg(unix)]
        let original = fs::File::open(&path)?;
        write_json(&path, &42, 3)?;
        #[cfg(unix)]
        assert_eq!(std::io::read_to_string(original)?, "123");
        assert_eq!(read_json::<u32>(&path, 3)?, 42);
        fs::remove_file(path)?;
        Ok(())
    }
}
