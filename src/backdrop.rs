//! What is behind the digits and what ink they get from it.
//!
//! The screen is read around the small view; our own picture is taken out of what was read, and the
//! luminance of what is left decides between light and dark digits and whether they need a halo.

use std::sync::OnceLock;

use crate::consts::*;
use crate::look::Palette;
use crate::app::InkTone;
use crate::view::Ink;

/// Share of the background above this luminance decides "light"; white and black read equally well here.
const MID_LUM: f32 = 0.18;
/// The background is light when more than this share of it is light.
const LIGHT_SHARE: f32 = 0.5;
/// Where our picture is this opaque, nothing can be said about the colour behind it.
const MASK_LIMIT: u32 = 153;
/// Share of the sampled pixels that must be usable for a reading to count.
const MIN_USABLE: f32 = 0.10;
/// Number of lines of digits the small view has.
const LINES: usize = 2;

fn srgb_table() -> &'static [f32; 256] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0.0; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let c = i as f32 / 255.0;
            *v = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        }
        t
    })
}

/// Relative luminance (0..=1) of a colour `0x00RRGGBB`.
pub fn luminance(rgb: u32) -> f32 {
    lum_rgb([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8])
}

pub fn lum_rgb(rgb: Rgb) -> f32 {
    let t = srgb_table();
    0.2126 * t[rgb[0] as usize] + 0.7152 * t[rgb[1] as usize] + 0.0722 * t[rgb[2] as usize]
}

fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Luminance of what is behind us, per sampled pixel, or `None` when too little of it can be seen.
///
/// `screen` is what the screen shows (`0x00RRGGBB`), `ours` our picture as it is on the screen
/// (premultiplied RGBA), `mask` the alpha of the same picture drawn with the halo. Every `step`-th
/// pixel is looked at; pixels under the picture or its halo are skipped.
pub fn recover(screen: &[u32], ours: &[u8], mask: &[u8], step: usize) -> Option<Vec<f32>> {
    let n = screen.len().min(ours.len() / 4).min(mask.len());
    let step = step.max(1);
    let mut out = Vec::with_capacity(n / step + 1);
    let mut sampled = 0usize;
    for i in (0..n).step_by(step) {
        sampled += 1;
        if mask[i] as u32 >= MASK_LIMIT {
            continue;
        }
        out.push(luminance(behind(screen[i], &ours[i * 4..i * 4 + 4])));
    }
    (sampled > 0 && out.len() as f32 >= sampled as f32 * MIN_USABLE).then_some(out)
}

fn behind(screen: u32, ours: &[u8]) -> u32 {
    let rest = 255 - ours[3] as i32;
    if rest <= 0 {
        return screen;
    }
    let mut rgb = 0u32;
    for (k, shift) in [16u32, 8, 0].into_iter().enumerate() {
        let on_screen = ((screen >> shift) & 0xff) as i32;
        let v = ((on_screen - ours[k] as i32) * 255 + rest / 2) / rest;
        rgb |= (v.clamp(0, 255) as u32) << shift;
    }
    rgb
}

/// The ink choice with its memory: light or dark, and the halo of each line, both with hysteresis.
#[derive(Clone, Debug)]
pub struct Chooser {
    light: bool,
    halo: [bool; LINES],
    lums: Vec<f32>,
    /// The colours that decide about the halo, and those on the screen, which may still be on their way there.
    palette: Palette,
    shown: Palette,
}

impl Default for Chooser {
    fn default() -> Self {
        Self::new()
    }
}

impl Chooser {
    /// Before the first reading: white digits with the halo.
    pub fn new() -> Self {
        Chooser { light: false, halo: [true; LINES], lums: Vec::new(), palette: Palette::default(), shown: Palette::default() }
    }

    /// The colours the inks are taken from.
    pub fn set_palette(&mut self, palette: Palette, shown: Palette) {
        (self.palette, self.shown) = (palette, shown);
    }

    pub fn is_light(&self) -> bool {
        self.light
    }

    /// Takes a new reading. An empty one changes nothing.
    pub fn update(&mut self, lums: &[f32]) {
        if lums.is_empty() {
            return;
        }
        let share = lums.iter().filter(|&&l| l > MID_LUM).count() as f32 / lums.len() as f32;
        let keep = if self.light { -MIXED_KEEP } else { MIXED_KEEP };
        self.light = share > LIGHT_SHARE + keep;
        self.lums.clear();
        self.lums.extend_from_slice(lums);
    }

    pub fn ink(&mut self, line: usize, tone: InkTone) -> Ink {
        let line = line.min(LINES - 1);
        let rgb = tone_rgb(&self.palette, self.light, tone);
        let on_dark = tone_rgb(&self.shown, false, tone);
        if self.lums.is_empty() {
            return Ink { rgb: on_dark, halo: self.halo[line], on_light: false };
        }
        let l = lum_rgb(rgb);
        let bad = self.lums.iter().filter(|&&v| contrast(v, l) < MIN_CONTRAST).count() as f32
            / self.lums.len() as f32;
        let keep = if self.halo[line] { -MIXED_KEEP } else { MIXED_KEEP };
        let halo = bad > MIXED_SHARE + keep;
        self.halo[line] = halo;
        if halo {
            Ink { rgb: on_dark, halo, on_light: false }
        } else {
            Ink { rgb: tone_rgb(&self.shown, self.light, tone), halo, on_light: self.light }
        }
    }
}

fn tone_rgb(palette: &Palette, light: bool, tone: InkTone) -> Rgb {
    let of = if light { palette.on_light } else { palette.on_dark };
    match tone {
        InkTone::Normal => of.ink,
        InkTone::Paused => of.dim,
        InkTone::Finished => palette.done_small,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small deterministic generator.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 40) as f32) / (1u64 << 24) as f32
        }
    }

    fn ink(rgb: Rgb, halo: bool, on_light: bool) -> Ink {
        Ink { rgb, halo, on_light }
    }

    fn colours() -> Palette {
        Palette::default()
    }

    fn pack(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) << 16 | (g as u32) << 8 | b as u32
    }

    #[test]
    fn luminance_ends_and_middle() {
        assert!(luminance(0) < 1e-6);
        assert!((luminance(0xffffff) - 1.0).abs() < 1e-4);
        assert!((luminance(0x808080) - 0.2159).abs() < 1e-3);
        assert!(luminance(0x00ff00) > luminance(0xff0000));
    }

    #[test]
    fn first_choice_is_white_with_halo() {
        let mut c = Chooser::new();
        assert_eq!(c.ink(0, InkTone::Normal), ink(colours().on_dark.ink, true, false));
        assert_eq!(c.ink(1, InkTone::Paused), ink(colours().on_dark.dim, true, false));
    }

    #[test]
    fn flat_backgrounds() {
        let mut c = Chooser::new();
        c.update(&[0.006]);
        assert_eq!(c.ink(0, InkTone::Normal), ink(colours().on_dark.ink, false, false));
        c.update(&[0.85]);
        assert_eq!(c.ink(0, InkTone::Normal), ink(colours().on_light.ink, false, true));
        assert_eq!(c.ink(0, InkTone::Paused), ink(colours().on_light.dim, false, true));
        assert_eq!(c.ink(0, InkTone::Finished), ink(colours().done_small, false, true));
    }

    #[test]
    fn mixed_background_gets_the_halo_and_light_digits() {
        let mut c = Chooser::new();
        let lums: Vec<f32> = (0..100).map(|i| if i < 45 { 0.9 } else { 0.01 }).collect();
        c.update(&lums);
        let ink = c.ink(0, InkTone::Normal);
        assert!(ink.halo);
        assert_eq!(ink.rgb, colours().on_dark.ink);
    }

    #[test]
    fn light_choice_keeps_within_the_band() {
        let mut c = Chooser::new();
        let share = |p: usize| -> Vec<f32> { (0..100).map(|i| if i < p { 0.9 } else { 0.01 }).collect() };
        c.update(&share(52));
        assert!(!c.is_light());
        c.update(&share(55));
        assert!(c.is_light());
        c.update(&share(48));
        assert!(c.is_light());
        c.update(&share(44));
        assert!(!c.is_light());
        c.update(&share(52));
        assert!(!c.is_light());
    }

    #[test]
    fn halo_is_kept_near_its_limit() {
        let mut c = Chooser::new();
        // White digits: a pixel is bad when its luminance is close to white; 17 % bad stays below the limit
        // of a new halo (19 %), but is kept once the halo is on (above 11 %).
        let lums = |bad: usize| -> Vec<f32> { (0..100).map(|i| if i < bad { 0.8 } else { 0.01 }).collect() };
        c.update(&lums(2));
        assert!(!c.ink(0, InkTone::Normal).halo);
        c.update(&lums(17));
        assert!(!c.ink(0, InkTone::Normal).halo);
        c.update(&lums(25));
        assert!(c.ink(0, InkTone::Normal).halo);
        c.update(&lums(17));
        assert!(c.ink(0, InkTone::Normal).halo);
        c.update(&lums(8));
        assert!(!c.ink(0, InkTone::Normal).halo);
    }

    #[test]
    fn lines_keep_their_own_halo() {
        let mut c = Chooser::new();
        c.update(&[0.01; 100]);
        assert!(!c.ink(0, InkTone::Normal).halo);
        assert!(!c.ink(1, InkTone::Normal).halo);
        c.update(&(0..100).map(|i| if i < 15 { 0.8 } else { 0.01 }).collect::<Vec<_>>());
        // White ink: 15 % bad, a new halo needs 19 %.
        assert!(!c.ink(0, InkTone::Normal).halo);
        c.update(&(0..100).map(|i| if i < 25 { 0.8 } else { 0.01 }).collect::<Vec<_>>());
        assert!(c.ink(0, InkTone::Normal).halo);
        c.update(&(0..100).map(|i| if i < 15 { 0.8 } else { 0.01 }).collect::<Vec<_>>());
        assert!(c.ink(0, InkTone::Normal).halo);
        assert!(!c.ink(1, InkTone::Normal).halo);
    }

    #[test]
    fn empty_reading_changes_nothing() {
        let mut c = Chooser::new();
        c.update(&[0.85]);
        c.update(&[]);
        assert!(c.is_light());
    }

    /// A photo-like background: smooth gradient plus noise.
    fn photo(w: usize, h: usize) -> Vec<u32> {
        let mut rng = Rng(7);
        let mut v = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let base = 40.0 + 170.0 * (y as f32 / h as f32) * (0.5 + 0.5 * (x as f32 / 23.0).sin());
                let n = |r: &mut Rng| ((base + (r.next() - 0.5) * 60.0).clamp(0.0, 255.0)) as u8;
                v.push(pack(n(&mut rng), n(&mut rng), n(&mut rng) / 2));
            }
        }
        v
    }

    /// A picture of white strokes with a soft dark halo around them; returns (ours, mask) for the halo drawn / not.
    fn picture(w: usize, h: usize, with_halo: bool) -> (Vec<u8>, Vec<u8>) {
        let mut ours = vec![0u8; w * h * 4];
        let mut mask = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let stroke = (x / 6) % 3 == 0 && y > h / 4 && y < 3 * h / 4 && x > w / 4 && x < 3 * w / 4;
                let near = x > w / 4 - 8 && x < 3 * w / 4 + 8 && y > h / 4 - 8 && y < 3 * h / 4 + 8;
                let i = y * w + x;
                let halo = if near { 170u8 } else { 0 };
                mask[i] = if stroke { 255 } else { halo };
                let (r, a) = if stroke { (255u8, 255u8) } else if with_halo { (0, halo) } else { (0, 0) };
                ours[i * 4..i * 4 + 4].copy_from_slice(&[r, r, r, a]);
            }
        }
        (ours, mask)
    }

    fn over(bg: &[u32], ours: &[u8]) -> Vec<u32> {
        bg.iter()
            .zip(ours.chunks(4))
            .map(|(&b, o)| {
                let k = 255 - o[3] as u32;
                let ch = |shift: u32, c: u8| ((((b >> shift) & 0xff) * k + 127) / 255 + c as u32).min(255);
                ch(16, o[0]) << 16 | ch(8, o[1]) << 8 | ch(0, o[2])
            })
            .collect()
    }

    fn choice(lums: &[f32]) -> (bool, Ink) {
        let mut c = Chooser::new();
        c.update(lums);
        (c.is_light(), c.ink(0, InkTone::Normal))
    }

    #[test]
    fn round_trip_gives_the_same_choice() {
        let (w, h) = (120, 60);
        let bg = photo(w, h);
        for with_halo in [false, true] {
            let (ours, mask) = picture(w, h, with_halo);
            let screen = over(&bg, &ours);
            let got = recover(&screen, &ours, &mask, 3).expect("enough pixels");
            let direct: Vec<f32> =
                (0..w * h).step_by(3).filter(|&i| mask[i] < 153).map(|i| luminance(bg[i])).collect();
            assert_eq!(choice(&got), choice(&direct), "halo drawn: {with_halo}");
            let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
            assert!((mean(&got) - mean(&direct)).abs() < 0.03);
        }
    }

    #[test]
    fn recover_gives_up_when_covered() {
        let screen = vec![0x202020u32; 100];
        let ours = vec![255u8; 400];
        let mask = vec![255u8; 100];
        assert!(recover(&screen, &ours, &mask, 1).is_none());
        let mut mask = mask;
        for m in mask.iter_mut().take(8) {
            *m = 0;
        }
        assert!(recover(&screen, &ours, &mask, 1).is_none());
        for m in mask.iter_mut().take(12) {
            *m = 0;
        }
        assert_eq!(recover(&screen, &ours, &mask, 1).map(|v| v.len()), Some(12));
    }

    /// A background with a bad share near the limit must not make the halo flicker as it goes on and off.
    #[test]
    fn halo_does_not_flicker_on_a_borderline_background() {
        let (w, h) = (200, 40);
        let mut rng = Rng(3);
        // 15 % of the pixels are close to white, the rest dark; placed at random.
        let bg: Vec<u32> = (0..w * h).map(|_| if rng.next() < 0.15 { pack(215, 215, 215) } else { pack(20, 20, 20) }).collect();
        let mut chooser = Chooser::new();
        let mut halos = Vec::new();
        let mut on = true;
        for _ in 0..12 {
            let (ours, mask) = picture(w, h, on);
            let screen = over(&bg, &ours);
            let lums = recover(&screen, &ours, &mask, 2).expect("enough pixels");
            chooser.update(&lums);
            halos.push(chooser.ink(0, InkTone::Normal).halo);
            on = chooser.ink(0, InkTone::Normal).halo;
        }
        assert!(halos.windows(2).all(|p| p[0] == p[1]), "{halos:?}");
    }
}
