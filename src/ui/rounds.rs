//! The round buttons beside the card: mute, ring mode and sound test, in pictures of their own.

use tiny_skia::{FillRule, FilterQuality, PathBuilder, Pixmap, PixmapPaint, Transform};

use super::Renderer;
use super::extras::drop_shadow;
use super::icons::{self, Icon};
use super::shapes::{Rect, paint};
use super::text::Weight;
use crate::consts::*;
use crate::view::{Round, Rounds};

const ICON: f32 = 18.0;
const TEXT_EM: f32 = 14.0;
/// Size of a button as it starts from the level, as a share of its full one.
const SMALL: f32 = 0.6;
const SHADOW_DY: f32 = 4.0;
const SHADOW_SIGMA: f32 = 7.0;
const SHADOW_ALPHA: f32 = 0.42;
/// How far the shadow can be seen beyond the circle moved down by `SHADOW_DY`.
const SHADOW_REACH: f32 = 18.0;

/// Centre and size (share of the full one) of a button that is `out` of the way from the level to its place.
fn place(v: &Rounds, i: usize, out: f32) -> ((f32, f32), f32) {
    let ((x, y), (lx, ly)) = (v.arc.at[i], v.arc.level());
    let back = (1.0 - out) / 2.0;
    ((x + (lx - x) * back, y + (ly - y) * back), SMALL + (1.0 - SMALL) * out)
}

/// The picture's box in device px: everything that the buttons can cover on their way.
fn frame(v: &Rounds, s: f32) -> [i32; 4] {
    let r = ROUND_SIZE / 2.0;
    let mut b = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
    for i in 0..Round::ALL.len() {
        for out in [0.0, 1.0] {
            let ((x, y), k) = place(v, i, out);
            let side = (r + SHADOW_REACH) * k;
            b = [
                b[0].min(x - side),
                b[1].min(y - (r + SHADOW_REACH - SHADOW_DY) * k),
                b[2].max(x + side),
                b[3].max(y + (r + SHADOW_REACH + SHADOW_DY) * k),
            ];
        }
    }
    [(b[0] * s).floor() as i32, (b[1] * s).floor() as i32, (b[2] * s).ceil() as i32, (b[3] * s).ceil() as i32]
}

/// The buttons that can be seen: which, centre, size, alpha.
fn seen(v: &Rounds) -> impl Iterator<Item = (Round, (f32, f32), f32, f32)> {
    Round::ALL.into_iter().filter_map(|b| {
        let i = b.index();
        let (at, k) = place(v, i, v.out[i].clamp(0.0, 1.0));
        let alpha = v.alpha[i].clamp(0.0, 1.0);
        (alpha > 0.0).then_some((b, at, k, alpha))
    })
}

/// An empty picture of the buttons' box and its top left corner, device px.
fn sheet(v: &Rounds, scale: f32) -> (Pixmap, (f32, f32)) {
    let [x0, y0, x1, y1] = frame(v, scale);
    let pm = Pixmap::new((x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32).expect("the buttons have a size");
    (pm, (x0 as f32, y0 as f32))
}

impl Renderer {
    /// The buttons that are out and the place of the picture's top left corner relative to the card (logical px).
    /// Everything beside the circles is fully clear, so clicks go through there.
    pub fn rounds(&mut self, v: &Rounds, scale: f32) -> (Pixmap, (f32, f32)) {
        self.fonts.scale = scale;
        let (mut pm, origin) = sheet(v, scale);
        for (b, at, k, alpha) in seen(v) {
            self.round_button(&mut pm, v, b, origin, at, k, alpha, scale);
        }
        (pm, (origin.0 / scale, origin.1 / scale))
    }

    /// The shadows of the same buttons, in a picture of the same size and place.
    pub fn round_shadows(&mut self, v: &Rounds, scale: f32) -> Pixmap {
        let (mut pm, origin) = sheet(v, scale);
        for (_, at, k, alpha) in seen(v) {
            self.round_shadow(&mut pm, origin, at, k, alpha, scale);
        }
        pm
    }

    fn round_shadow(&mut self, pm: &mut Pixmap, (ox, oy): (f32, f32), (x, y): (f32, f32), k: f32, alpha: f32, s: f32) {
        let half = ROUND_SIZE / 2.0 + SHADOW_REACH + SHADOW_DY;
        let sprite = match &self.round_shadow {
            Some((key, sprite)) if *key == s.to_bits() => sprite,
            _ => {
                let size = (2.0 * half * s).ceil() as u32;
                let mid = size as f32 / s / 2.0;
                let r = ROUND_SIZE / 2.0;
                let circle = Rect::new(mid - r, mid - r, ROUND_SIZE, ROUND_SIZE);
                let sprite = drop_shadow((size, size), circle, r, SHADOW_DY, SHADOW_SIGMA, SHADOW_ALPHA, s);
                &self.round_shadow.insert((s.to_bits(), sprite)).1
            }
        };
        let mid = sprite.width() as f32 / 2.0;
        let (mut left, mut top) = (x * s - ox - mid * k, y * s - oy - mid * k);
        let mut quality = FilterQuality::Bilinear;
        if k == 1.0 {
            // a button in its place: the soft shadow may stand on a whole px, which is much quicker
            (left, top, quality) = (left.round(), top.round(), FilterQuality::Nearest);
        }
        let fade = PixmapPaint { opacity: alpha, quality, ..PixmapPaint::default() };
        pm.draw_pixmap(0, 0, sprite.as_ref(), &fade, Transform::from_translate(left, top).pre_scale(k, k), None);
    }

    /// The circle and its sign, drawn apart and then laid on the picture as one, so that they fade together.
    #[allow(clippy::too_many_arguments)]
    fn round_button(&mut self, pm: &mut Pixmap, v: &Rounds, b: Round, (ox, oy): (f32, f32), (x, y): (f32, f32), k: f32, alpha: f32, s: f32) {
        let r = ROUND_SIZE / 2.0 * k;
        let (left, top) = (((x - r) * s).floor() - 1.0, ((y - r) * s).floor() - 1.0);
        let size = (2.0 * r * s).ceil() as u32 + 3;
        let mut layer = Pixmap::new(size, size).expect("a button has a size");
        // the centre inside the layer, logical px
        let (cx, cy) = (x - left / s, y - top / s);
        let p = self.palette;
        if let Some(circle) = PathBuilder::from_circle(cx, cy, r) {
            layer.fill_path(&circle, &paint(p.ground, 1.0), FillRule::Winding, Transform::from_scale(s, s), None);
        }
        let sound = &v.sound;
        let (icon, lit) = match b {
            Round::Mute => {
                let off = sound.off();
                let icon = if off { Icon::SoundOff } else if sound.percent < 50 { Icon::SoundLow } else { Icon::Sound };
                (Some(icon), off)
            }
            Round::Mode => (sound.nonstop.then_some(Icon::Infinity), sound.nonstop),
            Round::Test => (Some(if sound.testing { Icon::Stop } else { Icon::Note }), sound.testing),
        };
        let ink = if v.hover == Some(b) {
            p.hover
        } else if lit {
            p.labels.sign_on
        } else {
            p.labels.sign
        };
        match icon {
            Some(icon) => {
                let side = ICON * k;
                icons::draw(&mut layer, icon, (cx - side / 2.0, cy - side / 2.0), side, icon == Icon::Stop, ink, 1.0, s);
            }
            None => {
                // letters stand on whole logical px of the card, also in a button that does not
                let at = (cx, cy - (y - y.floor()));
                self.waiting = (p.glass > 0).then(Vec::new);
                self.text(&mut layer, Weight::Regular, "1\u{d7}", TEXT_EM * k, at, ink, 1.0, s);
                self.flush(s, &mut layer);
                self.waiting = None;
            }
        }
        let fade = PixmapPaint { opacity: alpha, ..PixmapPaint::default() };
        pm.draw_pixmap((left - ox) as i32, (top - oy) as i32, layer.as_ref(), &fade, Transform::identity(), None);
    }
}
