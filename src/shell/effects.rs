//! Feeding the app and doing what it answers.

use super::{Shell, now_ms};
use super::ground::HOLD_MS;
use crate::app::{Card, Effect, Event};
use crate::panel::Vis;
use crate::platform::windows::{keyboard, system};

/// A Preview that waits for the first look at what is behind it before it comes out.
pub(super) struct Held {
    pub from_edge: bool,
    pub until: i64,
}

/// What a whole batch of effects asks for; only the last word on showing counts.
#[derive(Default)]
struct Batch {
    show: Option<(Card, bool)>,
    hide: bool,
    redraw: bool,
    take_keys: bool,
}

impl Shell {
    /// Hands one event to the app and does everything it asks for once the event is fully handled.
    pub(super) fn feed(&mut self, ev: Event, now: i64) {
        let mut batch = Batch::default();
        for fx in self.app.event(ev, now) {
            self.collect(fx, &mut batch);
        }
        self.apply(&batch, now);
    }

    fn collect(&mut self, fx: Effect, batch: &mut Batch) {
        match fx {
            Effect::Show { card, from_edge } => {
                (batch.show, batch.hide, batch.redraw) = (Some((card, from_edge)), false, true);
            }
            Effect::Hide => (batch.show, batch.hide) = (None, true),
            Effect::Redraw => batch.redraw = true,
            Effect::Chime { volume } => self.sound.chime(u32::from(volume)),
            Effect::Alarm { volume } => self.sound.alarm(volume.map(u32::from)),
            Effect::Test { volume, nonstop } => self.sound.test(u32::from(volume), nonstop),
            Effect::StopTest => self.sound.stop_test(),
            Effect::Level(volume) => self.sound.set_test_level(u32::from(volume)),
            Effect::TakeKeyboard => batch.take_keys = true,
            Effect::GiveKeyboard { return_focus } => {
                batch.take_keys = false;
                if return_focus {
                    keyboard::give_back();
                } else {
                    keyboard::release();
                }
                // the window that has the keyboard now may have come over the panel
                self.raise_pending = true;
            }
            Effect::Save => self.dirty = true,
            Effect::KeepAwake(on) => system::keep_awake(on),
        }
    }

    fn apply(&mut self, batch: &Batch, now: i64) {
        self.cards.set_edge(self.app.place().edge);
        if self.game() {
            return;
        }
        if batch.hide {
            self.held = None;
            self.cards.hide(now);
            return;
        }
        if let Some((card, from_edge)) = batch.show {
            self.show(card, from_edge, now, true);
        } else if batch.redraw && self.held.is_none() {
            // drawn once a frame, however many events ask for it
            self.redraw_due = true;
        }
        if batch.take_keys && self.held.is_none() {
            self.take_keyboard(now);
        }
    }

    fn show(&mut self, card: Card, from_edge: bool, now: i64, may_hold: bool) {
        self.held = None;
        if may_hold && card == Card::Preview && from_edge && !self.cards.visible() && self.ground.stale(now) && self.request_ground() {
            self.held = Some(Held { from_edge, until: now + HOLD_MS });
            return;
        }
        let keep = !from_edge && self.cards.current() == Some(card);
        self.redraw_due = false;
        self.redraw(now, keep);
        // drawing the card took a part of the first frames: the motion starts only now
        let now = now_ms();
        self.cards.show(card, from_edge, now);
        self.raise_pending = true;
        self.cards.tick(now);
    }

    /// Draws the card that is shown now and puts it at its place.
    pub(super) fn redraw(&mut self, now: i64, keep: bool) {
        let rects = self.app.rects();
        let local = i64::from(system::local_ms_of_day());
        match self.app.vis() {
            Vis::Preview => {
                let ground = &self.ground;
                let view = self.app.preview(local, now, &|line, tone| ground.ink(line, tone));
                if self.cards.update_preview(&view, rects.0, keep, now) {
                    self.ground.view_changed(now);
                }
            }
            Vis::Expanded => {
                let view = self.app.expanded(local, now);
                self.cards.update_expanded(&view, rects.1, keep, now);
                self.cards.update_rounds(self.app.rounds(now).as_ref());
            }
            Vis::Hidden => {}
        }
        if self.cards.visible() && now - self.last_raise >= 1000 {
            self.last_raise = now;
            self.raise_pending |= self.cards.is_covered();
        }
    }

    /// Lets a held Preview out when its reading is in or the wait is over.
    pub(super) fn release_held(&mut self, now: i64) {
        let Some(h) = self.held.as_ref() else { return };
        if self.ground.busy() && now < h.until {
            return;
        }
        let from_edge = h.from_edge;
        self.held = None;
        if self.app.vis() == Vis::Preview && !self.game() {
            self.show(Card::Preview, from_edge, now, false);
        }
    }

    pub(super) fn release_held_due(&mut self, now: i64) {
        if self.held.as_ref().is_some_and(|h| now >= h.until) {
            self.release_held(now);
        }
    }

    fn take_keyboard(&mut self, now: i64) {
        self.cards.tick(now);
        let ok = self.cards.expanded_layer().is_some_and(keyboard::take);
        if !ok {
            self.feed(Event::FocusLost, now);
        }
    }
}
