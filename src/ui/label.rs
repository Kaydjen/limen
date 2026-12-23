//! The picture of a hint: one or two lines on a small dark label with its shadow.

use tiny_skia::{Pixmap, PixmapPaint, Transform};

use super::Renderer;
use super::extras::drop_shadow;
use super::shapes::{Rect, fill_rrect};
use super::text::Weight;
use crate::consts::*;

/// Room (logical px) around the label in its picture, for the shadow. Whole device px at the usual scales.
pub const TIP_MARGIN: f32 = 20.0;
const BG: Rgb = [0x1a, 0x1a, 0x1a];
const PAD_X: f32 = 9.0;
const PAD_Y: f32 = 3.0;
const RADIUS_TIP: f32 = 7.0;
const MAIN_EM: f32 = 12.0;
const MAIN_LINE: f32 = 16.0;
const MORE_EM: f32 = 11.0;
const MORE_LINE: f32 = 13.0;
const SHADOW_DY: f32 = 4.0;
const SHADOW_SIGMA: f32 = 7.0;
const SHADOW_ALPHA: f32 = 0.55;

impl Renderer {
    /// Width and height (logical px) of the label, without the room for its shadow.
    pub fn tip_size(&mut self, main: &str, more: Option<&str>) -> (f32, f32) {
        self.fonts.scale = 1.0;
        let mut w = self.fonts.width(Weight::Regular, main, MAIN_EM);
        let mut h = 2.0 * PAD_Y + MAIN_LINE;
        if let Some(more) = more {
            w = w.max(self.fonts.width(Weight::Regular, more, MORE_EM));
            h += MORE_LINE;
        }
        (w + 2.0 * PAD_X, h)
    }

    /// The label at `(TIP_MARGIN, TIP_MARGIN)` of its picture.
    pub fn tip(&mut self, main: &str, more: Option<&str>, scale: f32) -> Pixmap {
        let (w, h) = self.tip_size(main, more);
        self.fonts.scale = scale;
        let size = |v: f32| ((v + 2.0 * TIP_MARGIN) * scale).ceil() as u32;
        let r = Rect::new(TIP_MARGIN, TIP_MARGIN, w, h);
        let mut pm = Pixmap::new(size(w), size(h)).expect("the label has a size");
        let shadow = drop_shadow((pm.width(), pm.height()), r, RADIUS_TIP, SHADOW_DY, SHADOW_SIGMA, SHADOW_ALPHA, scale);
        pm.draw_pixmap(0, 0, shadow.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        fill_rrect(&mut pm, r, RADIUS_TIP, BG, 1.0, scale);
        let top = r.y + PAD_Y;
        self.text(&mut pm, Weight::Regular, main, MAIN_EM, (r.cx(), top + MAIN_LINE / 2.0), P1, 1.0, scale);
        if let Some(more) = more {
            self.text(&mut pm, Weight::Regular, more, MORE_EM, (r.cx(), top + MAIN_LINE + (MORE_LINE / 2.0).ceil()), P3, 1.0, scale);
        }
        pm
    }
}
