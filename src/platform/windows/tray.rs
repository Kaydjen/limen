//! One notification-area icon with a small menu. It belongs to the hub window and is added
//! again when the shell restarts.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::input::{Event, Hub, WM_TRAY};
use super::util::wide;

const ICON_ID: u32 = 1;
const ID_SHOW: usize = 1;
const ID_PIN: usize = 2;
const ID_AUTOSTART: usize = 3;
const ID_QUIT: usize = 4;
const ID_GAMES_ONCE: usize = 5;

/// What the tray asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// A left click: call the panel.
    Call,
    Show,
    TogglePin,
    ToggleGamesOnce,
    ToggleAutostart,
    Quit,
}

/// The state shown as check marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrayMenu {
    pub pinned: bool,
    pub autostart: bool,
    pub games_once: bool,
}

pub struct Tray {
    hwnd: isize,
    icon: HICON,
}

impl Tray {
    /// `rgba` is a straight (not premultiplied) w x h picture.
    pub fn new(hub: &Hub, rgba: &[u8], w: i32, h: i32) -> Option<Tray> {
        let icon = make_icon(rgba, w, h)?;
        let tray = Tray { hwnd: hub.id(), icon };
        tray.add();
        dark_menus();
        Some(tray)
    }

    fn data(&self) -> NOTIFYICONDATAW {
        // SAFETY: an all-zero notification struct is a valid empty one.
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd as _;
        nid.uID = ICON_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = self.icon;
        for (d, s) in nid.szTip.iter_mut().zip(wide("limen")) {
            *d = s;
        }
        nid
    }

    fn add(&self) {
        let nid = self.data();
        // SAFETY: a fully initialised notification struct.
        unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
    }

    /// Turns events into actions; the menu opens here, in the caller's loop and never inside
    /// the window procedure.
    pub fn handle(&self, e: &Event, menu: TrayMenu) -> Option<TrayAction> {
        match e {
            Event::TaskbarCreated => {
                self.add();
                None
            }
            Event::TrayLeftClick => Some(TrayAction::Call),
            Event::TrayRightClick => self.show_menu(menu),
            _ => None,
        }
    }

    fn show_menu(&self, state: TrayMenu) -> Option<TrayAction> {
        let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        // SAFETY: the menu lives only inside this block; the strings outlive `AppendMenuW`,
        // which copies them.
        let id = unsafe {
            let m = CreatePopupMenu();
            if m.is_null() {
                return None;
            }
            AppendMenuW(m, MF_STRING, ID_SHOW, wide("Show").as_ptr());
            AppendMenuW(m, MF_STRING | check(state.pinned), ID_PIN, wide("Pin").as_ptr());
            AppendMenuW(m, MF_STRING | check(state.games_once), ID_GAMES_ONCE, wide("One beep in games").as_ptr());
            AppendMenuW(m, MF_STRING | check(state.autostart), ID_AUTOSTART, wide("Start with Windows").as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(m, MF_STRING, ID_QUIT, wide("Quit").as_ptr());
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            // without this the menu does not close on a click elsewhere
            SetForegroundWindow(self.hwnd as _);
            let id = TrackPopupMenu(m, TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_BOTTOMALIGN, p.x, p.y, 0, self.hwnd as _, std::ptr::null());
            PostMessageW(self.hwnd as _, WM_NULL, 0, 0);
            DestroyMenu(m);
            id as usize
        };
        match id {
            ID_SHOW => Some(TrayAction::Show),
            ID_PIN => Some(TrayAction::TogglePin),
            ID_GAMES_ONCE => Some(TrayAction::ToggleGamesOnce),
            ID_AUTOSTART => Some(TrayAction::ToggleAutostart),
            ID_QUIT => Some(TrayAction::Quit),
            _ => None,
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let nid = self.data();
        // SAFETY: removes our icon, then frees the icon handle.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
            DestroyIcon(self.icon);
        }
    }
}

fn make_icon(rgba: &[u8], w: i32, h: i32) -> Option<HICON> {
    if w <= 0 || h <= 0 || rgba.len() != (w * h * 4) as usize {
        return None;
    }
    // SAFETY: the section is written within its size and both bitmaps are deleted after the
    // icon has copied them.
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let screen = GetDC(null_mut());
        let color = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        ReleaseDC(null_mut(), screen);
        if color.is_null() || bits.is_null() {
            return None;
        }
        super::layer::rgba_to_bgra(rgba, std::slice::from_raw_parts_mut(bits.cast(), rgba.len()));
        let mask = CreateBitmap(w, h, 1, 1, std::ptr::null());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        DeleteObject(color);
        DeleteObject(mask);
        (!icon.is_null()).then_some(icon)
    }
}

/// Asks the system for dark pop-up menus (the shell's own switch, ordinal 135 of the theme
/// library). Where it is missing the menu stays light.
fn dark_menus() {
    type SetPreferredAppMode = unsafe extern "system" fn(i32) -> i32;
    // SAFETY: the export, when present, has this signature on the Windows versions that have it.
    unsafe {
        let lib = LoadLibraryW(wide("uxtheme.dll").as_ptr());
        if lib.is_null() {
            return;
        }
        if let Some(f) = GetProcAddress(lib, 135 as _) {
            let set: SetPreferredAppMode = std::mem::transmute(f);
            set(2);
        }
        if let Some(f) = GetProcAddress(lib, 136 as _) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(f);
            flush();
        }
    }
}
