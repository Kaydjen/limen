//! The round buttons beside the card: when they come out of the level and go back, and their motion.

use crate::arc::Arc;
use crate::consts::*;
use crate::core::Id;
use crate::view::{self, Hit};

use super::motion::Tween;
use super::{App, Vis};

#[derive(Clone, Copy, Debug)]
pub struct RoundsState {
    pub open: bool,
    /// The countdown the buttons were opened for.
    view: Id,
    /// Since when the pointer rests on the level.
    since: Option<i64>,
    close_at: Option<i64>,
    grown: Tween,
    alpha: [Tween; 3],
    out: [Tween; 3],
}

impl Default for RoundsState {
    fn default() -> RoundsState {
        RoundsState {
            open: false,
            view: Id::Main,
            since: None,
            close_at: None,
            grown: Tween::eased(ROUND_MOVE_MS),
            alpha: [Tween::linear(ROUND_FADE_MS); 3],
            out: [Tween::eased(ROUND_MOVE_MS); 3],
        }
    }
}

impl RoundsState {
    /// They come one after another and go all together.
    fn set(&mut self, open: bool, now: i64) {
        self.open = open;
        self.since = None;
        self.close_at = None;
        let to = if open { 1.0 } else { 0.0 };
        self.grown.set(to, now, 0);
        for i in 0..3 {
            let late = if open { i as i64 * ROUND_LATE_MS } else { 0 };
            self.alpha[i].set(to, now, late);
            self.out[i].set(to, now, late);
        }
    }

    /// Gone at once, without motion: the card is not on the screen.
    pub fn reset(&mut self) {
        *self = RoundsState { view: self.view, ..RoundsState::default() };
    }

    /// `on_level`: the pointer rests on the level with nothing held; `holds`: it is in the reach of the open buttons.
    pub fn step(&mut self, view: Id, on_level: bool, holds: bool, now: i64) {
        if view != self.view {
            self.view = view;
            self.since = None;
            if self.open {
                self.set(false, now);
            }
        }
        if !self.open {
            self.since = if on_level { self.since.or(Some(now)) } else { None };
            if self.since.is_some_and(|t| now - t >= ROUND_OPEN_MS) {
                self.set(true, now);
            }
        } else if holds {
            self.close_at = None;
        } else {
            match self.close_at {
                None => self.close_at = Some(now + ROUND_HIDE_MS),
                Some(t) if now >= t => self.set(false, now),
                Some(_) => {}
            }
        }
    }

    pub fn grown(&self, now: i64) -> f32 {
        self.grown.value(now)
    }

    pub fn moving(&self, now: i64) -> bool {
        self.tweens().any(|t| t.moving(now))
    }

    fn tweens(&self) -> impl Iterator<Item = &Tween> {
        std::iter::once(&self.grown).chain(&self.alpha).chain(&self.out)
    }

    /// The times at which something changes by itself.
    pub fn wakes(&self, now: i64) -> impl Iterator<Item = i64> {
        let open_at = self.since.map(|t| t + ROUND_OPEN_MS);
        open_at.into_iter().chain(self.close_at).chain(self.tweens().filter_map(move |t| t.end(now)))
    }
}

impl App {
    /// Where the round buttons stand at the current place.
    pub fn arc(&self) -> Arc {
        Arc::layout_beside(self.rects().1, self.takes_left())
    }

    /// The pointer from the card's top left corner.
    pub(super) fn pointer_on_card(&self) -> Option<(f32, f32)> {
        let ex = self.rects().1;
        self.pointer.map(|(x, y)| (x - ex.x, y - ex.y))
    }

    fn on_level(&self) -> bool {
        let zone = self.arc().level_zone();
        self.pointer_on_card().is_some_and(|p| zone.contains(p))
    }

    /// On the level, on the buttons or between them.
    pub(super) fn holds_rounds(&self) -> bool {
        let zone = self.arc().zone();
        self.on_level() || self.pointer_on_card().is_some_and(|p| zone.contains(p))
    }

    /// True when the buttons came out or went back.
    pub(super) fn rounds_step(&mut self, now: i64) -> bool {
        let before = self.rounds.open;
        if self.sm.vis != Vis::Expanded {
            self.rounds.reset();
        } else {
            let busy = self.buttons || self.picker.dragging() || self.panel_drag;
            let (on_level, holds) = (self.on_level() && !busy, self.holds_rounds());
            self.rounds.step(self.view, on_level, holds, now);
        }
        self.rounds.open != before
    }

    /// `None` once they are back in the level.
    pub fn rounds(&self, now: i64) -> Option<view::Rounds> {
        let r = &self.rounds;
        let alpha = [0, 1, 2].map(|i| r.alpha[i].value(now));
        if !r.open && !r.moving(now) && alpha.iter().all(|a| *a <= 0.0) {
            return None;
        }
        Some(view::Rounds {
            arc: self.arc(),
            sound: self.sound(now),
            alpha,
            out: [0, 1, 2].map(|i| r.out[i].value(now)),
            hover: match self.hover {
                Some(Hit::Round(b)) => Some(b),
                _ => None,
            },
        })
    }
}
