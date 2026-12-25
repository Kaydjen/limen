//! What is behind the digits: asks the screen reader for the card's rectangle, takes our own
//! picture out of the answer and keeps the ink choice.

use std::cell::RefCell;

use super::Shell;
use crate::app::{InkTone, Line};
use crate::backdrop::{self, Chooser};
use crate::look::Palette;
use crate::panel::Vis;
use crate::platform::windows::{ReadResult, Rect as Px};
use crate::view::Ink;

/// A reading older than this is read again before the panel comes out by itself.
const STALE_MS: i64 = 1500;
/// Longest wait for a reading before the panel comes out anyway.
pub const HOLD_MS: i64 = 40;
/// The longest time between two readings of a panel that stays on the screen.
const REPEAT_MS: i64 = 1000;
/// A change of the view is read this long after it, so the new digits are already on the screen.
const SETTLE_MS: i64 = 500;
/// Retry when a reading would have disturbed an animation or a drag.
const RETRY_MS: i64 = 100;
/// Every n-th pixel is looked at.
const STEP: usize = 4;

/// What was on the screen of ours when the reading was asked for.
struct Ask {
    ours: Vec<u8>,
    mask: Vec<u8>,
}

pub struct Ground {
    chooser: RefCell<Chooser>,
    ask: Option<Ask>,
    last_done: Option<i64>,
    next_read: Option<i64>,
}

impl Ground {
    pub fn new() -> Ground {
        Ground { chooser: RefCell::new(Chooser::new()), ask: None, last_done: None, next_read: None }
    }

    pub fn ink(&self, line: Line, t: InkTone) -> Ink {
        self.chooser.borrow_mut().ink(line as usize, t)
    }

    pub fn set_palette(&mut self, palette: Palette, shown: Palette) {
        self.chooser.get_mut().set_palette(palette, shown);
    }

    pub fn busy(&self) -> bool {
        self.ask.is_some()
    }

    pub fn stale(&self, now: i64) -> bool {
        self.last_done.is_none_or(|t| now - t > STALE_MS)
    }

    pub fn next_read(&self) -> Option<i64> {
        self.next_read
    }

    /// A change of the Preview view asks for a reading soon, unless one is already planned.
    pub fn view_changed(&mut self, now: i64) {
        if self.next_read.is_none() {
            let earliest = self.last_done.map_or(now, |t| t + REPEAT_MS);
            self.next_read = Some((now + SETTLE_MS).max(earliest));
        }
    }

    /// A Preview that stays is read again and again: what is behind it can change at any time.
    pub fn repeat(&mut self, now: i64) {
        self.next_read.get_or_insert(now + REPEAT_MS);
    }

    pub fn retry_later(&mut self, now: i64) {
        self.next_read = Some(now + RETRY_MS);
    }

    pub fn cancel(&mut self) {
        self.ask = None;
        self.next_read = None;
    }

    /// A reading of a place where nothing of ours is on the screen: all of it is the background.
    pub fn begin_bare(&mut self, (w, h): (i32, i32)) {
        let n = (w.max(0) * h.max(0)) as usize;
        self.begin(Ask { ours: vec![0; n * 4], mask: vec![0; n] });
    }

    fn begin(&mut self, ask: Ask) {
        self.ask = Some(ask);
        self.next_read = None;
    }

    /// Takes the answer; true when the ink of a line changed.
    pub fn finish(&mut self, result: ReadResult, now: i64) -> bool {
        let Some(ask) = self.ask.take() else { return false };
        let ReadResult::Pixels(shot) = result else { return false };
        self.last_done = Some(now);
        let screen = to_rgb(&shot.rgba);
        let Some(lums) = backdrop::recover(&screen, &ask.ours, &ask.mask, STEP) else { return false };
        let before = self.inks();
        self.chooser.borrow_mut().update(&lums);
        before != self.inks()
    }

    fn inks(&self) -> [Ink; 4] {
        let c = &mut *self.chooser.borrow_mut();
        [c.ink(0, InkTone::Normal), c.ink(1, InkTone::Normal), c.ink(0, InkTone::Finished), c.ink(1, InkTone::Paused)]
    }
}

/// `0x00RRGGBB` per pixel of a straight RGBA picture.
pub fn to_rgb(rgba: &[u8]) -> Vec<u32> {
    rgba.as_chunks::<4>().0.iter().map(|p| u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2])).collect()
}

/// The part of a `pic` (size `size`, `ch` bytes per pixel) that starts at `from` and is `to` big;
/// what lies outside the picture is zero.
pub fn crop(pic: &[u8], size: (i32, i32), ch: usize, from: (i32, i32), to: (i32, i32)) -> Vec<u8> {
    let mut out = vec![0u8; (to.0.max(0) * to.1.max(0)) as usize * ch];
    for y in 0..to.1 {
        let sy = y + from.1;
        if !(0..size.1).contains(&sy) {
            continue;
        }
        let (x0, x1) = ((-from.0).max(0), to.0.min(size.0 - from.0));
        if x0 >= x1 {
            continue;
        }
        let src = (sy * size.0 + x0 + from.0) as usize * ch;
        let dst = (y * to.0 + x0) as usize * ch;
        let n = (x1 - x0) as usize * ch;
        out[dst..dst + n].copy_from_slice(&pic[src..src + n]);
    }
    out
}

impl Shell {
    /// Asks the reader for the Preview card's rectangle. False when it cannot be done now.
    pub(super) fn request_ground(&mut self) -> bool {
        if self.ground.busy() || self.game() || self.suspended() {
            return false;
        }
        let r = self.app.rects().0;
        let g = self.cards.geo();
        let (left, top) = g.px(r.x, r.y);
        let (w, h) = (g.len(r.w), g.len(r.h));
        if w <= 0 || h <= 0 {
            return false;
        }
        let ask = self.ask_for((w, h));
        if !self.reader.request(Px { left, top, right: left + w, bottom: top + h }) {
            return false;
        }
        self.ground.begin(ask);
        true
    }

    /// Our own picture on the screen, cut to the card; nothing when we are not there.
    fn ask_for(&mut self, card: (i32, i32)) -> Ask {
        let n = (card.0 * card.1) as usize;
        let on = self.cards.preview_on_screen().map(|on| (crop(on.pic, on.size, 4, on.inset, card), on.size, on.inset));
        let nothing = || Ask { ours: vec![0; n * 4], mask: vec![0; n] };
        let Some((ours, size, inset)) = on else { return nothing() };
        let Some(halo) = self.cards.halo_mask() else { return nothing() };
        let halo = crop(halo, size, 1, inset, card);
        // our own strokes always count, also where they are not a part of an 8
        let mask = halo.into_iter().zip(ours.as_chunks::<4>().0).map(|(h, o)| h.max(o[3])).collect();
        Ask { ours, mask }
    }

    /// The answer is there. Redraws when an ink changed and lets a held panel out.
    pub(super) fn on_ground_read(&mut self, now: i64) {
        // one reader for both: the answer goes to whoever asked
        if self.on_sample_read(now) {
            return;
        }
        let changed = self.reader.take().is_some_and(|r| self.ground.finish(r, now));
        if changed && self.app.vis() == Vis::Preview && self.held.is_none() {
            self.redraw(now, false);
        }
        self.release_held(now);
        if self.app.vis() == Vis::Preview && !self.suspended() {
            self.ground.repeat(now);
        }
    }

    /// The periodic reading of a Preview that stays on the screen.
    pub(super) fn ground_due(&mut self, now: i64) {
        let Some(at) = self.ground.next_read() else { return };
        if now < at {
            return;
        }
        let ok = self.app.vis() == Vis::Preview
            && !self.game()
            && !self.suspended();
        if !ok {
            self.ground.cancel();
        } else if self.cards.animating() || self.fade.running() || self.cards.dragging() || self.mouse.is_down() || !self.request_ground() {
            self.ground.retry_later(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_drops_the_alpha_and_packs_the_channels() {
        assert_eq!(to_rgb(&[1, 2, 3, 255, 0xff, 0, 0x10, 255]), vec![0x010203, 0xff0010]);
    }

    #[test]
    fn crop_takes_the_inner_part_row_by_row() {
        let pic: Vec<u8> = (0..16).collect(); // 4x4, one byte per pixel
        assert_eq!(crop(&pic, (4, 4), 1, (1, 1), (2, 2)), vec![5, 6, 9, 10]);
    }

    #[test]
    fn crop_fills_what_lies_outside_with_zero() {
        let pic = vec![7u8; 4]; // 2x2
        assert_eq!(crop(&pic, (2, 2), 1, (-1, -1), (3, 3)), vec![0, 0, 0, 0, 7, 7, 0, 7, 7]);
        assert_eq!(crop(&pic, (2, 2), 1, (5, 5), (2, 2)), vec![0; 4]);
    }

    #[test]
    fn a_staying_panel_is_read_once_a_second() {
        let mut g = Ground::new();
        g.repeat(1000);
        assert_eq!(g.next_read(), Some(2000));
        g.repeat(1500);
        assert_eq!(g.next_read(), Some(2000));
    }

    #[test]
    fn a_reading_after_a_change_waits_and_keeps_the_gap() {
        let mut g = Ground::new();
        g.view_changed(1000);
        assert_eq!(g.next_read(), Some(1500));
        g.view_changed(1100);
        assert_eq!(g.next_read(), Some(1500));
        g.cancel();
        g.last_done = Some(1400);
        g.view_changed(1450);
        assert_eq!(g.next_read(), Some(2400));
    }

    #[test]
    fn an_old_reading_is_stale() {
        let mut g = Ground::new();
        assert!(g.stale(0));
        g.last_done = Some(1000);
        assert!(!g.stale(2000));
        assert!(g.stale(2600));
    }
}
