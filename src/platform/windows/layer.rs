//! A layered, topmost, no-activate tool window with one picture buffer it owns.

use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::input::{WinId, create_window};

/// A frame is one compositor period; the fallback sleep imitates it.
const FRAME_FALLBACK: Duration = Duration::from_millis(16);
/// `DwmFlush` that returns sooner than this did not wait for the compositor.
const FLUSH_TOO_FAST: Duration = Duration::from_millis(2);

/// The most windows over ours that are looked at.
const MOST_ABOVE: usize = 300;

pub struct Layer {
    hwnd: HWND,
    dc: HDC,
    dib: HBITMAP,
    /// The bitmap the DC came with; a selected bitmap cannot be deleted.
    stock: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
    pos: (i32, i32),
    alpha: u8,
    /// The system has the picture: only the place and the alpha are left to tell it.
    handed_over: bool,
}

impl Layer {
    /// Created hidden. A `click_through` layer lets the mouse through to the window under it.
    pub fn new(click_through: bool) -> Option<Layer> {
        let mut ex = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        if click_through {
            ex |= WS_EX_TRANSPARENT;
        }
        let hwnd = create_window(ex, 0, 0);
        if hwnd.is_null() {
            return None;
        }
        // SAFETY: a memory DC that is deleted in `drop`.
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        Some(Layer { hwnd, dc, dib: null_mut(), stock: null_mut(), bits: null_mut(), w: 0, h: 0, pos: (0, 0), alpha: 255, handed_over: false })
    }

    pub fn id(&self) -> WinId {
        self.hwnd as WinId
    }

    pub(super) fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    /// Copies a premultiplied RGBA picture into the buffer (made again when the size changes).
    pub fn put(&mut self, rgba: &[u8], w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 || rgba.len() != (w as usize) * (h as usize) * 4 {
            return false;
        }
        if (w, h) != (self.w, self.h) || self.dib.is_null() {
            self.free();
            if !self.make_buffer(w, h) {
                return false;
            }
        }
        // SAFETY: `bits` points to the DIB section of exactly w * h * 4 bytes.
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, rgba.len()) };
        rgba_to_bgra(rgba, dst);
        self.handed_over = false;
        true
    }

    fn make_buffer(&mut self, w: i32, h: i32) -> bool {
        let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits = null_mut();
        // SAFETY: `bi` is fully initialised; the section is selected into our DC and deleted
        // in `free`.
        let dib = unsafe { CreateDIBSection(self.dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        if dib.is_null() || bits.is_null() {
            return false;
        }
        // SAFETY: both handles are valid.
        self.stock = unsafe { SelectObject(self.dc, dib) };
        (self.dib, self.bits, self.w, self.h) = (dib, bits.cast(), w, h);
        true
    }

    /// Moves and fades without touching the pixels. Positions are in device px.
    pub fn place(&mut self, x: i32, y: i32, alpha: u8) -> bool {
        if self.dib.is_null() && !self.handed_over {
            return false;
        }
        self.pos = (x, y);
        self.alpha = alpha;
        let dst = POINT { x, y };
        let size = SIZE { cx: self.w, cy: self.h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
        if self.handed_over {
            // SAFETY: the structures outlive the call; without a source the system keeps the picture it has.
            return unsafe { UpdateLayeredWindow(self.hwnd, null_mut(), &dst, null(), null_mut(), null(), 0, &blend, ULW_ALPHA) != 0 };
        }
        // SAFETY: all structures are initialised and outlive the call; the DC holds our buffer.
        self.handed_over = unsafe { UpdateLayeredWindow(self.hwnd, null_mut(), &dst, &size, self.dc, &src, 0, &blend, ULW_ALPHA) != 0 };
        self.handed_over
    }

    /// Shows without activating; topmost is asserted again on every show.
    pub fn show(&self) {
        // SAFETY: plain calls on our window.
        unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
        self.raise();
    }

    pub fn hide(&self) {
        // SAFETY: a plain call on our window.
        unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }

    pub fn raise(&self) {
        // SAFETY: a plain call on our window.
        unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }

    /// A window that is not one of `ours` lies over this one.
    pub fn is_covered(&self, ours: &[WinId]) -> bool {
        let rect_of = |hwnd: HWND| {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            // SAFETY: `r` is a valid out parameter.
            (unsafe { GetWindowRect(hwnd, &mut r) } != 0).then_some(r)
        };
        let Some(mine) = rect_of(self.hwnd) else { return false };
        let mut above = self.hwnd;
        // the order may change while it is walked: the number of steps is limited
        for _ in 0..MOST_ABOVE {
            // SAFETY: plain queries; a window that is gone meanwhile gives null.
            above = unsafe { GetWindow(above, GW_HWNDPREV) };
            if above.is_null() {
                return false;
            }
            let other = !ours.contains(&(above as WinId)) && unsafe { IsWindowVisible(above) } != 0;
            if other && rect_of(above).is_some_and(|r| r.left < mine.right && mine.left < r.right && r.top < mine.bottom && mine.top < r.bottom) {
                return true;
            }
        }
        false
    }

    pub fn is_visible(&self) -> bool {
        // SAFETY: a plain query.
        unsafe { IsWindowVisible(self.hwnd) != 0 }
    }

    /// Forgets the picture; the window stays.
    pub fn free(&mut self) {
        self.handed_over = false;
        self.drop_buffer();
    }

    /// Drops our copy of a picture that is handed over: it can still be moved and faded.
    pub fn drop_handed_over(&mut self) {
        if self.handed_over {
            self.drop_buffer();
        }
    }

    fn drop_buffer(&mut self) {
        if self.dib.is_null() {
            return;
        }
        // SAFETY: the section is deselected before it is deleted.
        unsafe {
            SelectObject(self.dc, self.stock);
            DeleteObject(self.dib);
        }
        (self.dib, self.bits, self.w, self.h) = (null_mut(), null_mut(), 0, 0);
    }

    /// Takes or gives back the mouse capture (a drag keeps getting events outside the window).
    pub fn capture(&self, on: bool) {
        // SAFETY: plain calls.
        unsafe {
            if on {
                SetCapture(self.hwnd);
            } else {
                ReleaseCapture();
            }
        }
    }

    pub(super) fn set_no_activate(&self, on: bool) {
        // SAFETY: changes one extended-style bit of our own window.
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let bit = WS_EX_NOACTIVATE as isize;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex | bit } else { ex & !bit });
        }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        self.free();
        // SAFETY: both handles belong to us and are released once.
        unsafe {
            DeleteDC(self.dc);
            DestroyWindow(self.hwnd);
        }
    }
}

/// Premultiplied RGBA to the premultiplied BGRA of a layered window.
pub fn rgba_to_bgra(src: &[u8], dst: &mut [u8]) {
    for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
        *d = [s[2], s[1], s[0], s[3]];
    }
}

/// Waits for the next compositor frame. When the compositor does not wait (error, composition
/// off, a locked session) it sleeps one frame instead, so a loop never spins.
pub fn frame() -> Duration {
    let t = Instant::now();
    // SAFETY: a plain call without arguments.
    let hr = unsafe { DwmFlush() };
    if hr < 0 || t.elapsed() < FLUSH_TOO_FAST {
        std::thread::sleep(FRAME_FALLBACK.saturating_sub(t.elapsed()));
    }
    t.elapsed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_swap_and_alpha_stays() {
        let mut out = [0u8; 8];
        rgba_to_bgra(&[1, 2, 3, 4, 10, 20, 30, 40], &mut out);
        assert_eq!(out, [3, 2, 1, 4, 30, 20, 10, 40]);
    }

    #[test]
    fn new_picture_sizes_do_not_leak_bitmaps() {
        let count = || unsafe {
            windows_sys::Win32::System::Threading::GetGuiResources(windows_sys::Win32::System::Threading::GetCurrentProcess(), windows_sys::Win32::System::Threading::GR_GDIOBJECTS)
        };
        let mut layer = Layer::new(false).unwrap();
        assert!(layer.put(&[0; 16], 2, 2));
        let before = count();
        for i in 0..200 {
            let w = 2 + i % 2;
            assert!(layer.put(&vec![0; (w * 2 * 4) as usize], w, 2));
        }
        assert!(count() <= before + 5, "{before} -> {}", count());
    }
}
