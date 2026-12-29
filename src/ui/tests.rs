use super::*;
use crate::i18n::Language;
use crate::preferences::Theme;

fn capture(window: &impl IsA<gtk::Window>, name: &str) {
    let delay = if name.starts_with("guide") || name == "motion-sync" {
        1550
    } else {
        380
    };
    glib::MainContext::default().block_on(glib::timeout_future(Duration::from_millis(delay)));
    let window = window.as_ref();
    let child = if window.is_modal() {
        window.clone().upcast()
    } else {
        window.child().unwrap()
    };
    snapshot(&child, name);
}

fn snapshot(child: &impl IsA<gtk::Widget>, name: &str) {
    let paint = gtk::WidgetPaintable::new(Some(child));
    let snapshot = gtk::Snapshot::new();
    paint.snapshot(&snapshot, child.width().into(), child.height().into());
    let node = snapshot
        .to_node()
        .unwrap_or_else(|| panic!("Rendu indisponible : {name}"));
    child
        .native()
        .unwrap()
        .renderer()
        .unwrap()
        .render_texture(&node, None)
        .save_to_png(format!("target/{name}.png"))
        .unwrap();
}

fn bottom(ui: &Studio) {
    let scroll = ui
        .body
        .visible_child()
        .unwrap()
        .downcast::<gtk::ScrolledWindow>()
        .unwrap();
    let adjustment = scroll.vadjustment();
    adjustment.set_value(adjustment.upper() - adjustment.page_size());
}

fn find<T: IsA<gtk::Widget>>(root: &impl IsA<gtk::Widget>, class: &str) -> Option<T> {
    if let Some(stack) = root.as_ref().downcast_ref::<gtk::Stack>() {
        return find(&stack.visible_child()?, class);
    }
    let mut child = root.first_child();
    while let Some(w) = child {
        if w.is_child_visible() {
            if w.is::<T>() && (class.is_empty() || w.has_css_class(class)) {
                return w.downcast().ok();
            }
            if let Some(found) = find(&w, class) {
                return Some(found);
            }
        }
        child = w.next_sibling();
    }
    None
}

fn disclosures(root: &impl IsA<gtk::Widget>) -> Vec<Button> {
    let mut buttons = Vec::new();
    let mut child = root.first_child();
    while let Some(w) = child {
        child = w.next_sibling();
        if !w.is_visible() || !w.is_child_visible() {
            continue;
        }
        if w.has_css_class("disclosure") {
            buttons.push(w.downcast::<Button>().unwrap());
        } else {
            buttons.extend(disclosures(&w));
        }
    }
    buttons
}

fn check_map(dialog: &gtk::Window, count: usize) {
    let area = find::<gtk::DrawingArea>(dialog, "diagram").unwrap();
    let click = area
        .observe_controllers()
        .iter::<glib::Object>()
        .find_map(|controller| controller.ok()?.downcast::<gtk::GestureClick>().ok())
        .unwrap();
    let overlay = area.parent().unwrap();
    let spots = [
        (-28., -62.),
        (28., -62.),
        (0., -70.),
        (-52., 1.),
        (-52., -29.),
        (0., 29.),
    ];
    for (i, (dx, dy)) in spots.into_iter().enumerate() {
        let x = f64::from(area.width()) / 2. + dx;
        let y = f64::from(area.height()) / 2. + dy;
        assert_eq!(
            overlay.pick(x, y, gtk::PickFlags::DEFAULT).as_ref(),
            Some(area.upcast_ref())
        );
        click.emit_by_name::<()>("released", &[&1, &x, &y]);
        let active = i.min(count - 1);
        assert_eq!(
            find::<Label>(dialog, "heading").unwrap().label(),
            tr(buttons::BUTTONS[active])
        );
        assert_eq!(find::<Button>(dialog, "guide-link").is_some(), active > 0);
    }
}

fn check_shells(window: &gtk::ApplicationWindow, ui: &Rc<Studio>) {
    use shell::Color::{Rose, White};

    let swatch = |name: &str| {
        let grid = find::<gtk::Grid>(&ui.shell.popover().unwrap(), "").unwrap();
        grid.observe_children()
            .iter::<glib::Object>()
            .map(|w| w.unwrap().downcast::<gtk::ToggleButton>().unwrap())
            .find(|pick| find::<Label>(pick, "").unwrap().label() == name)
            .unwrap()
    };
    ui.tab(Page::Dpi).set_active(true);
    ui.finish(Ok(Mouse::simulated()));
    assert!(ui.shell.is_visible() && swatch("Noir").is_active());
    ui.shell.popup();
    capture(window, "shell-black");
    let popover = ui.shell.popover().unwrap();
    assert!(popover.is_mapped());
    snapshot(&popover, "shell-picker");
    swatch("Rose").emit_clicked();
    assert_eq!(ui.illustration.color(), Rose);
    assert!(swatch("Rose").is_active() && !ui.dirty());
    capture(window, "shell-rose");
    ui.finish(Ok(Mouse::simulated_model([2, 85], 3)));
    assert_eq!(ui.connection.label(), tr("USB filaire"));
    assert!(swatch("Rose").is_active());
    ui.finish(Ok(Mouse::simulated_model([2, 88], 0)));
    assert_eq!(ui.illustration.color(), White);
    assert!(!ui.shell.is_visible());
    #[cfg(unix)]
    {
        use shell::Color::{Black, MetalPurple, MetalRed};

        ui.finish(Ok(Mouse::simulated_x1()));
        assert_eq!(ui.illustration.color(), Black);
        ui.shell.popup();
        swatch("Violet métallisé").emit_clicked();
        assert_eq!(ui.illustration.color(), MetalPurple);
        ui.shell.popup();
        capture(window, "shell-x1-purple");
        snapshot(&ui.shell.popover().unwrap(), "shell-x1-picker");
        swatch("Rouge métallisé").emit_clicked();
        assert_eq!(ui.illustration.color(), MetalRed);
        capture(window, "shell-x1-red");
        ui.finish(Ok(Mouse::simulated_x1()));
        assert!(swatch("Rouge métallisé").is_active() && !ui.dirty());
    }
    ui.finish(Ok(Mouse::simulated_model([2, 40], 5)));
    assert!(swatch("Noir").is_active());
    ui.tab(Page::Buttons).set_active(true);
    ui.illustration.point_to(Some(4));
    ui.shell.popup();
    swatch("Blanc").emit_clicked();
    assert_eq!(ui.illustration.color(), White);
    assert!(!ui.dirty());
    capture(window, "shell-z1");
    ui.guide.emit_clicked();
    let guide = modal(window);
    capture(&guide, "shell-z1-map");
    check_map(&guide, 6);
    guide.close();
    ui.finish(Ok(Mouse::simulated()));
    assert_eq!(ui.illustration.color(), Rose);
    ui.guide.emit_clicked();
    let guide = modal(window);
    capture(&guide, "shell-rose-map");
    check_map(&guide, 6);
    guide.close();
    let (fresh, reopened) = build(&window.application().unwrap(), ui.prefs.get());
    reopened.finish(Ok(Mouse::simulated_model([2, 40], 3)));
    assert_eq!(reopened.illustration.color(), White);
    reopened.finish(Ok(Mouse::simulated()));
    assert_eq!(reopened.illustration.color(), Rose);
    fresh.destroy();
    window.set_default_size(980, 640);
    ui.prefs.set(Preferences {
        theme: Theme::Light,
        ..ui.prefs.get()
    });
    ui.appearance();
    ui.tab(Page::Lighting).set_active(true);
    let settings = ui.draft.borrow().as_ref().unwrap().settings.clone();
    ui.shell.popup();
    swatch("Blanc").emit_clicked();
    capture(window, "shell-white-compact");
    assert!(window.height() <= 660 && ui.shell.is_mapped());
    assert_eq!(ui.draft.borrow().as_ref().unwrap().settings, settings);
    assert!(!ui.dirty());
}

fn check_diagrams(window: &gtk::ApplicationWindow, ui: &Rc<Studio>) {
    ui.prefs.set(Preferences {
        theme: Theme::Dark,
        animations: true,
        ..ui.prefs.get()
    });
    ui.appearance();
    ui.tab(Page::Buttons).set_active(true);
    ui.guide.emit_clicked();
    let dialog = modal(window);
    assert_eq!(dialog.title().as_deref(), Some("Guide des boutons"));
    capture(&dialog, "guide-boutons");
    let tabs = find::<Box>(&dialog, "segments").unwrap();
    let tab =
        |widget: Option<gtk::Widget>| widget.unwrap().downcast::<gtk::ToggleButton>().unwrap();
    tab(tabs.first_child().unwrap().next_sibling()).set_active(true);
    capture(&dialog, "guide-anti-rebond");
    assert_eq!(
        find::<Label>(&dialog, "tip-text").unwrap().label(),
        explain::actions::DEBOUNCE.description()
    );
    tab(tabs.last_child()).set_active(true);
    capture(&dialog, "guide-test");
    find::<Button>(&dialog, "guide-link")
        .unwrap()
        .emit_clicked();
    assert!(!dialog.is_visible());
    let test = modal(window);
    assert!(find::<gtk::SpinButton>(&test, "").is_some());
    test.close();
    assert!(!ui.dirty());
    ui.tab(Page::Performance).set_active(true);
    ui.guide.emit_clicked();
    let dialog = modal(window);
    let picker = find::<Box>(&dialog, "guide-picker").unwrap();
    let next = picker.last_child().unwrap().downcast::<Button>().unwrap();
    next.emit_clicked();
    capture(&dialog, "guide-motion-sync");
    assert_eq!(
        find::<Label>(&dialog, "tip-text").unwrap().label(),
        explain::sensor::SYNC.description()
    );
    dialog.close();
    let buttons = disclosures(&ui.body.visible_child().unwrap());
    assert_eq!(buttons.len(), 6);
    let sync = &buttons[1];
    let toggle = find::<gtk::Switch>(&ui.body, "").unwrap();
    let original = toggle.is_active();
    sync.emit_clicked();
    assert!(sync.has_css_class("open"));
    capture(window, "motion-sync");
    let diagram = find::<gtk::DrawingArea>(&ui.body, "diagram").unwrap();
    assert_eq!(diagram.height(), 128);
    if ui.motion() {
        find::<Button>(&ui.body, "replay").unwrap().emit_clicked();
    }
    assert_eq!(toggle.is_active(), original);
    assert!(!ui.dirty());
    toggle.set_active(!original);
    assert!(ui.dirty() && sync.has_css_class("open"));
    sync.emit_clicked();
    assert!(!sync.has_css_class("open") && ui.dirty());
    ui.cancel.emit_clicked();
    let rotation = disclosures(&ui.body.visible_child().unwrap())
        .pop()
        .unwrap();
    rotation.emit_clicked();
    capture(window, "schema-rotation");
    let scroll = ui.body.visible_child().unwrap();
    let panel = find::<Box>(&scroll, "explanation").unwrap();
    let bounds = panel.compute_bounds(&scroll).unwrap();
    assert!(bounds.y() >= 0. && bounds.y() + bounds.height() <= scroll.height() as f32 + 1.);
    rotation.emit_clicked();

    ui.tab(Page::Lighting).set_active(true);
    capture(window, "palettes");
    ui.prefs.set(Preferences {
        animations: false,
        ..ui.prefs.get()
    });
    ui.appearance();
    for (page, _) in PAGES {
        ui.tab(page).set_active(true);
        let buttons = disclosures(&ui.body.visible_child().unwrap());
        assert!(!buttons.is_empty(), "{}", ui.title.label());
        ui.guide.emit_clicked();
        let dialog = modal(window);
        assert!(find::<gtk::DrawingArea>(&dialog, "diagram").is_some());
        assert!(find::<Button>(&dialog, "replay").is_none());
        dialog.close();
        for button in buttons {
            button.emit_clicked();
            assert!(button.has_css_class("open"));
            assert!(find::<gtk::DrawingArea>(&ui.body, "diagram").is_some());
            assert!(find::<Button>(&ui.body, "replay").is_none());
            button.emit_clicked();
            assert!(!button.has_css_class("open") && !ui.dirty());
        }
    }
}

fn check_window_buttons(window: &gtk::ApplicationWindow, count: usize) {
    let controls = find::<gtk::WindowControls>(window, "").unwrap();
    let mut button = controls.first_child();
    let mut seen = 0;
    while let Some(w) = button {
        button = w.next_sibling();
        if w.is::<Button>() && w.is_visible() {
            assert!(w.height() > 0);
            assert_eq!(w.width(), w.height(), "{}", w.css_name());
            seen += 1;
        }
    }
    assert_eq!(seen, count);
}

fn modal(window: &gtk::ApplicationWindow) -> gtk::Window {
    gtk::Window::list_toplevels()
        .into_iter()
        .filter_map(|w| w.downcast::<gtk::Window>().ok())
        .find(|w| w.transient_for().as_ref() == Some(window.upcast_ref()) && w.is_visible())
        .unwrap()
}

#[test]
#[ignore = "Nécessite GTK et une A9 Pro Max ou GLISSE_TEST_DEVICE=sim ; aucune écriture matérielle"]
fn interface() {
    #[cfg(windows)]
    crate::windows::configure_fonts();
    gtk::init().unwrap();
    install_style();
    let app = gtk::Application::builder()
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>).unwrap();
    let prefs = Preferences {
        language: Language::Fr,
        theme: Theme::Light,
        tray: false,
        low_battery: false,
        ..Default::default()
    };
    let (welcome, stack) = wizard::create(&app, prefs);
    welcome.present();
    capture(&welcome, "bienvenue");
    check_window_buttons(&welcome, 1);
    let english = find::<gtk::ToggleButton>(&stack, "language")
        .unwrap()
        .next_sibling()
        .unwrap()
        .downcast::<gtk::ToggleButton>()
        .unwrap();
    english.set_active(true);
    let next = find::<Button>(&stack, "intro-next").unwrap();
    assert_eq!(next.label().as_deref(), Some("Continue"));
    next.emit_clicked();
    capture(&welcome, "welcome");
    assert_eq!(stack.visible_child_name().as_deref(), Some("options"));
    let tray_tip = find::<Button>(&stack, "disclosure").unwrap();
    tray_tip.emit_clicked();
    capture(&welcome, "welcome-diagram");
    tray_tip.emit_clicked();
    let (window, ui) = build(&app, prefs);
    welcome.destroy();
    if std::env::var("GLISSE_TEST_DEVICE").as_deref() == Ok("sim") {
        ui.finish(Ok(Mouse::simulated()));
        window.present();
    } else {
        let main = glib::MainLoop::new(None, false);
        let ready = ui.body.connect_sensitive_notify(glib::clone!(
            #[strong]
            main,
            move |body| {
                if body.is_sensitive() {
                    main.quit();
                }
            }
        ));
        ui.sync();
        window.present();
        main.run();
        ui.body.disconnect(ready);
    }
    assert!(
        ui.draft.borrow().is_some(),
        "{}",
        ui.connection_error.borrow()
    );
    capture(&window, "sensibilite");
    check_window_buttons(&window, 3);
    let stages = ui.draft.borrow().as_ref().unwrap().settings.stages.len();
    for dpi in [400., 800., 1600., 2400., 3200., 4800., 6400., 12800.]
        .into_iter()
        .skip(stages)
    {
        find::<Button>(&ui.body, "add-stage")
            .unwrap()
            .emit_clicked();
        find::<gtk::SpinButton>(&ui.body, "dpi")
            .unwrap()
            .set_value(dpi);
    }
    assert!(
        !find::<Button>(&ui.body, "add-stage")
            .unwrap()
            .is_sensitive()
    );
    capture(&window, "huit-paliers");
    if ui.tab(Page::Lighting).is_visible() {
        ui.tab(Page::Lighting).set_active(true);
        capture(&window, "huit-couleurs");
        ui.tab(Page::Dpi).set_active(true);
    }
    let first = find::<Button>(&ui.body, "stage").unwrap();
    first.emit_clicked();
    assert_eq!(ui.draft.borrow().as_ref().unwrap().settings.active, 0);
    find::<Button>(&ui.body, "remove-stage")
        .unwrap()
        .emit_clicked();
    assert_eq!(
        ui.draft.borrow().as_ref().unwrap().settings.stages.len(),
        crate::mouse::MAX_STAGES - 1
    );
    ui.cancel.emit_clicked();
    assert!(!ui.dirty());
    let spin = find::<gtk::SpinButton>(&ui.body, "dpi").unwrap();
    let old = spin.value();
    let scale = find::<gtk::Scale>(&ui.body, "precision").unwrap();
    spin.set_value(400.);
    scale.emit_move_slider(gtk::ScrollType::StepRight);
    assert_eq!(spin.value_as_int(), 450);
    assert!(
        find::<Button>(&ui.body, "selected")
            .unwrap()
            .tooltip_text()
            .unwrap()
            .contains("450")
    );
    scale.emit_move_slider(gtk::ScrollType::StepLeft);
    assert_eq!(spin.value_as_int(), 400);
    spin.set_value(if old == 800. { 1600. } else { 800. });
    assert!(ui.dirty() && ui.apply.is_sensitive());
    capture(&window, "modification");
    ui.cancel.emit_clicked();
    assert!(!ui.dirty());
    let link = find::<gtk::Switch>(&ui.body, "").unwrap();
    if link.is_active() {
        link.set_active(false);
    }
    let input = find::<gtk::SpinButton>(&ui.body, "dpi").unwrap();
    let before = ui.draft.borrow().as_ref().unwrap().settings.clone();
    let index = before.active;
    let new_x = if old == 900. { 800 } else { 900 };
    input.set_text(&new_x.to_string());
    input.update();
    let now = ui.draft.borrow().as_ref().unwrap().settings.stages[index];
    assert_eq!(now.x, new_x);
    assert_eq!(now.y, before.stages[index].y);
    capture(&window, "axes");
    assert_eq!(
        find::<gtk::SpinButton>(&ui.body, "dpi")
            .unwrap()
            .value_as_int(),
        i32::from(new_x)
    );
    ui.cancel.emit_clicked();
    ui.guide.emit_clicked();
    let dialog = modal(&window);
    capture(&dialog, "guide");
    dialog.close();
    let mut tabs = Vec::new();
    let mut child = ui.nav.first_child();
    while let Some(w) = child {
        child = w.next_sibling();
        if let Ok(b) = w.downcast::<gtk::ToggleButton>() {
            tabs.push(b);
        }
    }
    for (i, name) in [
        "performances",
        "boutons",
        "macros",
        "profils",
        "batterie",
        "eclairage",
        "mises-a-jour",
        "preferences",
    ]
    .iter()
    .enumerate()
    {
        if i == 4 {
            ui.prefs.set(Preferences {
                low_battery: true,
                ..prefs
            });
        }
        if !tabs[i + 1].is_visible() {
            continue;
        }
        tabs[i + 1].set_active(true);
        capture(&window, name);
        match ui.page.get() {
            Page::Performance => {
                let toggle = find::<gtk::Switch>(&ui.body, "").unwrap();
                toggle.set_active(!toggle.is_active());
                assert!(ui.dirty());
                ui.cancel.emit_clicked();
                ui.guide.emit_clicked();
                let dialog = modal(&window);
                capture(&dialog, "guide-capteur");
                dialog.close();
                ui.calibrate();
                let dialog = modal(&window);
                capture(&dialog, "calibrage");
                dialog.close();
            }
            Page::Buttons => {
                assert!(!find::<Button>(&ui.body, "assign").unwrap().is_sensitive());
                ui.guide.emit_clicked();
                let guide = modal(&window);
                capture(&guide, "guide-boutons-clair");
                check_map(&guide, 6);
                let left = find::<gtk::ToggleButton>(&guide, "map-key").unwrap();
                left.set_active(true);
                assert!(find::<Button>(&guide, "guide-link").is_none());
                let rear = left
                    .parent()
                    .unwrap()
                    .last_child()
                    .unwrap()
                    .downcast::<gtk::ToggleButton>()
                    .unwrap();
                rear.set_active(true);
                assert!(!ui.dirty());
                find::<Button>(&guide, "guide-link").unwrap().emit_clicked();
                assert!(!guide.is_visible());
                let dialog = modal(&window);
                let categories = find::<Box>(&dialog, "segments").unwrap();
                let key_tab = categories
                    .first_child()
                    .unwrap()
                    .next_sibling()
                    .unwrap()
                    .downcast::<gtk::ToggleButton>()
                    .unwrap();
                key_tab.set_active(true);
                capture(&dialog, "raccourci");
                let key_help = find::<Button>(&dialog, "disclosure").unwrap();
                key_help.emit_clicked();
                capture(&dialog, "schema-raccourci");
                assert!(!ui.dirty());
                key_help.emit_clicked();
                let choose = find::<Button>(&dialog, "primary").unwrap();
                if choose.is_sensitive() {
                    choose.emit_clicked();
                    assert_eq!(
                        ui.draft.borrow().as_ref().unwrap().settings.buttons[3],
                        crate::mouse::actions::SHORTCUT
                    );
                    ui.cancel.emit_clicked();
                } else {
                    dialog.close();
                }
                ui.click_test();
                let dialog = modal(&window);
                capture(&dialog, "test-clics");
                find::<Button>(&dialog, "disclosure")
                    .unwrap()
                    .emit_clicked();
                capture(&dialog, "schema-clics");
                dialog.close();
            }
            Page::Lighting => {
                let input = find::<gtk::Entry>(&ui.body, "").unwrap();
                let active = ui.draft.borrow().as_ref().unwrap().settings.active;
                input.set_text("#C28ED3");
                assert!(ui.dirty());
                assert_eq!(
                    ui.draft
                        .borrow()
                        .as_ref()
                        .unwrap()
                        .settings
                        .lighting
                        .color(active),
                    Some([0xc2, 0x8e, 0xd3])
                );
                let first = find::<gtk::ToggleButton>(&ui.body, "color-key").unwrap();
                if let Some(other) = first.next_sibling().and_downcast::<gtk::ToggleButton>() {
                    other.set_active(true);
                    assert_eq!(ui.draft.borrow().as_ref().unwrap().settings.active, active);
                }
                capture(&window, "couleur-modifiee");
                ui.cancel.emit_clicked();
            }
            Page::Updates => {
                let app = find::<Box>(&ui.body, "app-update").unwrap();
                assert!(disclosures(&app).is_empty());
                assert_eq!(
                    find::<gtk::LinkButton>(&app, "").is_some(),
                    !crate::updates::configured()
                );
                ui.updates.showcase();
                ui.render();
                capture(&window, "mise-a-jour-disponible");
                let notes = find::<Button>(&ui.body, "flat").unwrap();
                notes.emit_clicked();
                let dialog = modal(&window);
                capture(&dialog, "versions");
                dialog.close();
                if std::env::var("GLISSE_TEST_DEVICE").as_deref() == Ok("sim") {
                    ui.updates
                        .verified(&ui.draft.borrow().as_ref().unwrap().original);
                    ui.render();
                    capture(&window, "firmware");
                    ui.pairing_button().emit_clicked();
                    glib::MainContext::default()
                        .block_on(glib::timeout_future(Duration::from_millis(100)));
                    let dialog = modal(&window);
                    capture(&dialog, "appairage");
                    dialog.close();
                    glib::MainContext::default()
                        .block_on(glib::timeout_future(Duration::from_millis(100)));
                    assert!(!ui.maintenance_busy.get());
                }
            }
            Page::Power => {
                let test = find::<Button>(&ui.body, "test-alert").unwrap();
                assert!(test.is_sensitive());
                ui.prefs.set(prefs);
            }
            Page::Macros => {
                ui.macro_editor(0, vec![]);
                let dialog = modal(&window);
                capture(&dialog, "editeur");
                let steps = find::<Button>(&dialog, "disclosure").unwrap();
                steps.emit_clicked();
                capture(&dialog, "schema-editeur");
                steps.emit_clicked();
                let record = find::<gtk::ToggleButton>(&dialog, "").unwrap();
                record.set_active(true);
                let ok = find::<Button>(&dialog, "primary").unwrap();
                assert!(!ok.is_sensitive());
                record.set_active(false);
                let add = find::<Button>(&dialog, "icon").unwrap();
                add.emit_clicked();
                let list = find::<gtk::ListBox>(&dialog, "sequence").unwrap();
                assert!(list.row_at_index(1).is_some());
                capture(&dialog, "sequence");
                ok.emit_clicked();
                assert!(matches!(
                    ui.draft.borrow().as_ref().unwrap().settings.bindings.macros[0],
                    crate::mouse::actions::Slot::Known(_)
                ));
                ui.cancel.emit_clicked();
            }
            _ => (),
        }
    }
    ui.prefs.set(Preferences {
        theme: Theme::Dark,
        ..prefs
    });
    ui.appearance();
    tabs[0].set_active(true);
    capture(&window, "sombre");
    for (lang, name, title) in [
        (Language::En, "english", "Sensitivity"),
        (Language::Es, "espanol", "Sensibilidad"),
    ] {
        ui.prefs.set(Preferences {
            language: lang,
            ..ui.prefs.get()
        });
        lang.activate();
        ui.relabel();
        assert_eq!(ui.title.label(), title);
        let popup = ui.shell.popover().unwrap();
        let shell_title = find::<Label>(&popup, "heading").unwrap();
        assert_eq!(
            shell_title.label(),
            if lang == Language::En {
                "Shell color"
            } else {
                "Color de la carcasa"
            }
        );
        capture(&window, name);
        for (i, tab) in tabs.iter().enumerate().skip(1) {
            if !tab.is_visible() {
                continue;
            }
            tab.set_active(true);
            capture(&window, &format!("{name}-{i}"));
            if ui.page.get() == Page::Buttons {
                ui.guide.emit_clicked();
                let guide = modal(&window);
                capture(&guide, &format!("guide-{name}"));
                assert_eq!(guide.title().as_deref(), Some(tr("Guide des boutons")));
                assert!(guide.width() <= 570 && guide.height() <= 530);
                guide.close();
            }
            assert!(window.width() <= 1100, "Vue trop large : {name}-{i}");
        }
        tabs[0].set_active(true);
    }
    Language::En.activate();
    ui.prefs.set(Preferences {
        language: Language::En,
        theme: Theme::Light,
        ..prefs
    });
    ui.appearance();
    ui.relabel();
    capture(&window, "english-light");
    tabs[2].set_active(true);
    capture(&window, "english-buttons");
    tabs[0].set_active(true);
    ui.finish(Ok(Mouse::simulated_model([2, 88], 0)));
    assert_eq!(ui.product.label(), "A9 SE NK");
    assert!(find::<gtk::Switch>(&ui.body, "").is_none());
    let rate = find::<Box>(&ui.body, "rate").unwrap();
    assert!(!rate.last_child().unwrap().is_sensitive());
    let input = find::<gtk::SpinButton>(&ui.body, "dpi").unwrap();
    input.emit_change_value(gtk::ScrollType::StepForward);
    assert_eq!(input.value_as_int(), 500);
    assert_eq!(
        ui.draft.borrow().as_ref().unwrap().settings.stages[0],
        crate::mouse::Dpi { x: 500, y: 500 }
    );
    ui.cancel.emit_clicked();

    for (id, link, name, start, end) in [
        ([2, 38], 1, "X1 Pro", 30000, 30100),
        ([2, 42], 5, "F1 Ultimate", 10000, 10050),
        ([1, 58], 3, "F1 V3 Extreme +", 40000, 40002),
    ] {
        ui.finish(Ok(Mouse::simulated_model(id, link)));
        assert_eq!(ui.product.label(), name);
        assert_eq!(ui.profile.is_sensitive(), id == [1, 58]);
        let input = find::<gtk::SpinButton>(&ui.body, "dpi").unwrap();
        input.set_value(start.into());
        input.emit_change_value(gtk::ScrollType::StepForward);
        assert_eq!(input.value_as_int(), end);
        input.emit_change_value(gtk::ScrollType::StepBackward);
        assert_eq!(input.value_as_int(), start);
        ui.cancel.emit_clicked();
        if id == [2, 38] {
            ui.tab(Page::Lighting).set_active(true);
            capture(&window, "rgb");
            let modes = find::<Box>(&ui.body, "segments").unwrap();
            let off = modes
                .first_child()
                .unwrap()
                .downcast::<gtk::ToggleButton>()
                .unwrap();
            off.set_active(true);
            assert!(
                !ui.draft
                    .borrow()
                    .as_ref()
                    .unwrap()
                    .settings
                    .lighting
                    .dpi
                    .unwrap()
                    .enabled
            );
            capture(&window, "rgb-off");
            ui.cancel.emit_clicked();
            tabs[0].set_active(true);
        }
        if id == [2, 42] {
            let lift = find::<gtk::DropDown>(&ui.body, "").unwrap();
            lift.set_selected(10);
            assert_eq!(ui.draft.borrow().as_ref().unwrap().settings.lift, 11);
            ui.cancel.emit_clicked();
            capture(&window, "english-f1");
            ui.tab(Page::Buttons).set_active(true);
            ui.guide.emit_clicked();
            let guide = modal(&window);
            capture(&guide, "guide-f1");
            check_map(&guide, 5);
            guide.close();
            tabs[0].set_active(true);
        }
    }
    assert!(!ui.battery.is_visible());
    ui.tab(Page::Buttons).set_active(true);
    capture(&window, "english-f1-buttons");
    ui.finish(Ok(Mouse::simulated_f1()));
    capture(&window, "fast-trigger");
    let topics = explain::topics(&ui.body.visible_child().unwrap());
    assert!(!topics.iter().any(|(name, _)| name == tr("Anti-rebond")));
    assert_eq!(
        topics
            .iter()
            .filter(|(name, _)| name == tr("Déclenchement rapide (Fast Trigger)"))
            .count(),
        1
    );
    bottom(&ui);
    capture(&window, "bhop");
    let filter = find::<gtk::Scale>(&ui.body, "").unwrap();
    filter.set_value(417.);
    assert_eq!(
        ui.draft.borrow().as_ref().unwrap().settings.tuning.bhop_ms,
        Some(420)
    );
    ui.cancel.emit_clicked();
    ui.tab(Page::Power).set_active(true);
    capture(&window, "endurance");
    ui.tab(Page::Performance).set_active(true);
    capture(&window, "fps13k");
    bottom(&ui);
    capture(&window, "tracking");
    ui.guide.emit_clicked();
    let guide = modal(&window);
    capture(&guide, "guide-performance");
    guide.close();
    tabs[0].set_active(true);
    ui.prefs.set(Preferences {
        language: prefs.language,
        ..ui.prefs.get()
    });
    prefs.language.activate();
    ui.relabel();
    assert!(!ui.dirty());
    ui.finish(Err(anyhow::anyhow!(
        "Branchez votre souris ATK ou son récepteur USB."
    )));
    assert_eq!(ui.product.label(), "ATK");
    assert!(!ui.shell.is_visible());
    assert!(!ui.apply.is_sensitive() && ui.refresh.is_sensitive());
    capture(&window, "deconnecte");
    ui.tab(Page::Buttons).set_active(true);
    ui.guide.emit_clicked();
    let offline = modal(&window);
    assert!(find::<gtk::ToggleButton>(&offline, "map-key").is_some());
    assert!(find::<Button>(&offline, "guide-link").is_none());
    offline.close();
    ui.updates
        .extra_receiver
        .replace(Some(crate::firmware::Target::simulated_receiver()));
    ui.tab(Page::Updates).set_active(true);
    ui.present_status(None);
    assert!(ui.connection.label().contains("2.00"));
    assert!(find::<Button>(&ui.body, "pair").is_some());
    assert!(find::<Button>(&ui.body, "primary").is_some());
    capture(&window, "recepteur-seul");
    window.set_default_size(980, 640);
    ui.prefs.set(Preferences {
        animations: false,
        ..prefs
    });
    ui.appearance();
    ui.finish(Ok(Mouse::simulated()));
    ui.tab(Page::Lighting).set_active(true);
    capture(&window, "compact");
    assert!(window.height() <= 660);
    let nav = ui
        .nav
        .ancestor(gtk::ScrolledWindow::static_type())
        .unwrap()
        .downcast::<gtk::ScrolledWindow>()
        .unwrap();
    let scroll = nav.vadjustment();
    assert!(
        scroll.page_size() >= scroll.upper(),
        "Navigation clipped: {} / {}",
        scroll.page_size(),
        scroll.upper()
    );
    assert!(!ui.motion());
    window.set_default_size(1100, 760);
    check_diagrams(&window, &ui);
    // The swatches save immediately. Only exercise writes in a fresh test config.
    if std::env::var("GLISSE_TEST_DEVICE").as_deref() == Ok("sim")
        && glib::user_config_dir().starts_with(std::env::temp_dir())
        && !crate::preferences::directory().join("shells").exists()
    {
        check_shells(&window, &ui);
    }
    #[cfg(unix)]
    {
        ui.tab(Page::Macros).set_active(true);
        ui.finish(Ok(Mouse::simulated_x1()));
        assert!(ui.page.get() == Page::Dpi);
        assert_eq!(ui.product.label(), "X1");
        assert!(!ui.tab(Page::Macros).is_visible());
        assert!(!ui.tab(Page::Profiles).is_visible());
        assert_eq!(
            find::<gtk::SpinButton>(&ui.body, "dpi").unwrap().value(),
            800.
        );
        capture(&window, "x1");
        ui.tab(Page::Buttons).set_active(true);
        assert!(find::<Button>(&ui.body, "assign").is_none());
        ui.tab(Page::Updates).set_active(true);
        assert!(find::<Button>(&ui.body, "pair").is_none());
        ui.finish(Ok(Mouse::simulated()));
        assert!(ui.tab(Page::Macros).is_visible());
        assert!(ui.tab(Page::Profiles).is_visible());
    }
    window.destroy();
}
