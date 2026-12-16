//! Drawing: plain data (`view`) in, pixels out. No window, no OS types.

mod blur;
mod expanded;
mod extras;
mod icons;
mod layout;
mod preview;
mod shapes;
mod text;

use tiny_skia::Pixmap;

use text::Fonts;

pub use ab_glyph::InvalidFont;
pub use extras::{SHADOW_MARGIN, shadow, tray_icon};
pub use layout::{hit_expanded, hit_preview, tooltip_text};

/// Room (logical px) around the Preview card for the halo, which fades out about 24 px from the digits.
pub const PREVIEW_MARGIN: f32 = 28.0;

pub struct Renderer {
    fonts: Fonts,
    /// The empty Expanded card, for one pixmap size and scale.
    card: Option<((u32, u32, u32), Pixmap)>,
    /// Scratch picture of one reel.
    layer: Option<Pixmap>,
}

impl Renderer {
    /// Takes the font files as they are: weight 600 and weight 400.
    pub fn new(semibold: Vec<u8>, regular: Vec<u8>) -> Result<Renderer, InvalidFont> {
        Ok(Renderer { fonts: Fonts::new(semibold, regular)?, card: None, layer: None })
    }

    /// Frees what drawing has kept: glyph masks and pictures. Everything is made again when needed.
    pub fn clear_cache(&mut self) {
        self.fonts.clear();
        self.card = None;
        self.layer = None;
    }

    /// A small label for a hover hint.
    pub fn tooltip(&mut self, text: &str, scale: f32) -> Pixmap {
        extras::tooltip(&mut self.fonts, text, scale)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tiny_skia::Pixmap;

    use super::*;
    use crate::consts::*;
    use crate::view::*;

    fn renderer() -> Option<Renderer> {
        let dir = std::env::var("WINDIR").ok()?;
        let font = |name: &str| fs::read(format!("{dir}/Fonts/{name}")).ok();
        Renderer::new(font("seguisb.ttf")?, font("segoeui.ttf")?).ok()
    }

    #[test]
    fn rejects_bad_font_data() {
        assert!(Renderer::new(vec![1, 2, 3], vec![4, 5, 6]).is_err());
    }

    #[test]
    fn preview_has_no_fully_clear_pixel_inside_the_card() {
        let Some(mut r) = renderer() else { return };
        let ink = Ink { rgb: INK_ON_DARK, halo: false };
        let p = Preview { big: "12:34".into(), big_ink: ink, sub: None };
        let m = PREVIEW_MARGIN;
        let mut pm = Pixmap::new(((PREVIEW_W + 2.0 * m) * 2.0) as u32, ((PREVIEW_H1 + 2.0 * m) * 2.0) as u32).unwrap();
        r.draw_preview(&p, 2.0, &mut pm);
        let alpha = |x: f32, y: f32| pm.pixel(((x + m) * 2.0) as u32, ((y + m) * 2.0) as u32).unwrap().alpha();
        assert!(alpha(5.0, 22.0) >= 1);
        assert!(alpha(135.0, 22.0) >= 1);
        assert_eq!(alpha(0.5, 0.5), 0, "the rounded corner is outside the card");
        assert_eq!(alpha(-m + 1.0, 22.0), 0);
    }

    #[test]
    fn expanded_fills_its_card_and_tooltip_has_text() {
        let Some(mut r) = renderer() else { return };
        let v = Expanded {
            main: Main::Ring { kind: RingKind::Running, digits: "12:34".into(), part: 0.5, next: None },
            other: Other::Plus,
            bell: Bell::On,
            tools: None,
            pinned: false,
            rings_at: Some("14:44".into()),
            hover: None,
            pressed: false,
            hover_mix: 0.0,
        };
        let mut pm = Pixmap::new((EXPANDED_W * 2.0) as u32, (EXPANDED_H * 2.0) as u32).unwrap();
        r.draw_expanded(&v, 2.0, &mut pm);
        assert_eq!(pm.pixel(216, 296).unwrap().alpha(), 255);
        assert!(pm.data().chunks(4).any(|p| p[0] > 200), "the digits are drawn");
        let tip = r.tooltip("Reset", 2.0);
        assert_eq!(tip.height(), 48);
        assert!(tip.data().chunks(4).any(|p| p[0] > 150));
        r.clear_cache();
        r.draw_expanded(&v, 2.0, &mut pm);
    }

    #[test]
    fn digits_share_one_width() {
        let Some(mut r) = renderer() else { return };
        let mut w = |t: &str| r.fonts.width(text::Weight::Semibold, t, 40.0);
        assert!((w("1111") - w("0000")).abs() < 0.01);
        assert!((w("1:11") - w("8:80")).abs() < 0.01);
    }
}
