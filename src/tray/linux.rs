use std::thread;

use async_channel::Sender;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem, ToolTip};

use super::{Event, ICON_SIZE, Status, battery_argb, status_lines};
use crate::i18n::tr;

pub struct Tray {
    handle: Handle<Item>,
    updates: Sender<Option<Status>>,
}

impl Tray {
    pub fn start(sender: Sender<Event>) -> anyhow::Result<Self> {
        let handle = Item {
            sender,
            status: None,
        }
        .spawn()?;
        let (updates, receiver) = async_channel::bounded(1);
        let tray = Self { handle, updates };

        let handle = tray.handle.clone();
        thread::Builder::new()
            .name("glisse-tray".into())
            .spawn(move || {
                while let Ok(status) = receiver.recv_blocking() {
                    if handle.update(|item| item.status = status).is_none() {
                        break;
                    }
                }
            })?;
        Ok(tray)
    }

    pub fn update(&self, status: Option<Status>) {
        let _ = self.updates.force_send(status);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.handle.shutdown();
    }
}

struct Item {
    sender: Sender<Event>,
    status: Option<Status>,
}

impl Item {
    fn action(label: &str, event: Event) -> MenuItem<Self> {
        StandardItem {
            label: label.into(),
            activate: Box::new(move |item: &mut Self, _| {
                let _ = item.sender.try_send(event);
            }),
            ..Default::default()
        }
        .into()
    }
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "io.github.glisseapp.Glisse".into()
    }

    fn title(&self) -> String {
        "Glisse".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![Icon {
            width: ICON_SIZE as i32,
            height: ICON_SIZE as i32,
            data: battery_argb(self.status.as_ref()).into_flattened(),
        }]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.title(),
            description: status_lines(self.status.as_ref()).join("\n"),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut menu = Vec::new();
        for label in status_lines(self.status.as_ref()) {
            menu.push(
                StandardItem {
                    label,
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        }
        menu.extend([
            MenuItem::Separator,
            Self::action(tr("Ouvrir Glisse"), Event::Open),
            Self::action(tr("Actualiser"), Event::Refresh),
            MenuItem::Separator,
            Self::action(tr("Quitter"), Event::Quit),
        ]);
        menu
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        let _ = self.sender.try_send(Event::Open);
    }

    fn tray_unavailable(&self, _reason: ksni::Error) -> bool {
        let _ = self.sender.force_send(Event::Unavailable);
        false
    }
}
