use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use gtk::prelude::*;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};

pub fn configure_fonts() {
    // Use the bundled Fontconfig backend: some Win32 font drivers render solid glyphs.
    if std::env::var_os("PANGOCAIRO_BACKEND").is_none() {
        // Windows environment updates are thread-safe; do this before GTK chooses a font map.
        unsafe { std::env::set_var("PANGOCAIRO_BACKEND", "fc") };
    }
}

pub fn attach_cli() {
    if let Some(arg) = std::env::args_os().nth(1)
        && arg != "--background"
        && unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }.is_null()
    {
        // Joining a parent console would replace any existing redirected pipes.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

// A Windows desktop doesn't normally provide the session bus used by GApplication.
// This auto-reset event also lets the installer detect a running tray instance.
pub fn primary_instance(app: &gtk::Application, background: bool) -> bool {
    let raw = unsafe {
        CreateEventW(
            std::ptr::null(),
            0,
            0,
            windows_sys::w!("Local\\io.github.glisseapp.Glisse.Activate"),
        )
    };
    if raw.is_null() {
        eprintln!("CreateEventW: {}", io::Error::last_os_error());
        return false;
    }
    let existing = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let event = unsafe { OwnedHandle::from_raw_handle(raw) };
    if existing {
        if !background {
            unsafe { SetEvent(event.as_raw_handle()) };
        }
        return false;
    }
    let (sender, receiver) = async_channel::bounded(1);
    std::thread::spawn(move || {
        while unsafe { WaitForSingleObject(event.as_raw_handle(), INFINITE) } == WAIT_OBJECT_0 {
            if sender.send_blocking(()).is_err() {
                break;
            }
        }
    });
    let app = app.downgrade();
    gtk::glib::spawn_future_local(async move {
        while receiver.recv().await.is_ok() {
            let Some(app) = app.upgrade() else { break };
            app.activate();
        }
    });
    true
}
