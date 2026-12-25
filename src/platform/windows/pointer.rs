//! The cursor position and the state of the mouse buttons. Polling only, no hooks.

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON};

use super::front::Front;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Buttons {
    pub left: bool,
    pub right: bool,
}

pub fn position() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: `p` is a valid out parameter.
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// The time of the user's last input of any kind: it says whether anything happened at all,
/// without asking what.
pub fn last_input() -> u32 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` is a valid out parameter with its size set.
    unsafe { GetLastInputInfo(&mut info) };
    info.dwTime
}

/// The buttons as the user means them (left stays left when the buttons are swapped). `None`
/// in game mode: nothing is read there.
pub fn buttons() -> Option<Buttons> {
    if Front::query().game {
        return None;
    }
    // SAFETY: plain queries; only mouse buttons are ever asked for.
    let (swapped, l, r) = unsafe { (GetSystemMetrics(SM_SWAPBUTTON) != 0, GetAsyncKeyState(i32::from(VK_LBUTTON)), GetAsyncKeyState(i32::from(VK_RBUTTON))) };
    Some(logical(swapped, l < 0, r < 0))
}

/// The key state names the physical buttons; the logical left one is the right one when swapped.
fn logical(swapped: bool, physical_left: bool, physical_right: bool) -> Buttons {
    if swapped {
        Buttons { left: physical_right, right: physical_left }
    } else {
        Buttons { left: physical_left, right: physical_right }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swapped_buttons_trade_places() {
        assert_eq!(logical(true, true, false), Buttons { left: false, right: true });
        assert_eq!(logical(false, true, false), Buttons { left: true, right: false });
    }
}
