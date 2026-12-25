//! The soft dark (or light) glow under the texts of a see-through card, which keeps them readable.
//!
//! While it is on, texts wait: at the end of a part of the card one plane of their coverage is blurred and laid
//! over what is drawn already, then the texts go on top. So the cost does not grow with the number of glyphs.

use tiny_skia::{Path, Pixmap, PixmapPaint, Stroke, Transform};

use super::shapes::Rect;
use super::shapes::{fill_rrect, paint};
use super::text::{Fonts, Placed, Weight, blit, coverage_table};
use crate::consts::Rgb;

/// Strength of the near and of the wide glow of a text, and of the glow of the ring's arc, at the most see-through.
const NEAR: f32 = 0.6;
const WIDE: f32 = 0.5;
const ARC: f32 = 0.5;
/// Their blurs, logical px.
const NEAR_SIGMA: f32 = 1.0;
const WIDE_SIGMA: f32 = 3.5;
const ARC_SIGMA: f32 = 3.0;
/// The value of a px of a plane that is covered whole.
const FULL: u16 = 4 * 255;

/// What waits for the glow that goes under it.
pub enum Job {
    Text { w: Weight, em: f32, glyphs: Vec<Placed>, rgb: Rgb, alpha: f32 },
    /// A reel, drawn apart: its own alpha is what glows.
    Layer { pic: Pixmap, x: i32, y: i32 },
    /// `within`, logical px, is the box of the ring: its glow ends there.
    Arc { path: Path, stroke: Stroke, rgb: Rgb, alpha: f32, scale: f32, within: Rect },
    /// The caret under a typed number: it goes over the glow and has none of its own.
    Caret { bar: Rect, rgb: Rgb, alpha: f32, scale: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Glow {
    /// Black on a dark card, white on a light one.
    pub rgb: Rgb,
    /// 0..=1, grows with the see-through.
    pub strength: f32,
}

/// Coverage at half of the card's resolution, inside a box of it: each px holds the sum of the four under it,
/// 0..=FULL. Whole numbers of 16 bits, twice as many at a time as fractions.
struct Plane {
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    v: Vec<u16>,
}

impl Plane {
    /// The plane under the box `[x0, y0, x1, y1]` (device px), on even px and in fours, so that it can be halved again.
    fn new([x0, y0, x1, y1]: [i32; 4]) -> Plane {
        let (x, y) = (x0.div_euclid(2), y0.div_euclid(2));
        let size = |from: i32, to: i32| (((to + 1).div_euclid(2) - from).max(1) as usize).next_multiple_of(2);
        let (w, h) = (size(x, x1), size(y, y1));
        Plane { x, y, w, h, v: vec![0; w * h] }
    }

    /// One row of device px from `(x, y)`, `S` bytes to a px, the last of them its coverage 0..=255,
    /// taken `k` / 128 times.
    fn add<const S: usize>(&mut self, x: i32, y: i32, cover: &[[u8; S]], k: u16) {
        let row = y.div_euclid(2) - self.y;
        if row < 0 || row >= self.h as i32 {
            return;
        }
        let line = &mut self.v[row as usize * self.w..][..self.w];
        let from = x - 2 * self.x;
        // cut what hangs out, then an odd first px, so that the rest goes in pairs
        let cut = (-from).max(0) as usize;
        let room = (2 * self.w as i32 - from).max(0) as usize;
        let Some(cover) = cover.get(cut..cover.len().min(room)) else { return };
        let mut at = (from + cut as i32) as usize;
        let put = |v: &mut u16, c: u16| *v = v.saturating_add((c * k) >> 7);
        let cover = match cover.split_first() {
            Some((first, rest)) if at % 2 == 1 => {
                put(&mut line[at / 2], u16::from(first[S - 1]));
                at += 1;
                rest
            }
            _ => cover,
        };
        let (pairs, last) = cover.as_chunks::<2>();
        let line = &mut line[(at / 2).min(self.w)..];
        for (v, p) in line.iter_mut().zip(pairs) {
            put(v, u16::from(p[0][S - 1]) + u16::from(p[1][S - 1]));
        }
        if let (Some(p), Some(v)) = (last.first(), line.get_mut(pairs.len())) {
            put(v, u16::from(p[S - 1]));
        }
    }

    fn halved(&self) -> Plane {
        let (w, h) = (self.w / 2, self.h / 2);
        let mut v = vec![0; w * h];
        for (y, out) in v.chunks_exact_mut(w).enumerate() {
            let (a, b) = self.v[2 * y * self.w..][..2 * self.w].split_at(self.w);
            for ((o, a), b) in out.iter_mut().zip(a.as_chunks::<2>().0).zip(b.as_chunks::<2>().0) {
                *o = (a[0] + a[1] + b[0] + b[1] + 2) >> 2;
            }
        }
        Plane { x: 0, y: 0, w, h, v }
    }

    /// Twice the size, each pixel between the middles of the small ones.
    fn doubled(&self) -> Vec<u16> {
        let w = self.w * 2;
        let mut out = vec![0; w * self.h * 2];
        let mut row = vec![0; self.w + 2];
        for (y, line) in out.chunks_exact_mut(w).enumerate() {
            between_rows(&mut row, self, y);
            for (pair, three) in line.as_chunks_mut::<2>().0.iter_mut().zip(row.array_windows::<3>()) {
                *pair = between(three);
            }
        }
        out
    }

    /// Blurs by `sigma` device px in all, of which the change of size by `f` gives a part by itself.
    fn blur(&mut self, sigma: f32, f: f32) {
        self.v.iter_mut().for_each(|v| *v = (*v).min(FULL));
        // halving and doubling spread like a gaussian of this variance, device px
        let own = (f * f - 1.0) / 12.0 + f * f / 6.0;
        let rest = (sigma * sigma - own).max(0.0).sqrt() / f;
        convolve(&mut self.v, self.w, &kernel(rest));
    }
}

/// The row `y` of the doubled plane before it is doubled across: four times its values, with one more at each end.
fn between_rows(row: &mut [u16], plane: &Plane, y: usize) {
    let (w, (a, b)) = (plane.w, near(y, plane.h));
    let lines = plane.v[a * w..][..w].iter().zip(&plane.v[b * w..][..w]);
    row[1..=w].iter_mut().zip(lines).for_each(|(r, (a, b))| *r = 3 * a + b);
    (row[0], row[w + 1]) = (row[1], row[w]);
}

/// The two pixels of the doubled row on the middle one of `three`.
fn between(three: &[u16; 3]) -> [u16; 2] {
    let middle = 3 * three[1] + 8;
    [(middle + three[0]) >> 4, (middle + three[2]) >> 4]
}

/// Half of a gaussian from its middle, in 64ths that sum to 64 over both halves: FULL times 64 fits in 16 bits.
fn kernel(sigma: f32) -> Vec<u16> {
    let reach = (2.5 * sigma).ceil() as usize;
    let g: Vec<f32> = (0..=reach).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma).max(1e-6)).exp()).collect();
    let all = 2.0 * g.iter().sum::<f32>() - g[0];
    let mut k: Vec<u16> = g.iter().map(|v| (v / all * 64.0).round() as u16).collect();
    k[0] = 64 - 2 * k[1..].iter().sum::<u16>();
    while k.last() == Some(&0) {
        k.pop();
    }
    k
}

/// Blurs across and then down. The kernels are a few px wide, so plain sums over whole rows are the quickest;
/// what lies outside counts as zero. Rows with nothing in them, a good part of a card, are passed over.
fn convolve(v: &mut [u16], w: usize, k: &[u16]) {
    let reach = k.len() - 1;
    if reach == 0 {
        return;
    }
    let mut wide = vec![0; w + 2 * reach];
    let mut sum = vec![0; w];
    let mut used = Vec::with_capacity(v.len() / w);
    for line in v.chunks_exact_mut(w) {
        used.push(line.iter().fold(0, |all, &v| all | v) != 0);
        if used.last() == Some(&false) {
            continue;
        }
        wide[reach..reach + w].copy_from_slice(line);
        sum.iter_mut().zip(&wide[reach..]).for_each(|(o, c)| *o = c * k[0] + 32);
        for (i, &k) in k.iter().enumerate().skip(1) {
            let (left, right) = (&wide[reach - i..][..w], &wide[reach + i..][..w]);
            sum.iter_mut().zip(left).zip(right).for_each(|((o, a), b)| *o += (a + b) * k);
        }
        line.iter_mut().zip(&sum).for_each(|(o, s)| *o = s >> 6);
    }
    let src = v.to_vec();
    let h = used.len();
    for (y, line) in v.chunks_exact_mut(w).enumerate() {
        let (first, last) = (y.saturating_sub(reach), (y + reach).min(h - 1));
        if !used[first..=last].contains(&true) {
            continue;
        }
        sum.fill(32);
        for from in (first..=last).filter(|&from| used[from]) {
            let k = k[y.abs_diff(from)];
            sum.iter_mut().zip(&src[from * w..][..w]).for_each(|(o, c)| *o += c * k);
        }
        line.iter_mut().zip(&sum).for_each(|(o, s)| *o = s >> 6);
    }
}

/// The two small pixels that a pixel of the doubled picture lies between, the nearer one first.
fn near(i: usize, limit: usize) -> (usize, usize) {
    let near = (i / 2).min(limit - 1);
    let far = if i.is_multiple_of(2) { near.saturating_sub(1) } else { (near + 1).min(limit - 1) };
    (near, far)
}

/// The box of the device px that a job covers.
fn bounds(fonts: &mut Fonts, job: &Job) -> Option<[i32; 4]> {
    match job {
        Job::Text { w, em, glyphs, .. } => {
            let mut b: Option<[i32; 4]> = None;
            for p in glyphs {
                let g = fonts.glyph(*w, p.c, *em);
                let (left, top) = (p.x + g.left, p.y + g.top);
                b = join(b, [left, top, left + g.w as i32, top + g.h as i32]);
            }
            b
        }
        Job::Layer { pic, x, y } => Some([*x, *y, x + pic.width() as i32, y + pic.height() as i32]),
        // nothing of it glows
        Job::Caret { .. } => None,
        Job::Arc { path, stroke, scale, .. } => {
            let b = path.bounds();
            let out = stroke.width;
            let dev = |v: f32| (v * scale).floor() as i32;
            Some([dev(b.left() - out), dev(b.top() - out), dev(b.right() + out) + 1, dev(b.bottom() + out) + 1])
        }
    }
}

fn join(a: Option<[i32; 4]>, b: [i32; 4]) -> Option<[i32; 4]> {
    Some(a.map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]))
}

/// The alpha of the glow at half resolution, in 256ths.
fn glow(fonts: &mut Fonts, jobs: &[Job], strength: f32, s: f32, area: [i32; 4]) -> Plane {
    let mut texts = Plane::new(area);
    let mut arc: Option<(Vec<u16>, Rect, f32)> = None;
    for job in jobs {
        match job {
            Job::Text { w, em, glyphs, alpha, .. } => {
                let k = (alpha * 128.0).round() as u16;
                for p in glyphs {
                    let g = fonts.glyph(*w, p.c, *em);
                    for (row, line) in g.cover.chunks_exact(g.w.max(1)).enumerate() {
                        texts.add(p.x + g.left, p.y + g.top + row as i32, line.as_chunks::<1>().0, k);
                    }
                }
            }
            Job::Layer { pic, x, y } => {
                for (row, line) in pic.data().chunks_exact(pic.width() as usize * 4).enumerate() {
                    texts.add(*x, y + row as i32, line.as_chunks::<4>().0, 128);
                }
            }
            Job::Caret { .. } => {}
            Job::Arc { path, stroke, scale, within, alpha, .. } => {
                let Some(mut pic) = Pixmap::new(texts.w as u32, texts.h as u32) else { continue };
                let half = Transform::from_scale(scale / 2.0, scale / 2.0).post_translate(-texts.x as f32, -texts.y as f32);
                pic.stroke_path(path, &paint([0; 3], *alpha), stroke, half, None);
                let cover = pic.data().as_chunks::<4>().0.iter().map(|p| 4 * u16::from(p[3])).collect();
                arc = Some((cover, *within, *scale));
            }
        }
    }
    let (w, h) = (texts.w, texts.h);
    let mut wide = texts.halved();
    texts.blur(NEAR_SIGMA * s, 2.0);
    wide.blur(WIDE_SIGMA * s, 4.0);
    let wide = wide.doubled();
    let share = |most: f32| (most * strength * 256.0).round() as u16;
    // one glow over another: what both let through
    let over = |a: u16, b: u16| a + b - ((a * b) >> 8);
    let (near_k, wide_k) = (share(NEAR), share(WIDE));
    for (v, b) in texts.v.iter_mut().zip(&wide) {
        *v = over(((*v >> 2) * near_k + 127) >> 8, ((b >> 2) * wide_k + 127) >> 8);
    }
    if let Some((cover, within, scale)) = arc {
        // the first and past the last px of the plane whose middle is inside the box
        let span = |from: f32, size: f32, origin: i32, len: usize| {
            let at = |v: f32| ((v * scale / 2.0 - origin as f32 - 0.5).ceil().max(0.0) as usize).min(len);
            at(from)..at(from + size)
        };
        let (across, down) = (span(within.x, within.w, texts.x, w), span(within.y, within.h, texts.y, h));
        let mut small = Plane { x: 0, y: 0, w, h, v: cover }.halved();
        small.blur(ARC_SIGMA * s, 4.0);
        let arc_k = share(ARC);
        let big = small.doubled();
        for y in down {
            let row = y * w + across.start..y * w + across.end;
            for (v, b) in texts.v[row.clone()].iter_mut().zip(&big[row]) {
                *v = over(*v, ((b >> 2) * arc_k + 127) >> 8);
            }
        }
    }
    texts
}

/// Lays `rgb` over the pixmap with the plane's alpha. In whole numbers and eight px at a time: this is the part
/// of the glow that runs for every pixel of the card.
fn lay(pm: &mut Pixmap, plane: &Plane, rgb: Rgb) {
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let (left, top) = (2 * plane.x, 2 * plane.y);
    let (x0, y0) = (left.max(0), top.max(0));
    let (x1, y1) = ((left + 2 * plane.w as i32).min(pw), (top + 2 * plane.h as i32).min(ph));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let data = pm.data_mut();
    let colour: [u16; 32] = std::array::from_fn(|i| if i % 4 == 3 { 255 } else { u16::from(rgb[i % 4]) });
    let mut row = vec![0; plane.w + 2];
    let mut full = vec![0; 2 * plane.w];
    for y in y0..y1 {
        between_rows(&mut row, plane, (y - top) as usize);
        if row.iter().fold(0, |all, &v| all | v) == 0 {
            continue;
        }
        for (pair, three) in full.as_chunks_mut::<2>().0.iter_mut().zip(row.array_windows::<3>()) {
            *pair = between(three);
        }
        let line = &mut data[(y * pw + x0) as usize * 4..(y * pw + x1) as usize * 4];
        let alphas = &full[(x0 - left) as usize..][..(x1 - x0) as usize];
        let (eights, rest) = line.as_chunks_mut::<32>();
        let (alpha8, alpha_rest) = alphas.as_chunks::<8>();
        for (p, a) in eights.iter_mut().zip(alpha8) {
            if a.iter().fold(0, |all, &a| all | a) != 0 {
                let a: [u16; 32] = std::array::from_fn(|i| a[i / 4]);
                for i in 0..32 {
                    // never over 255 * 256, as the two shares make 256
                    p[i] = ((u16::from(p[i]) * (256 - a[i]) + colour[i] * a[i] + 128) >> 8) as u8;
                }
            }
        }
        for (p, &a) in rest.as_chunks_mut::<4>().0.iter_mut().zip(alpha_rest) {
            for i in 0..4 {
                p[i] = ((u16::from(p[i]) * (256 - a) + colour[i] * a + 128) >> 8) as u8;
            }
        }
    }
}

/// Puts the glow of the waiting texts under them and draws them.
pub fn flush(pm: &mut Pixmap, fonts: &mut Fonts, jobs: Vec<Job>, glowing: Glow, s: f32, spare: &mut Vec<Pixmap>) {
    let mut area = None;
    for job in &jobs {
        if let Some(b) = bounds(fonts, job) {
            area = join(area, b);
        }
    }
    if let Some([x0, y0, x1, y1]) = area {
        // three sigmas of the widest blur
        let reach = (3.0 * WIDE_SIGMA * s).ceil() as i32;
        let plane = glow(fonts, &jobs, glowing.strength, s, [x0 - reach, y0 - reach, x1 + reach, y1 + reach]);
        lay(pm, &plane, glowing.rgb);
    }
    for job in jobs {
        match job {
            Job::Text { w, em, glyphs, rgb, alpha } => {
                let table = coverage_table(rgb);
                for p in glyphs {
                    blit(pm, fonts.glyph(w, p.c, em), p.x, p.y, rgb, alpha, &table);
                }
            }
            Job::Layer { pic, x, y } => {
                pm.draw_pixmap(x, y, pic.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                spare.push(pic);
            }
            Job::Caret { bar, rgb, alpha, scale } => fill_rrect(pm, bar, bar.h / 2.0, rgb, alpha, scale),
            Job::Arc { path, stroke, rgb, alpha, scale, .. } => {
                pm.stroke_path(&path, &paint(rgb, alpha), &stroke, Transform::from_scale(scale, scale), None);
            }
        }
    }
}
