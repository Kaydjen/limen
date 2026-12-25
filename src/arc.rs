//! Where the three round buttons stand: around the card's corner; at the left or top screen edge
//! in a line along the free side; in the top left corner of the screen the level and the pin
//! change places and the line goes down the card's right side.
//! Points are logical px from the card's top left corner; the buttons are outside the card.

use crate::consts::*;
use crate::geometry::{Bounds, Rect};
use crate::view::Round;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    /// Centres of the buttons, in the order of `Round`.
    pub at: [(f32, f32); 3],
    pub mirrored: bool,
}

impl Arc {
    /// For the card `card` on its monitor.
    pub fn layout(card: Rect) -> Arc {
        Arc::layout_beside(card, false)
    }

    /// The same when something else may stand at the card's left side: the buttons then keep off it.
    pub fn layout_beside(card: Rect, left_taken: bool) -> Arc {
        let need = ROUND_OFF + ROUND_SIZE / 2.0 + 2.0;
        let left = card.x >= need && !left_taken;
        // a row above the card needs room for its hints too
        let top = card.y >= need + if left { 0.0 } else { TIP_OVER };
        let mirrored = !left && !top;
        let mut at = [(0.0, 0.0); 3];
        for (i, p) in at.iter_mut().enumerate() {
            let n = i as f32;
            *p = if left && top {
                let (sin, cos) = (n * std::f32::consts::FRAC_PI_4).sin_cos();
                let d = RADIUS + ROUND_OFF;
                (RADIUS - d * cos, RADIUS - d * sin)
            } else if top {
                (LEVEL_X + n * ROUND_STEP, -ROUND_OFF)
            } else {
                (-ROUND_OFF, LEVEL_Y + n * ROUND_STEP)
            };
            if mirrored {
                p.0 = card.w - p.0;
            }
        }
        Arc { at, mirrored }
    }

    /// Where the level is: the buttons come out of this point.
    pub fn level(&self) -> (f32, f32) {
        (if self.mirrored { EXPANDED_W - LEVEL_X } else { LEVEL_X }, LEVEL_Y)
    }

    /// The part of the card on which the level lives: a rest there opens the buttons.
    pub fn level_zone(&self) -> Bounds {
        let (x0, x1) = if self.mirrored { (EXPANDED_W - LEVEL_ZONE_W, EXPANDED_W) } else { (0.0, LEVEL_ZONE_W) };
        Bounds { x0, x1, y0: 0.0, y1: LEVEL_ZONE_H }
    }

    /// The box around the buttons that keeps them open, gaps included.
    pub fn zone(&self) -> Bounds {
        let m = ROUND_SIZE / 2.0 + ROUND_REACH;
        let min = |f: fn(&(f32, f32)) -> f32| self.at.iter().map(f).fold(f32::INFINITY, f32::min);
        let max = |f: fn(&(f32, f32)) -> f32| self.at.iter().map(f).fold(f32::NEG_INFINITY, f32::max);
        Bounds { x0: min(|p| p.0) - m, x1: max(|p| p.0) + m, y0: min(|p| p.1) - m, y1: max(|p| p.1) + m }
    }

    /// The button under a point.
    pub fn hit(&self, x: f32, y: f32) -> Option<Round> {
        let r = ROUND_SIZE / 2.0;
        Round::ALL.into_iter().find(|b| {
            let (cx, cy) = self.at[b.index()];
            (x - cx).powi(2) + (y - cy).powi(2) <= r * r
        })
    }

    /// True when the buttons stand one above another.
    pub fn is_column(&self) -> bool {
        self.at[0].0 == self.at[2].0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From this distance to the screen's side there is room for the buttons.
    const NEED: f32 = ROUND_OFF + ROUND_SIZE / 2.0 + 2.0;

    fn arc(x: f32, y: f32) -> Arc {
        Arc::layout(Rect { x, y, w: EXPANDED_W, h: EXPANDED_H })
    }

    #[test]
    fn with_room_on_both_sides_they_go_around_the_corner() {
        let a = arc(400.0, 400.0);
        assert!(!a.mirrored && !a.is_column());
        let near = |(x, y): (f32, f32), (ex, ey): (f32, f32)| (x - ex).abs() < 1e-3 && (y - ey).abs() < 1e-3;
        assert!(near(a.at[0], (-ROUND_OFF, RADIUS)), "{:?}", a.at[0]);
        assert!(near(a.at[2], (RADIUS, -ROUND_OFF)), "{:?}", a.at[2]);
        assert!(a.at[1].0 < 0.0 && a.at[1].1 < 0.0);
    }

    #[test]
    fn at_the_top_they_go_down_the_left_side() {
        let a = arc(400.0, 8.0);
        assert!(!a.mirrored && a.is_column());
        assert_eq!(a.at, [(-28.0, 24.0), (-28.0, 66.0), (-28.0, 108.0)]);
    }

    #[test]
    fn at_the_left_they_go_in_a_row_above() {
        let a = arc(8.0, 400.0);
        assert!(!a.mirrored && !a.is_column());
        assert_eq!(a.at, [(30.0, -28.0), (72.0, -28.0), (114.0, -28.0)]);
    }

    #[test]
    fn in_the_top_left_corner_they_go_down_the_right_side() {
        let a = arc(8.0, 8.0);
        assert!(a.mirrored && a.is_column());
        assert_eq!(a.at, [(244.0, 24.0), (244.0, 66.0), (244.0, 108.0)]);
        assert_eq!(a.level(), (EXPANDED_W - LEVEL_X, LEVEL_Y));
        assert_eq!(a.level_zone().x1, EXPANDED_W);
    }

    #[test]
    fn the_left_limit() {
        assert_eq!(arc(NEED, 400.0), arc(400.0, 400.0));
        assert_eq!(arc(NEED - 1.0, 400.0), arc(8.0, 400.0));
    }

    #[test]
    fn the_top_limit() {
        assert_eq!(arc(400.0, NEED), arc(400.0, 400.0));
        assert_eq!(arc(400.0, NEED - 1.0), arc(400.0, 8.0));
        // a row above the card needs room for its hints too
        assert_eq!(arc(8.0, NEED + TIP_OVER), arc(8.0, 400.0));
        assert_eq!(arc(8.0, NEED + TIP_OVER - 1.0), arc(8.0, 8.0));
    }
}
