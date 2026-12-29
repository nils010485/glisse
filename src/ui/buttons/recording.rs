use super::*;

#[rustfmt::skip]
const EVDEV: [u8; 96] = [
    30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25,
    16, 19, 31, 20, 22, 47, 17, 45, 21, 44, 2, 3, 4, 5, 6, 7,
    8, 9, 10, 11, 28, 1, 14, 15, 57, 12, 13, 26, 27, 43, 0, 39,
    40, 41, 51, 52, 53, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68,
    87, 88, 99, 70, 119, 110, 102, 104, 111, 107, 109, 106, 105, 108, 103, 69,
    98, 55, 74, 78, 96, 79, 80, 81, 75, 76, 77, 71, 72, 73, 82, 83,
];

#[cfg(not(windows))]
fn usage(key: &gdk::KeyEvent) -> Option<u8> {
    evdev_usage(u8::try_from(key.keycode().checked_sub(8)?).ok()?)
}

#[cfg(windows)]
fn usage(key: &gdk::KeyEvent) -> Option<u8> {
    if key.keyval() == gdk::Key::KP_Enter {
        return Some(88);
    }
    windows_usage(u16::try_from(key.keycode()).ok()?)
}

#[cfg(windows)]
fn windows_usage(vk: u16) -> Option<u8> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

    // GDK's Win32 keycodes are virtual keys. Only unprefixed AT scan codes
    // share their physical positions with evdev, including on non-US layouts.
    match vk {
        VK_SNAPSHOT => Some(70),
        VK_PAUSE => Some(72),
        VK_INSERT => Some(73),
        VK_HOME => Some(74),
        VK_PRIOR => Some(75),
        VK_DELETE => Some(76),
        VK_END => Some(77),
        VK_NEXT => Some(78),
        VK_RIGHT => Some(79),
        VK_LEFT => Some(80),
        VK_DOWN => Some(81),
        VK_UP => Some(82),
        VK_NUMLOCK => Some(83),
        VK_DIVIDE => Some(84),
        VK_APPS => Some(101),
        VK_LWIN => Some(227),
        VK_RCONTROL => Some(228),
        VK_RMENU => Some(230),
        VK_RWIN => Some(231),
        _ => {
            let code = unsafe { MapVirtualKeyW(vk.into(), MAPVK_VK_TO_VSC_EX) };
            match code {
                1..=83 | 87 | 88 => evdev_usage(code as u8),
                _ => None,
            }
        }
    }
}

fn evdev_usage(code: u8) -> Option<u8> {
    match code {
        0 => None,
        127 => Some(101),
        29 => Some(224),
        42 => Some(225),
        56 => Some(226),
        125 => Some(227),
        97 => Some(228),
        54 => Some(229),
        100 => Some(230),
        126 => Some(231),
        _ => EVDEV.iter().position(|v| *v == code).map(|i| i as u8 + 4),
    }
}

#[derive(Default)]
struct Recording {
    steps: Vec<Step>,
    held: Vec<Key>,
    last: u32,
}

impl Recording {
    fn add(&mut self, key: Key, down: bool, time: u32, capacity: usize) {
        if down {
            if self.steps.len() + self.held.len() + 2 > capacity || self.held.contains(&key) {
                return;
            }
            self.held.push(key);
        } else if let Some(i) = self.held.iter().position(|k| *k == key) {
            self.held.remove(i);
        } else {
            return;
        }
        if let Some(last) = self.steps.last_mut() {
            last.delay_ms = time.wrapping_sub(self.last).clamp(1, u16::MAX as u32) as u16;
        }
        self.last = time;
        self.steps.push(Step {
            key,
            down,
            delay_ms: 50,
        });
    }

    fn finish(mut self) -> Vec<Step> {
        for key in self.held.into_iter().rev() {
            self.steps.push(Step {
                key,
                down: false,
                delay_ms: 50,
            });
        }
        self.steps
    }
}

impl Sequence {
    pub(super) fn recorder(
        self: &Rc<Self>,
        input: &Box,
        scroll: &gtk::ScrolledWindow,
        ok: &Button,
    ) -> Box {
        let bar = row(10);
        let toggle = gtk::ToggleButton::with_label(tr("Saisie au clavier"));
        let help = label(
            tr("Ajoute les touches avec leurs délais réels."),
            "subtitle",
        );
        help.set_hexpand(true);
        bar.append(&help);
        bar.append(&toggle);
        let recording = Rc::new(RefCell::new(Recording::default()));
        toggle.connect_toggled(glib::clone!(
            #[weak(rename_to = editor)]
            self,
            #[weak]
            help,
            #[weak]
            scroll,
            #[weak]
            input,
            #[weak]
            ok,
            #[strong]
            recording,
            move |toggle| {
                let active = toggle.is_active();
                input.set_sensitive(!active);
                scroll.set_sensitive(!active);
                ok.set_sensitive(!active);
                if active {
                    toggle.grab_focus();
                    toggle.set_label(tr("Arrêter"));
                    help.set_label(tr("Tapez la séquence ici. Échap pour terminer."));
                } else {
                    toggle.set_label(tr("Saisie au clavier"));
                    help.set_label(tr("Ajoute les touches avec leurs délais réels."));
                    editor.data.borrow_mut().extend(recording.take().finish());
                    editor.render();
                    scroll_to_end(scroll);
                }
            }
        ));
        toggle.connect_has_focus_notify(|b| {
            if !b.has_focus() {
                b.set_active(false);
            }
        });
        let keys = gtk::EventControllerLegacy::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_event(glib::clone!(
            #[weak(rename_to = editor)]
            self,
            #[weak]
            toggle,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, event| {
                let Some(key) = event.downcast_ref::<gdk::KeyEvent>() else {
                    return glib::Propagation::Proceed;
                };
                if !toggle.is_active() || !toggle.has_focus() {
                    return glib::Propagation::Proceed;
                }
                let down = event.event_type() == gdk::EventType::KeyPress;
                if key.keyval() == gdk::Key::Escape {
                    toggle.set_active(false);
                } else if let Some(code) = usage(key) {
                    let used = event_count(&editor.data.borrow());
                    let mut take = recording.borrow_mut();
                    take.add(
                        Key::Keyboard(code),
                        down,
                        event.time(),
                        MAX_EVENTS.saturating_sub(used),
                    );
                    let total = used + take.steps.len();
                    editor.summary.set_label(&tf!(
                        "{total} / {MAX_EVENTS} événements",
                        total = total,
                        MAX_EVENTS = MAX_EVENTS
                    ));
                    let full = total + 2 > MAX_EVENTS && take.held.is_empty();
                    drop(take);
                    if full {
                        toggle.set_active(false);
                    }
                }
                glib::Propagation::Stop
            }
        ));
        toggle.add_controller(keys);
        bar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_keys_match_hid_catalogue() {
        let mut keys: Vec<_> = (0..=u8::MAX).filter_map(evdev_usage).collect();
        keys.sort();
        assert_eq!(keys, KEYS.iter().map(|k| k.0).collect::<Vec<_>>());
        assert_eq!(evdev_usage(30), Some(4));
        assert_eq!(evdev_usage(29), Some(224));
        assert_eq!(evdev_usage(103), Some(82));
    }

    #[cfg(windows)]
    #[test]
    fn win32_keycodes_are_not_xkb_codes() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        assert_eq!(windows_usage(VK_F2), Some(59));
        assert_eq!(windows_usage(VK_UP), Some(82));
        assert_eq!(windows_usage(VK_RCONTROL), Some(228));
        assert_eq!(windows_usage(VK_LWIN), Some(227));
    }

    #[test]
    fn recording_reserves_releases_and_ignores_repeats() {
        let mut take = Recording::default();
        for (code, down, time) in [
            (224, true, 1),
            (6, true, 25),
            (6, true, 31),
            (7, true, 40),
            (6, false, 50),
        ] {
            take.add(Key::Keyboard(code), down, time, 4);
        }
        let steps = take.finish();
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[0].delay_ms, 24);
        assert_eq!(steps[1].delay_ms, 25);
        Macro { steps }.encode().unwrap();
    }
}
