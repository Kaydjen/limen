//! What is in front of the panel: full-screen programs and games.

use super::{Shell, now_ms};
use crate::app::Event;
use crate::platform::windows::{Front, input, keyboard};
use super::cards::Cards;
use super::mouse::Mouse;
use super::poll::front_interval;

/// How long the cursor must stay hidden in a full-screen window before the panel stays away.
const COVERED_MS: i64 = 3000;

/// The app's view of the front window. In game mode everything is blocked.
pub fn front_event(game: bool, f: &Front, covered: bool) -> Event {
    if game {
        Event::Front { blocked: true, exclusive: true, covered: true }
    } else {
        Event::Front { blocked: f.cursor_hidden || f.cursor_locked, exclusive: false, covered }
    }
}

/// Full screen with a hidden cursor for `COVERED_MS` without a break; `since` remembers the start.
pub fn covered(since: &mut Option<i64>, f: &Front, now: i64) -> bool {
    if f.full_screen && f.cursor_hidden {
        since.get_or_insert(now);
    } else {
        *since = None;
    }
    since.is_some_and(|s| now - s >= COVERED_MS)
}

impl Shell {
    pub(super) fn check_front(&mut self, now: i64) {
        // the lock screen would pass for a game; what was in front before it still is
        if self.locked {
            self.next_front = now + front_interval(false);
            return;
        }
        let f = Front::query();
        let was_game = self.gate.active();
        let game = self.gate.see(&f);
        let cover = covered(&mut self.cursor_hidden_since, &f, now);
        let leaving = game && !f.game;
        self.next_front = now + front_interval(leaving);
        if game && !was_game {
            self.enter_game();
        }
        self.feed(front_event(game, &f, cover), now);
    }

    /// Every window, picture and cache goes; they are made again when first needed.
    fn enter_game(&mut self) {
        self.held = None;
        self.ground.cancel();
        self.pending_drag = None;
        self.mouse = Mouse::default();
        self.watch.in_edge = false;
        self.watch.in_strip = false;
        self.watch.right = false;
        self.watch.still = None;
        self.down = None;
        input::set_capturing(false);
        self.hub.set_hotkey(None);
        keyboard::release();
        self.cards.destroy();
        self.tip = None;
        self.cards = Cards::new(self.cards.geo());
        self.fade.finish();
        self.wear_colours();
        self.popups = Default::default();
        // the menu and the settings do not come back after the game
        self.feed(Event::Suspend, now_ms());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front(full: bool, hidden: bool, locked: bool) -> Front {
        Front { full_screen: full, cursor_hidden: hidden, cursor_locked: locked, ..Front::default() }
    }

    #[test]
    fn game_mode_blocks_everything() {
        let e = front_event(true, &front(false, false, false), false);
        assert_eq!(e, Event::Front { blocked: true, exclusive: true, covered: true });
    }

    #[test]
    fn a_hidden_or_locked_cursor_blocks() {
        let e = front_event(false, &front(false, true, false), false);
        assert_eq!(e, Event::Front { blocked: true, exclusive: false, covered: false });
        let e = front_event(false, &front(false, false, true), true);
        assert_eq!(e, Event::Front { blocked: true, exclusive: false, covered: true });
        let e = front_event(false, &front(false, false, false), false);
        assert_eq!(e, Event::Front { blocked: false, exclusive: false, covered: false });
    }

    #[test]
    fn covered_needs_three_seconds_of_a_hidden_cursor_in_full_screen() {
        let mut since = None;
        let f = front(true, true, false);
        assert!(!covered(&mut since, &f, 1000));
        assert!(!covered(&mut since, &f, 3999));
        assert!(covered(&mut since, &f, 4000));
    }

    #[test]
    fn a_break_starts_the_count_again() {
        let mut since = None;
        let f = front(true, true, false);
        covered(&mut since, &f, 0);
        assert!(!covered(&mut since, &front(true, false, false), 2000));
        assert!(!covered(&mut since, &f, 3500));
        assert!(!covered(&mut since, &f, 6000));
        assert!(covered(&mut since, &f, 6500));
    }
}
