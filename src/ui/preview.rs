//! The Preview card: digits without a background, with a halo when the ink needs one.

use tiny_skia::Pixmap;

use super::blur;
use super::layout::*;
use super::shapes::Rect;
use super::text::Weight;
use super::{PREVIEW_MARGIN, Renderer};
use crate::consts::*;
use crate::view::*;

const BIG_EM: f32 = 34.0;
const SUB_EM: f32 = 17.0;
/// Blur radius in px and strength of each layer of the halo, the nearest first.
const HALO: [(f32, f32); 4] = [(2.0, 0.95), (5.0, 0.75), (12.0, 0.55), (26.0, 0.35)];

struct Line<'a> {
    text: &'a str,
    ink: Ink,
    em: f32,
    cy: f32,
}

impl Renderer {
    /// `pm` is the card with `PREVIEW_MARGIN` around it.
    pub fn draw_preview(&mut self, v: &Preview, scale: f32, pm: &mut Pixmap) {
        self.fonts.scale = scale;
        pm.fill(tiny_skia::Color::TRANSPARENT);
        let mut lines = vec![Line { text: &v.big, ink: v.big_ink, em: BIG_EM, cy: preview_line_y(0) }];
        if let Some((text, ink)) = &v.sub {
            lines.push(Line { text, ink: *ink, em: SUB_EM, cy: preview_line_y(1) });
        }
        for line in &lines {
            self.preview_line(line, scale, pm);
        }
        catch_clicks(v, scale, pm);
    }

    fn preview_line(&mut self, line: &Line, s: f32, pm: &mut Pixmap) {
        let at = ((PREVIEW_W / 2.0 + PREVIEW_MARGIN) * s, (line.cy + PREVIEW_MARGIN) * s);
        let em = line.em * s;
        if line.ink.halo {
            self.halo(line, at, em, s, pm);
        }
        self.fonts.draw(pm, Weight::Semibold, line.text, em, at, line.ink.rgb, 1.0, true);
    }

    /// Black soft shadow of the digits, painted under them.
    fn halo(&mut self, line: &Line, at: (f32, f32), em: f32, s: f32, pm: &mut Pixmap) {
        let reach = (HALO[HALO.len() - 1].0 * s * 1.5).ceil() as i32;
        let half = (self.fonts.width(Weight::Semibold, line.text, em) / 2.0).ceil() as i32 + 2;
        let high = (em * 0.9).ceil() as i32;
        let (x0, y0) = (at.0 as i32 - half - reach, at.1 as i32 - high - reach);
        let (w, h) = ((2 * (half + reach)) as usize, (2 * (high + reach)) as usize);
        let mut cover = vec![0.0f32; w * h];
        self.fonts.cover(&mut cover, (w, h), (x0, y0), Weight::Semibold, line.text, em, at, true);
        let mut shadow = vec![1.0f32; w * h];
        for (blur_px, strength) in HALO {
            let layer = blur::soft(&cover, w, h, blur_px / 2.0 * s);
            for (rest, c) in shadow.iter_mut().zip(&layer) {
                *rest *= 1.0 - strength * c;
            }
        }
        composite_black(pm, &shadow, (w, h), (x0, y0));
    }
}

/// Paints black with alpha `1 - rest` over the pixmap.
fn composite_black(pm: &mut Pixmap, rest: &[f32], (w, h): (usize, usize), (x0, y0): (i32, i32)) {
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let (px, py) = (x + x0, y + y0);
            if px < 0 || py < 0 || px >= pw || py >= ph {
                continue;
            }
            let keep = rest[y as usize * w + x as usize];
            if keep >= 0.999 {
                continue;
            }
            let k = ((py * pw + px) * 4) as usize;
            for c in &mut data[k..k + 4] {
                *c = (*c as f32 * keep).round() as u8;
            }
            let a = ((1.0 - keep) * 255.0).round() as u32;
            data[k + 3] = (a + data[k + 3] as u32).min(255) as u8;
        }
    }
}

/// Every clear pixel inside the card gets the least alpha, so that the window takes clicks between the strokes.
/// Over a light background that pixel is white, otherwise the card would show as a shade darker.
fn catch_clicks(v: &Preview, s: f32, pm: &mut Pixmap) {
    let card = Rect::new(0.0, 0.0, PREVIEW_W, preview_height(v));
    let (pw, ph) = (pm.width() as usize, pm.height() as usize);
    let clear = if v.big_ink.rgb[0] < 128 { [1; 4] } else { [0, 0, 0, 1] };
    let data = pm.data_mut();
    for y in 0..ph {
        for x in 0..pw {
            let k = (y * pw + x) * 4;
            if data[k + 3] != 0 {
                continue;
            }
            let (lx, ly) = ((x as f32 + 0.5) / s - PREVIEW_MARGIN, (y as f32 + 0.5) / s - PREVIEW_MARGIN);
            if card.hit(lx, ly, RADIUS) {
                data[k..k + 4].copy_from_slice(&clear);
            }
        }
    }
}
