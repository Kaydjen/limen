//! One notification-area icon. It belongs to the hub window and is added again when the shell
//! restarts; its clicks come as events of that window.

use std::ptr::null_mut;

use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::input::{Hub, WM_TRAY};
use super::util::wide;

const ICON_ID: u32 = 1;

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

    /// Also after the shell of Windows restarted: the icon went with it.
    pub fn add(&self) {
        let nid = self.data();
        // SAFETY: a fully initialised notification struct.
        unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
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
