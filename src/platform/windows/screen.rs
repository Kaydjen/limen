//! Reading a rectangle of the screen on a helper thread, the list of monitors, the taskbar.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Shell::{ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::{MONITORINFOF_PRIMARY, PostMessageW};

use super::front::Front;
use super::input::{Hub, WM_SCREEN};
use super::util::from_wide;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

impl From<RECT> for Rect {
    fn from(r: RECT) -> Rect {
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// The device name, such as `\\.\DISPLAY1`.
    pub name: String,
    pub rect: Rect,
    pub work: Rect,
    /// Effective DPI / 96.
    pub scale: f32,
    pub primary: bool,
}

unsafe extern "system" fn collect(m: HMONITOR, _dc: HDC, _r: *mut RECT, out: LPARAM) -> i32 {
    // SAFETY: `out` is the vector passed by `monitors`; the structures are initialised with sizes.
    unsafe {
        let list = &mut *(out as *mut Vec<Monitor>);
        let mut mi: MONITORINFOEXW = std::mem::zeroed();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, (&raw mut mi).cast()) == 0 {
            return 1;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 {
            dx = 96;
        }
        list.push(Monitor {
            name: from_wide(&mi.szDevice),
            rect: mi.monitorInfo.rcMonitor.into(),
            work: mi.monitorInfo.rcWork.into(),
            scale: dx as f32 / 96.0,
            primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }
    1
}

pub fn monitors() -> Vec<Monitor> {
    let mut list: Vec<Monitor> = Vec::new();
    // SAFETY: the callback runs inside this call and only writes into `list`.
    unsafe { EnumDisplayMonitors(null_mut(), std::ptr::null(), Some(collect), (&raw mut list) as LPARAM) };
    list
}

/// The monitor called `name`, else the primary one, else any.
pub fn pick(list: &[Monitor], name: &str) -> Option<Monitor> {
    list.iter().find(|m| m.name == name).or_else(|| list.iter().find(|m| m.primary)).or(list.first()).cloned()
}

pub fn find(name: &str) -> Option<Monitor> {
    pick(&monitors(), name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taskbar {
    pub side: Side,
    /// Width (side bars) or height (top and bottom bars) in device px, as the system reports it.
    pub thickness: i32,
    pub auto_hide: bool,
}

fn side_of(edge: u32) -> Side {
    match edge {
        0 => Side::Left,
        1 => Side::Top,
        2 => Side::Right,
        _ => Side::Bottom,
    }
}

pub fn taskbar() -> Option<Taskbar> {
    // SAFETY: `abd` is initialised with its size and lives through both calls.
    unsafe {
        let mut abd: APPBARDATA = std::mem::zeroed();
        abd.cbSize = size_of::<APPBARDATA>() as u32;
        if SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd) == 0 {
            return None;
        }
        let r = abd.rc;
        let side = side_of(abd.uEdge);
        let thickness = if matches!(side, Side::Left | Side::Right) { r.right - r.left } else { r.bottom - r.top };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32;
        Some(Taskbar { side, thickness, auto_hide: state & ABS_AUTOHIDE != 0 })
    }
}

/// Pixels of a rectangle of the screen: RGBA, alpha 255, row by row from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub rect: Rect,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadResult {
    Pixels(Shot),
    /// Game mode: nothing was read.
    Skipped,
    Failed,
}

struct Shared {
    busy: AtomicBool,
    result: Mutex<Option<ReadResult>>,
}

/// One reader thread; it sleeps while idle. A request while one is running is refused.
pub struct ScreenReader {
    tx: Option<Sender<Rect>>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl ScreenReader {
    pub fn new(hub: &Hub) -> ScreenReader {
        let (tx, rx) = channel::<Rect>();
        let shared = Arc::new(Shared { busy: AtomicBool::new(false), result: Mutex::new(None) });
        let (s, hwnd) = (Arc::clone(&shared), hub.id());
        let thread = std::thread::spawn(move || {
            for rect in rx {
                let result = guarded_read(rect);
                *s.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
                s.busy.store(false, Ordering::SeqCst);
                // SAFETY: posting to a window handle is allowed from any thread; a handle that
                // no longer exists only makes the call fail.
                unsafe { PostMessageW(hwnd as HWND, WM_SCREEN, 0, 0) };
            }
        });
        ScreenReader { tx: Some(tx), shared, thread: Some(thread) }
    }

    /// Asks for `rect` (device px). False when a read is still running.
    pub fn request(&self, rect: Rect) -> bool {
        if self.shared.busy.swap(true, Ordering::SeqCst) {
            return false;
        }
        let sent = self.tx.as_ref().is_some_and(|t| t.send(rect).is_ok());
        if !sent {
            self.shared.busy.store(false, Ordering::SeqCst);
        }
        sent
    }

    /// The finished result, once, after `Event::ScreenRead`.
    pub fn take(&self) -> Option<ReadResult> {
        self.shared.result.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

impl Drop for ScreenReader {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A fresh game-mode check right before the one place the screen is read.
fn guarded_read(rect: Rect) -> ReadResult {
    if Front::query().game {
        return ReadResult::Skipped;
    }
    blit(rect).map_or(ReadResult::Failed, ReadResult::Pixels)
}

fn blit(rect: Rect) -> Option<Shot> {
    let (w, h) = (rect.width(), rect.height());
    if w <= 0 || h <= 0 {
        return None;
    }
    // SAFETY: every handle is checked and released here; the DIB section holds w * h * 4 bytes.
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bits = null_mut();
        let dib = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut out = None;
        if !dib.is_null() && !bits.is_null() {
            let old = SelectObject(dc, dib);
            if BitBlt(dc, 0, 0, w, h, screen, rect.left, rect.top, SRCCOPY) != 0 {
                GdiFlush();
                let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                out = Some(Shot { rect, rgba: bgra_to_opaque_rgba(src) });
            }
            SelectObject(dc, old);
        }
        if !dib.is_null() {
            DeleteObject(dib);
        }
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        out
    }
}

fn bgra_to_opaque_rgba(src: &[u8]) -> Vec<u8> {
    src.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(name: &str, primary: bool) -> Monitor {
        let r = Rect { left: 0, top: 0, right: 10, bottom: 10 };
        Monitor { name: name.into(), rect: r, work: r, scale: 1.0, primary }
    }

    #[test]
    fn a_missing_monitor_falls_back_to_the_primary() {
        let list = [mon("A", false), mon("B", true)];
        assert_eq!(pick(&list, "A").unwrap().name, "A");
        assert_eq!(pick(&list, "gone").unwrap().name, "B");
        assert!(pick(&[], "A").is_none());
    }

    #[test]
    fn pixels_become_opaque_rgba() {
        assert_eq!(bgra_to_opaque_rgba(&[1, 2, 3, 0]), vec![3, 2, 1, 255]);
    }

    #[test]
    fn taskbar_edges() {
        assert_eq!(side_of(2), Side::Right);
        assert_eq!(side_of(3), Side::Bottom);
    }
}
