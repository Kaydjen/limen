//! Scaling of a finished panel picture for the grow and shrink motion.
//!
//! The picture is premultiplied RGBA and the result has the same size: it is the picture scaled
//! around its centre, with nothing outside it. Bilinear, in fixed point: the red/blue and the
//! green/alpha channels are processed together in one 32-bit word each.

/// Marks a source index outside the picture: it reads as transparent.
const OUTSIDE: u32 = u32::MAX;
const LANES: u32 = 0x00ff_00ff;
/// Below this distance from 1 the picture is copied as it is.
const EXACT: f32 = 1e-4;

#[derive(Clone, Copy)]
struct Tap {
    first: u32,
    second: u32,
    /// Share of `second`, 0..=256.
    weight: u32,
}

fn index(i: i32, n: usize) -> u32 {
    if i >= 0 && (i as usize) < n { i as u32 } else { OUTSIDE }
}

/// For each destination pixel of a line of `n`, the two source pixels it blends.
fn taps(n: usize, factor: f32) -> Vec<Tap> {
    let centre = n as f32 / 2.0;
    (0..n)
        .map(|d| {
            let s = (d as f32 + 0.5 - centre) / factor + centre - 0.5;
            let i = s.floor();
            let weight = ((s - i) * 256.0) as u32;
            Tap { first: index(i as i32, n), second: index(i as i32 + 1, n), weight: weight.min(256) }
        })
        .collect()
}

/// `a` to `b` by `w`/256, in both channel pairs at once.
fn blend(a: u32, b: u32, w: u32) -> u32 {
    let v = 256 - w;
    let rb = ((a & LANES) * v + (b & LANES) * w) >> 8 & LANES;
    let ag = (((a >> 8) & LANES) * v + ((b >> 8) & LANES) * w) >> 8 & LANES;
    rb | (ag << 8)
}

fn word(row: &[[u8; 4]], i: u32) -> u32 {
    if i == OUTSIDE { 0 } else { u32::from_ne_bytes(row[i as usize]) }
}

/// Writes `src` (`w` x `h`, premultiplied RGBA) scaled by `factor` around its centre into `dst`.
pub fn scale_into(src: &[u8], w: usize, h: usize, factor: f32, dst: &mut Vec<u8>) {
    dst.clear();
    if (factor - 1.0).abs() < EXACT || factor <= 0.0 {
        dst.extend_from_slice(src);
        return;
    }
    dst.resize(w * h * 4, 0);
    let (cols, rows) = (taps(w, factor), taps(h, factor));
    let blank = vec![[0u8; 4]; w];
    let line = |i: u32| -> &[[u8; 4]] {
        if i == OUTSIDE { &blank } else { src[i as usize * w * 4..][..w * 4].as_chunks::<4>().0 }
    };
    for (y, out) in dst.chunks_exact_mut(w * 4).enumerate() {
        let ty = rows[y];
        let (r0, r1) = (line(ty.first), line(ty.second));
        for (o, tx) in out.as_chunks_mut::<4>().0.iter_mut().zip(&cols) {
            let top = blend(word(r0, tx.first), word(r0, tx.second), tx.weight);
            let bottom = blend(word(r1, tx.first), word(r1, tx.second), tx.weight);
            *o = blend(top, bottom, ty.weight).to_ne_bytes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: usize, h: usize) -> Vec<u8> {
        (0..w * h * 4).map(|i| (i * 7 % 251) as u8).collect()
    }

    #[test]
    fn scale_one_is_the_exact_picture() {
        let src = picture(13, 9);
        let mut out = Vec::new();
        scale_into(&src, 13, 9, 1.0, &mut out);
        assert_eq!(out, src);
    }

    #[test]
    fn a_flat_picture_stays_flat_inside_and_clear_outside() {
        let (w, h) = (40, 30);
        let src = [200u8, 100, 50, 255].repeat(w * h);
        let mut out = Vec::new();
        scale_into(&src, w, h, 0.5, &mut out);
        let px = |x: usize, y: usize| &out[(y * w + x) * 4..][..4];
        assert_eq!(px(20, 15), [200, 100, 50, 255]);
        assert_eq!(px(0, 0), [0, 0, 0, 0]);
        assert_eq!(px(w - 1, h - 1), [0, 0, 0, 0]);
    }

    #[test]
    fn the_scaled_picture_is_centred() {
        let (w, h) = (64, 48);
        let src = [255u8; 4].repeat(w * h);
        let mut out = Vec::new();
        scale_into(&src, w, h, 0.86, &mut out);
        let alpha = |x: usize, y: usize| out[(y * w + x) * 4 + 3];
        let covered_left = (0..w).find(|&x| alpha(x, h / 2) == 255).unwrap();
        let covered_right = (0..w).rev().find(|&x| alpha(x, h / 2) == 255).unwrap();
        assert_eq!(covered_left + covered_right + 1, w);
    }

    #[test]
    fn growing_keeps_flat_colour_and_never_exceeds_the_source() {
        let (w, h) = (20, 20);
        let src = [10u8, 20, 30, 255].repeat(w * h);
        let mut out = Vec::new();
        scale_into(&src, w, h, 1.2, &mut out);
        assert!(out.chunks(4).all(|p| p == [10, 20, 30, 255]));
    }

    #[test]
    fn blend_ends_are_exact() {
        assert_eq!(blend(0x11223344, 0xaabbccdd, 0), 0x11223344);
        assert_eq!(blend(0x11223344, 0xaabbccdd, 256), 0xaabbccdd);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn the_panel_picture_scales_in_under_three_milliseconds() {
        let (w, h) = (486, 666);
        let src = picture(w, h);
        let mut out = Vec::new();
        scale_into(&src, w, h, 0.9, &mut out);
        let t = std::time::Instant::now();
        for _ in 0..10 {
            scale_into(&src, w, h, 0.9, &mut out);
        }
        let each = t.elapsed() / 10;
        assert!(each.as_micros() < 3000, "{each:?}");
    }
}
