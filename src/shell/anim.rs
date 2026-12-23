//! Motion of a card: the easing curve and a tween that can be redirected at any moment.

use crate::consts::EASE;

/// How a card looks at one moment. The offsets are device px from its resting place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    pub alpha: f32,
}

impl Pose {
    pub const REST: Pose = Pose { dx: 0.0, dy: 0.0, scale: 1.0, alpha: 1.0 };

    fn lerp(self, to: Pose, move_t: f32, fade_t: f32) -> Pose {
        let m = |a: f32, b: f32| if move_t >= 1.0 { b } else { a + (b - a) * move_t };
        Pose { dx: m(self.dx, to.dx), dy: m(self.dy, to.dy), scale: m(self.scale, to.scale), alpha: if fade_t >= 1.0 { to.alpha } else { self.alpha + (to.alpha - self.alpha) * fade_t } }
    }
}

fn bezier(a: f32, b: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    3.0 * a * u * u * t + 3.0 * b * u * t * t + t * t * t
}

/// The cubic Bezier easing of the panel's motion at progress `x` (0..=1).
pub fn ease(x: f32) -> f32 {
    let [x1, y1, x2, y2] = EASE;
    let x = x.clamp(0.0, 1.0);
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if bezier(x1, x2, mid) < x { lo = mid } else { hi = mid }
    }
    bezier(y1, y2, (lo + hi) / 2.0)
}

/// A move from one pose to another: offsets and scale follow the easing curve over `move_ms`,
/// the opacity goes linearly over `fade_ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    from: Pose,
    to: Pose,
    start: i64,
    move_ms: i64,
    fade_ms: i64,
}

fn progress(now: i64, start: i64, ms: i64) -> f32 {
    if ms <= 0 { 1.0 } else { ((now - start) as f32 / ms as f32).clamp(0.0, 1.0) }
}

impl Tween {
    pub fn new(from: Pose, to: Pose, start: i64, move_ms: i64, fade_ms: i64) -> Tween {
        Tween { from, to, start, move_ms, fade_ms }
    }

    /// The same motion for a window that keeps its size.
    pub fn without_scale(self) -> Tween {
        Tween { from: Pose { scale: 1.0, ..self.from }, to: Pose { scale: 1.0, ..self.to }, ..self }
    }

    pub fn at(&self, now: i64) -> Pose {
        let moved = progress(now, self.start, self.move_ms);
        let eased = if moved <= 0.0 || moved >= 1.0 { moved } else { ease(moved) };
        self.from.lerp(self.to, eased, progress(now, self.start, self.fade_ms))
    }

    pub fn done(&self, now: i64) -> bool {
        now - self.start >= self.move_ms.max(self.fade_ms)
    }

    pub fn target(&self) -> Pose {
        self.to
    }

    /// A new move that starts from where this one is at `now`.
    pub fn redirect(&self, to: Pose, now: i64, move_ms: i64, fade_ms: i64) -> Tween {
        Tween::new(self.at(now), to, now, move_ms, fade_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIDDEN: Pose = Pose { dx: 0.0, dy: 157.5, scale: 1.0, alpha: 0.0 };

    #[test]
    fn easing_runs_from_zero_to_one_and_never_goes_back() {
        assert!(ease(0.0).abs() < 1e-4);
        assert!((ease(1.0) - 1.0).abs() < 1e-4);
        let mut last = 0.0;
        for i in 0..=100 {
            let v = ease(i as f32 / 100.0);
            assert!(v >= last - 1e-5, "{i}: {v} < {last}");
            last = v;
        }
        assert!(ease(0.2) > 0.4, "it starts fast: {}", ease(0.2));
    }

    #[test]
    fn a_tween_starts_and_ends_at_its_poses() {
        let t = Tween::new(HIDDEN, Pose::REST, 100, 220, 130);
        assert_eq!(t.at(0), HIDDEN);
        assert_eq!(t.at(100), HIDDEN);
        assert_eq!(t.at(100 + 220), Pose::REST);
        assert!(!t.done(100 + 219));
        assert!(t.done(100 + 220));
    }

    #[test]
    fn opacity_ends_before_the_move_and_is_linear() {
        let t = Tween::new(HIDDEN, Pose::REST, 0, 220, 130);
        assert!((t.at(65).alpha - 0.5).abs() < 1e-5);
        assert_eq!(t.at(130).alpha, 1.0);
        assert!(t.at(130).dy > 0.0);
    }

    #[test]
    fn an_interrupted_tween_continues_from_where_it_was() {
        let out = Tween::new(HIDDEN, Pose::REST, 0, 220, 130);
        let seen = out.at(80);
        let back = out.redirect(HIDDEN, 80, 220, 60);
        assert_eq!(back.at(80), seen);
        assert_eq!(back.at(80 + 220), HIDDEN);
        assert_eq!(back.target(), HIDDEN);
        let mid = back.at(80 + 30);
        assert!(mid.dy > seen.dy && mid.alpha < seen.alpha);
    }

    #[test]
    fn zero_length_moves_finish_at_once() {
        let t = Tween::new(HIDDEN, Pose::REST, 5, 0, 0);
        assert_eq!(t.at(5), Pose::REST);
        assert!(t.done(5));
    }
}
