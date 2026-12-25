//! The change from one set of colours to another: all of them go over together, so that a light
//! theme after a dark one does not flash.

use crate::look::Palette;

/// How long the colours take.
const FADE_MS: i64 = 300;

pub struct Fade {
    from: Palette,
    to: Palette,
    shown: Palette,
    /// When the colours set off; `None` = they have arrived.
    start: Option<i64>,
    /// A line was being dragged when the colours were set last.
    held: bool,
}

/// Starts and ends softly: a colour that the pointer only passes over is hardly seen.
fn soft(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl Fade {
    pub fn new(palette: Palette) -> Fade {
        Fade { from: palette, to: palette, shown: palette, start: None, held: false }
    }

    /// The colours of this moment.
    pub fn shown(&self) -> Palette {
        self.shown
    }

    /// The colours they are going to.
    pub fn target(&self) -> Palette {
        self.to
    }

    pub fn running(&self) -> bool {
        self.start.is_some()
    }

    /// Goes to other colours from those on the screen. With nothing on the screen they are there at once. A dragged
    /// line is followed without a delay; only its first step, which may be a long one, is soft.
    pub fn set(&mut self, to: Palette, visible: bool, held: bool, now: i64) {
        let dragged = held && self.held;
        self.held = held;
        if to == self.to {
            return;
        }
        self.to = to;
        if !visible || (dragged && self.start.is_none()) {
            self.finish();
        } else if !dragged {
            (self.from, self.start) = (self.shown, Some(now));
        }
    }

    pub fn finish(&mut self) {
        (self.shown, self.start) = (self.to, None);
    }

    /// Moves on to the colours of `now`. True when they changed.
    pub fn step(&mut self, visible: bool, held: bool, now: i64) -> bool {
        self.held &= held;
        let Some(start) = self.start else { return false };
        let was = self.shown;
        let t = (now - start) as f32 / FADE_MS as f32;
        if t >= 1.0 || !visible {
            self.finish();
        } else {
            self.shown = self.from.mix(&self.to, soft(t.max(0.0)));
        }
        self.shown != was
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Look;

    fn theme(i: u8) -> Palette {
        let mut look = Look::default();
        look.dress(i);
        look.palette(None)
    }

    #[test]
    fn a_light_theme_comes_step_by_step_and_arrives_exactly() {
        let mut f = Fade::new(theme(0));
        f.set(theme(1), true, false, 0);
        assert_eq!(f.shown(), theme(0), "nothing jumps");
        let mut last = 0;
        for now in (0..FADE_MS).step_by(16) {
            f.step(true, false, now);
            let v = f.shown().ground[0];
            assert!(v >= last && v - last <= 25, "{now}: {last} -> {v}");
            last = v;
        }
        assert!(f.step(true, false, FADE_MS));
        assert_eq!(f.shown(), theme(1));
        assert!(!f.running() && !f.step(true, false, FADE_MS + 16));
    }

    #[test]
    fn a_colour_only_passed_over_is_hardly_seen_and_the_way_back_starts_there() {
        let mut f = Fade::new(theme(0));
        f.set(theme(1), true, false, 0);
        f.step(true, false, 50);
        let seen = f.shown();
        assert!(seen.ground[0] < 25, "{:?}", seen.ground);
        f.set(theme(0), true, false, 50);
        assert_eq!(f.shown(), seen);
        f.step(true, false, 50 + FADE_MS);
        assert_eq!(f.shown(), theme(0));
    }

    #[test]
    fn nothing_on_the_screen_needs_no_fade() {
        let mut f = Fade::new(theme(0));
        f.set(theme(1), false, false, 0);
        assert_eq!((f.shown(), f.running()), (theme(1), false));
        f.set(theme(2), true, false, 0);
        f.step(false, false, 16);
        assert_eq!((f.shown(), f.running()), (theme(2), false));
    }

    #[test]
    fn a_dragged_line_is_followed_at_once_after_its_first_step() {
        let mut f = Fade::new(theme(0));
        f.set(theme(2), true, true, 0);
        assert!(f.running(), "the press may be far from where the line stood");
        f.set(theme(3), true, true, 100);
        f.step(true, true, FADE_MS);
        assert_eq!(f.shown(), theme(3), "moves do not make the first step longer");
        f.set(theme(4), true, true, 400);
        assert_eq!((f.shown(), f.running()), (theme(4), false));
        // the next press is a first step again
        f.step(true, false, 500);
        f.set(theme(1), true, true, 600);
        assert!(f.running());
    }
}
