//! The pointer: the poll for the strip and for what is outside our windows, the window mouse
//! messages, dragging the panel and the hint.

use super::Shell;
use super::mouse::Act;
use super::poll::{Rest, rests, wants_buttons};
use crate::app::{Card, Event};
use crate::geometry::{self, Rect};
use crate::panel::Vis;
use crate::platform::windows::input::Event as Input;
use crate::platform::windows::{WinId, input, pointer, screen, system};
use crate::ui;
use crate::view::Hit;

#[derive(Default)]
pub(super) struct Watch {
    pub in_edge: bool,
    pub in_strip: bool,
    pub left: bool,
    pub right: bool,
    /// Where the pointer was at the last poll that told the app, and how the panel was shown then.
    pub still: Option<((i32, i32), Vis)>,
    /// The last poll had nothing new to see.
    pub resting: bool,
    /// The settings are open and the pointer is on none of our cards.
    pub away: bool,
    /// `pointer::last_input` as of the last full poll.
    pub input: u32,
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
        let (menu, settings) = (self.app.menu().is_some(), self.app.settings().is_some());
        let over_ours = self.cards.over_popups(at, now)
            || match vis {
                Vis::Expanded => !self.outside(logical, now),
                Vis::Preview => inside(&self.app.rects().0, logical),
                Vis::Hidden => false,
            };
        self.watch.away = settings && !over_ours;
        let input = pointer::last_input();
        let rest = Rest {
            vis_expanded: vis == Vis::Expanded,
            still: self.watch.still == Some((at, vis)),
            held: self.mouse.is_down() || self.mouse.right_is_down() || self.popups.pressed() || self.watch.left || self.watch.right,
            over_ours,
            menu,
            settings,
            input: input != self.watch.input,
        };
        self.watch.resting = rests(rest);
        if self.watch.resting {
            // nothing new: a press here comes as a message of our window, and looking whether a
            // game is in front before the buttons may be read is dear
            return;
        }
        self.watch.input = input;
        let wanted = wants_buttons(vis, in_edge) || menu;
        let buttons = if wanted { pointer::buttons() } else { None };
        let left = if wanted { buttons.is_some_and(|b| b.left) } else { self.mouse.is_down() };
        let right = buttons.is_some_and(|b| b.right);
        self.feed(Event::Pointer { pos: Some(logical), buttons: left }, now);
        let pressed = (left && !self.watch.left) || (right && !self.watch.right);
        let held = self.mouse.is_down() || self.mouse.right_is_down() || self.popups.pressed();
        // never for a press on a window of ours
        let ours = self.cards.over_popups(at, now)
            || match self.app.vis() {
                Vis::Expanded => !self.outside(logical, now),
                Vis::Preview => inside(&self.app.rects().0, logical),
                Vis::Hidden => false,
            };
        if pressed && !held && (self.app.vis() == Vis::Expanded || menu) && !ours {
            self.feed(Event::OutsidePress, now);
        }
        (self.watch.left, self.watch.right) = (left, right);
        self.watch.still = Some((at, self.app.vis()));
    }

    /// Neither on the card nor where the round buttons that are out keep it open.
    fn outside(&self, p: (f32, f32), now: i64) -> bool {
        let card = self.app.rects().1;
        let zone = self.app.rounds(now).map(|r| r.arc.zone());
        !inside(&card, p) && !zone.is_some_and(|z| z.contains((p.0 - card.x, p.1 - card.y)))
    }

    // ---- messages of our windows ----

    pub(super) fn on_mouse(&mut self, e: Input, now: i64) {
        if self.popup_mouse(&e, now) {
            return;
        }
        match e {
            Input::MouseMove { win, x, y } => self.on_move(win, (x, y), now),
            Input::MouseLeave { win } => self.on_leave(win, now),
            Input::LeftDown { win, x, y } => self.on_down(win, (x, y), now),
            Input::LeftUp { win, x, y } => self.on_up(win, (x, y), now),
            Input::RightDown { win, x, y } => self.on_right_down(win, (x, y), now),
            Input::RightUp { win, x, y } => self.on_right_up(win, (x, y), now),
            Input::Wheel { x, y, delta, .. } => self.on_wheel((x, y), delta, now),
            Input::CaptureLost { .. } => self.on_capture_lost(now),
            _ => {}
        }
    }

    /// The card a window belongs to; the round buttons are a part of Expanded.
    fn card_of(&self, win: WinId) -> Option<Card> {
        if self.cards.preview_id() == Some(win) {
            Some(Card::Preview)
        } else if self.cards.expanded_id() == Some(win) || self.cards.rounds_id() == Some(win) {
            Some(Card::Expanded)
        } else {
            None
        }
    }

    /// What of `card` is at a point given from the corner of its window `win` (client px). It is
    /// found from the point of the screen, so that all of the panel's windows agree.
    fn hit_from(&self, card: Card, win: WinId, p: (i32, i32), now: i64) -> Option<Hit> {
        self.hit_at(card, self.cards.screen_point(win, p, now)?, now)
    }

    fn hit_at(&self, card: Card, screen: (i32, i32), now: i64) -> Option<Hit> {
        self.cards.under(screen, now).filter(|(of, _)| *of == card).map(|(_, hit)| hit)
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
            let hit = self.hit_from(Card::Expanded, win, p, now);
            self.feed(Event::Hover(hit), now);
        }
    }

    /// Going from the card to a round button or back is no leaving: what is under the pointer
    /// now is looked up, whichever window was left.
    fn on_leave(&mut self, win: WinId, now: i64) {
        if !self.mouse.is_down() && self.card_of(win) == Some(Card::Expanded) {
            self.poll_pointer(now);
            let hit = self.hit_at(Card::Expanded, pointer::position(), now);
            self.feed(Event::Hover(hit), now);
        }
    }

    fn on_down(&mut self, win: WinId, p: (i32, i32), now: i64) {
        let Some(card) = self.card_of(win) else { return };
        let hit = self.hit_from(card, win, p, now);
        let acts = self.mouse.press(card, hit, pointer::position());
        if self.mouse.is_down() {
            self.cards.capture(win, true);
        }
        self.run_acts(acts, now);
    }

    fn on_up(&mut self, win: WinId, p: (i32, i32), now: i64) {
        let Some(card) = self.mouse.card() else { return };
        let hit = self.hit_from(card, win, p, now);
        self.cards.capture(win, false);
        let acts = self.mouse.release(hit, pointer::position(), self.cards.geo().scale);
        self.run_acts(acts, now);
    }

    fn on_right_down(&mut self, win: WinId, p: (i32, i32), now: i64) {
        let Some(card) = self.card_of(win) else { return };
        let hit = self.hit_from(card, win, p, now);
        self.feed(Event::RightPress, now);
        if self.mouse.right_press(card, hit) {
            self.cards.capture(win, true);
        }
    }

    fn on_right_up(&mut self, win: WinId, p: (i32, i32), now: i64) {
        let Some(card) = self.mouse.right_card() else { return };
        let hit = self.hit_from(card, win, p, now);
        let Some(clicked) = self.mouse.right_release(hit) else { return };
        self.cards.capture(win, false);
        if let Some(hit) = clicked {
            let spot = self.spot(pointer::position());
            self.feed(Event::RightClick { hit, spot }, now);
        }
    }

    fn on_capture_lost(&mut self, now: i64) {
        let acts = self.mouse.lost(pointer::position(), self.cards.geo().scale);
        self.run_acts(acts, now);
    }

    fn on_wheel(&mut self, at: (i32, i32), delta: i32, now: i64) {
        if self.app.vis() != Vis::Expanded {
            return;
        }
        let Some(hit) = self.hit_at(Card::Expanded, at, now) else { return };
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
        self.cards.begin_drag(card, from, now);
        self.feed(Event::PanelDragged(true), now);
    }

    /// The card where it was let go goes to the app, which snaps it to an edge; the card glides there.
    fn drop_panel(&mut self, now: i64) {
        if let Some(p) = self.pending_drag.take() {
            self.cards.drag_to(p, now);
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
        self.tip = None;
        self.monitor = m.name;
        let s = geo.screen();
        self.feed(Event::Screen { w: s.w, h: s.h }, now);
    }

    // ---- its shape ----

    /// The up-down arrow over what the wheel turns. It is looked up afresh, because the panel can
    /// change under a pointer that stands still.
    pub(super) fn sync_cursor(&mut self, now: i64) {
        let over = self.app.hovers() && !self.suspended();
        let hit = if over && !self.mouse.is_down() { self.hit_at(Card::Expanded, pointer::position(), now) } else { None };
        let want = self.mouse.turns(hit);
        if want != self.turning {
            self.turning = want;
            input::set_turning_cursor(want, over || self.mouse.is_down());
        }
    }

    // ---- the hint ----

    /// Puts on the screen the hint that the app wants now, or takes the one there away.
    pub(super) fn sync_tip(&mut self, now: i64) {
        let want = self.app.tip().filter(|_| self.app.vis() == Vis::Expanded && !self.game());
        if want == self.tip {
            return;
        }
        self.tip = want;
        if !want.is_some_and(|hit| self.show_tip(hit, now)) {
            self.cards.hide_tip(now);
        }
    }

    /// False when the button has no hint or is not there.
    fn show_tip(&mut self, hit: Hit, now: i64) -> bool {
        let view = self.app.expanded(i64::from(system::local_ms_of_day()), now);
        let arc = self.app.arc();
        let (Some((main, more)), Some(b)) = (ui::tip_text(hit, &view), ui::button(&view, &arc, hit)) else { return false };
        let card = self.app.rects().1;
        let button = Rect { x: card.x + b.x, y: card.y + b.y, w: b.w, h: b.h };
        let screen = self.cards.geo().screen();
        self.cards.show_tip(&main, more, |size| ui::place_tip(size, hit, button, &view, &arc, card, screen), now);
        true
    }
}
