//! When the tip of a button is shown: after a rest on it, at once right after another tip,
//! and not again after it was hidden until the pointer goes elsewhere.

use crate::consts::*;
use crate::view::Hit;

/// The words of a tip; `None` = the button has none, or is not there.
pub type Words = Option<(String, Option<&'static str>)>;

#[derive(Clone, Debug, Default)]
pub struct TipTimer {
    hover: Option<Hit>,
    /// The words when the pointer came to the button.
    words: Words,
    since: i64,
    shown: bool,
    /// When a tip was last on the screen.
    last_seen: Option<i64>,
    done: bool,
}

impl TipTimer {
    pub fn hover(&self) -> Option<Hit> {
        self.hover
    }

    /// The button whose tip is on the screen.
    pub fn shown(&self) -> Option<Hit> {
        self.hover.filter(|_| self.shown)
    }

    pub fn over(&mut self, hit: Option<Hit>, words: Words, now: i64) {
        if hit == self.hover {
            return;
        }
        self.hide(now);
        let warm = self.last_seen.is_some_and(|t| now - t < TIP_WARM_MS);
        self.hover = hit;
        self.words = words;
        self.since = if warm { now - TIP_DELAY_MS } else { now };
        self.done = hit.is_none();
    }

    fn hide(&mut self, now: i64) {
        if self.shown {
            self.shown = false;
            self.last_seen = Some(now);
        }
    }

    /// Hidden for as long as the pointer stays on this button.
    pub fn dismiss(&mut self, now: i64) {
        self.hide(now);
        self.done = true;
    }

    /// `words` are those of the button under the pointer now.
    pub fn step(&mut self, words: Words, now: i64) {
        if self.done {
            return;
        }
        if words != self.words {
            self.dismiss(now);
        } else if !self.shown && now >= self.since + TIP_DELAY_MS {
            if words.is_some() {
                self.shown = true;
            } else {
                self.done = true;
            }
        }
    }

    /// When the tip is due.
    pub fn due(&self) -> Option<i64> {
        (self.hover.is_some() && !self.done && !self.shown).then_some(self.since + TIP_DELAY_MS)
    }
}
