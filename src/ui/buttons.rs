mod recording;

use super::explain::{Guide, actions};
use super::*;
use crate::mouse::{ACTIONS, Action, actions::*};

pub(super) const BUTTONS: [&str; 6] = [
    "Clic gauche",
    "Clic droit",
    "Clic de la molette",
    "Latéral arrière",
    "Latéral avant",
    "Sous la souris",
];

pub(super) fn can_assign(s: &Settings, i: usize) -> bool {
    i > 0 && i < s.model.button_count() && s.buttons[0] == [1, 1, 0]
}

fn picker<T: Copy + PartialEq>(list: &[(T, &str)], active: T) -> gtk::DropDown {
    let names = list.iter().map(|p| tr(p.1)).collect::<Vec<_>>();
    let dd = gtk::DropDown::from_strings(&names);
    dd.set_enable_search(list.len() > 10);
    dd.set_selected(list.iter().position(|(id, _)| *id == active).unwrap_or(0) as u32);
    dd.set_valign(Align::Center);
    dd
}

fn spin(min: u16, max: u16, value: u16) -> gtk::SpinButton {
    let input = gtk::SpinButton::with_range(min.into(), max.into(), 1.);
    input.set_numeric(true);
    input.set_value(value.into());
    input.set_width_chars(if max > 999 { 5 } else { 3 });
    input.set_valign(Align::Center);
    input
}

impl Studio {
    pub(super) fn sheet(&self, title: &str, width: i32) -> gtk::Window {
        let parent = self.window();
        let window = gtk::Window::builder()
            .transient_for(&parent)
            .modal(true)
            .destroy_with_parent(true)
            .default_width(width)
            .title(title)
            .build();
        window.add_css_class("studio");
        window.add_css_class("sheet");
        if parent.has_css_class("dark") {
            window.add_css_class("dark");
        }
        if !self.motion() {
            window.add_css_class("still");
        }
        window
    }

    fn assignments(self: &Rc<Self>, s: &Settings) -> Box {
        let bindings = section(tr("Affectations"));
        let list = group();
        for (i, title) in BUTTONS[..s.model.button_count()].iter().enumerate() {
            let description = s.bindings.label(i, s.buttons[i]);
            let assign = button("");
            let side = row(10);
            let name = label(&description, "binding-name");
            name.set_max_width_chars(28);
            name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            side.append(&name);
            let icon = if i == 0 {
                "system-lock-screen-symbolic"
            } else {
                "go-next-symbolic"
            };
            let arrow = gtk::Image::from_icon_name(icon);
            arrow.set_pixel_size(14);
            side.append(&arrow);
            assign.set_child(Some(&side));
            assign.set_sensitive(can_assign(s, i));
            assign.add_css_class("assign");
            assign.set_tooltip_text(Some(if i == 0 {
                tr("Clic principal protégé")
            } else {
                tr("Modifier l’affectation")
            }));
            assign.connect_clicked(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| ui.assignment(i)
            ));
            if i != 0 {
                list.append(&separator());
            }
            let line = actions::BINDINGS[i]
                .with_guide(Guide::Bindings)
                .leading_option(tr(title), "", &assign, &art::binding(i));
            if let Some(header) = line.first_child() {
                header.add_css_class("binding-line");
            }
            let hover = gtk::EventControllerMotion::new();
            hover.connect_enter(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_, _, _| ui.illustration.point_to(Some(i))
            ));
            hover.connect_leave(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| ui.illustration.point_to(None)
            ));
            line.add_controller(hover);
            list.append(&line);
        }
        bindings.append(&list);
        bindings
    }

    pub(super) fn buttons_page(self: &Rc<Self>, s: &Settings) -> Box {
        let page = column(24);
        if s.model != crate::mouse::models::X1 {
            page.append(&self.assignments(s));
        }
        let response = section(tr("Réponse des clics"));
        let panel = group();
        if s.model.id != [1, 63] {
            let mut delays = vec![0, 1, 2, 4, 8, 15, 20];
            delays.retain(|v| *v >= s.model.min_debounce());
            if !delays.contains(&s.debounce) {
                delays.push(s.debounce);
                delays.sort();
            }
            let names = delays.iter().map(|n| format!("{n} ms")).collect::<Vec<_>>();
            let chosen = delays.iter().position(|v| *v == s.debounce).unwrap();
            let debounce = choices(
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
                chosen,
                glib::clone!(
                    #[weak(rename_to = ui)]
                    self,
                    move |i| ui.edit(|s| s.debounce = delays[i])
                ),
            );
            panel.append(&actions::DEBOUNCE.option(
                tr("Anti-rebond"),
                tr("Un délai court peut provoquer des doubles clics involontaires."),
                &debounce,
            ));
            panel.append(&separator());
        }
        let test = button(tr("Tester…"));
        test.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.click_test()
        ));
        panel.append(&actions::CLICK_TEST.with_guide(Guide::ClickTest).option(
            tr("Test des boutons"),
            tr("Compter les clics, mesurer les intervalles et vérifier la molette."),
            &test,
        ));
        response.append(&panel);
        page.append(&response);
        self.tuning_controls(&page, s);
        self.turn_controls(&page, s);
        page
    }

    fn turn_controls(self: &Rc<Self>, page: &Box, s: &Settings) {
        let Some(turn) = s.turn else {
            return;
        };
        let section = section(tr("Rotation rapide"));
        let card = group();
        let direction = segments(
            &[tr("Vers la gauche"), tr("Vers la droite")],
            usize::from(!turn.left),
            glib::clone!(
                #[weak(rename_to=ui)]
                self,
                move |index| ui.edit(|s| {
                    if let Some(t) = &mut s.turn {
                        t.left = index == 0;
                    }
                })
            ),
        );
        let enabled = s.buttons.iter().any(|b| b[0] == 12);
        let hint = if enabled {
            ""
        } else {
            tr("Affectez la rotation rapide à un bouton pour activer ce geste.")
        };
        card.append(
            &actions::TURN_DIRECTION
                .with_guide(Guide::Title("Rotation rapide"))
                .option(tr("Direction"), hint, &direction),
        );
        card.append(&separator());
        let count = spin(100, 6000, turn.count);
        count.connect_value_changed(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |input| ui.edit(|s| {
                if let Some(t) = &mut s.turn {
                    t.count = input.value_as_int() as u16;
                }
            })
        ));
        card.append(&actions::TURN_AMOUNT.option(
            tr("Amplitude"),
            tr("Nombre de pas envoyés par la souris. L’angle dépend de la sensibilité du jeu."),
            &count,
        ));
        card.append(&separator());
        let duration = spin(100, 1000, turn.duration);
        duration.connect_value_changed(glib::clone!(
            #[weak(rename_to=ui)]
            self,
            move |input| ui.edit(|s| {
                if let Some(t) = &mut s.turn {
                    t.duration = input.value_as_int() as u16;
                }
            })
        ));
        let timer = row(8);
        timer.append(&duration);
        timer.append(&label("ms", "detail"));
        card.append(&actions::TURN_DURATION.option(
            tr("Durée"),
            tr("Un délai court accélère la rotation."),
            &timer,
        ));
        section.append(&card);
        page.append(&section);
    }

    pub(super) fn assignment(self: &Rc<Self>, index: usize) {
        let draft = self.draft.borrow();
        let Some(d) = draft.as_ref() else {
            return;
        };
        let s = &d.settings;
        if !can_assign(s, index) || self.busy.get() || self.maintenance_busy.get() {
            return;
        }
        let code = s.buttons[index];
        let previous = &s.bindings.shortcuts[index];
        let window = self.sheet(tr(BUTTONS[index]), 580);
        window.set_default_height(490);
        let content = padded(18);
        let stack = gtk::Stack::builder()
            .vhomogeneous(false)
            .valign(Align::Start)
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(if self.motion() { 150 } else { 0 })
            .build();
        let actions: Vec<_> = ACTIONS
            .iter()
            .chain(EXTRA_ACTIONS)
            .copied()
            .filter(|(a, _)| match a[0] {
                4 => false,
                9 => d.original.can_cycle_profile(),
                12 => s.turn.is_some() && (code[0] == 12 || !s.buttons.iter().any(|b| b[0] == 12)),
                _ => true,
            })
            .collect();
        let normal = picker(&actions, code);
        let standard = group();
        standard.append(&actions::MOUSE_ACTION.option(tr("Action"), "", &normal));
        stack.add_named(&standard, Some("0"));
        let (key, modifiers) = if let Slot::Known(Shortcut::Keyboard { key, modifiers }) = previous
        {
            (*key, modifiers.clone())
        } else {
            (4, vec![])
        };
        let keyboard = group();
        let key_menu = picker(KEYS, key);
        keyboard.append(&actions::KEY.option(
            tr("Touche"),
            tr("Position physique sur un clavier US."),
            &key_menu,
        ));
        keyboard.append(&separator());
        let modifier_row = row(5);
        let modifier_buttons: Vec<_> = MODIFIERS
            .iter()
            .map(|(code, name)| {
                let toggle = gtk::ToggleButton::with_label(tr(name));
                toggle.set_active(modifiers.contains(code));
                modifier_row.append(&toggle);
                toggle
            })
            .collect();
        keyboard.append(&actions::MODIFIERS.option(
            tr("Modificateurs"),
            tr("Deux au maximum."),
            &modifier_row,
        ));
        stack.add_named(&keyboard, Some("1"));
        let media = group();
        let media_menu = picker(
            MEDIA,
            match previous {
                Slot::Known(Shortcut::Media(code)) => *code,
                _ => 0xcd,
            },
        );
        media.append(&actions::MEDIA.option(tr("Commande"), "", &media_menu));
        stack.add_named(&media, Some("2"));
        let burst = group();
        let (ms, count) = if let [4, ms, count] = code {
            (ms, count)
        } else {
            (50, 2)
        };
        let repeats = picker(
            &[
                (0, tr("Pendant le maintien")),
                (1, tr("Un clic")),
                (2, tr("Double clic")),
                (3, tr("Triple clic")),
            ],
            count,
        );
        let interval = spin(3, 255, ms.into());
        burst.append(&actions::BURST.option(tr("Répétition"), "", &repeats));
        burst.append(&separator());
        burst.append(&actions::INTERVAL.option(
            tr("Intervalle en ms"),
            tr("Temps entre deux clics gauches."),
            &interval,
        ));
        stack.add_named(&burst, Some("3"));
        let macros = group();
        let slots: Vec<_> = s
            .bindings
            .macros
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| matches!(slot, Slot::Known(_)).then_some(i as u8))
            .collect();
        let names: Vec<_> = slots.iter().map(|slot| tf!("Macro {}", slot + 1)).collect();
        let macro_choice =
            gtk::DropDown::from_strings(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let (slot, mode) = if let [6, slot, mode] = code {
            (slot, mode)
        } else {
            (0, 1)
        };
        macro_choice.set_selected(slots.iter().position(|v| *v == slot).unwrap_or(0) as u32);
        let mut modes = MACRO_MODES.to_vec();
        modes.push((0, tr("Nombre de répétitions")));
        let mode_choice = picker(
            &modes,
            if (2..=MAX_LOOPS).contains(&mode) {
                0
            } else {
                mode
            },
        );
        let loops = spin(2, MAX_LOOPS.into(), mode.clamp(2, MAX_LOOPS).into());
        let loops_line = actions::LOOPS.option(tr("Répétitions"), "", &loops);
        loops_line.set_visible(mode_choice.selected() == MACRO_MODES.len() as u32);
        mode_choice.connect_selected_notify(glib::clone!(
            #[weak]
            loops_line,
            move |dd| loops_line.set_visible(dd.selected() as usize == MACRO_MODES.len())
        ));
        if slots.is_empty() {
            macros.append(&option(
                tr("Aucune macro"),
                tr("Créez une séquence dans la rubrique Macros."),
                &row(0),
            ));
        } else {
            macros.append(&actions::MACRO_CHOICE.option(tr("Séquence"), "", &macro_choice));
            macros.append(&separator());
            macros.append(&actions::PLAYBACK.option(tr("Lecture"), "", &mode_choice));
            macros.append(&loops_line);
        }
        stack.add_named(&macros, Some("4"));
        let selected = match code[0] {
            5 if matches!(previous, Slot::Known(Shortcut::Media(_))) => 2,
            5 => 1,
            4 => 3,
            6 => 4,
            _ => 0,
        };
        let ok = button(tr("Choisir"));
        ok.add_css_class("primary");
        let unavailable = matches!(previous, Slot::Unknown(_));
        let empty = slots.is_empty();
        let select = glib::clone!(
            #[weak]
            stack,
            #[weak]
            ok,
            move |i: usize| {
                stack.set_visible_child_name(&i.to_string());
                ok.set_sensitive(!(empty && i == 4 || unavailable && (i == 1 || i == 2)));
            }
        );
        select(selected);
        let category = segments(
            &[
                tr("Souris"),
                tr("Clavier"),
                tr("Média"),
                tr("Rafale"),
                tr("Macro"),
            ],
            selected,
            select,
        );
        content.append(&category);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(150)
            .vexpand(true)
            .child(&stack)
            .build();
        content.append(&scroll);
        if unavailable {
            content.append(&label(
                tr("Le raccourci existant est protégé car son format est inconnu."),
                "subtitle",
            ));
        }
        let footer = row(10);
        footer.set_halign(Align::End);
        footer.append(&cancel(&window));
        footer.append(&ok);
        content.append(&footer);
        ok.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[weak]
            window,
            #[weak]
            stack,
            move |_| {
                let mut shortcut = None;
                let action: Action = match stack.visible_child_name().as_deref() {
                    Some("1") => {
                        let modifiers = modifier_buttons
                            .iter()
                            .enumerate()
                            .filter_map(|(i, b)| b.is_active().then_some(MODIFIERS[i].0))
                            .collect();
                        shortcut = Some(Shortcut::Keyboard {
                            modifiers,
                            key: KEYS[key_menu.selected() as usize].0,
                        });
                        SHORTCUT
                    }
                    Some("2") => {
                        shortcut = Some(Shortcut::Media(MEDIA[media_menu.selected() as usize].0));
                        SHORTCUT
                    }
                    Some("3") => [4, interval.value_as_int() as u8, repeats.selected() as u8],
                    Some("4") => {
                        let Some(&slot) = slots.get(macro_choice.selected() as usize) else {
                            return;
                        };
                        let mode = modes[mode_choice.selected() as usize].0;
                        [
                            6,
                            slot,
                            if mode == 0 {
                                loops.value_as_int() as u8
                            } else {
                                mode
                            },
                        ]
                    }
                    _ => actions[normal.selected() as usize].0,
                };
                if let Some(ref shortcut) = shortcut
                    && let Err(e) = shortcut.encode()
                {
                    gtk::AlertDialog::builder()
                        .message(e.to_string())
                        .detail(tr("Associez une touche à deux modificateurs au maximum."))
                        .build()
                        .show(Some(&window));
                    return;
                }
                if let Some(d) = ui.draft.borrow_mut().as_mut() {
                    d.settings.buttons[index] = action;
                    d.settings.bindings.shortcuts[index] = shortcut.map_or_else(
                        || d.original.settings.bindings.shortcuts[index].clone(),
                        Slot::Known,
                    );
                }
                window.close();
                ui.render();
                ui.controls();
            }
        ));
        window.set_child(Some(&content));
        window.present();
    }

    pub(super) fn macros_page(self: &Rc<Self>, s: &Settings) -> Box {
        let page = column(24);
        let title = actions::SLOTS.section(tr("Mémoire de la souris"));
        let body = group();
        let editor = padded(12);
        let grid = gtk::Grid::builder()
            .column_homogeneous(true)
            .column_spacing(6)
            .row_spacing(6)
            .build();
        let active = self.macro_slot.get();
        for (i, slot) in s.bindings.macros.iter().enumerate() {
            let b = button(&format!("M{}", i + 1));
            b.add_css_class("slot");
            if matches!(slot, Slot::Known(_)) {
                b.add_css_class("filled");
            }
            if i == active {
                b.add_css_class("selected");
            }
            b.set_tooltip_text(Some(match slot {
                Slot::Empty => tr("Libre"),
                Slot::Unknown(_) => tr("Protégé"),
                Slot::Known(_) => tr("Programmé"),
            }));
            b.connect_clicked(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| {
                    if ui.macro_slot.replace(i) != i {
                        ui.render();
                    }
                }
            ));
            grid.attach(&b, i as i32 % 6, i as i32 / 6, 1, 1);
        }
        editor.append(&grid);
        body.append(&editor);
        body.append(&separator());
        let slot = &s.bindings.macros[active];
        let (steps, description) = match slot {
            Slot::Known(m) => (
                m.steps.clone(),
                tf!("{} actions dans la séquence.", m.steps.len()),
            ),
            Slot::Empty => (vec![], tr("Emplacement libre.").to_owned()),
            Slot::Unknown(_) => (
                vec![],
                tr("Format inconnu, protégé contre l’écriture.").to_owned(),
            ),
        };
        let edit = button(if steps.is_empty() {
            tr("Créer…")
        } else {
            tr("Modifier…")
        });
        edit.set_sensitive(!matches!(slot, Slot::Unknown(_)));
        edit.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[strong]
            steps,
            move |_| ui.macro_editor(active, steps.clone())
        ));
        if matches!(slot, Slot::Empty) {
            let placeholder = padded(10);
            placeholder.add_css_class("blank");
            placeholder.append(&art::artwork(include_bytes!("../../assets/macro.svg"), 132));
            let heading = label(&tf!("Macro {}", active + 1), "blank-title");
            heading.set_halign(Align::Center);
            placeholder.append(&heading);
            let desc = label(
                tr(
                    "Ajoutez des touches, des clics et des délais, puis associez la séquence à un bouton.",
                ),
                "subtitle",
            );
            desc.set_halign(Align::Center);
            desc.set_wrap(true);
            desc.set_max_width_chars(46);
            desc.set_justify(gtk::Justification::Center);
            placeholder.append(&desc);
            edit.set_label(&tf!("Créer la macro {}", active + 1));
            edit.add_css_class("primary");
            edit.set_halign(Align::Center);
            edit.set_margin_top(9);
            placeholder.append(&edit);
            body.append(&placeholder);
        } else {
            let name = tf!("Macro {}", active + 1);
            let line = if matches!(slot, Slot::Known(_)) {
                actions::SEQUENCE.option(&name, &description, &edit)
            } else {
                option(&name, &description, &edit)
            };
            body.append(&line);
        }
        title.append(&body);
        page.append(&title);
        if !steps.is_empty() {
            let preview = section(tr("Séquence"));
            let list = group();
            let options = macro_keys();
            for (i, step) in steps.iter().enumerate() {
                if i > 0 {
                    list.append(&separator());
                }
                let desc = step_title(step, &options);
                list.append(&option(
                    &desc,
                    "",
                    &label(&format!("{} ms", step.delay_ms), "detail"),
                ));
            }
            preview.append(&list);
            page.append(&preview);
        }
        page
    }

    pub(super) fn macro_editor(self: &Rc<Self>, index: usize, steps: Vec<Step>) {
        let window = self.sheet(&tf!("Macro {}", index + 1), 660);
        window.set_default_height(495);
        let content = padded(14);
        let options = macro_keys();
        let input = row(8);
        let key = picker(&options, Key::Keyboard(4));
        key.set_hexpand(true);
        let mode =
            gtk::DropDown::from_strings(&[tr("Appui complet"), tr("Enfoncer"), tr("Relâcher")]);
        let delay = spin(1, 65535, 50);
        let add = icon_button("list-add-symbolic", tr("Ajouter à la séquence"));
        input.append(&key);
        input.append(&mode);
        input.append(&delay);
        input.append(&label("ms", "subtitle"));
        input.append(&add);
        content.append(&input);
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("sequence");
        let empty = column(8);
        empty.set_valign(Align::Center);
        empty.set_halign(Align::Center);
        empty.append(&art::artwork(include_bytes!("../../assets/macro.svg"), 100));
        let hint = label(tr("Séquence vide"), "heading");
        hint.set_halign(Align::Center);
        empty.append(&hint);
        empty.append(&label(
            tr("Choisissez une action, puis cliquez sur + pour l’ajouter."),
            "subtitle",
        ));
        list.set_placeholder(Some(&empty));
        let sequence = actions::SEQUENCE.section(tr("Séquence"));
        list.set_vexpand(true);
        sequence.append(&list);
        let scroll = gtk::ScrolledWindow::builder()
            .min_content_height(150)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&sequence)
            .build();
        content.append(&scroll);
        let data = RefCell::new(steps);
        let summary = label("", "detail");
        summary.set_hexpand(true);
        let editor = Rc::new(Sequence {
            list,
            options,
            data,
            summary,
        });
        editor.render();
        add.connect_clicked(glib::clone!(
            #[strong]
            editor,
            #[weak]
            key,
            #[weak]
            mode,
            #[weak]
            delay,
            #[weak]
            scroll,
            move |_| {
                let key = editor.options[key.selected() as usize].0;
                let mut steps = editor.data.borrow_mut();
                let events = if matches!(key, Key::WheelUp | Key::WheelDown) {
                    &[true][..]
                } else {
                    match mode.selected() {
                        1 => &[true][..],
                        2 => &[false][..],
                        _ => &[true, false][..],
                    }
                };
                let cost = if matches!(key, Key::WheelUp | Key::WheelDown) {
                    2
                } else {
                    events.len()
                };
                if event_count(&steps) + cost > MAX_EVENTS {
                    editor.summary.set_label(&tf!(
                        "{MAX_EVENTS} événements au maximum",
                        MAX_EVENTS = MAX_EVENTS
                    ));
                    return;
                }
                for &down in events {
                    steps.push(Step {
                        key,
                        down,
                        delay_ms: delay.value_as_int() as u16,
                    });
                }
                drop(steps);
                editor.render();
                scroll_to_end(scroll);
            }
        ));
        let footer = row(10);
        let ok = button(tr("Terminer"));
        ok.add_css_class("primary");
        content.prepend(&editor.recorder(&input, &scroll, &ok));
        footer.append(&editor.summary);
        footer.append(&cancel(&window));
        footer.append(&ok);
        ok.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[weak]
            window,
            move |_| {
                let sequence = Macro {
                    steps: editor.data.borrow().clone(),
                };
                if let Err(e) = sequence.encode() {
                    gtk::AlertDialog::builder()
                        .message(tr("Vérifiez la séquence"))
                        .detail(e.to_string())
                        .build()
                        .show(Some(&window));
                    return;
                }
                ui.edit(|s| s.bindings.macros[index] = Slot::Known(sequence));
                window.close();
                ui.render();
            }
        ));
        content.append(&footer);
        window.set_child(Some(&content));
        window.present();
    }
}

fn scroll_to_end(scroll: gtk::ScrolledWindow) {
    glib::idle_add_local_once(move || scroll.vadjustment().set_value(scroll.vadjustment().upper()));
}

fn cancel(window: &gtk::Window) -> Button {
    let cancel = button(tr("Annuler"));
    cancel.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| window.close()
    ));
    cancel
}

fn macro_keys() -> Vec<(Key, &'static str)> {
    let mut keys: Vec<_> = KEYS
        .iter()
        .map(|&(code, title)| (Key::Keyboard(code), title))
        .collect();
    keys.extend([
        (Key::Mouse(1), tr("Clic gauche")),
        (Key::Mouse(2), tr("Clic droit")),
        (Key::Mouse(4), tr("Clic central")),
        (Key::Mouse(8), tr("Précédent")),
        (Key::Mouse(16), tr("Suivant")),
        (Key::WheelUp, tr("Molette vers le haut")),
        (Key::WheelDown, tr("Molette vers le bas")),
    ]);
    keys.extend(
        MEDIA
            .iter()
            .filter_map(|&(code, name)| u8::try_from(code).ok().map(|id| (Key::Media(id), name))),
    );
    keys
}

fn step_title(step: &Step, options: &[(Key, &str)]) -> String {
    let key = options
        .iter()
        .find(|x| x.0 == step.key)
        .map_or(tr("Inconnu"), |x| tr(x.1));
    if matches!(step.key, Key::WheelUp | Key::WheelDown) {
        return key.to_owned();
    }
    let action = if step.down {
        tr("Enfoncer")
    } else {
        tr("Relâcher")
    };
    tf!("{action} : {key}", action = action, key = key)
}

struct Sequence {
    list: gtk::ListBox,
    options: Vec<(Key, &'static str)>,
    data: RefCell<Vec<Step>>,
    summary: Label,
}

fn event_count(steps: &[Step]) -> usize {
    steps.len()
        + steps
            .iter()
            .filter(|s| matches!(s.key, Key::WheelUp | Key::WheelDown))
            .count()
}

impl Sequence {
    fn render(self: &Rc<Self>) {
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
        let steps = self.data.borrow();
        let events = event_count(&steps);
        self.summary.set_label(&tf!(
            "{events} / {MAX_EVENTS} événements",
            events = events,
            MAX_EVENTS = MAX_EVENTS
        ));
        for (i, step) in steps.iter().enumerate() {
            let line = row(6);
            let title = label(&step_title(step, &self.options), "option-name");
            title.set_hexpand(true);
            line.append(&title);
            let time = spin(1, 65535, step.delay_ms);
            time.connect_value_changed(glib::clone!(
                #[weak(rename_to = editor)]
                self,
                move |w| editor.data.borrow_mut()[i].delay_ms = w.value_as_int() as u16
            ));
            line.append(&time);
            line.append(&label("ms", "subtitle"));
            for (icon, tip, offset) in [
                ("go-up-symbolic", tr("Monter"), -1),
                ("go-down-symbolic", tr("Descendre"), 1),
                ("edit-delete-symbolic", tr("Supprimer"), 0),
            ] {
                let b = icon_button(icon, tip);
                let to = i.wrapping_add_signed(offset);
                b.set_sensitive(to < steps.len());
                b.connect_clicked(glib::clone!(
                    #[weak(rename_to = editor)]
                    self,
                    move |_| {
                        if i == to {
                            editor.data.borrow_mut().remove(i);
                        } else {
                            editor.data.borrow_mut().swap(i, to);
                        }
                        editor.render();
                    }
                ));
                line.append(&b);
            }
            self.list.append(&line);
        }
    }
}
