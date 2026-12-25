//! Text: glyph masks made on demand and cached, digits of one width, every glyph on a whole device px.

use std::collections::HashMap;

use ab_glyph::{Font, FontVec, InvalidFont, PxScale};
use tiny_skia::Pixmap;

use crate::consts::Rgb;

/// The colon sits this much higher (em) than in the font, to stay at the middle of the digits.
const COLON_LIFT: f32 = 0.07;
/// Sizes of cached masks differ by this fraction of a device px at most.
const SIZE_STEPS: f32 = 4.0;
/// Past this many masks the cache is dropped, so that a turning reel cannot grow it without end.
const CACHE_LIMIT: usize = 6000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Semibold,
    Regular,
}

pub struct Glyph {
    pub left: i32,
    pub top: i32,
    pub w: usize,
    pub h: usize,
    pub cover: Vec<u8>,
}

struct Face {
    font: FontVec,
    /// Advance of every digit, in units of the font.
    cell: f32,
    masks: HashMap<(char, u32), Glyph>,
}

impl Face {
    fn new(data: Vec<u8>) -> Result<Face, InvalidFont> {
        let font = FontVec::try_from_vec(data)?;
        let cell = font.h_advance_unscaled(font.glyph_id('0'));
        Ok(Face { font, cell, masks: HashMap::new() })
    }

    fn em_to_scale(&self, em: f32) -> PxScale {
        PxScale::from(em * self.font.height_unscaled() / self.font.units_per_em().unwrap_or(2048.0))
    }

    fn advance(&self, c: char, em: f32) -> f32 {
        let units = if c.is_ascii_digit() { self.cell } else { self.font.h_advance_unscaled(self.font.glyph_id(c)) };
        units * em / self.font.units_per_em().unwrap_or(2048.0)
    }

    /// How far a digit is moved to the middle of its cell.
    fn centering(&self, c: char, em: f32) -> f32 {
        if !c.is_ascii_digit() {
            return 0.0;
        }
        (self.advance(c, em) - self.font.h_advance_unscaled(self.font.glyph_id(c)) * em / self.font.units_per_em().unwrap_or(2048.0)) / 2.0
    }

    fn mask(&mut self, c: char, size: u32) -> &Glyph {
        if self.masks.len() > CACHE_LIMIT {
            self.masks.clear();
        }
        let (font, scale) = (&self.font, self.em_to_scale(size as f32 / SIZE_STEPS));
        self.masks.entry((c, size)).or_insert_with(|| {
            let id = font.glyph_id(c);
            let empty = Glyph { left: 0, top: 0, w: 0, h: 0, cover: Vec::new() };
            let Some(outline) = font.outline_glyph(id.with_scale(scale)) else { return empty };
            let b = outline.px_bounds();
            let (w, h) = (b.width().ceil() as usize, b.height().ceil() as usize);
            let mut cover = vec![0u8; w * h];
            outline.draw(|x, y, a| {
                if (x as usize) < w && (y as usize) < h {
                    cover[y as usize * w + x as usize] = (a * 255.0).round().min(255.0) as u8;
                }
            });
            Glyph { left: b.min.x.floor() as i32, top: b.min.y.floor() as i32, w, h, cover }
        })
    }
}

/// A glyph with the device px where its mask starts.
pub struct Placed {
    pub c: char,
    pub x: i32,
    pub y: i32,
}

pub struct Fonts {
    semibold: Face,
    regular: Face,
    /// Device px per logical px: font metrics are rounded in logical px.
    pub scale: f32,
}

impl Fonts {
    pub fn new(semibold: Vec<u8>, regular: Vec<u8>) -> Result<Fonts, InvalidFont> {
        Ok(Fonts { semibold: Face::new(semibold)?, regular: Face::new(regular)?, scale: 1.0 })
    }

    pub fn clear(&mut self) {
        self.semibold.masks = HashMap::new();
        self.regular.masks = HashMap::new();
    }

    fn face(&mut self, w: Weight) -> &mut Face {
        match w {
            Weight::Semibold => &mut self.semibold,
            Weight::Regular => &mut self.regular,
        }
    }

    /// Width in device px of `text` at `em` device px.
    pub fn width(&mut self, w: Weight, text: &str, em: f32) -> f32 {
        let face = self.face(w);
        text.chars().map(|c| face.advance(c, em)).sum()
    }

    /// Where each glyph goes when the text is centred on `cx` with the middle of its line at `cy` (device px).
    pub fn place(&mut self, w: Weight, text: &str, em: f32, cx: f32, cy: f32, lift_colon: bool) -> Vec<Placed> {
        let scale = self.scale;
        let face = self.face(w);
        let mut pen = cx - text.chars().map(|c| face.advance(c, em)).sum::<f32>() / 2.0;
        let base = cy + baseline_below_middle(face, em, scale);
        let mut out = Vec::with_capacity(text.len());
        for c in text.chars() {
            let lift = if lift_colon && c == ':' { COLON_LIFT * em } else { 0.0 };
            out.push(Placed { c, x: (pen + face.centering(c, em)).round() as i32, y: (base - lift).round() as i32 });
            pen += face.advance(c, em);
        }
        out
    }

    /// Distance (device px) from the middle of a line to its baseline at `em` device px.
    pub fn below(&mut self, w: Weight, em: f32) -> f32 {
        let scale = self.scale;
        baseline_below_middle(self.face(w), em, scale)
    }

    /// Mask of a glyph at `em` device px.
    pub fn glyph(&mut self, w: Weight, c: char, em: f32) -> &Glyph {
        self.face(w).mask(c, (em * SIZE_STEPS).round().max(1.0) as u32)
    }

    /// Draws `text` over the pixmap, source-over, premultiplied.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, pm: &mut Pixmap, w: Weight, text: &str, em: f32, at: (f32, f32), rgb: Rgb, alpha: f32, lift_colon: bool) {
        let table = coverage_table(rgb);
        for p in self.place(w, text, em, at.0, at.1, lift_colon) {
            let g = self.glyph(w, p.c, em);
            blit(pm, g, p.x, p.y, rgb, alpha, &table);
        }
    }

    /// Adds the coverage of `text` to a float layer of `lw` x `lh` px whose top left is device px `(ox, oy)`.
    #[allow(clippy::too_many_arguments)]
    pub fn cover(&mut self, layer: &mut [f32], (lw, lh): (usize, usize), (ox, oy): (i32, i32), w: Weight, text: &str, em: f32, at: (f32, f32), lift_colon: bool) {
        for p in self.place(w, text, em, at.0, at.1, lift_colon) {
            let g = self.glyph(w, p.c, em);
            for row in 0..g.h {
                let y = p.y + g.top + row as i32 - oy;
                if y < 0 || y >= lh as i32 {
                    continue;
                }
                for col in 0..g.w {
                    let x = p.x + g.left + col as i32 - ox;
                    if x >= 0 && x < lw as i32 {
                        let v = &mut layer[y as usize * lw + x as usize];
                        *v = (*v + g.cover[row * g.w + col] as f32 / 255.0).min(1.0);
                    }
                }
            }
        }
    }
}

/// Distance from the middle of a line box to the baseline: the line box is centred on the font's ascent plus descent.
fn baseline_below_middle(face: &Face, em: f32, scale: f32) -> f32 {
    let upem = face.font.units_per_em().unwrap_or(2048.0);
    let logical = em / scale;
    let asc = (face.font.ascent_unscaled() * logical / upem).round();
    let desc = (-face.font.descent_unscaled() * logical / upem).round();
    ((asc - desc) / 2.0).floor() * scale
}

/// Light text on a dark ground looks thinner than dark text on a light one, so its edges get a little more weight.
const LIGHT_BOOST: f32 = 0.5;

/// What `blit` makes of each coverage in this colour. It is dear: once for a text, not for each glyph.
pub fn coverage_table(rgb: Rgb) -> [u8; 256] {
    let light = (rgb[0] as f32 * 0.3 + rgb[1] as f32 * 0.59 + rgb[2] as f32 * 0.11) / 255.0;
    let exponent = 1.0 - LIGHT_BOOST * light;
    std::array::from_fn(|m| ((m as f32 / 255.0).powf(exponent) * 255.0).round() as u8)
}

pub fn blit(pm: &mut Pixmap, g: &Glyph, x: i32, y: i32, rgb: Rgb, alpha: f32, table: &[u8; 256]) {
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let a8 = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    let data = pm.data_mut();
    for row in 0..g.h {
        let py = y + g.top + row as i32;
        if py < 0 || py >= ph {
            continue;
        }
        for col in 0..g.w {
            let px = x + g.left + col as i32;
            let m = table[g.cover[row * g.w + col] as usize] as u32;
            if px < 0 || px >= pw || m == 0 {
                continue;
            }
            let a = (m * a8 + 127) / 255;
            let k = ((py * pw + px) * 4) as usize;
            let d = &mut data[k..k + 4];
            let inv = 255 - a;
            for i in 0..3 {
                d[i] = ((rgb[i] as u32 * a + 127) / 255 + (d[i] as u32 * inv + 127) / 255).min(255) as u8;
            }
            d[3] = (a + (d[3] as u32 * inv + 127) / 255).min(255) as u8;
        }
    }
}
