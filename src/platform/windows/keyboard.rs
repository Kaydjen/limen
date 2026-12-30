//! The keyboard hand-over: the panel takes the foreground while the user types and gives it
//! back to the window it took it from. No tricks to force the foreground: if the system
//! refuses, `take` says so and the caller waits for the user's click.

use std::cell::Cell;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
};

use super::input::{WinId, set_typing};
use super::layer::Layer;
use crate::hotkey::Mods;

thread_local! {
    static PREVIOUS: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static OURS: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
}

/// Makes `layer` the foreground window. Returns whether it is in front afterwards.
pub fn take(layer: &Layer) -> bool {
    // SAFETY: a plain query.
    let before = unsafe { GetForegroundWindow() };
    PREVIOUS.with(|p| p.set(previous_after_take(before, is_ours(before), p.get())));
    let old = OURS.with(|o| o.replace(layer.hwnd()));
    if !old.is_null() && old != layer.hwnd() {
        set_typing(old, false);
    }
    set_typing(layer.hwnd(), true);
    layer.set_no_activate(false);
    // SAFETY: a plain call on our window.
    let ok = unsafe { SetForegroundWindow(layer.hwnd()) } != 0;
    layer.set_no_activate(true);
    // SAFETY: a plain query.
    ok && unsafe { GetForegroundWindow() } == layer.hwnd()
}

/// The window to give the keyboard back to: the program that had it, never a window of ours.
fn previous_after_take(before: HWND, before_is_ours: bool, kept: HWND) -> HWND {
    if before_is_ours { kept } else { before }
}

/// Whether the window belongs to this program: all of them live on this thread.
pub(super) fn is_ours(hwnd: HWND) -> bool {
    // SAFETY: a plain query; a null or dead handle gives zero.
    !hwnd.is_null() && unsafe { GetWindowThreadProcessId(hwnd, std::ptr::null_mut()) == GetCurrentThreadId() }
}

/// Whether `win` is the window that has the typing state.
pub fn holds(win: WinId) -> bool {
    OURS.with(|o| o.get() as WinId == win)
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

/// Whether a key is held, as the thread's message queue last saw it.
pub fn key_down(vk: u32) -> bool {
    // SAFETY: a plain query of this thread's key state.
    unsafe { GetKeyState(vk as i32) < 0 }
}

/// Whether Shift is held, as the message being handled saw it.
pub fn shift_down() -> bool {
    key_down(u32::from(VK_SHIFT))
}

/// The modifiers held right now, as the message being handled saw them.
pub fn mods() -> Mods {
    Mods {
        ctrl: key_down(u32::from(VK_CONTROL)),
        alt: key_down(u32::from(VK_MENU)),
        shift: key_down(u32::from(VK_SHIFT)),
        win: key_down(u32::from(VK_LWIN)) || key_down(u32::from(VK_RWIN)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_never_holds_a_window_of_ours() {
        let program = 1 as HWND;
        let ours = 2 as HWND;
        assert_eq!(previous_after_take(program, false, std::ptr::null_mut()), program);
        // from the panel to the menu and back: the program stays
        assert_eq!(previous_after_take(ours, true, program), program);
        assert!(previous_after_take(ours, true, std::ptr::null_mut()).is_null());
    }
}
