//! Motion as a function of time, and the adding up of small wheel steps.

use crate::consts::EASE;

/// A value that goes to a target in `ms`, after an optional delay.
#[derive(Clone, Copy, Debug)]
pub struct Tween {
    from: f32,
    to: f32,
    at: i64,
    ms: i64,
    eased: bool,
}

impl Tween {
    /// At rest at 0; with the `EASE` curve.
    pub const fn eased(ms: i64) -> Tween {
        Tween { from: 0.0, to: 0.0, at: 0, ms, eased: true }
    }

    pub const fn linear(ms: i64) -> Tween {
        Tween { from: 0.0, to: 0.0, at: 0, ms, eased: false }
    }

    pub fn value(&self, now: i64) -> f32 {
        let t = ((now - self.at) as f32 / self.ms as f32).clamp(0.0, 1.0);
        if t >= 1.0 {
            return self.to;
        }
        if t <= 0.0 {
            return self.from;
        }
        let t = if self.eased { ease(t) } else { t };
        self.from + (self.to - self.from) * t
    }

    /// Goes on from where it is.
    pub fn set(&mut self, to: f32, now: i64, delay: i64) {
        self.from = self.value(now);
        self.to = to;
        self.at = now + delay;
    }

    pub fn jump(&mut self, v: f32) {
        (self.from, self.to) = (v, v);
    }

    /// Where it is going, or where it is.
    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn moving(&self, now: i64) -> bool {
        self.end(now).is_some()
    }

    /// When it arrives, if it is still on its way.
    pub fn end(&self, now: i64) -> Option<i64> {
        let end = self.at + self.ms;
        (self.from != self.to && now < end).then_some(end)
    }
}

/// The CSS cubic-bezier `EASE`: the progress at the share `t` of the time.
fn ease(t: f32) -> f32 {
    let [x1, y1, x2, y2] = EASE;
    let bezier = |a: f32, b: f32, s: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if bezier(x1, x2, mid) < t { lo = mid } else { hi = mid }
    }
    bezier(y1, y2, (lo + hi) / 2.0)
}

/// Small steps of a smooth wheel add up to a notch; a change of direction starts again.
#[derive(Clone, Copy, Debug, Default)]
pub struct Notch(f32);

impl Notch {
    /// The direction, 1 or -1, once a full notch is there.
    pub fn add(&mut self, notches: f32) -> Option<i64> {
        let same = self.0 != 0.0 && notches.signum() == self.0.signum();
        self.0 = if same { self.0 + notches } else { notches };
        if self.0.abs() < 1.0 - 1e-4 {
            return None;
        }
        let dir = if self.0 > 0.0 { 1 } else { -1 };
        self.0 = 0.0;
        Some(dir)
    }

    pub fn clear(&mut self) {
        self.0 = 0.0;
    }
}
