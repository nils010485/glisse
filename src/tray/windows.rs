use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::rc::{Rc, Weak};
use std::time::Duration;

use anyhow::{Result, ensure};
use async_channel::Sender;
use gtk::glib;
use muda::{ContextMenu, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_NOSOUND,
    NIIF_RESPECT_QUIET_TIME, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK,
    NOTIFYICONDATAW, RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIcon, CreateWindowExW, DestroyIcon, DestroyWindow, PostMessageW, RegisterWindowMessageW,
    WM_APP, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows_sys::w;

use super::{Event, ICON_SIZE, Status, battery_argb, status_lines};
use crate::i18n::tr;

const TRAY_MESSAGE: u32 = WM_APP + 1;

// A notification can own the icon temporarily, without enabling hide-on-close.
thread_local! {
    static ICON: RefCell<Weak<ShellIcon>> = const { RefCell::new(Weak::new()) };
}

struct ShellIcon {
    window: HWND,
    sender: RefCell<Option<Sender<Event>>>,
    status: RefCell<Option<Status>>,
}

impl ShellIcon {
    fn acquire() -> Result<Rc<Self>> {
        if let Some(icon) = ICON.with_borrow(Weak::upgrade) {
            return Ok(icon);
        }
        // A hidden top-level window receives TaskbarCreated after Explorer restarts.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("Glisse"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        ensure!(!window.is_null(), "CreateWindowExW");
        let icon = Rc::new(Self {
            window,
            sender: RefCell::default(),
            status: RefCell::default(),
        });
        let restart = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        ensure!(restart != 0, "RegisterWindowMessageW");
        let attached = unsafe { SetWindowSubclass(window, Some(window_proc), 1, restart as usize) };
        ensure!(attached != 0, "SetWindowSubclass");
        icon.publish(NIM_ADD)?;
        ICON.set(Rc::downgrade(&icon));
        Ok(icon)
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            ..Default::default()
        }
    }

    fn publish(&self, operation: u32) -> Result<()> {
        let tip = if self.sender.borrow().is_some() {
            let lines = status_lines(self.status.borrow().as_ref());
            wide(&format!("Glisse · {}", lines.join("\n")))
        } else {
            wide("Glisse")
        };
        let mut pixels = battery_argb(self.status.borrow().as_ref());
        let mut mask = [0u8; ICON_SIZE * ICON_SIZE / 8];
        for (i, pixel) in pixels.iter_mut().enumerate() {
            if pixel[0] == 0 {
                mask[i / 8] |= 0x80 >> (i % 8);
            }
            pixel.reverse(); // ARGB to Win32 BGRA
        }
        let size = ICON_SIZE as i32;
        // CreateIcon copies a 1-bit AND mask and 32-bit color bitmap, both 32 pixels wide.
        let image = unsafe {
            CreateIcon(
                null_mut(),
                size,
                size,
                1,
                32,
                mask.as_ptr(),
                pixels.as_flattened().as_ptr(),
            )
        };
        ensure!(!image.is_null(), "CreateIcon");
        let data = NOTIFYICONDATAW {
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            hIcon: image,
            szTip: tip,
            uCallbackMessage: TRAY_MESSAGE,
            ..self.data()
        };
        let accepted = unsafe { Shell_NotifyIconW(operation, &data) };
        unsafe { DestroyIcon(image) };
        ensure!(accepted != 0, "Shell_NotifyIconW");
        Ok(())
    }

    fn update(&self, status: Option<Status>) -> Result<()> {
        self.status.replace(status);
        self.publish(NIM_MODIFY)
    }

    fn send(&self, event: Event) {
        if let Some(sender) = self.sender.borrow().as_ref() {
            let _ = sender.try_send(event);
        }
    }

    fn show_menu(&self) -> Result<()> {
        let menu = Menu::new();
        for line in status_lines(self.status.borrow().as_ref()) {
            menu.append(&MenuItem::new(line, false, None))?;
        }
        menu.append_items(&[
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("open", tr("Ouvrir Glisse"), true, None),
            &MenuItem::with_id("refresh", tr("Actualiser"), true, None),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("quit", tr("Quitter"), true, None),
        ])?;
        // The menu tracks synchronously on the thread that owns the window.
        unsafe {
            menu.show_context_menu_for_hwnd(self.window as isize, None);
            PostMessageW(self.window, WM_NULL, 0, 0);
        }
        if let Ok(event) = MenuEvent::receiver().try_recv() {
            match event.id.as_ref() {
                "open" => self.send(Event::Open),
                "refresh" => self.send(Event::Refresh),
                "quit" => self.send(Event::Quit),
                _ => (),
            }
        }
        Ok(())
    }
}

impl Drop for ShellIcon {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data());
            RemoveWindowSubclass(self.window, Some(window_proc), 1);
            DestroyWindow(self.window);
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    restart: usize,
) -> LRESULT {
    if message != TRAY_MESSAGE && message != restart as u32 {
        return unsafe { DefSubclassProc(window, message, wparam, lparam) };
    }
    let Some(icon) = ICON
        .with_borrow(Weak::upgrade)
        .filter(|i| i.window == window)
    else {
        return 0;
    };
    let result = if message == restart as u32 {
        icon.publish(NIM_ADD)
    } else {
        match lparam as u32 {
            WM_LBUTTONUP | NIN_BALLOONUSERCLICK => {
                icon.send(Event::Open);
                return 0;
            }
            WM_RBUTTONUP if icon.sender.borrow().is_some() => icon.show_menu(),
            _ => return 0,
        }
    };
    if result.is_err() {
        icon.send(Event::Unavailable);
    }
    0
}

pub struct Tray(Rc<ShellIcon>);

impl Tray {
    pub fn start(sender: Sender<Event>, status: Option<Status>) -> Result<Self> {
        let tray = Self(ShellIcon::acquire()?);
        tray.0.sender.replace(Some(sender));
        tray.0.update(status)?;
        Ok(tray)
    }

    pub fn update(&self, status: Option<Status>) {
        if self.0.update(status).is_err() {
            self.0.send(Event::Unavailable);
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.0.sender.take();
    }
}

fn wide<const N: usize>(text: &str) -> [u16; N] {
    let mut buffer = [0; N];
    for (out, unit) in buffer[..N - 1].iter_mut().zip(text.encode_utf16()) {
        *out = unit;
    }
    buffer
}

pub async fn notify(title: &str, body: &str, low_battery: bool) -> Result<()> {
    let icon = ShellIcon::acquire()?;
    let data = NOTIFYICONDATAW {
        uFlags: NIF_INFO,
        szInfoTitle: wide(&format!("Glisse · {title}")),
        szInfo: wide(body),
        dwInfoFlags: if low_battery {
            NIIF_WARNING | NIIF_RESPECT_QUIET_TIME
        } else {
            NIIF_INFO | NIIF_NOSOUND
        },
        ..icon.data()
    };
    ensure!(
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } != 0,
        "Shell_NotifyIconW"
    );
    glib::timeout_future(Duration::from_secs(10)).await;
    Ok(())
}
