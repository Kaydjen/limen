//! The program: joins the app logic to the windows, the mouse, the screen and the clock.
//! One thread; the screen reader is the only other one.

mod anim;
mod cards;
mod effects;
mod fade;
mod front;
mod ground;
mod keys;
mod life;
mod mouse;
mod pointer;
mod poll;
mod popups;
mod save;
mod scale;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::app::{App, Event};
use crate::consts::Rgb;
use crate::platform::windows::sound::Sound;
use crate::platform::windows::timers::{self, CoalescedTimer, ExactTimer};
use crate::platform::windows::{
    GameGate, Hub, ScreenReader, Tray, WinId, frame, input, keyboard, system,
};
use cards::Cards;
use effects::Held;
use fade::Fade;
use ground::Ground;
use mouse::Mouse;
use pointer::Watch;
use popups::Popups;
use crate::view::Hit;

const POLL_TIMER: usize = 1;

pub struct Shell {
    hub: Hub,
    reader: ScreenReader,
    sound: Sound,
    tray: Option<Tray>,
    exact: Option<ExactTimer>,
    poll: Option<CoalescedTimer>,
    poll_ms: Option<u32>,
    app: App,
    cards: Cards,
    mouse: Mouse,
    ground: Ground,
    /// The colours on the screen, on their way to the chosen ones.
    fade: Fade,
    popups: Popups,
    /// The accent colour of Windows, where there is one.
    windows_colour: Option<Rgb>,
    gate: GameGate,
    monitor: String,
    state_path: Option<PathBuf>,
    locked: bool,
    display_off: bool,
    quit: bool,
    held: Option<Held>,
    pending_drag: Option<(i32, i32)>,
    watch: Watch,
    /// The button whose hint is on the screen.
    tip: Option<Hit>,
    /// The pointer is the up-down arrow.
    turning: bool,
    /// Key of the latest captured `Combo`: recording stays on until it is released so a repeat cannot fire.
    down: Option<u32>,
    /// Clock times are shown with 12 hours.
    h12: bool,
    next_front: i64,
    cursor_hidden_since: Option<i64>,
    dirty: bool,
    last_write: i64,
    last_frame: Option<i64>,
    last_raise: i64,
    raise_pending: bool,
    /// What is shown changed since it was drawn.
    redraw_due: bool,
    /// There was no state file: nobody has seen the panel yet.
    first_run: bool,
}

pub fn now_ms() -> i64 {
    system::monotonic_ms() as i64
}

/// Runs the program until it is told to quit.
pub fn run() {
    if let Some(mut shell) = Shell::new() {
        shell.start();
        shell.run_loop();
        shell.finish();
    }
}

impl Shell {
    pub(super) fn game(&self) -> bool {
        self.gate.active()
    }

    /// Nothing is looked at: the PC is locked, the display is off or a game owns the screen.
    pub(super) fn suspended(&self) -> bool {
        self.locked || self.display_off || self.game()
    }

    fn run_loop(&mut self) {
        while !self.quit {
            input::pump();
            while let Some(e) = input::next() {
                self.on_event(e);
            }
            self.on_time(now_ms());
            if !self.quit {
                self.sleep();
            }
        }
    }

    fn on_event(&mut self, e: input::Event) {
        use input::Event as E;
        let now = now_ms();
        match e {
            E::Timer(POLL_TIMER) => self.poll_pointer(now),
            E::ScreenRead => self.on_ground_read(now),
            E::MouseMove { .. } | E::MouseLeave { .. } | E::LeftDown { .. } | E::LeftUp { .. } | E::RightDown { .. }
            | E::RightUp { .. }
            | E::Wheel { .. }
            | E::CaptureLost { .. } => {
                self.on_mouse(e, now);
            }
            E::KeyDown { vk, .. } => {
                if let Some(k) = keys::from_vk(vk, keyboard::shift_down()) {
                    self.feed(Event::Key(k), now);
                }
            }
            E::Char { ch, .. } => {
                if let Some(k) = keys::from_char(ch) {
                    self.feed(Event::Key(k), now);
                }
            }
            E::Combo { vk, mods } => {
                self.down = Some(vk);
                if self.app.recording()
                    && let Some(rec) = keys::record(vk, mods)
                {
                    self.feed(Event::Record(rec), now);
                }
            }
            E::FocusLost { win } => self.on_focus_lost(win, now),
            // another display ends the settings and the menu, a window that moved to another monitor does not
            E::DisplayChanged => {
                self.feed(Event::Suspend, now);
                self.refresh_monitor(now);
            }
            E::DpiChanged { .. } => self.refresh_monitor(now),
            E::Suspending => {
                self.down = None;
                self.feed(Event::Suspend, now);
            }
            E::SettingChanged => {
                self.read_time_format(now);
                self.read_accent_colour(now);
            }
            E::TimeChanged | E::Resume => self.feed(Event::Clock { wall_ms: system::wall_ms() }, now),
            E::SessionLock | E::DisplayOff => self.set_suspended(e, true, now),
            E::SessionUnlock | E::DisplayOn => self.set_suspended(e, false, now),
            E::TaskbarCreated | E::TrayLeftClick | E::TrayRightClick => self.on_tray(&e, now),
            E::SecondInstance => self.call(now),
            E::HotKey => self.on_hotkey(now),
            E::Quit => self.quit = true,
            E::EndSession => self.write_state(now),
            E::Timer(_) | E::Exact => {}
        }
    }

    fn on_focus_lost(&mut self, win: WinId, now: i64) {
        self.down = None;
        if keyboard::holds(win) {
            keyboard::release();
            // the window that took the keyboard may have come over the panel
            self.raise_pending = true;
            let settings = self.app.settings().is_some();
            self.feed(Event::FocusLost, now);
            // the press that took the keyboard may be one outside, too short for the slow poll
            if settings && !self.suspended() {
                self.poll_pointer(now);
            }
        }
    }

    fn set_suspended(&mut self, e: input::Event, on: bool, now: i64) {
        match e {
            input::Event::SessionLock | input::Event::SessionUnlock => {
                self.locked = on;
                self.next_front = now;
                self.feed(Event::Lock(on), now);
            }
            _ => self.display_off = on,
        }
        self.watch.still = None;
        if on {
            self.down = None;
            self.feed(Event::Suspend, now);
            self.feed(Event::Pointer { pos: None, buttons: false }, now);
        }
    }

    /// Everything that is due, in one place.
    fn on_time(&mut self, now: i64) {
        if self.app.next_wake(now).is_some_and(|t| t <= now) {
            self.feed(Event::Tick, now);
        }
        if now >= self.next_front {
            self.check_front(now);
        }
        self.ground_due(now);
        self.release_held_due(now);
        self.sync_tip(now);
        self.sync_hotkey(now);
        self.step_frame(now);
        self.sync_cursor(now);
        self.write_due(now);
        self.sync_poll();
    }

    /// One frame of the motion: the dragged card, the reels, the windows.
    fn step_frame(&mut self, now: i64) {
        if let Some(p) = self.pending_drag.take() {
            self.cards.drag_to(p, now);
        }
        if self.app.animating() && !self.game() {
            let dt = self.last_frame.map_or(16, |t| now - t).max(1);
            self.feed(Event::Animate(dt as f32), now);
            self.last_frame = Some(now);
        } else {
            self.last_frame = None;
        }
        if self.fade.step(self.cards.visible(), self.popups.line_held(), now) {
            self.wear_colours();
            self.redraw_due = true;
            self.popups.due = true;
        }
        if std::mem::take(&mut self.redraw_due) && !self.game() && self.held.is_none() {
            self.redraw(now, false);
        }
        self.step_popups(now);
        self.cards.tick(now);
        self.raise_pending |= self.cards.take_out_of_order();
        // not in a motion: it would lose a frame, and what comes on the screen lands on top anyway
        if self.raise_pending && self.cards.visible() && !self.cards.animating() && !self.fade.running() && !self.popups.line_held() {
            self.cards.raise();
            (self.raise_pending, self.last_raise) = (false, now);
        }
        if !self.cards.animating() {
            self.cards.release_idle();
        }
    }

    /// Before a frame is drawn: the settings show whether the shortcut works.
    fn sync_hotkey(&mut self, now: i64) {
        if self.down.is_some_and(|vk| !keyboard::key_down(vk)) {
            self.down = None;
        }
        let capturing = self.app.recording() || self.down.is_some();
        input::set_capturing(capturing);
        let want = (!self.suspended() && !capturing)
            .then(|| self.app.hotkey().map(|k| keys::hotkey_vk(&k)))
            .flatten();
        let refused = !self.hub.set_hotkey(want);
        if want.is_some() && refused != self.app.hotkey_refused() {
            self.feed(Event::HotkeyRefused(refused), now);
        }
    }

    fn sync_poll(&mut self) {
        let input = poll::PollInput {
            suspended: self.suspended(),
            vis: self.app.vis(),
            needs_pointer: self.app.needs_pointer(),
            in_edge: self.watch.in_edge,
            resting: self.watch.resting,
            menu: self.app.menu().is_some(),
            away: self.watch.away && self.app.settings().is_some(),
        };
        let want = poll::poll_rate(input);
        if want == self.poll_ms {
            return;
        }
        // The old timer goes first: it is killed by the same id the new one uses.
        self.poll = None;
        self.poll = want.map(|ms| CoalescedTimer::start(&self.hub, POLL_TIMER, ms, if ms >= poll::IDLE_MS { ms / 2 } else { 0 }));
        self.poll_ms = want;
        if want.is_none() {
            self.watch.in_edge = false;
            self.watch.in_strip = false;
        }
    }

    fn frame_mode(&self) -> bool {
        !self.game() && (self.cards.animating() || self.app.animating() || self.fade.running())
    }

    /// The earliest moment something is due, if anything is.
    fn next_deadline(&self, now: i64) -> Option<i64> {
        let save = save::next_write(self.dirty, self.last_write, now, false);
        [
            self.app.next_wake(now),
            Some(self.next_front),
            self.ground.next_read(),
            self.held.as_ref().map(|h| h.until),
            save,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn sleep(&mut self) {
        if self.frame_mode() {
            frame();
            input::pump();
            return;
        }
        let now = now_ms();
        let at = self.next_deadline(now);
        match (&self.exact, at) {
            (Some(e), Some(t)) => {
                e.arm((t - now).max(1) as u64);
                timers::wait(None, Some(e));
            }
            (Some(e), None) => {
                e.cancel();
                timers::wait(None, Some(e));
            }
            (None, Some(t)) => timers::wait(Some(Instant::now() + Duration::from_millis((t - now).max(1) as u64)), None),
            (None, None) => timers::wait(None, None),
        }
    }
}
