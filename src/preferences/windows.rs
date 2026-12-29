use std::env;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use windows_registry::CURRENT_USER;

use super::notification_text;
use crate::i18n::tr;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Glisse";

fn command(exe: &Path) -> Result<String> {
    let path = exe
        .to_str()
        .context(tr("Chemin de l’application non UTF-8"))?;
    let command = format!("\"{path}\" --background");
    ensure!(
        !path.contains('"') && command.encode_utf16().count() <= 260,
        tr("Chemin incompatible avec le démarrage automatique")
    );
    Ok(command)
}

pub fn autostart() -> bool {
    let Ok(value) = CURRENT_USER
        .open(RUN_KEY)
        .and_then(|key| key.get_string(RUN_VALUE))
    else {
        return false;
    };
    env::current_exe()
        .is_ok_and(|exe| command(&exe).is_ok_and(|cmd| cmd.eq_ignore_ascii_case(&value)))
}

pub fn set_autostart(enable: bool) -> Result<()> {
    if enable {
        let value = command(&env::current_exe()?)?;
        CURRENT_USER.create(RUN_KEY)?.set_string(RUN_VALUE, value)?;
    } else if autostart() {
        CURRENT_USER
            .options()
            .write()
            .open(RUN_KEY)?
            .remove_value(RUN_VALUE)?;
    }
    Ok(())
}

pub fn system_dark() -> bool {
    CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("AppsUseLightTheme"))
        .is_ok_and(|light| light == 0)
}

pub async fn notify(level: Option<u8>, _priority: bool) -> Result<()> {
    let (title, body) = notification_text(level);
    crate::tray::notify(&title, body, level.is_some()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_command_quotes_only_the_executable_and_fits_the_run_key() {
        let exe = Path::new(r"C:\Program Files\Souris été\glisse.exe");
        assert_eq!(
            command(exe).unwrap(),
            r#""C:\Program Files\Souris été\glisse.exe" --background"#
        );
        assert!(command(Path::new(&"a".repeat(260))).is_err());
    }
}
