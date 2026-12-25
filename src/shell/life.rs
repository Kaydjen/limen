//! Start and end: the state file, the tray, the monitor and the quit.

use std::path::PathBuf;

use super::cards::{Cards, Geo};
use super::ground::Ground;
use super::mouse::Mouse;
use super::pointer::Watch;
use super::{Shell, now_ms, save};
use crate::app::{App, Event, Saved};
use crate::platform::windows::sound::Sound;
use crate::platform::windows::timers::ExactTimer;
use crate::platform::windows::{GameGate, Hub, ScreenReader, Tray, TrayAction, TrayMenu, input, keyboard, screen, system};
use crate::ui;

const STATE_FILE: &str = "state.txt";
const TRAY_ICON_PX: u32 = 32;

/// Straight alpha from a premultiplied picture.
pub fn unpremultiply(rgba: &[u8]) -> Vec<u8> {
    let mut out = rgba.to_vec();
    for p in out.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        if a != 0 && a != 255 {
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    out
}

fn state_path() -> Option<PathBuf> {
    Some(system::state_dir()?.join(STATE_FILE))
}

/// A missing file means a first start.
fn load(path: Option<&PathBuf>) -> (Option<Saved>, Option<String>) {
    let Some(text) = path.and_then(|p| std::fs::read_to_string(p).ok()) else { return (None, None) };
    let (saved, monitor) = save::parse(&text);
    (Some(saved), monitor)
}

impl Shell {
    pub(super) fn new() -> Option<Shell> {
        let hub = Hub::new()?;
        let path = state_path();
        let (saved, name) = load(path.as_ref());
        let mon = screen::pick(&screen::monitors(), name.as_deref().unwrap_or(""))?;
        let geo = Geo::of(&mon);
        let (now, wall) = (now_ms(), system::wall_ms());
        let first_run = saved.is_none();
        let saved = saved.unwrap_or_else(|| first_start(geo.scale));
        let app = App::new(saved, now, wall);
        let windows_colour = system::accent_colour();
        let palette = app.look().palette(windows_colour);
        let mut cards = Cards::new(geo);
        cards.set_edge(app.place().edge);
        cards.set_palette(palette);
        let mut ground = Ground::new();
        ground.set_palette(palette);
        let tray = Tray::new(&hub, &unpremultiply(ui::tray_icon(TRAY_ICON_PX).data()), TRAY_ICON_PX as i32, TRAY_ICON_PX as i32);
        Some(Shell {
            reader: ScreenReader::new(&hub),
            hub,
            sound: Sound::new(),
            tray,
            exact: ExactTimer::new(),
            poll: None,
            poll_ms: None,
            app,
            cards,
            mouse: Mouse::default(),
            ground,
            windows_colour,
            gate: GameGate::default(),
            monitor: mon.name,
            state_path: path,
            locked: false,
            display_off: false,
            quit: false,
            held: None,
            pending_drag: None,
            watch: Watch::default(),
            tip: None,
            turning: false,
            h12: false,
            next_front: now,
            cursor_hidden_since: None,
            dirty: false,
            last_write: now - save::WRITE_GAP_MS,
            last_frame: None,
            last_raise: now,
            raise_pending: false,
            redraw_due: false,
            first_run,
        })
    }

    pub(super) fn start(&mut self) {
        let now = now_ms();
        // before anything is drawn
        self.h12 = system::clock_h12();
        self.feed(Event::TimeFormat { h12: self.h12 }, now);
        let s = self.cards.geo().screen();
        self.feed(Event::Screen { w: s.w, h: s.h }, now);
        self.feed(Event::Tick, now);
        self.check_front(now);
        if self.first_run {
            // a new user sees where the panel lives; written at once, so it happens only this time
            self.write_state(now);
            self.call(now);
        }
        self.sync_poll();
    }

    /// Everything we started is stopped and every held key and button given back.
    pub(super) fn finish(&mut self) {
        self.write_state(now_ms());
        keyboard::release();
        self.hub.set_hotkey(false);
        self.poll = None;
        self.cards.destroy();
        self.sound.stop();
        system::keep_awake(false);
        self.tray = None;
    }

    // ---- the state file ----

    pub(super) fn write_due(&mut self, now: i64) {
        let animating = self.cards.animating();
        if save::next_write(self.dirty, self.last_write, now, animating).is_some_and(|t| now >= t) {
            self.write_state(now);
        }
    }

    pub(super) fn write_state(&mut self, now: i64) {
        let Some(path) = self.state_path.as_ref() else { return };
        let text = save::compose(&self.app.saved(now, system::wall_ms()), &self.monitor);
        let _ = system::write_atomic(path, text.as_bytes());
        (self.dirty, self.last_write) = (false, now);
    }

    // ---- the system's settings ----

    /// A setting of the system changed: the way it shows the time may be another one now.
    pub(super) fn read_time_format(&mut self, now: i64) {
        let h12 = system::clock_h12();
        if h12 != self.h12 {
            self.h12 = h12;
            self.feed(Event::TimeFormat { h12 }, now);
        }
    }

    /// The accent colour of Windows may be another one: what wears it is drawn again.
    pub(super) fn read_accent_colour(&mut self, now: i64) {
        let colour = system::accent_colour();
        if colour == self.windows_colour {
            return;
        }
        self.windows_colour = colour;
        let palette = self.app.look().palette(colour);
        self.cards.set_palette(palette);
        self.ground.set_palette(palette);
        self.tip = None;
        if !self.game() {
            self.redraw(now, false);
        }
    }

    // ---- monitor ----

    /// The monitor changed its size, place or scale: find it again.
    pub(super) fn refresh_monitor(&mut self, now: i64) {
        let Some(m) = screen::find(&self.monitor) else { return };
        let geo = Geo::of(&m);
        if geo == self.cards.geo() {
            return;
        }
        self.monitor = m.name;
        self.cards.set_geo(geo);
        self.tip = None;
        let s = geo.screen();
        self.feed(Event::Screen { w: s.w, h: s.h }, now);
        if !self.game() {
            self.redraw(now, false);
        }
    }

    // ---- tray ----

    pub(super) fn on_tray(&mut self, e: &input::Event, now: i64) {
        let state = self.app.state();
        let menu = TrayMenu { pinned: state.pinned, autostart: system::autostart_enabled(), games_once: state.games_once };
        let action = self.tray.as_ref().and_then(|t| t.handle(e, menu));
        match action {
            Some(TrayAction::Call | TrayAction::Show) => self.call(now),
            Some(TrayAction::TogglePin) => {
                let pinned = !self.app.state().pinned;
                self.feed(Event::SetPinned(pinned), now);
            }
            Some(TrayAction::ToggleGamesOnce) => {
                let once = !self.app.state().games_once;
                self.feed(Event::SetGamesOnce(once), now);
            }
            Some(TrayAction::ToggleAutostart) => {
                let _ = if system::autostart_enabled() { system::autostart_remove() } else { system::autostart_set() };
            }
            Some(TrayAction::Quit) => self.quit = true,
            None => {}
        }
    }

    pub(super) fn call(&mut self, now: i64) {
        if !self.game() {
            self.feed(Event::Call, now);
        }
    }

    pub(super) fn on_hotkey(&mut self, now: i64) {
        self.check_front(now);
        if self.suspended() {
            return;
        }
        if self.app.vis() == crate::panel::Vis::Hidden {
            self.request_ground();
        }
        self.feed(Event::Toggle, now);
    }
}

/// A first start: clear of a taskbar on the right.
fn first_start(scale: f32) -> Saved {
    let mut saved = Saved::default();
    saved.place.offset = save::first_offset(screen::taskbar(), scale);
    saved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_alpha_restores_the_colour() {
        assert_eq!(unpremultiply(&[50, 100, 0, 100]), vec![128, 255, 0, 100]);
        assert_eq!(unpremultiply(&[9, 8, 7, 255]), vec![9, 8, 7, 255]);
        assert_eq!(unpremultiply(&[0, 0, 0, 0]), vec![0, 0, 0, 0]);
    }
}
