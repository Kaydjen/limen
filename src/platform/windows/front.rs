//! What is in front of the desktop, from window-level queries only: the foreground window, its
//! rectangle and class, the cursor state and the shell's notification state. No process is
//! ever opened or read.

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows_sys::Win32::UI::Shell::SHQueryUserNotificationState;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::util::{NAME, from_wide};

const QUNS_BUSY: i32 = 2;
const QUNS_RUNNING_D3D_FULL_SCREEN: i32 = 3;
const QUNS_PRESENTATION_MODE: i32 = 4;

/// Classes of programs that may be full screen without being a game: VS Code and the
/// browsers, the terminals, Notepad, Explorer, the desktop, the taskbar, and ourselves.
const KNOWN_CLASSES: [&str; 11] = [
    "Chrome_WidgetWin_1",
    "MozillaWindowClass",
    "CASCADIA_HOSTING_WINDOW_CLASS",
    "ConsoleWindowClass",
    "Notepad",
    "CabinetWClass",
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    NAME,
];
/// Windows of the shell: they may cover a monitor but are no full-screen app.
const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];
/// Alt+Tab and Task View: they cover the monitor for a moment and say nothing about what is under them.
const SWITCHER_CLASSES: [&str; 2] = ["XamlExplorerHostIslandWindow", "MultitaskingViewFrame"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Front {
    /// A window that is neither titled nor maximised covers a whole monitor, or the shell
    /// says so, or the window also holds the cursor.
    pub full_screen: bool,
    pub cursor_hidden: bool,
    pub cursor_locked: bool,
    /// A Direct3D app owns the screen exclusively.
    pub exclusive: bool,
    /// The window in front is on the short list of ordinary programs.
    pub known_app: bool,
    /// The window in front only switches between windows.
    pub switcher: bool,
    /// Exclusive full screen, or full screen by a program that is not a known one. This is
    /// the instant answer; `GameGate` adds the delay on leaving.
    pub game: bool,
}

/// Plain numbers about the foreground window, for the pure decision.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    pub class: &'a str,
    pub window: RECT,
    pub monitor: RECT,
    /// A title bar, or maximised: with an auto-hide taskbar such a window covers the monitor too.
    pub ordinary: bool,
    pub cursor_locked: bool,
    pub notification: Option<i32>,
}

fn covers(a: &RECT, b: &RECT) -> bool {
    a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
}

/// `full_screen`, `exclusive`, `known_app`, `game` of a window; the cursor fields stay false.
pub fn classify(f: &Facts) -> Front {
    let switcher = SWITCHER_CLASSES.contains(&f.class);
    let shell = switcher || SHELL_CLASSES.contains(&f.class);
    let exclusive = f.notification == Some(QUNS_RUNNING_D3D_FULL_SCREEN);
    let shell_says_full = matches!(f.notification, Some(QUNS_BUSY | QUNS_PRESENTATION_MODE));
    let full_screen = !shell && covers(&f.window, &f.monitor) && (!f.ordinary || shell_says_full || f.cursor_locked);
    let known_app = KNOWN_CLASSES.contains(&f.class);
    Front { full_screen, exclusive, known_app, switcher, game: exclusive || (full_screen && !known_app), ..Front::default() }
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: the buffer and its length match.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    from_wide(&buf[..n.max(0) as usize])
}

fn cursor_hidden() -> bool {
    let mut ci = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, flags: 0, hCursor: std::ptr::null_mut(), ptScreenPos: windows_sys::Win32::Foundation::POINT { x: 0, y: 0 } };
    // SAFETY: `ci` is initialised with its size.
    unsafe { GetCursorInfo(&mut ci) != 0 && ci.flags & CURSOR_SHOWING == 0 }
}

/// The cursor is held inside a rectangle smaller than the whole desktop.
fn cursor_locked() -> bool {
    let mut clip = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: plain queries with valid out parameters.
    let (got, desk) = unsafe {
        let got = GetClipCursor(&mut clip) != 0;
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        (got, RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) })
    };
    got && !covers(&clip, &desk)
}

impl Front {
    pub fn query() -> Front {
        // SAFETY: plain queries; nothing but window handles and local buffers is involved.
        let hwnd = unsafe { GetForegroundWindow() };
        let mut front = Front { cursor_hidden: cursor_hidden(), cursor_locked: cursor_locked(), ..Front::default() };
        let mut state = 0i32;
        // SAFETY: `state` is a valid out parameter.
        let have_state = unsafe { SHQueryUserNotificationState(&mut state) } >= 0;
        let notification = have_state.then_some(state);
        if hwnd.is_null() {
            front.exclusive = notification == Some(QUNS_RUNNING_D3D_FULL_SCREEN);
            front.game = front.exclusive;
            return front;
        }
        let class = class_of(hwnd);
        let (window, monitor, ordinary) = window_facts(hwnd);
        let c = classify(&Facts { class: &class, window, monitor, ordinary, cursor_locked: front.cursor_locked, notification });
        Front { cursor_hidden: front.cursor_hidden, cursor_locked: front.cursor_locked, ..c }
    }
}

fn window_facts(hwnd: HWND) -> (RECT, RECT, bool) {
    let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: valid out parameters; `mi` carries its size.
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetWindowRect(hwnd, &mut wr) == 0 || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            // an empty window covers nothing
            return (RECT { left: 0, top: 0, right: 0, bottom: 0 }, RECT { left: 0, top: 0, right: 1, bottom: 1 }, true);
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        (wr, mi.rcMonitor, style & WS_CAPTION == WS_CAPTION || style & WS_MAXIMIZE != 0)
    }
}

/// Game mode with its delay: on at once, off only after `CLEAR_NEEDED` clear checks in a row,
/// made `CHECK_MS` apart, so a quick switch of windows inside a game does not reopen anything.
#[derive(Debug, Default)]
pub struct GameGate {
    active: bool,
    clear: u8,
}

impl GameGate {
    pub const CHECK_MS: u64 = 200;
    pub const CLEAR_NEEDED: u8 = 3;

    /// The answer to what is in front now. A window switcher changes nothing: a game may be under it.
    pub fn see(&mut self, f: &Front) -> bool {
        if f.switcher && !f.game { self.active } else { self.update(f.game) }
    }

    fn update(&mut self, game_now: bool) -> bool {
        if game_now {
            self.active = true;
            self.clear = 0;
        } else if self.active {
            self.clear += 1;
            if self.clear >= Self::CLEAR_NEEDED {
                self.active = false;
                self.clear = 0;
            }
        }
        self.active
    }

    pub fn active(&self) -> bool {
        self.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MON: RECT = RECT { left: 0, top: 0, right: 3840, bottom: 2160 };
    const WORK: RECT = RECT { left: 0, top: 0, right: 3784, bottom: 2160 };

    fn facts(class: &str, window: RECT, caption: bool, n: Option<i32>) -> Front {
        classify(&Facts { class, window, monitor: MON, ordinary: caption, cursor_locked: false, notification: n })
    }

    #[test]
    fn full_screen_code_editor_is_full_screen_but_no_game() {
        let f = facts("Chrome_WidgetWin_1", MON, false, Some(1));
        assert!(f.full_screen && f.known_app && !f.game && !f.exclusive);
    }

    #[test]
    fn unknown_full_screen_window_is_a_game() {
        let f = facts("UnrealWindow", MON, false, Some(1));
        assert!(f.full_screen && !f.known_app && f.game);
    }

    #[test]
    fn exclusive_is_a_game_even_for_a_known_class() {
        let f = facts("Chrome_WidgetWin_1", MON, false, Some(QUNS_RUNNING_D3D_FULL_SCREEN));
        assert!(f.exclusive && f.game);
    }

    #[test]
    fn maximised_window_with_a_title_bar_is_not_full_screen() {
        let f = facts("SomeApp", WORK, true, Some(1));
        assert!(!f.full_screen && !f.game);
        assert!(!facts("SomeApp", MON, true, Some(1)).game);
    }

    #[test]
    fn an_ordinary_window_that_holds_the_cursor_is_a_game() {
        let f = Facts { class: "SomeGame", window: MON, monitor: MON, ordinary: true, cursor_locked: true, notification: Some(1) };
        assert!(classify(&f).game);
        assert!(!classify(&Facts { class: "Chrome_WidgetWin_1", ..f }).game);
    }

    #[test]
    fn the_desktop_never_counts() {
        let f = facts("Progman", MON, false, Some(QUNS_BUSY));
        assert!(!f.full_screen && !f.game);
    }

    #[test]
    fn a_window_switcher_neither_starts_game_mode_nor_ends_it() {
        let switcher = facts("XamlExplorerHostIslandWindow", MON, false, Some(QUNS_BUSY));
        assert!(!switcher.full_screen && !switcher.game);
        let mut g = GameGate::default();
        assert!(!g.see(&switcher));
        assert!(g.see(&facts("UnrealWindow", MON, false, Some(1))));
        for _ in 0..10 {
            assert!(g.see(&switcher), "the game is still under it");
        }
        let editor = facts("Chrome_WidgetWin_1", MON, false, Some(1));
        assert!(g.see(&editor) && g.see(&editor) && !g.see(&editor));
    }

    #[test]
    fn game_gate_enters_at_once_and_leaves_after_three_clear_checks() {
        let mut g = GameGate::default();
        assert!(g.update(true));
        assert!(g.update(false));
        assert!(g.update(false));
        assert!(g.update(true), "a game check in between starts the count again");
        assert!(g.update(false));
        assert!(g.update(false));
        assert!(!g.update(false));
        assert!(!g.update(false));
    }
}
