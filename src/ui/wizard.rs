use super::explain::system;
use super::*;

pub(super) fn present(app: &gtk::Application, prefs: Preferences) {
    let (window, _) = create(app, prefs);
    window.present();
}

pub(super) fn create(
    app: &gtk::Application,
    prefs: Preferences,
) -> (gtk::ApplicationWindow, gtk::Stack) {
    prefs.language.activate();
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Glisse")
        .default_width(796)
        .default_height(568)
        .build();
    window.set_titlebar(Some(&row(0)));
    window.add_css_class("studio");
    window.add_css_class("welcome");
    let animate = prefs.motion();
    if !animate {
        window.add_css_class("still");
    }
    if background::dark_theme(prefs.theme) {
        window.add_css_class("dark");
    }
    let root = row(0);
    window.set_child(Some(&root));
    let stage = column(0);
    stage.add_css_class("sidebar");
    stage.set_width_request(310);
    stage.append(&handle(&brand()));
    let art = Illustration::new();
    art.set_motion(animate);
    art.area.set_vexpand(true);
    stage.append(&art.area);
    stage.append(&gtk::Box::builder().height_request(75).build());
    root.append(&stage);

    let main = column(0);
    main.set_hexpand(true);
    main.add_css_class("panel");
    root.append(&main);
    let titlebar = row(0);
    titlebar.add_css_class("intro-bar");
    let blank = row(0);
    blank.set_hexpand(true);
    titlebar.append(&blank);
    let close = gtk::WindowControls::new(gtk::PackType::End);
    close.set_valign(Align::Center);
    close.set_decoration_layout(Some(":close"));
    titlebar.append(&close);
    main.append(&handle(&titlebar));
    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::SlideLeftRight)
        .transition_duration(if animate { 290 } else { 0 })
        .vexpand(true)
        .build();
    main.append(&stack);
    let locale = column(0);
    locale.add_css_class("intro-page");
    let welcome = label("", "intro-title");
    let prompt = label("", "intro-detail");
    locale.append(&welcome);
    locale.append(&prompt);
    let languages = column(8);
    let language = Rc::new(Cell::new(prefs.language));
    let next = button("");
    next.add_css_class("primary");
    next.add_css_class("intro-next");
    let mut group = None;
    for (i, name) in NAMES.iter().enumerate() {
        let lang = LANGUAGES[i];
        let pick = gtk::ToggleButton::new();
        pick.add_css_class("language");
        let line = row(10);
        let caption = label(name, "option-name");
        caption.set_mnemonic_widget(Some(&pick));
        caption.set_hexpand(true);
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.set_visible(false);
        line.append(&caption);
        line.append(&check);
        pick.set_child(Some(&line));
        if let Some(first) = &group {
            pick.set_group(Some(first));
        } else {
            group = Some(pick.clone());
        }
        pick.connect_toggled(glib::clone!(
            #[strong]
            language,
            #[weak]
            next,
            #[weak]
            welcome,
            #[weak]
            prompt,
            move |b| {
                check.set_visible(b.is_active());
                if b.is_active() {
                    lang.activate();
                    language.set(lang);
                    welcome.set_label(tr("Bienvenue"));
                    prompt.set_label(tr("Choisissez la langue de Glisse."));
                    next.set_label(tr("Continuer"));
                }
            }
        ));
        pick.set_active(lang == prefs.language);
        languages.append(&pick);
    }
    locale.append(&languages);
    let spacer = column(0);
    spacer.set_vexpand(true);
    locale.append(&spacer);
    locale.append(&next);
    stack.add_named(&locale, Some("language"));

    let options = column(0);
    options.add_css_class("intro-page");
    let heading = label("", "intro-title");
    let detail = label("", "intro-detail");
    detail.set_wrap(true);
    options.append(&heading);
    options.append(&detail);
    let controls = widgets::group();
    let tray = gtk::Switch::builder().active(prefs.tray).build();
    let alert = gtk::Switch::builder().active(prefs.low_battery).build();
    let auto = gtk::Switch::builder().active(prefs.auto_updates).build();
    controls.set_valign(Align::Start);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(190)
        .vexpand(true)
        .margin_bottom(14)
        .child(&controls)
        .build();
    options.append(&scroll);
    let footer = row(10);
    let back = button("");
    back.add_css_class("intro-next");
    let done = button("");
    done.add_css_class("primary");
    done.add_css_class("intro-next");
    done.set_hexpand(true);
    footer.append(&back);
    footer.append(&done);
    options.append(&footer);
    stack.add_named(&options, Some("options"));
    next.connect_clicked(glib::clone!(
        #[weak]
        stack,
        #[strong]
        art,
        #[strong]
        tray,
        #[strong]
        alert,
        #[strong]
        auto,
        #[weak]
        done,
        #[weak]
        back,
        move |_| {
            heading.set_label(tr("À votre façon"));
            detail.set_label(tr("Vous pourrez modifier ces choix dans les préférences."));
            while let Some(w) = controls.first_child() {
                controls.remove(&w);
            }
            controls.append(&system::TRAY.option(
                tr("Zone de notification"),
                tr("Garder Glisse dans la barre système après la fermeture."),
                &tray,
            ));
            controls.append(&separator());
            controls.append(&system::ALERT.option(
                tr("Batterie faible"),
                tr("Recevoir une alerte à 20 % lorsque Glisse est ouvert."),
                &alert,
            ));
            if crate::updates::configured() {
                controls.append(&separator());
                controls.append(&system::AUTO_UPDATE.option(
                    tr("Vérification automatique"),
                    tr("Une fois par jour pour Glisse. Vous décidez quand installer."),
                    &auto,
                ));
            }
            back.set_label(tr("Retour"));
            done.set_label(tr("Ouvrir Glisse"));
            stack.set_visible_child_name("options");
            art.turn(Page::Power, animate);
        }
    ));
    back.connect_clicked(glib::clone!(
        #[weak]
        stack,
        move |_| {
            stack.set_visible_child_name("language");
            art.turn(Page::Dpi, animate);
        }
    ));
    done.connect_clicked(glib::clone!(
        #[weak]
        window,
        #[weak]
        app,
        move |_| {
            let settings = Preferences {
                language: language.get(),
                onboarded: true,
                tray: tray.is_active(),
                hide_on_close: tray.is_active(),
                low_battery: alert.is_active(),
                auto_updates: auto.is_active(),
                ..prefs
            };
            if let Err(e) = settings.save() {
                gtk::AlertDialog::builder()
                    .message(tr("Échec de l’enregistrement"))
                    .detail(e.to_string())
                    .build()
                    .show(Some(&window));
                return;
            }
            launch(&app, settings, false);
            window.destroy();
        }
    ));
    (window, stack)
}
