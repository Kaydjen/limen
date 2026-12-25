//! The settings and the menu on the screen: their windows follow the app, the small view reads
//! what is behind it, and the messages of their windows become events.

use super::cards::{Geo, Popup};
use super::ground::Ground;
use super::mouse::{Mouse, changed};
use super::{Shell, now_ms};
use crate::app::{Event, Spot};
use crate::geometry::Rect;
use crate::look::Palette;
use crate::platform::windows::input::Event as Input;
use crate::platform::windows::screen::{self, Rect as ScreenRect};
use crate::platform::windows::{Rect as Px, WinId, pointer};
use crate::view::{MenuItem, SetHit};

/// The screen is composed again after a window left it; a reading before that may still see it.
const SETTLE_MS: i64 = 50;
/// The reader was busy with another reading.
const RETRY_MS: i64 = 30;

#[derive(Default)]
pub(super) struct Popups {
    /// Their windows may show something else than the app wants.
    pub due: bool,
    pub sample: Option<SampleRead>,
    /// The monitor the menu was asked for on.
    pub menu_geo: Option<Geo>,
    /// What the left button went down on.
    card_press: Option<SetHit>,
    menu_press: Option<MenuItem>,
}

/// What is behind the small view: read once for a place, with a chooser of inks of its own.
pub(super) struct SampleRead {
    ground: Ground,
    /// The place it was read for.
    place: Option<(Rect, Geo)>,
    due: Option<i64>,
    read: bool,
}

impl Popups {
    pub fn pressed(&self) -> bool {
        self.card_press.is_some() || self.menu_press.is_some()
    }

    /// A line is being dragged: no window is raised meanwhile.
    pub fn line_held(&self) -> bool {
        matches!(self.card_press, Some(SetHit::Line(_)))
    }

    pub fn next_read(&self) -> Option<i64> {
        self.sample.as_ref().and_then(|s| s.due)
    }
}

/// The monitor without a taskbar that is out, in logical px from its own corner. A taskbar that
/// hides itself takes nothing from the work area.
fn free_area(monitor: ScreenRect, work: ScreenRect, scale: f32) -> Rect {
    Rect {
        x: (work.left - monitor.left) as f32 / scale,
        y: (work.top - monitor.top) as f32 / scale,
        w: work.width() as f32 / scale,
        h: work.height() as f32 / scale,
    }
}

impl Shell {
    // ---- the windows ----

    /// Brings the windows of the menu and of the settings up to what the app shows.
    pub(super) fn sync_popups(&mut self, now: i64) {
        if self.game() {
            return;
        }
        if let Some(menu) = self.app.menu() {
            let geo = self.popups.menu_geo.unwrap_or(self.cards.geo());
            self.cards.show_menu(&menu, geo, now);
        }
        // while the panel is dragged the card only moves along
        if !self.cards.dragging()
            && let Some(view) = self.app.settings()
        {
            self.cards.show_settings(&view, now);
            self.sync_sample(now);
        }
    }

    fn sync_sample(&mut self, now: i64) {
        let palette: Palette = self.app.look().palette(self.windows_colour);
        let s = self.popups.sample.get_or_insert_with(|| SampleRead { ground: Ground::new(), place: None, due: None, read: false });
        s.ground.set_palette(palette);
        let ground = &s.ground;
        let Some(view) = self.app.sample(now, &|line, tone| ground.ink(line, tone)) else { return };
        let place = Some((view.rect, self.cards.geo()));
        if s.place != place {
            (s.place, s.read, s.due) = (place, false, Some(now + SETTLE_MS));
            s.ground.cancel();
            self.cards.hide_for_reading();
        }
        if s.read {
            self.cards.show_sample(&view, now);
            self.cards.show_card_shadow(now);
        }
    }

    /// Takes away the windows of what has closed.
    fn drop_popups(&mut self, now: i64) {
        if self.app.menu().is_none() {
            self.cards.close_menu();
            self.popups.menu_press = None;
            self.popups.menu_geo = None;
        }
        if self.app.settings().is_none() {
            self.cards.close_settings(now);
            self.popups.sample = None;
            self.popups.card_press = None;
        }
    }

    pub(super) fn step_popups(&mut self, now: i64) {
        self.sample_due(now);
        if std::mem::take(&mut self.popups.due) {
            self.sync_popups(now);
            self.drop_popups(now);
            self.look_again(now);
        }
    }

    /// After a redraw something else may be under a pointer that stands still.
    fn look_again(&mut self, now: i64) {
        if self.suspended() || self.mouse.is_down() || self.popups.pressed() {
            return;
        }
        let (menu, settings) = (self.app.menu(), self.app.settings());
        if menu.is_none() && settings.is_none() {
            return;
        }
        let p = pointer::position();
        if let Some(v) = settings
            && let Some(hit) = changed(self.cards.settings_hit(p, now), v.hover)
        {
            self.feed(Event::SettingsHover(hit), now);
        }
        if let Some(m) = menu
            && let Some(item) = changed(self.cards.menu_hit(p), m.hover)
        {
            self.feed(Event::MenuHover(item), now);
        }
    }

    // ---- what is behind the small view ----

    /// Asks for the reading of the place of the small view when it is due.
    fn sample_due(&mut self, now: i64) {
        let suspended = self.suspended();
        let Some(s) = self.popups.sample.as_mut() else { return };
        if s.due.is_none_or(|t| t > now) || suspended {
            return;
        }
        let Some((rect, geo)) = s.place else { return };
        let (left, top) = geo.px(rect.x, rect.y);
        let (w, h) = (geo.len(rect.w), geo.len(rect.h));
        if self.ground.busy() || !self.reader.request(Px { left, top, right: left + w, bottom: top + h }) {
            s.due = Some(now + RETRY_MS);
            return;
        }
        s.ground.begin_bare((w, h));
        s.due = None;
    }

    /// Takes the answer of the reader if the small view was waiting for it.
    pub(super) fn on_sample_read(&mut self, now: i64) -> bool {
        let Some(s) = self.popups.sample.as_mut().filter(|s| s.ground.busy()) else { return false };
        if let Some(result) = self.reader.take() {
            s.ground.finish(result, now);
            s.read = true;
            self.popups.due = true;
        }
        true
    }

    // ---- messages of their windows ----

    /// Takes a mouse message that is for the card, the small view or the menu.
    pub(super) fn popup_mouse(&mut self, e: &Input, now: i64) -> bool {
        match *e {
            Input::MouseMove { win, x, y } => self.popup_move(win, (x, y), now),
            Input::MouseLeave { win } => self.popup_leave(win, now),
            Input::LeftDown { win, x, y } => self.popup_down(win, (x, y), now),
            Input::LeftUp { win, x, y } => self.popup_up(win, (x, y), now),
            // the right button does nothing on them, and nothing lets it through
            Input::RightDown { win, .. } | Input::RightUp { win, .. } => self.cards.popup_of(win).is_some(),
            Input::Wheel { x, y, delta, .. } => self.popup_wheel((x, y), delta, now),
            Input::CaptureLost { .. } => self.popup_lost(now),
            _ => false,
        }
    }

    fn popup_move(&mut self, win: WinId, client: (i32, i32), now: i64) -> bool {
        let Some(popup) = self.cards.popup_of(win) else { return false };
        let Some(p) = self.cards.screen_point(win, client, now) else { return true };
        match popup {
            Popup::Card => match self.popups.card_press {
                Some(SetHit::Line(line)) => {
                    let along = self.cards.along(line, p, now);
                    self.feed(Event::SettingsDrag { along }, now);
                }
                _ => self.hover_card(self.cards.settings_hit(p, now), now),
            },
            Popup::Menu => self.hover_menu_item(self.cards.menu_hit(p), now),
            Popup::Sample => {}
        }
        true
    }

    fn popup_leave(&mut self, win: WinId, now: i64) -> bool {
        let Some(popup) = self.cards.popup_of(win) else { return false };
        match popup {
            Popup::Card if self.popups.card_press.is_none() => self.hover_card(None, now),
            Popup::Menu => self.hover_menu_item(None, now),
            _ => {}
        }
        true
    }

    fn hover_card(&mut self, under: Option<SetHit>, now: i64) {
        let Some(v) = self.app.settings() else { return };
        if let Some(hit) = changed(under, v.hover) {
            self.feed(Event::SettingsHover(hit), now);
        }
    }

    fn hover_menu_item(&mut self, under: Option<MenuItem>, now: i64) {
        let Some(m) = self.app.menu() else { return };
        if let Some(item) = changed(under, m.hover) {
            self.feed(Event::MenuHover(item), now);
        }
    }

    fn popup_down(&mut self, win: WinId, client: (i32, i32), now: i64) -> bool {
        let Some(popup) = self.cards.popup_of(win) else { return false };
        let Some(p) = self.cards.screen_point(win, client, now) else { return true };
        match popup {
            Popup::Card => {
                if let Some(hit) = self.cards.settings_hit(p, now) {
                    self.popups.card_press = Some(hit);
                    self.cards.capture(win, true);
                    let along = match hit {
                        SetHit::Line(line) => self.cards.along(line, p, now),
                        _ => 0.0,
                    };
                    self.feed(Event::SettingsPress { hit, along }, now);
                }
            }
            Popup::Menu => {
                self.popups.menu_press = self.cards.menu_hit(p);
                if self.popups.menu_press.is_some() {
                    self.cards.capture(win, true);
                }
            }
            Popup::Sample => {}
        }
        true
    }

    fn popup_up(&mut self, win: WinId, client: (i32, i32), now: i64) -> bool {
        let at = self.cards.screen_point(win, client, now);
        // taken before the capture goes: its loss must find nothing to release
        if let Some(pressed) = self.popups.card_press.take() {
            self.cards.capture(win, false);
            let up = at.and_then(|p| self.cards.settings_hit(p, now));
            self.feed(Event::SettingsRelease, now);
            if up == Some(pressed) {
                self.feed(Event::SettingsClick(pressed), now);
            }
            self.popups.due = true;
            return true;
        }
        if let Some(pressed) = self.popups.menu_press.take() {
            self.cards.capture(win, false);
            if at.and_then(|p| self.cards.menu_hit(p)) == Some(pressed) {
                self.click_menu(pressed, now);
            }
            return true;
        }
        self.cards.popup_of(win).is_some()
    }

    fn click_menu(&mut self, item: MenuItem, now: i64) {
        // the settings must not open over a game that came since the last look
        if item == MenuItem::Settings {
            self.check_front(now);
        }
        self.feed(Event::MenuClick(item), now);
    }

    fn popup_wheel(&mut self, at: (i32, i32), delta: i32, now: i64) -> bool {
        // the menu lies over everything
        if self.cards.menu_hit(at).is_some() {
            return true;
        }
        let Some(hit) = self.cards.settings_hit(at, now) else { return false };
        self.feed(Event::SettingsWheel(hit, delta as f32 / 120.0), now);
        true
    }

    fn popup_lost(&mut self, now: i64) -> bool {
        let menu = self.popups.menu_press.take().is_some();
        if self.popups.card_press.take().is_some() {
            self.feed(Event::SettingsRelease, now);
            return true;
        }
        menu
    }

    // ---- ends and places ----

    /// The app ends the drag of the panel or of a line: the mouse is given back.
    pub(super) fn end_drag(&mut self) {
        self.pending_drag = None;
        self.mouse = Mouse::default();
        self.popups.card_press = None;
        self.cards.cancel_drag(now_ms());
        self.cards.release_capture();
    }

    /// Where a menu asked for at the screen point `at` goes, and on which monitor.
    pub(super) fn spot(&mut self, at: (i32, i32)) -> Spot {
        let monitor = screen::monitors().into_iter().find(|m| Geo::of(m).contains(at));
        let geo = monitor.as_ref().map_or(self.cards.geo(), Geo::of);
        self.popups.menu_geo = Some(geo);
        let area = match monitor {
            Some(m) => free_area(m.rect, m.work, geo.scale),
            None => {
                let s = geo.screen();
                Rect { x: 0.0, y: 0.0, w: s.w, h: s.h }
            }
        };
        Spot { at: geo.point_to_logical(at), area }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: ScreenRect = ScreenRect { left: -1920, top: 0, right: 0, bottom: 1080 };

    fn free(left: i32, top: i32, right: i32, bottom: i32) -> (f32, f32, f32, f32) {
        let work = ScreenRect { left: MONITOR.left + left, top: MONITOR.top + top, right: MONITOR.right - right, bottom: MONITOR.bottom - bottom };
        let r = free_area(MONITOR, work, 1.5);
        (r.x, r.y, r.w, r.h)
    }

    #[test]
    fn the_free_area_is_the_monitor_without_a_taskbar_on_each_side() {
        assert_eq!(free(0, 0, 0, 60), (0.0, 0.0, 1280.0, 680.0), "bottom");
        assert_eq!(free(0, 60, 0, 0), (0.0, 40.0, 1280.0, 680.0), "top");
        assert_eq!(free(90, 0, 0, 0), (60.0, 0.0, 1220.0, 720.0), "left");
        assert_eq!(free(0, 0, 90, 0), (0.0, 0.0, 1220.0, 720.0), "right");
    }

    #[test]
    fn a_taskbar_that_hides_takes_nothing_from_the_free_area() {
        assert_eq!(free(0, 0, 0, 0), (0.0, 0.0, 1280.0, 720.0));
    }
}
