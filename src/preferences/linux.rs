use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use gtk::{gio, glib, prelude::*};

use super::notification_text;
use crate::i18n::tr;

fn autostart_file() -> PathBuf {
    glib::user_config_dir().join("autostart/io.github.glisseapp.Glisse.desktop")
}

pub fn autostart() -> bool {
    autostart_file().is_file()
}

pub fn set_autostart(enable: bool) -> Result<()> {
    let file = autostart_file();
    if enable {
        let exe = match std::env::var_os("APPIMAGE") {
            Some(path) if std::env::var_os("APPDIR").is_some() => PathBuf::from(path),
            _ => std::env::current_exe()?,
        };
        let path = exe
            .to_str()
            .context(tr("Chemin de l’application non UTF-8"))?;
        ensure!(
            !path.contains(['\n', '\r', '"', '\\', '`', '$', '%']),
            tr("Chemin incompatible avec le démarrage automatique")
        );
        fs::create_dir_all(file.parent().unwrap())?;
        let desktop = format!(
            "[Desktop Entry]\nType=Application\nName=Glisse\nExec=\"{path}\" --background\nIcon=io.github.glisseapp.Glisse\nTerminal=false\n"
        );
        glib::file_set_contents(file, desktop.as_bytes())?;
    } else if file.is_file() {
        fs::remove_file(file)?;
    }
    Ok(())
}

const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
const BANNER_MS: i32 = 5000;

fn notification_args(level: Option<u8>, priority: bool) -> glib::Variant {
    let (title, body) = notification_text(level);
    let icon = if level.is_some() {
        "battery-low-symbolic"
    } else {
        "preferences-system-notifications-symbolic"
    };
    let urgency = if priority { 2u8 } else { 1u8 };
    let hints = HashMap::from([
        ("urgency", urgency.to_variant()),
        ("suppress-sound", (priority || level.is_none()).to_variant()),
        ("transient", level.is_none().to_variant()),
        ("desktop-entry", "io.github.glisseapp.Glisse".to_variant()),
    ]);
    (
        "Glisse",
        0u32,
        icon,
        title,
        body,
        Vec::<String>::new(),
        hints,
        BANNER_MS,
    )
        .to_variant()
}

pub async fn notify(level: Option<u8>, priority: bool) -> Result<()> {
    let bus = gio::bus_get_future(gio::BusType::Session).await?;
    let reply = bus
        .call_future(
            Some(NOTIFICATIONS),
            NOTIFICATIONS_PATH,
            NOTIFICATIONS,
            "Notify",
            Some(&notification_args(level, priority)),
            Some(&<(u32,)>::static_variant_type()),
            gio::DBusCallFlags::NONE,
            5000,
        )
        .await?;
    let (id,) = reply.get::<(u32,)>().context("Notify")?;
    glib::timeout_future(std::time::Duration::from_millis(BANNER_MS as u64)).await;
    if priority {
        bus.call_future(
            Some(NOTIFICATIONS),
            NOTIFICATIONS_PATH,
            NOTIFICATIONS,
            "CloseNotification",
            Some(&(id,).to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            2500,
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_banner_uses_the_freedesktop_signature_and_priority() {
        for level in [None, Some(15)] {
            for priority in [false, true] {
                let args = notification_args(level, priority);
                assert_eq!(args.type_().as_str(), "(susssasa{sv}i)");
                let hints = args.child_get::<HashMap<String, glib::Variant>>(6);
                let urgency = hints["urgency"].get::<u8>().unwrap();
                assert_eq!(urgency, if priority { 2 } else { 1 });
                assert_eq!(
                    hints["suppress-sound"].get(),
                    Some(priority || level.is_none())
                );
                assert_eq!(hints["transient"].get(), Some(level.is_none()));
                assert_eq!(args.child_get::<i32>(7), 5000);
            }
        }
    }
}
