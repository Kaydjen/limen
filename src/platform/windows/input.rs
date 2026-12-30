//! Window messages turned into plain events. The window procedure only queues and returns:
//! nothing is handled inside it, so a message that arrives inside one of our own calls cannot
//! re-enter the app.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification, UnregisterPowerSettingNotification};
use windows_sys::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, TME_LEAVE,
    TRACKMOUSEEVENT, TrackMouseEvent, UnregisterHotKey,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::keyboard;
use super::util::{NAME, wide};
use crate::hotkey::Mods;

/// The window an event belongs to (its handle).
pub type WinId = isize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    MouseMove { win: WinId, x: i32, y: i32 },
    MouseLeave { win: WinId },
    LeftDown { win: WinId, x: i32, y: i32 },
    LeftUp { win: WinId, x: i32, y: i32 },
    RightDown { win: WinId, x: i32, y: i32 },
    RightUp { win: WinId, x: i32, y: i32 },
    /// `delta` is in 1/120 of a notch and may be smaller than a notch; `x`, `y` are screen px.
    Wheel { win: WinId, x: i32, y: i32, delta: i32 },
    CaptureLost { win: WinId },
    KeyDown { win: WinId, vk: u32 },
    Char { win: WinId, ch: char },
    /// A key pressed while recording a shortcut, with the modifiers held at that moment.
    Combo { vk: u32, mods: Mods },
    FocusLost { win: WinId },
    DpiChanged { win: WinId, dpi: u32 },
    DisplayChanged,
    /// The PC's clock or time zone was set.
    TimeChanged,
    /// A setting of the system changed, the way it shows the time among others.
    SettingChanged,
    /// The PC is going to sleep.
    Suspending,
    SessionLock,
    SessionUnlock,
    DisplayOn,
    DisplayOff,
    Resume,
    TaskbarCreated,
    TrayLeftClick,
    TrayRightClick,
    /// A second copy of the program was started and asks this one to show itself.
    SecondInstance,
    /// The global hotkey was pressed.
    HotKey,
    /// A coalescable timer fired (its id).
    Timer(usize),
    /// The exact timer fired.
    Exact,
    /// The screen reader has a result to take.
    ScreenRead,
    /// One of our windows was asked to close.
    Quit,
    /// Windows is about to end the session or has ended it: save now.
    EndSession,
}

pub(super) const WM_TRAY: u32 = WM_APP + 1;
pub(super) const WM_SCREEN: u32 = WM_APP + 2;

const WM_MOUSELEAVE: u32 = 0x02A3;
const HOTKEY_ID: i32 = 1;
const FLAG_TYPING: isize = 1;
const FLAG_TRACKING: isize = 2;
const FLAG_HUB: isize = 4;

thread_local! {
    static QUEUE: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static HIGH_SURROGATE: Cell<u16> = const { Cell::new(0) };
    /// Our windows show the up-down arrow in place of the ordinary one.
    static TURNING: Cell<bool> = const { Cell::new(false) };
    /// Key presses become `Combo` events and do not reach `DefWindowProcW`.
    static CAPTURING: Cell<bool> = const { Cell::new(false) };
}

pub fn set_capturing(on: bool) {
    CAPTURING.set(on);
}

fn cursor(turning: bool) -> HCURSOR {
    // SAFETY: a stock cursor of the system, shared and never freed.
    unsafe { LoadCursorW(null_mut(), if turning { IDC_SIZENS } else { IDC_ARROW }) }
}

/// The pointer over our windows from now on. With `now` it is over one of them or held by one,
/// and changes without waiting for the next mouse message.
pub fn set_turning_cursor(on: bool, now: bool) {
    TURNING.set(on);
    if now {
        // SAFETY: a stock cursor; the pointer is ours at this moment.
        unsafe { SetCursor(cursor(on)) };
    }
}

pub(super) fn push(e: Event) {
    QUEUE.with(|q| q.borrow_mut().push_back(e));
}

/// The next queued event, if any. Call `pump` first to move OS messages into the queue.
pub fn next() -> Option<Event> {
    QUEUE.with(|q| q.borrow_mut().pop_front())
}

/// Dispatch every waiting OS message; the window procedure turns them into events.
pub fn pump() {
    // SAFETY: a plain message loop on the thread that owns the windows.
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

pub(super) fn set_flag(hwnd: HWND, flag: isize, on: bool) {
    // SAFETY: the window belongs to this thread; the user data holds only our flag bits.
    unsafe {
        let old = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        let new = if on { old | flag } else { old & !flag };
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, new);
    }
}

pub(super) fn set_typing(hwnd: HWND, on: bool) {
    set_flag(hwnd, FLAG_TYPING, on);
}

fn has_flag(hwnd: HWND, flag: isize) -> bool {
    // SAFETY: a plain read of the window's user data.
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) & flag != 0 }
}

fn registered(name: &str) -> u32 {
    // SAFETY: the name is a NUL-terminated string that lives through the call.
    unsafe { RegisterWindowMessageW(wide(name).as_ptr()) }
}

pub(super) fn taskbar_created_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| registered("TaskbarCreated"))
}

pub(super) fn second_instance_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| registered("limen.second-instance"))
}

fn point(lp: LPARAM) -> (i32, i32) {
    (i32::from(lp as i16), i32::from((lp >> 16) as i16))
}

fn wheel_delta(wp: WPARAM) -> i32 {
    i32::from((wp >> 16) as i16)
}

fn track_leave(hwnd: HWND) {
    if has_flag(hwnd, FLAG_TRACKING) {
        return;
    }
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
    // SAFETY: a fully initialised request for our own window.
    if unsafe { TrackMouseEvent(&mut t) } != 0 {
        set_flag(hwnd, FLAG_TRACKING, true);
    }
}

/// The keyboard moving from one window of ours to another is not a loss of focus.
fn focus_lost(win: WinId, to_ours: bool) -> Option<Event> {
    (!to_ours).then_some(Event::FocusLost { win })
}

fn char_event(win: WinId, unit: u16) -> Option<Event> {
    let high = HIGH_SURROGATE.with(Cell::take);
    let ch = match unit {
        0xD800..=0xDBFF => {
            HIGH_SURROGATE.with(|h| h.set(unit));
            return None;
        }
        0xDC00..=0xDFFF if high != 0 => char::decode_utf16([high, unit]).next()?.ok()?,
        _ => char::from_u32(u32::from(unit))?,
    };
    (!ch.is_control()).then_some(Event::Char { win, ch })
}

fn display_state_event(lp: LPARAM) -> Option<Event> {
    // SAFETY: for this notification `lp` points to a setting block owned by the system for the
    // duration of the message.
    let s = unsafe { (lp as *const POWERBROADCAST_SETTING).as_ref()? };
    if !same_guid(&s.PowerSetting, &GUID_CONSOLE_DISPLAY_STATE) {
        return None;
    }
    Some(if s.Data[0] == 0 { Event::DisplayOff } else { Event::DisplayOn })
}

fn translate(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<Event> {
    let win = hwnd as WinId;
    let (x, y) = point(lp);
    match msg {
        WM_MOUSEMOVE => {
            track_leave(hwnd);
            Some(Event::MouseMove { win, x, y })
        }
        WM_MOUSELEAVE => {
            set_flag(hwnd, FLAG_TRACKING, false);
            Some(Event::MouseLeave { win })
        }
        WM_LBUTTONDOWN => Some(Event::LeftDown { win, x, y }),
        WM_LBUTTONUP => Some(Event::LeftUp { win, x, y }),
        WM_RBUTTONDOWN => Some(Event::RightDown { win, x, y }),
        WM_RBUTTONUP => Some(Event::RightUp { win, x, y }),
        WM_MOUSEWHEEL => Some(Event::Wheel { win, x, y, delta: wheel_delta(wp) }),
        // taking the capture again in the window that has it is no loss
        WM_CAPTURECHANGED if lp != hwnd as LPARAM => Some(Event::CaptureLost { win }),
        WM_KEYDOWN => Some(Event::KeyDown { win, vk: wp as u32 }),
        WM_CHAR => char_event(win, wp as u16),
        WM_KILLFOCUS => focus_lost(win, keyboard::is_ours(wp as HWND)),
        WM_DPICHANGED => Some(Event::DpiChanged { win, dpi: (wp & 0xFFFF) as u32 }),
        WM_DISPLAYCHANGE => Some(Event::DisplayChanged),
        WM_TIMECHANGE if has_flag(hwnd, FLAG_HUB) => Some(Event::TimeChanged),
        // the second one tells of a changed accent colour
        WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED if has_flag(hwnd, FLAG_HUB) => Some(Event::SettingChanged),
        WM_TIMER => Some(Event::Timer(wp)),
        WM_HOTKEY if wp as i32 == HOTKEY_ID => Some(Event::HotKey),
        WM_SCREEN => Some(Event::ScreenRead),
        WM_QUERYENDSESSION | WM_ENDSESSION if has_flag(hwnd, FLAG_HUB) => Some(Event::EndSession),
        WM_WTSSESSION_CHANGE => match wp as u32 {
            WTS_SESSION_LOCK => Some(Event::SessionLock),
            WTS_SESSION_UNLOCK => Some(Event::SessionUnlock),
            _ => None,
        },
        WM_POWERBROADCAST => match wp as u32 {
            PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => Some(Event::Resume),
            PBT_APMSUSPEND => Some(Event::Suspending),
            PBT_POWERSETTINGCHANGE => display_state_event(lp),
            _ => None,
        },
        WM_TRAY => match lp as u32 {
            WM_LBUTTONUP => Some(Event::TrayLeftClick),
            WM_RBUTTONUP | WM_CONTEXTMENU => Some(Event::TrayRightClick),
            _ => None,
        },
        m if m == taskbar_created_msg() => Some(Event::TaskbarCreated),
        m if m == second_instance_msg() && has_flag(hwnd, FLAG_HUB) => Some(Event::SecondInstance),
        _ => None,
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_MOUSEACTIVATE && !has_flag(hwnd, FLAG_TYPING) {
        return MA_NOACTIVATE as LRESULT;
    }
    if msg == WM_SETCURSOR && lp as u32 & 0xFFFF == HTCLIENT && TURNING.get() {
        // SAFETY: a stock cursor, asked for by the system for our own window.
        unsafe { SetCursor(cursor(true)) };
        return 1;
    }
    if msg == WM_CLOSE {
        // the windows stay until the loop ends; only the loop decides to quit
        push(Event::Quit);
        return 0;
    }
    if CAPTURING.get() {
        match msg {
            // Read modifiers here, before the keys can be released ahead of the loop.
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                push(Event::Combo { vk: wp as u32, mods: keyboard::mods() });
                return 0;
            }
            // Swallow without DefWindowProcW so Alt+key does not beep and Alt+F4 does not close.
            WM_CHAR | WM_SYSCHAR => return 0,
            _ => {}
        }
    }
    if let Some(e) = translate(hwnd, msg, wp, lp) {
        push(e);
    }
    // SAFETY: the default handling of the same message.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn register_class() {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        // SAFETY: the class name lives in a static allocation for the process lifetime.
        unsafe {
            let name: &'static [u16] = Box::leak(wide(NAME).into_boxed_slice());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: GetModuleHandleW(null()),
                hCursor: cursor(false),
                lpszClassName: name.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
        }
    });
}

/// Creates a hidden pop-up window of class and title "limen".
pub(super) fn create_window(ex_style: u32, w: i32, h: i32) -> HWND {
    register_class();
    let name = wide(NAME);
    // SAFETY: the strings live through the call; the class was registered above.
    unsafe {
        CreateWindowExW(ex_style, name.as_ptr(), name.as_ptr(), WS_POPUP, 0, 0, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null())
    }
}

fn mod_flags(m: Mods) -> u32 {
    (if m.ctrl { MOD_CONTROL } else { 0 })
        | (if m.alt { MOD_ALT } else { 0 })
        | (if m.shift { MOD_SHIFT } else { 0 })
        | (if m.win { MOD_WIN } else { 0 })
}

/// The hidden window that owns the tray, the timers and the system messages. It stays for
/// the whole run; the windows we draw may come and go.
pub struct Hub {
    hwnd: HWND,
    power: isize,
    hotkey: Option<(Mods, u32)>,
}

impl Hub {
    pub fn new() -> Option<Hub> {
        let hwnd = create_window(WS_EX_TOOLWINDOW, 0, 0);
        if hwnd.is_null() {
            return None;
        }
        set_flag(hwnd, FLAG_HUB, true);
        // SAFETY: the window is ours; both registrations are undone in `drop`.
        let power = unsafe {
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            RegisterPowerSettingNotification(hwnd, &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE)
        };
        Some(Hub { hwnd, power, hotkey: None })
    }

    /// Registers or unregisters the global shortcut. Returns whether the wanted state holds.
    pub fn set_hotkey(&mut self, want: Option<(Mods, u32)>) -> bool {
        if self.hotkey == want {
            return true;
        }
        // SAFETY: `self.hwnd` is our own hub window; `HOTKEY_ID` is unique to it.
        unsafe {
            if self.hotkey.take().is_some() {
                UnregisterHotKey(self.hwnd, HOTKEY_ID);
            }
            let Some((mods, vk)) = want else { return true };
            let ok = RegisterHotKey(self.hwnd, HOTKEY_ID, mod_flags(mods) | MOD_NOREPEAT, vk) != 0;
            if ok {
                self.hotkey = Some((mods, vk));
            }
            ok
        }
    }

    pub fn id(&self) -> WinId {
        self.hwnd as WinId
    }

    pub(super) fn hwnd(&self) -> HWND {
        self.hwnd
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.set_hotkey(None);
        // SAFETY: undoes what `new` did, on the same window.
        unsafe {
            if self.power != 0 {
                UnregisterPowerSettingNotification(self.power);
            }
            WTSUnRegisterSessionNotification(self.hwnd);
            DestroyWindow(self.hwnd);
        }
    }
}

fn same_guid(a: &windows_sys::core::GUID, b: &windows_sys::core::GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_are_signed_halves() {
        assert_eq!(point(((-5i16 as u16 as isize) << 16) | 7), (7, -5));
    }

    #[test]
    fn a_window_answers_with_the_cursor_that_was_set() {
        let hwnd = create_window(WS_EX_TOOLWINDOW, 0, 0);
        // SAFETY: a hidden window of this test, asked the way the system asks.
        let ask = || unsafe {
            SendMessageW(hwnd, WM_SETCURSOR, hwnd as WPARAM, HTCLIENT as LPARAM);
            GetCursor()
        };
        assert_eq!(ask(), cursor(false));
        set_turning_cursor(true, false);
        assert_eq!(ask(), cursor(true));
        set_turning_cursor(false, false);
        assert_eq!(ask(), cursor(false));
        assert_ne!(cursor(true), cursor(false));
        // SAFETY: made above.
        unsafe { DestroyWindow(hwnd) };
    }

    #[test]
    fn there_is_no_focus_lost_between_our_own_windows() {
        assert_eq!(focus_lost(1, true), None);
        assert_eq!(focus_lost(1, false), Some(Event::FocusLost { win: 1 }));
    }

    #[test]
    fn wheel_delta_keeps_sign_and_sub_notch() {
        assert_eq!(wheel_delta((-30i16 as u16 as usize) << 16), -30);
        assert_eq!(wheel_delta(120usize << 16), 120);
    }

    #[test]
    fn surrogate_pairs_join() {
        assert_eq!(char_event(1, 0xD83D), None);
        assert_eq!(char_event(1, 0xDE00), Some(Event::Char { win: 1, ch: '\u{1F600}' }));
        assert_eq!(char_event(1, u16::from(b':')), Some(Event::Char { win: 1, ch: ':' }));
        assert_eq!(char_event(1, 8), None);
    }
}
