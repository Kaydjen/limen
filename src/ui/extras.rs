//! The shadow of the Expanded card, the hint label and the tray icon.

use std::f32::consts::{FRAC_PI_2, TAU};

use tiny_skia::{LineCap, Pixmap, Stroke, Transform};

use super::blur;
use super::icons;
use super::shapes::{Rect, fill_rrect, paint};
use super::text::{Fonts, Weight};
use crate::consts::*;

/// Room (logical px) around the card in the shadow picture; the shadow is invisible beyond it.
pub const SHADOW_MARGIN: f32 = 48.0;
const SHADOW_DY: f32 = 10.0;
const SHADOW_SIGMA: f32 = 17.0;
const SHADOW_ALPHA: f32 = 0.42;

const TIP_BG: Rgb = [0x14, 0x14, 0x14];
const TIP_EM: f32 = 12.0;
const TIP_H: f32 = 24.0;
const TIP_PAD: f32 = 10.0;
const TIP_RADIUS: f32 = 8.0;

/// The shadow of the Expanded card alone: the card's place is left clear. Sized `EXPANDED_W` x `EXPANDED_H`
/// plus `SHADOW_MARGIN` on every side, times `scale`.
pub fn shadow(scale: f32) -> Pixmap {
    let (w, h) = (((EXPANDED_W + 2.0 * SHADOW_MARGIN) * scale).round() as u32, ((EXPANDED_H + 2.0 * SHADOW_MARGIN) * scale).round() as u32);
    let mut shape = Pixmap::new(w, h).expect("the shadow has a size");
    let card = Rect::new(SHADOW_MARGIN, SHADOW_MARGIN, EXPANDED_W, EXPANDED_H);
    fill_rrect(&mut shape, Rect { y: card.y + SHADOW_DY, ..card }, RADIUS, BLACK, 1.0, scale);
    let mut a: Vec<f32> = shape.data().chunks(4).map(|p| p[3] as f32 / 255.0).collect();
    blur::gaussian(&mut a, w as usize, h as usize, SHADOW_SIGMA * scale);
    let mut hole = Pixmap::new(w, h).expect("the shadow has a size");
    fill_rrect(&mut hole, card, RADIUS, BLACK, 1.0, scale);
    for ((p, v), c) in shape.data_mut().chunks_mut(4).zip(&a).zip(hole.data().chunks(4)) {
        let keep = 1.0 - c[3] as f32 / 255.0;
        p.copy_from_slice(&[0, 0, 0, (v * SHADOW_ALPHA * keep * 255.0).round() as u8]);
    }
    shape
}

pub fn tooltip(fonts: &mut Fonts, text: &str, scale: f32) -> Pixmap {
    fonts.scale = scale;
    let em = TIP_EM * scale;
    let tw = fonts.width(Weight::Regular, text, em) / scale;
    let (w, h) = (tw + 2.0 * TIP_PAD, TIP_H);
    let mut pm = Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).expect("the label has a size");
    let full = Rect::new(0.0, 0.0, pm.width() as f32 / scale, h);
    fill_rrect(&mut pm, full, TIP_RADIUS, TIP_BG, 1.0, scale);
    let cx = pm.width() as f32 / 2.0;
    fonts.draw(&mut pm, Weight::Regular, text, em, (cx, h / 2.0 * scale), T2, 1.0, false);
    pm
}

/// A white ring with a gap, like the progress ring, on a clear background.
pub fn tray_icon(size: u32) -> Pixmap {
    let size = size.max(1);
    let mut pm = Pixmap::new(size, size).expect("the icon has a size");
    let s = size as f32;
    let width = (s * 0.13).max(1.6);
    let r = s / 2.0 - width / 2.0 - s * 0.06;
    let gap = TAU * 0.16;
    if let Some(arc) = icons::arc(s / 2.0, s / 2.0, r, -FRAC_PI_2 + gap / 2.0, TAU - gap) {
        let stroke = Stroke { width, line_cap: LineCap::Round, ..Stroke::default() };
        pm.stroke_path(&arc, &paint(INK_ON_DARK, 1.0), &stroke, Transform::identity(), None);
    }
    pm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_has_the_card_size_plus_margin_and_a_clear_card() {
        for scale in [1.0f32, 2.25] {
            let pm = shadow(scale);
            assert_eq!(pm.width(), ((EXPANDED_W + 2.0 * SHADOW_MARGIN) * scale).round() as u32);
            assert_eq!(pm.height(), ((EXPANDED_H + 2.0 * SHADOW_MARGIN) * scale).round() as u32);
            let mid = |x: f32, y: f32| pm.pixel((x * scale) as u32, (y * scale) as u32).unwrap().alpha();
            assert_eq!(mid(SHADOW_MARGIN + EXPANDED_W / 2.0, SHADOW_MARGIN + EXPANDED_H / 2.0), 0);
            assert!(mid(SHADOW_MARGIN + EXPANDED_W / 2.0, SHADOW_MARGIN + EXPANDED_H + 4.0) > 40);
            assert_eq!(mid(1.0, 1.0), 0);
        }
    }

    #[test]
    fn tray_icon_is_a_ring_with_a_gap() {
        for size in [16u32, 24, 32] {
            let pm = tray_icon(size);
            assert_eq!((pm.width(), pm.height()), (size, size));
            let alpha = |x: u32, y: u32| pm.pixel(x, y).unwrap().alpha();
            assert_eq!(alpha(size / 2, size / 2), 0, "the middle is clear");
            assert_eq!(alpha(0, 0), 0);
            assert!((0..size).any(|y| alpha(size / 2, y) > 200 && y > size / 2), "the bottom of the ring is drawn");
            assert!((0..size / 4).all(|y| alpha(size / 2, y) < 40), "the gap is at the top");
        }
    }
}
