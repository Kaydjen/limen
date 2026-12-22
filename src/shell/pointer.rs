//! The pointer: the poll for the strip and for what is outside our windows, the window mouse
//! messages, dragging the panel and the hover hint.

use super::Shell;
use super::mouse::Act;
use super::poll::wants_buttons;
use crate::app::{Card, Event};
use crate::geometry::{self, Rect};
use crate::panel::Vis;
use crate::platform::windows::input::Event as Input;
use crate::platform::windows::{WinId, pointer, screen};
use crate::ui;
use crate::view::Hit;

/// How long the pointer rests on an element before its hint shows.
const HINT_MS: i64 = 500;
/// Distance of the hint's bottom edge above the pointer (logical px).
const TIP_LIFT: f32 = 20.0;

#[derive(Default)]
pub(super) struct Watch {
    pub in_edge: bool,
    pub in_strip: bool,
    left: bool,
}

/// The element the pointer rests on and since when; `shown` also covers an element without a hint.
#[derive(Default)]
pub(super) struct Tip {
    hover: Option<Hit>,
    since: i64,
    shown: bool,
}

fn inside(r: &Rect, p: (f32, f32)) -> bool {
    p.0 >= r.x && p.0 < r.right() && p.1 >= r.y && p.1 < r.bottom()
}

impl Shell {
    // ---- the poll ----

    pub(super) fn poll_pointer(&mut self, now: i64) {
        let geo = self.cards.geo();
        let at = pointer::position();
        let logical = geo.point_to_logical(at);
        let place = self.app.place();
        let in_edge = geometry::edge_strip(&place, geo.screen()).contains(logical);
        let in_strip = geometry::strip(&place, geo.screen()).contains(logical);
        if self.app.vis() == Vis::Hidden {
            if (in_edge && !self.watch.in_edge) || (in_strip && !self.watch.in_strip) {
                self.check_front(now);
            }
            if in_strip && !self.watch.in_strip && !self.suspended() {
                self.request_ground();
            }
        }
        self.watch.in_edge = in_edge;
        self.watch.in_strip = in_strip;
        if self.suspended() {
            return;
        }
        let vis = self.app.vis();
        let left = if wants_buttons(vis, in_edge) { pointer::buttons().is_some_and(|b| b.left) } else { self.mouse.is_down() };
        self.feed(Event::Pointer { pos: Some(logical), buttons: left }, now);
        let outside = self.app.vis() == Vis::Expanded && !self.mouse.is_down() && !inside(&self.app.rects().1, logical);
        if left && !self.watch.left && outside {
            self.feed(Event::OutsidePress, now);
        }
        self.watch.left = left;
    }

    // ---- messages of our windows ----

    pub(super) fn on_mouse(&mut self, e: Input, now: i64) {
        match e {
            Input::MouseMove { win, x, y } => self.on_move(win, (x, y), now),
            Input::MouseLeave { win } => self.on_leave(win, now),
            Input::LeftDown { win, x, y } => self.on_down(win, (x, y), now),
            Input::LeftUp { x, y, .. } => self.on_up((x, y), now),
            Input::Wheel { x, y, delta, .. } => self.on_wheel((x, y), delta, now),
            Input::CaptureLost { .. } => self.on_capture_lost(now),
            _ => {}
        }
    }

    fn card_of(&self, win: WinId) -> Option<Card> {
        if self.cards.preview_id() == Some(win) {
            Some(Card::Preview)
        } else if self.cards.expanded_id() == Some(win) {
            Some(Card::Expanded)
        } else {
            None
        }
    }

    /// What is under a point of the picture of `card` (client px).
    fn hit_at(&self, card: Card, p: (i32, i32)) -> Option<Hit> {
        match card {
            Card::Preview => {
                let l = self.cards.preview_local(p);
                ui::hit_preview(self.cards.preview_view()?, l.0, l.1)
            }
            Card::Expanded => {
                let l = self.cards.expanded_local(p);
                ui::hit_expanded(self.cards.expanded_view()?, l.0, l.1)
            }
        }
    }

    fn on_move(&mut self, win: WinId, p: (i32, i32), now: i64) {
        if self.mouse.is_down() {
            let acts = self.mouse.moved(pointer::position(), self.cards.geo().scale);
            self.run_acts(acts, now);
            return;
        }
        if self.card_of(win) == Some(Card::Expanded) {
            // the app learns the position from the message too, not only from the poll
            self.poll_pointer(now);
            let hit = self.hit_at(Card::Expanded, p);
            self.set_hover(hit, now);
        }
    }

    fn on_leave(&mut self, win: WinId, now: i64) {
        if !self.mouse.is_down() && self.card_of(win) == Some(Card::Expanded) {
            self.poll_pointer(now);
            self.set_hover(None, now);
        }
    }

    fn set_hover(&mut self, hit: Option<Hit>, now: i64) {
        if self.tip.hover == hit {
            return;
        }
        self.cards.hide_tip();
        self.tip = Tip { hover: hit, since: now, shown: hit.is_none() };
        self.feed(Event::Hover(hit), now);
    }

    fn on_down(&mut self, win: WinId, p: (i32, i32), now: i64) {
        let Some(card) = self.card_of(win) else { return };
        let hit = self.hit_at(card, p);
        let acts = self.mouse.press(card, hit, pointer::position());
        if self.mouse.is_down() {
            self.cards.capture(card, true);
            self.reset_tip();
        }
        self.run_acts(acts, now);
    }

    fn on_up(&mut self, p: (i32, i32), now: i64) {
        let Some(card) = self.mouse.card() else { return };
        self.cards.capture(card, false);
        let hit = self.hit_at(card, p);
        let acts = self.mouse.release(hit, pointer::position(), self.cards.geo().scale);
        self.run_acts(acts, now);
    }

    fn on_capture_lost(&mut self, now: i64) {
        let acts = self.mouse.lost(pointer::position(), self.cards.geo().scale);
        self.run_acts(acts, now);
    }

    fn on_wheel(&mut self, at: (i32, i32), delta: i32, now: i64) {
        if self.app.vis() != Vis::Expanded {
            return;
        }
        let o = self.cards.expanded_origin();
        let l = self.cards.expanded_local((at.0 - o.0, at.1 - o.1));
        let Some(hit) = self.cards.expanded_view().and_then(|v| ui::hit_expanded(v, l.0, l.1)) else { return };
        self.reset_tip();
        self.feed(Event::Wheel(hit, delta as f32 / 120.0), now);
    }

    // ---- what the mouse did ----

    fn run_acts(&mut self, acts: Vec<Act>, now: i64) {
        for act in acts {
            match act {
                Act::Press(h) => self.feed(Event::Press(h), now),
                Act::Click(h) => self.feed(Event::Click(h), now),
                Act::DragReel { col, dy, done } => self.feed(Event::DragReel { col, dy, done }, now),
                Act::PanelDragStart => self.start_panel_drag(now),
                Act::PanelDragMove => self.pending_drag = Some(pointer::position()),
                Act::PanelDrop => self.drop_panel(now),
            }
        }
    }

    fn start_panel_drag(&mut self, now: i64) {
        let (Some(card), Some(from)) = (self.mouse.card(), self.mouse.origin()) else { return };
        self.reset_tip();
        self.cards.begin_drag(card, from, now);
        self.feed(Event::PanelDragged(true), now);
    }

    /// The card where it was let go goes to the app, which snaps it to an edge; the card glides there.
    fn drop_panel(&mut self, now: i64) {
        if let Some(p) = self.pending_drag.take() {
            self.cards.drag_to(p, now);
        }
        if let Some(card) = self.mouse.card() {
            self.cards.capture(card, false);
        }
        let Some(mut rect) = self.cards.end_drag() else { return };
        self.move_to_monitor_under_pointer(&mut rect, now);
        self.feed(Event::PanelDragged(false), now);
        self.feed(Event::Dropped(rect), now);
    }

    /// Another monitor takes over: its size goes to the app and the rectangle is converted to its px.
    fn move_to_monitor_under_pointer(&mut self, rect: &mut Rect, now: i64) {
        let at = pointer::position();
        let old = self.cards.geo();
        if old.contains(at) {
            return;
        }
        let Some(m) = screen::monitors().into_iter().find(|m| super::cards::Geo::of(m).contains(at)) else { return };
        let geo = super::cards::Geo::of(&m);
        let (x, y) = geo.point_to_logical(old.px(rect.x, rect.y));
        (rect.x, rect.y) = (x, y);
        self.cards.set_geo(geo);
        self.monitor = m.name;
        let s = geo.screen();
        self.feed(Event::Screen { w: s.w, h: s.h }, now);
    }

    // ---- the hint ----

    /// Hides the hint; it comes back only after the pointer moved to another element.
    pub(super) fn reset_tip(&mut self) {
        self.tip.shown = true;
        self.cards.hide_tip();
    }

    /// The panel closed: nothing is under the pointer any more.
    pub(super) fn clear_tip(&mut self) {
        self.tip = Tip { shown: true, ..Tip::default() };
        self.cards.hide_tip();
    }

    /// When the hint is due.
    pub(super) fn tip_at(&self) -> Option<i64> {
        (self.tip.hover.is_some() && !self.tip.shown).then_some(self.tip.since + HINT_MS)
    }

    pub(super) fn tip_due(&mut self, now: i64) {
        let Some(due) = self.tip_at().filter(|t| now >= *t) else { return };
        let hit = self.tip.hover;
        let text = hit.and_then(|h| self.cards.expanded_view().and_then(|v| ui::tooltip_text(h, v)));
        let showable = self.app.vis() == Vis::Expanded && !self.mouse.is_down();
        self.tip.since = due;
        let Some(text) = text.filter(|_| showable) else {
            self.tip.shown = true;
            return;
        };
        let geo = self.cards.geo();
        let at = pointer::position();
        let above = (at.0, at.1 - geo.len(TIP_LIFT));
        let right = geo.origin.0 + geo.size.0;
        self.cards.show_tip(text, above, (geo.origin.0, geo.origin.1, right), now);
        self.tip.shown = true;
    }
}
