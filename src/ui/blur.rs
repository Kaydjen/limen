//! Gaussian blur of one channel as three box passes.

/// Blurs `buf` (w x h, row by row) in place; what lies outside the buffer counts as zero.
pub fn gaussian(buf: &mut [f32], w: usize, h: usize, sigma: f32) {
    if sigma < 0.3 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0.0f32; buf.len()];
    for r in box_radii(sigma) {
        pass(buf, &mut tmp, w, h, r, true);
        pass(&tmp, buf, w, h, r, false);
    }
}

/// A blurred copy of `src`; a wide blur is done on a smaller picture and scaled back up, which hides nothing at that softness.
pub fn soft(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let f = ((sigma / 2.0).floor() as usize).clamp(1, 4);
    if f == 1 {
        let mut out = src.to_vec();
        gaussian(&mut out, w, h, sigma);
        return out;
    }
    let (sw, sh) = (w.div_ceil(f), h.div_ceil(f));
    let mut small = shrink(src, (w, h), (sw, sh), f);
    gaussian(&mut small, sw, sh, sigma / f as f32);
    enlarge(&small, (sw, sh), (w, h), f)
}

fn shrink(src: &[f32], (w, h): (usize, usize), (sw, sh): (usize, usize), f: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; sw * sh];
    for (y, line) in src.chunks_exact(w).enumerate().take(h) {
        let dst = &mut out[(y / f) * sw..(y / f + 1) * sw];
        for (d, block) in dst.iter_mut().zip(line.chunks(f)) {
            *d += block.iter().sum::<f32>();
        }
    }
    let k = 1.0 / (f * f) as f32;
    out.iter_mut().for_each(|v| *v *= k);
    out
}

/// Bilinear: each small pixel stands for the middle of an `f` x `f` block.
fn enlarge(small: &[f32], (sw, sh): (usize, usize), (w, h): (usize, usize), f: usize) -> Vec<f32> {
    let spots = |n: usize, limit: usize| -> Vec<(usize, usize, f32)> {
        (0..n)
            .map(|i| {
                let p = ((i as f32 + 0.5) / f as f32 - 0.5).max(0.0);
                let i0 = (p as usize).min(limit - 1);
                (i0, (i0 + 1).min(limit - 1), p.fract())
            })
            .collect()
    };
    let (xs, ys) = (spots(w, sw), spots(h, sh));
    let mut out = vec![0.0f32; w * h];
    let mut row = vec![0.0f32; w];
    let mut cached = (usize::MAX, usize::MAX);
    let mut rows = (vec![0.0f32; w], vec![0.0f32; w]);
    for (y, &(y0, y1, ty)) in ys.iter().enumerate() {
        if cached != (y0, y1) {
            let stretch = |r: usize, into: &mut Vec<f32>| {
                let line = &small[r * sw..(r + 1) * sw];
                for (v, &(x0, x1, tx)) in into.iter_mut().zip(&xs) {
                    *v = line[x0] * (1.0 - tx) + line[x1] * tx;
                }
            };
            stretch(y0, &mut rows.0);
            stretch(y1, &mut rows.1);
            cached = (y0, y1);
        }
        for ((v, a), b) in row.iter_mut().zip(&rows.0).zip(&rows.1) {
            *v = a * (1.0 - ty) + b * ty;
        }
        out[y * w..(y + 1) * w].copy_from_slice(&row);
    }
    out
}

/// Radii of three boxes whose sum is close to a gaussian of `sigma`.
fn box_radii(sigma: f32) -> [usize; 3] {
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let mut lo = ideal.floor() as usize;
    if lo.is_multiple_of(2) {
        lo = lo.saturating_sub(1);
    }
    let lo = lo.max(1);
    let up = lo + 2;
    let (lof, n) = (lo as f32, 3.0);
    let m = ((12.0 * sigma * sigma - n * lof * lof - 4.0 * n * lof - 3.0 * n) / (-4.0 * lof - 4.0)).round().clamp(0.0, 3.0) as usize;
    [0, 1, 2].map(|i| (if i < m { lo } else { up } - 1) / 2)
}

fn pass(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, horizontal: bool) {
    if horizontal {
        for (from, to) in src.chunks_exact(w).zip(dst.chunks_exact_mut(w)) {
            running_sum(from, to, 1, r);
        }
    } else {
        vertical(src, dst, w, h, r);
    }
}

fn running_sum(src: &[f32], dst: &mut [f32], step: usize, r: usize) {
    let len = src.len() / step;
    let inv = 1.0 / (2 * r + 1) as f32;
    let mut sum: f32 = (0..r.min(len)).map(|j| src[j * step]).sum();
    for j in 0..len {
        if j + r < len {
            sum += src[(j + r) * step];
        }
        dst[j * step] = sum * inv;
        if j >= r {
            sum -= src[(j - r) * step];
        }
    }
}

/// The same sums down the columns, walked row by row so that memory is read in order.
fn vertical(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let inv = 1.0 / (2 * r + 1) as f32;
    let mut sum = vec![0.0f32; w];
    for y in 0..r.min(h) {
        sum.iter_mut().zip(&src[y * w..(y + 1) * w]).for_each(|(s, v)| *s += v);
    }
    for y in 0..h {
        if y + r < h {
            sum.iter_mut().zip(&src[(y + r) * w..(y + r + 1) * w]).for_each(|(s, v)| *s += v);
        }
        dst[y * w..(y + 1) * w].iter_mut().zip(&sum).for_each(|(d, s)| *d = s * inv);
        if y >= r {
            sum.iter_mut().zip(&src[(y - r) * w..(y - r + 1) * w]).for_each(|(s, v)| *s -= v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_total_and_spreads_an_impulse() {
        let (w, h) = (81, 81);
        let mut b = vec![0.0; w * h];
        b[40 * w + 40] = 1000.0;
        gaussian(&mut b, w, h, 6.0);
        let sum: f32 = b.iter().sum();
        assert!((sum - 1000.0).abs() < 1.0, "{sum}");
        let peak = 1000.0 / (2.0 * std::f32::consts::PI * 36.0);
        assert!((b[40 * w + 40] - peak).abs() < peak * 0.1, "{} vs {peak}", b[40 * w + 40]);
    }
}
