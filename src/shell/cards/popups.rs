//! The windows of the settings and of the menu: the card with its shadow, the small view beside
//! it, and the menu with its shadow. A picture is drawn only when what it shows changed, and
//! everything of a window that is gone is given back.

use super::*;
use crate::look::Line;
use crate::view::{MenuItem, SetHit};

/// The card grows into its place while it fades in, and back while it goes.
const CARD_MOVE_MS: i64 = 160;
const CARD_FADE_MS: i64 = 120;
const CARD_FROM: Pose = Pose { dx: 0.0, dy: 0.0, scale: 0.97, alpha: 0.0 };
/// The menu only comes in like this: it goes at once.
const MENU_MS: i64 = 120;
const MENU_FROM: Pose = Pose { dx: 0.0, dy: 0.0, scale: 0.96, alpha: 0.0 };

/// The windows of the settings and of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Card,
    Sample,
    Menu,
}

impl Slot {
    /// Comes in from `from`, or from where it is; one that is already coming is left alone.
    fn appear(&mut self, from: Pose, move_ms: i64, fade_ms: i64, now: i64) {
        if self.tween.target().alpha < 1.0 {
            let from = if self.on { self.tween.at(now) } else { from };
            self.go(from, Pose::REST, now, move_ms, fade_ms);
        }
    }

    /// Goes, once.
    fn leave(&mut self, to: Pose, move_ms: i64, fade_ms: i64, now: i64) {
        if self.tween.target().alpha > 0.0 {
            self.go(self.tween.at(now), to, now, move_ms, fade_ms);
        }
    }

    /// Stands at `pos` at once, also after it was dragged along with the panel.
    fn snap(&mut self, pos: (i32, i32), now: i64) {
        let to = self.tween.target();
        if self.rest == pos && (to.dx, to.dy) == (0.0, 0.0) {
            return;
        }
        self.rest = pos;
        if to.alpha > 0.0 {
            self.tween = Tween::new(Pose::REST, Pose::REST, now, 0, 0);
        }
        self.settled = false;
    }

    /// The window is there and is not on its way out.
    pub(super) fn up(&self) -> bool {
        self.on && self.tween.target().alpha > 0.0
    }
}

impl Cards {
    // ---- the card of the settings ----

    /// Draws the card if it shows something else now, and puts it at its place.
    pub fn show_settings(&mut self, v: &view::Settings, now: i64) {
        let g = self.geo;
        let size = (g.len(v.rect.w), g.len(v.rect.h));
        let s = &self.slots[CARD];
        if (!s.has_pic || s.size != size || self.repaint[CARD] || self.seen_settings.as_ref() != Some(v))
            && let Some(pic) = self.render(size, |r, pm| r.draw_settings(v, g.scale, pm))
        {
            self.slots[CARD].set_picture(pic, size);
            self.seen_settings = Some(v.clone());
            self.repaint[CARD] = false;
            self.extras_drawn = true;
        }
        self.slots[CARD].snap(g.px(v.rect.x, v.rect.y), now);
        self.slots[CARD].appear(CARD_FROM, CARD_MOVE_MS, CARD_FADE_MS, now);
    }

    /// The shadow of the card; it fades in and is never scaled.
    pub fn show_card_shadow(&mut self, now: i64) {
        let Some(rect) = self.seen_settings.as_ref().map(|v| v.rect) else { return };
        let g = self.geo;
        if !self.slots[CARD_SHADOW].has_pic {
            let pm = ui::shadow(g.scale);
            let size = (pm.width() as i32, pm.height() as i32);
            self.slots[CARD_SHADOW].set_picture(pm.take(), size);
        }
        self.slots[CARD_SHADOW].snap(g.px(rect.x - SHADOW_MARGIN, rect.y - SHADOW_MARGIN), now);
        self.slots[CARD_SHADOW].appear(GONE, 0, CARD_FADE_MS, now);
    }

    pub fn show_sample(&mut self, v: &view::Sample, now: i64) {
        let g = self.geo;
        let size = (g.len(v.rect.w + 2.0 * PREVIEW_MARGIN), g.len(v.rect.h + 2.0 * PREVIEW_MARGIN));
        let s = &self.slots[SAMPLE];
        if (!s.has_pic || s.size != size || self.repaint[SAMPLE] || self.seen_sample.as_ref() != Some(v))
            && let Some(pic) = self.render(size, |r, pm| r.draw_preview(&v.preview, g.scale, pm))
        {
            self.slots[SAMPLE].set_picture(pic, size);
            self.seen_sample = Some(v.clone());
            self.repaint[SAMPLE] = false;
            self.extras_drawn = true;
        }
        self.slots[SAMPLE].snap(g.px(v.rect.x - PREVIEW_MARGIN, v.rect.y - PREVIEW_MARGIN), now);
        self.slots[SAMPLE].appear(GONE, 0, CARD_FADE_MS, now);
    }

    /// Takes the small view and the shadow of the card off the screen at once, so that what is
    /// behind the small view can be read.
    pub fn hide_for_reading(&mut self) {
        for i in [CARD_SHADOW, SAMPLE] {
            self.slots[i].free();
            self.slots[i].tween = Tween::new(GONE, GONE, 0, 0, 0);
        }
        self.seen_sample = None;
    }

    /// The card, its shadow and the small view fade away; `release_idle` frees them then.
    pub fn close_settings(&mut self, now: i64) {
        self.slots[CARD].leave(CARD_FROM, CARD_MOVE_MS, CARD_FADE_MS, now);
        self.slots[CARD_SHADOW].leave(GONE, 0, CARD_FADE_MS, now);
        self.slots[SAMPLE].leave(GONE, 0, CARD_FADE_MS, now);
    }

    // ---- the menu ----

    /// `geo` is the monitor the menu is on, which need not be the panel's.
    pub fn show_menu(&mut self, v: &view::Menu, geo: Geo, now: i64) {
        if geo != self.menu_geo {
            self.close_menu();
            self.menu_geo = geo;
        }
        let size = (geo.len(v.rect.w), geo.len(v.rect.h));
        let s = &self.slots[MENU];
        if (!s.has_pic || s.size != size || self.repaint[MENU] || self.seen_menu.as_ref() != Some(v))
            && let Some(pic) = self.render(size, |r, pm| r.draw_menu(v, geo.scale, pm))
        {
            self.slots[MENU].set_picture(pic, size);
            self.seen_menu = Some(v.clone());
            self.repaint[MENU] = false;
            self.extras_drawn = true;
        }
        if !self.slots[MENU_SHADOW].has_pic {
            let pm = ui::menu_shadow(v.rect.h, geo.scale);
            let size = (pm.width() as i32, pm.height() as i32);
            self.slots[MENU_SHADOW].set_picture(pm.take(), size);
        }
        self.slots[MENU_SHADOW].snap(geo.px(v.rect.x - SHADOW_MARGIN, v.rect.y - SHADOW_MARGIN), now);
        self.slots[MENU_SHADOW].appear(GONE, 0, MENU_MS, now);
        self.slots[MENU].snap(geo.px(v.rect.x, v.rect.y), now);
        self.slots[MENU].appear(MENU_FROM, MENU_MS, MENU_MS, now);
    }

    /// At once: the windows and pictures of the menu go.
    pub fn close_menu(&mut self) {
        self.seen_menu = None;
        self.slots[MENU].destroy();
        self.slots[MENU_SHADOW].destroy();
    }

    // ---- what is where ----

    pub fn popup_of(&self, win: WinId) -> Option<Popup> {
        [(CARD, Popup::Card), (SAMPLE, Popup::Sample), (MENU, Popup::Menu)]
            .into_iter()
            .find(|&(i, _)| self.slots[i].id() == Some(win))
            .map(|(_, popup)| popup)
    }

    /// A screen point from the corner of the card, in logical px, also outside of the card.
    pub fn on_card(&self, p: (i32, i32), now: i64) -> Option<(f32, f32)> {
        self.seen_settings.as_ref()?;
        let o = self.slots[CARD].up().then(|| self.slots[CARD].at(now))?;
        Some(((p.0 - o.0) as f32 / self.geo.scale, (p.1 - o.1) as f32 / self.geo.scale))
    }

    /// What of the card is at a point of the screen; `None` beside it.
    pub fn settings_hit(&self, p: (i32, i32), now: i64) -> Option<SetHit> {
        let v = self.seen_settings.as_ref()?;
        let (x, y) = self.on_card(p, now)?;
        let inside = (0.0..v.rect.w).contains(&x) && (0.0..v.rect.h).contains(&y);
        inside.then(|| ui::hit_settings(v, x, y))
    }

    /// Where on a line a point of the screen is, 0..=1; the ends for a point beyond them.
    pub fn along(&self, line: Line, p: (i32, i32), now: i64) -> f32 {
        self.on_card(p, now).map_or(0.0, |(x, _)| ui::along(line, x))
    }

    /// The row of the menu at a point of the screen.
    pub fn menu_hit(&self, p: (i32, i32)) -> Option<MenuItem> {
        let v = self.seen_menu.as_ref().filter(|_| self.slots[MENU].up())?;
        let (x, y) = self.menu_geo.point_to_logical(p);
        v.rows.iter().find(|(_, r)| x >= r.x && x < r.right() && y >= r.y && y < r.bottom()).map(|(item, _)| *item)
    }

    /// The point is on the card, on the small view or on the menu.
    pub fn over_popups(&self, p: (i32, i32), now: i64) -> bool {
        let within = |i: usize, inset: i32| {
            let s = &self.slots[i];
            let o = s.at(now);
            s.up() && p.0 >= o.0 + inset && p.0 < o.0 + s.size.0 - inset && p.1 >= o.1 + inset && p.1 < o.1 + s.size.1 - inset
        };
        within(CARD, 0) || within(SAMPLE, self.geo.len(PREVIEW_MARGIN)) || within(MENU, 0)
    }

    pub fn menu_layer(&self) -> Option<&Layer> {
        self.slots[MENU].layer.as_ref()
    }

    /// Gives back the windows of the card and of the small view that have faded away, and the
    /// caches their drawing left.
    pub(super) fn release_popups(&mut self) {
        for i in [CARD_SHADOW, CARD, SAMPLE] {
            if self.slots[i].has_pic && !self.slots[i].on {
                self.slots[i].destroy();
            }
        }
        if !self.slots[CARD].has_pic {
            self.seen_settings = None;
        }
        if !self.slots[SAMPLE].has_pic {
            self.seen_sample = None;
        }
        if self.extras_drawn && [CARD, SAMPLE, MENU].into_iter().all(|i| !self.slots[i].has_pic) {
            self.extras_drawn = false;
            if let Some(r) = &mut self.renderer {
                r.clear_cache();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Event, Saved, Spot};

    const GEO: Geo = Geo { origin: (0, 0), size: (3840, 2160), scale: 2.25 };

    fn settings_open() -> App {
        let mut app = App::new(Saved::default(), 0, 0);
        app.event(Event::Screen { w: 1707.0, h: 960.0 }, 0);
        app.event(Event::Call, 0);
        app.event(Event::TrayMenu(Spot { at: (1600.0, 900.0), area: Rect { x: 0.0, y: 0.0, w: 1707.0, h: 960.0 } }), 0);
        app.event(Event::MenuClick(MenuItem::Settings), 0);
        app
    }

    /// Cards that hold the pictures of the card and of the small view, without real windows.
    fn shown() -> Cards {
        let app = settings_open();
        let mut c = Cards::new(GEO);
        c.seen_settings = app.settings();
        for i in [CARD_SHADOW, CARD, SAMPLE] {
            c.slots[i].set_picture(vec![0; 4], (1, 1));
            c.slots[i].appear(GONE, 0, 0, 0);
        }
        c
    }

    #[test]
    fn game_mode_destroys_every_window_of_the_settings_and_the_menu() {
        let mut c = shown();
        for i in [MENU_SHADOW, MENU] {
            c.slots[i].set_picture(vec![0; 4], (1, 1));
        }
        c.destroy();
        assert!(c.slots.iter().all(|s| !s.has_pic && s.layer.is_none() && !s.on));
        assert!(c.seen_settings.is_none() && c.seen_sample.is_none() && c.seen_menu.is_none());
    }

    #[test]
    fn slots_are_freed_after_the_settings_close() {
        let mut c = shown();
        c.extras_drawn = true;
        c.close_settings(0);
        c.tick(1000);
        c.release_idle();
        for i in [CARD_SHADOW, CARD, SAMPLE] {
            assert!(!c.slots[i].has_pic && c.slots[i].pic.capacity() == 0 && c.slots[i].layer.is_none(), "{i}");
        }
        assert!(c.seen_settings.is_none() && !c.extras_drawn && c.renderer.is_none());
    }

    #[test]
    fn a_window_that_comes_again_is_not_restarted_and_one_that_goes_leaves_once() {
        let mut s = Slot::new(false);
        s.appear(CARD_FROM, CARD_MOVE_MS, CARD_FADE_MS, 0);
        let first = s.tween;
        s.appear(CARD_FROM, CARD_MOVE_MS, CARD_FADE_MS, 50);
        assert_eq!(s.tween, first);
        s.leave(CARD_FROM, CARD_MOVE_MS, CARD_FADE_MS, 200);
        let going = s.tween;
        s.leave(CARD_FROM, CARD_MOVE_MS, CARD_FADE_MS, 250);
        assert_eq!(s.tween, going);
    }

    #[test]
    fn a_window_dragged_along_stands_at_its_new_place_after_the_drop() {
        let mut s = Slot::new(false);
        s.snap((10, 10), 0);
        s.appear(GONE, 0, 0, 0);
        s.tween = Tween::new(Pose { dx: 300.0, ..Pose::REST }, Pose { dx: 300.0, ..Pose::REST }, 0, 0, 0);
        s.snap((10, 10), 0);
        assert_eq!(s.at(0), (10, 10), "dropped where it was");
        s.snap((500, 20), 0);
        assert_eq!(s.at(0), (500, 20));
    }

    #[test]
    fn a_point_beside_the_card_hits_nothing_of_it() {
        let mut c = shown();
        let r = c.seen_settings.as_ref().unwrap().rect;
        c.slots[CARD].snap(GEO.px(r.x, r.y), 0);
        c.slots[CARD].on = true;
        assert_eq!(c.settings_hit(GEO.px(r.x + 2.0, r.y + 2.0), 0), Some(SetHit::Body));
        assert_eq!(c.settings_hit(GEO.px(r.x - 2.0, r.y + 2.0), 0), None);
        assert_eq!(c.settings_hit(GEO.px(r.x + 2.0, r.bottom() + 2.0), 0), None);
    }
}
