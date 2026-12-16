//! A coalescable timer, an exact one, and the message wait with a deadline.

use std::ptr::null;
use std::time::Instant;

use windows_sys::Win32::Foundation::{HANDLE, CloseHandle, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::input::{Event, Hub, pump, push};

/// Ticks as `Event::Timer(id)`; the system may delay a tick by up to `tolerance_ms` to wake
/// the processor together with other work.
pub struct CoalescedTimer {
    hub: isize,
    id: usize,
}

impl CoalescedTimer {
    pub fn start(hub: &Hub, id: usize, period_ms: u32, tolerance_ms: u32) -> CoalescedTimer {
        // SAFETY: a timer on our own window, killed in `drop`.
        unsafe { SetCoalescableTimer(hub.hwnd(), id, period_ms, None, tolerance_ms) };
        CoalescedTimer { hub: hub.id(), id }
    }

    pub fn stop(&self) {
        // SAFETY: a plain call on our own window.
        unsafe { KillTimer(self.hub as _, self.id) };
    }
}

impl Drop for CoalescedTimer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A one-shot timer that wakes the message wait on time (high resolution where the system has
/// it) and shows up as `Event::Exact`.
pub struct ExactTimer(HANDLE);

impl ExactTimer {
    pub fn new() -> Option<ExactTimer> {
        // SAFETY: an unnamed timer; the handle is closed in `drop`.
        let h = unsafe {
            let hi = CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
            if hi.is_null() { CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS) } else { hi }
        };
        (!h.is_null()).then_some(ExactTimer(h))
    }

    /// Fires once, `ms` from now; replaces an earlier setting.
    pub fn arm(&self, ms: u64) {
        let due = -((ms.min(i64::MAX as u64 / 10_000) as i64) * 10_000);
        // SAFETY: `due` outlives the call.
        unsafe { SetWaitableTimer(self.0, &due, 0, None, null(), 0) };
    }

    pub fn cancel(&self) {
        // SAFETY: a plain call on our handle.
        unsafe { CancelWaitableTimer(self.0) };
    }
}

impl Drop for ExactTimer {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// Whole milliseconds to wait, rounded up so the wait never ends before the deadline.
fn timeout_ms(deadline: Option<Instant>, now: Instant) -> u32 {
    let Some(d) = deadline else { return INFINITE };
    let left = d.saturating_duration_since(now);
    let ms = left.as_millis() + u128::from(left.subsec_nanos() % 1_000_000 != 0);
    ms.min(u128::from(INFINITE - 1)) as u32
}

/// Sleeps until a message arrives, the exact timer fires or the deadline passes, then moves the
/// waiting messages into the event queue. The wait itself is as coarse as the system clock
/// tick; use the exact timer where that matters.
pub fn wait(deadline: Option<Instant>, exact: Option<&ExactTimer>) {
    let handles: Vec<HANDLE> = exact.map(|e| e.0).into_iter().collect();
    let ms = timeout_ms(deadline, Instant::now());
    // SAFETY: `handles` holds valid handles and outlives the call.
    let r = unsafe { MsgWaitForMultipleObjectsEx(handles.len() as u32, handles.as_ptr(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
    if !handles.is_empty() && r == WAIT_OBJECT_0 {
        push(Event::Exact);
    }
    pump();
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_rounds_up_and_never_goes_negative() {
        let now = Instant::now();
        assert_eq!(timeout_ms(Some(now + std::time::Duration::from_micros(1500)), now), 2);
        assert_eq!(timeout_ms(Some(now + std::time::Duration::from_millis(5)), now), 5);
        assert_eq!(timeout_ms(Some(now), now + std::time::Duration::from_secs(1)), 0);
        assert_eq!(timeout_ms(None, now), INFINITE);
    }
}
