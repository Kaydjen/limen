//! Rectangles, rounded shapes and fills in logical px.

use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

use crate::consts::Rgb;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }

    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }

    /// Inside the rectangle with corners of radius `r`.
    pub fn hit(&self, x: f32, y: f32, r: f32) -> bool {
        let r = r.min(self.w / 2.0).min(self.h / 2.0);
        let (dx, dy) = ((x - self.cx()).abs() - (self.w / 2.0 - r), (y - self.cy()).abs() - (self.h / 2.0 - r));
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h && (dx <= 0.0 || dy <= 0.0 || dx * dx + dy * dy <= r * r)
    }
}

pub fn rrect(r: Rect, radius: f32) -> Path {
    let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let k = rad * 0.552_284_8;
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    let mut p = PathBuilder::new();
    p.move_to(x + rad, y);
    p.line_to(x + w - rad, y);
    p.cubic_to(x + w - rad + k, y, x + w, y + rad - k, x + w, y + rad);
    p.line_to(x + w, y + h - rad);
    p.cubic_to(x + w, y + h - rad + k, x + w - rad + k, y + h, x + w - rad, y + h);
    p.line_to(x + rad, y + h);
    p.cubic_to(x + rad - k, y + h, x, y + h - rad + k, x, y + h - rad);
    p.line_to(x, y + rad);
    p.cubic_to(x, y + rad - k, x + rad - k, y, x + rad, y);
    p.close();
    p.finish().expect("a rounded rectangle has points")
}

pub fn paint(rgb: Rgb, alpha: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(rgb[0], rgb[1], rgb[2], (alpha.clamp(0.0, 1.0) * 255.0).round() as u8);
    p.anti_alias = true;
    p
}

/// Fills a rounded rectangle given in logical px; `s` maps them to the pixmap.
pub fn fill_rrect(pm: &mut Pixmap, r: Rect, radius: f32, rgb: Rgb, alpha: f32, s: f32) {
    pm.fill_path(&rrect(r, radius), &paint(rgb, alpha), FillRule::Winding, Transform::from_scale(s, s), None);
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}
