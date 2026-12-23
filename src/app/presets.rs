//! The three presets and the small window in which one of them is changed with the reels.

use crate::consts::*;
use crate::core::{Id, Kind, Msg};
use crate::picker::parts;
use crate::view::{Col, Faces, Pop};

use super::motion::Tween;
use super::{App, Effect};

/// How long the window takes to come and to go.
const POP_MS: i64 = 140;

/// The preset whose window is open, and what it was when it opened.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub preset: usize,
    from_secs: i64,
    id: Id,
    /// It was the set time of `id`, which follows it.
    chosen: bool,
}

#[derive(Clone, Debug)]
pub struct Presets {
    /// Seconds; 0 only while the window of that one is open.
    secs: [i64; 3],
    pub window: Option<Window>,
    /// The preset whose window was open last: it is still seen while the window goes.
    last: usize,
    shown: Tween,
}

impl Presets {
    pub fn new(secs: [i64; 3]) -> Presets {
        Presets { secs, window: None, last: 0, shown: Tween::eased(POP_MS) }
    }

    pub fn secs(&self, i: usize) -> Option<i64> {
        self.secs.get(i).copied()
    }

    /// What is saved: a zero is not, the time from before stands in its place.
    pub fn kept(&self) -> [i64; 3] {
        let mut secs = self.secs;
        if let Some(w) = self.window.filter(|w| secs[w.preset] == 0) {
            secs[w.preset] = w.from_secs;
        }
        secs
    }

    /// One number each when all three are made of one unit; a zero fits any.
    pub fn faces(&self) -> Faces {
        let split = self.secs.map(parts);
        let mut used = Col::ALL.into_iter().filter(|c| split.iter().any(|p| p[c.index()] != 0));
        let unit = used.next().unwrap_or(Col::Minutes);
        match used.next() {
            Some(_) => Faces::Full(self.secs),
            None => Faces::Unit(unit, split.map(|p| p[unit.index()])),
        }
    }

    pub fn pop(&self, now: i64) -> Option<Pop> {
        let shown = self.shown.value(now);
        let preset = match self.window {
            Some(w) => w.preset,
            None if shown > 0.0 => self.last,
            None => return None,
        };
        Some(Pop { preset, is_default: self.secs[preset] == PRESETS_DEF[preset], shown })
    }

    pub fn moving(&self, now: i64) -> bool {
        self.shown.moving(now)
    }

    pub fn end(&self, now: i64) -> Option<i64> {
        self.shown.end(now)
    }

    /// The window is gone without motion: the card is not on the screen.
    pub fn vanish(&mut self) {
        self.shown.jump(0.0);
    }
}

impl App {
    /// The seconds the reels set: the preset of the open window, else the armed time.
    pub(super) fn value(&self) -> i64 {
        match self.presets.window {
            Some(w) => self.presets.secs[w.preset],
            None => self.armed(),
        }
    }

    pub(super) fn open_preset(&mut self, i: usize, now: i64, fx: &mut Vec<Effect>) {
        self.close_preset(now, fx);
        let outs = self.picker.commit(self.value());
        self.apply(outs, now, fx);
        let Some(secs) = self.presets.secs(i) else { return };
        if !self.idle() {
            return;
        }
        self.presets.window = Some(Window { preset: i, from_secs: secs, id: self.view, chosen: self.armed() == secs });
        self.presets.last = i;
        self.presets.shown.set(1.0, now, 0);
        self.picker.jump(secs);
        self.dirty = true;
    }

    /// Keeps the value, typing included; left at zero it takes back the time it had.
    pub(super) fn close_preset(&mut self, now: i64, fx: &mut Vec<Effect>) {
        if self.presets.window.is_none() {
            return;
        }
        let outs = self.picker.commit(self.value());
        self.apply(outs, now, fx);
        let Some(w) = self.presets.window.take() else { return };
        if self.presets.secs[w.preset] == 0 {
            self.presets.secs[w.preset] = w.from_secs;
            let c = self.core.get(w.id);
            if w.chosen && c.kind == Kind::Idle && c.armed == 0 {
                self.dispatch(Msg::Arm { id: w.id, secs: w.from_secs }, now, fx);
            }
        }
        self.presets.shown.set(0.0, now, 0);
        self.picker.jump(self.armed());
        self.dirty = true;
    }

    /// Sets the preset of the open window; the set time follows if it was this preset.
    pub(super) fn put_preset(&mut self, secs: i64, now: i64, fx: &mut Vec<Effect>) {
        let Some(w) = self.presets.window else { return };
        let secs = secs.clamp(0, MAX_SECS);
        self.presets.secs[w.preset] = secs;
        self.dirty = true;
        if w.chosen {
            self.dispatch(Msg::Arm { id: w.id, secs }, now, fx);
        }
    }

    /// Back to the default, the reels turning the short way; the window stays open.
    pub(super) fn reset_preset(&mut self, now: i64, fx: &mut Vec<Effect>) {
        let Some(w) = self.presets.window else { return };
        let secs = PRESETS_DEF[w.preset];
        self.picker.turn_to(secs);
        self.put_preset(secs, now, fx);
    }
}
