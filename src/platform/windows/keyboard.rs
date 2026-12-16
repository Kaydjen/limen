//! The keyboard hand-over: the panel takes the foreground while the user types and gives it
//! back to the window it took it from. No tricks to force the foreground: if the system
//! refuses, `take` says so and the caller waits for the user's click.

use std::cell::Cell;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow, SetForegroundWindow};

use super::input::set_typing;
use super::layer::Layer;

thread_local! {
    static PREVIOUS: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static OURS: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
}

/// Makes `layer` the foreground window. Returns whether it is in front afterwards.
pub fn take(layer: &Layer) -> bool {
    // SAFETY: a plain query.
    let before = unsafe { GetForegroundWindow() };
    if before != layer.hwnd() {
        PREVIOUS.with(|p| p.set(before));
    }
    OURS.with(|o| o.set(layer.hwnd()));
    set_typing(layer.hwnd(), true);
    layer.set_no_activate(false);
    // SAFETY: a plain call on our window.
    let ok = unsafe { SetForegroundWindow(layer.hwnd()) } != 0;
    layer.set_no_activate(true);
    // SAFETY: a plain query.
    ok && unsafe { GetForegroundWindow() } == layer.hwnd()
}

/// Returns the foreground to the window recorded by `take`, only if we still hold it.
pub fn give_back() {
    let ours = OURS.with(|o| o.replace(std::ptr::null_mut()));
    let previous = PREVIOUS.with(|p| p.replace(std::ptr::null_mut()));
    if ours.is_null() {
        return;
    }
    set_typing(ours, false);
    // SAFETY: plain queries and one call on a window that is checked to exist.
    unsafe {
        if GetForegroundWindow() == ours && !previous.is_null() && IsWindow(previous) != 0 {
            SetForegroundWindow(previous);
        }
    }
}

/// Ends the typing state without touching the foreground: the user went to another window.
pub fn release() {
    let ours = OURS.with(|o| o.replace(std::ptr::null_mut()));
    PREVIOUS.with(|p| p.set(std::ptr::null_mut()));
    if !ours.is_null() {
        set_typing(ours, false);
    }
}

/// Whether Shift is held, as the message being handled saw it.
pub fn shift_down() -> bool {
    // SAFETY: a plain query.
    unsafe { GetKeyState(i32::from(VK_SHIFT)) < 0 }
}
