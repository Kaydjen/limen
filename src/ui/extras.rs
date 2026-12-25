//! Shadows and the tray icon.

use std::f32::consts::{FRAC_PI_2, TAU};

use tiny_skia::{LineCap, Pixmap, Stroke, Transform};

use super::blur;
use super::icons;
use super::menu::MENU_RADIUS;
use super::shapes::{Rect, fill_rrect, paint};
use crate::consts::*;

/// Room (logical px) around the card in the shadow picture; the shadow is invisible beyond it.
pub const SHADOW_MARGIN: f32 = 48.0;
const SHADOW_DY: f32 = 10.0;
const SHADOW_SIGMA: f32 = 17.0;
const SHADOW_ALPHA: f32 = 0.42;
const MENU_SHADOW_ALPHA: f32 = 0.5;

/// The shadow of the Expanded card alone: the card's place is left clear. Sized `EXPANDED_W` x `EXPANDED_H`
/// plus `SHADOW_MARGIN` on every side, times `scale`.
pub fn shadow(scale: f32) -> Pixmap {
    let (w, h) = (((EXPANDED_W + 2.0 * SHADOW_MARGIN) * scale).round() as u32, ((EXPANDED_H + 2.0 * SHADOW_MARGIN) * scale).round() as u32);
    let card = Rect::new(SHADOW_MARGIN, SHADOW_MARGIN, EXPANDED_W, EXPANDED_H);
    drop_shadow((w, h), card, RADIUS, SHADOW_DY, SHADOW_SIGMA, SHADOW_ALPHA, scale)
}

/// The shadow of a menu of this height, with `SHADOW_MARGIN` on every side, times `scale`.
pub fn menu_shadow(height: f32, scale: f32) -> Pixmap {
    let (w, h) = (((MENU_W + 2.0 * SHADOW_MARGIN) * scale).round() as u32, ((height + 2.0 * SHADOW_MARGIN) * scale).round() as u32);
    let menu = Rect::new(SHADOW_MARGIN, SHADOW_MARGIN, MENU_W, height);
    drop_shadow((w, h), menu, MENU_RADIUS, SHADOW_DY, SHADOW_SIGMA, MENU_SHADOW_ALPHA, scale)
}

/// A black shadow of a rounded rectangle in a picture of `w` x `h` device px, moved down by `dy`; the place
/// of the rectangle itself is left clear. Lengths are logical px, `s` maps them to the picture.
pub fn drop_shadow((w, h): (u32, u32), r: Rect, radius: f32, dy: f32, sigma: f32, alpha: f32, s: f32) -> Pixmap {
    let mut shape = Pixmap::new(w.max(1), h.max(1)).expect("a shadow has a size");
    fill_rrect(&mut shape, Rect { y: r.y + dy, ..r }, radius, BLACK, 1.0, s);
    let mut a: Vec<f32> = shape.data().chunks(4).map(|p| p[3] as f32 / 255.0).collect();
    blur::gaussian(&mut a, shape.width() as usize, shape.height() as usize, sigma * s);
    let mut hole = Pixmap::new(shape.width(), shape.height()).expect("a shadow has a size");
    fill_rrect(&mut hole, r, radius, BLACK, 1.0, s);
    for ((p, v), c) in shape.data_mut().chunks_mut(4).zip(&a).zip(hole.data().chunks(4)) {
        let keep = 1.0 - c[3] as f32 / 255.0;
        p.copy_from_slice(&[0, 0, 0, (v * alpha * keep * 255.0).round() as u8]);
    }
    shape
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
        pm.stroke_path(&arc, &paint([255; 3], 1.0), &stroke, Transform::identity(), None);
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
