//! Drawing: plain data (`view`) in, pixels out. No window, no OS types.

mod blur;
mod expanded;
mod extras;
mod halo;
mod icons;
mod label;
pub(crate) mod layout;
mod menu;
mod preview;
mod rounds;
mod settings;
pub(crate) mod shapes;
mod text;
mod tips;

use tiny_skia::Pixmap;

use text::Fonts;

use crate::look::Palette;

pub use ab_glyph::InvalidFont;
pub use extras::{SHADOW_MARGIN, menu_shadow, shadow, tray_icon};
pub use label::TIP_MARGIN;
pub use layout::{button, group_at, hit_expanded, hit_preview, row_hits};
pub use settings::{along, hit_settings};
pub use tips::{place as place_tip, text as tip_text};

/// Room (logical px) around the Preview card for the halo, which fades out about 24 px from the digits.
pub const PREVIEW_MARGIN: f32 = 28.0;

pub struct Renderer {
    fonts: Fonts,
    /// The colours of everything that is drawn.
    palette: Palette,
    /// Texts that wait for the glow under them; `None` = it is off and they are drawn at once.
    waiting: Option<Vec<halo::Job>>,
    /// The empty Expanded card, for one pixmap size and scale.
    card: Option<((u32, u32, u32), Pixmap)>,
    /// Scratch pictures of the reels; more than one only while they wait for the glow.
    layers: Vec<Pixmap>,
    /// The blurred shadow of the window of a preset, for one pixmap size and scale.
    pop_shadow: Option<((u32, u32, u32), Pixmap)>,
    /// The blurred shadow of one round button, for one scale.
    round_shadow: Option<(u32, Pixmap)>,
}

impl Renderer {
    /// Takes the font files as they are: weight 600 and weight 400.
    pub fn new(semibold: Vec<u8>, regular: Vec<u8>) -> Result<Renderer, InvalidFont> {
        Ok(Renderer {
            fonts: Fonts::new(semibold, regular)?,
            palette: Palette::default(),
            waiting: None,
            card: None,
            layers: Vec::new(),
            pop_shadow: None,
            round_shadow: None,
        })
    }

    /// The colours that everything is drawn in from now on. The kept pictures that have them are made again.
    pub fn set_palette(&mut self, palette: Palette) {
        if palette != self.palette {
            if (palette.ground, palette.opacity()) != (self.palette.ground, self.palette.opacity()) {
                self.card = None;
            }
            self.palette = palette;
            self.pop_shadow = None;
        }
    }

    /// Frees what drawing has kept: glyph masks and pictures. Everything is made again when needed.
    pub fn clear_cache(&mut self) {
        self.fonts.clear();
        self.card = None;
        self.layers = Vec::new();
        self.pop_shadow = None;
        self.round_shadow = None;
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tiny_skia::Pixmap;

    use super::*;
    use crate::arc::Arc;
    use crate::consts::*;
    use crate::geometry::Rect as Area;
    use crate::look::{Choice, Group, Line};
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
        let ink = Ink { rgb: [255; 3], halo: false, on_light: false };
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

    fn expanded(main: Main) -> Expanded {
        let sound = Sound { percent: 60, muted: false, nonstop: false, testing: false, grown: 0.0, open: false };
        Expanded { main, sound, mirrored: false, dots: [Dot::Busy, Dot::Idle], shown: 0, pinned: false, hover: None, pressed: false, hover_mix: 0.0, hot: None, shade: [0.0; 7], lit: None, lit_mix: 0.0, ghost: None }
    }

    fn ring() -> Expanded {
        expanded(Main::Ring {
            kind: RingKind::Running,
            digits: "12:34".into(),
            part: 0.5,
            total: "25 m".into(),
            rings_at: "14:44".into(),
            next: None,
            turned: None,
        })
    }

    fn pick(rings_at: Option<&str>, pop: Option<Pop>) -> Expanded {
        let presets = Faces::Unit(Col::Minutes, [5, 15, 25]);
        expanded(Main::Pick { reels: [0.0, 25.0, 0.0], edit: None, rings_at: rings_at.map(str::to_string), presets, pop })
    }

    fn card(r: &mut Renderer, v: &Expanded, s: f32) -> Pixmap {
        let mut pm = Pixmap::new((EXPANDED_W * s).round() as u32, (EXPANDED_H * s).round() as u32).unwrap();
        r.draw_expanded(v, s, &mut pm);
        pm
    }

    #[test]
    fn every_kind_of_card_is_drawn_and_drawn_again() {
        let Some(mut r) = renderer() else { return };
        let window = |shown| pick(Some("14:44"), Some(Pop { preset: 0, is_default: false, shown }));
        for v in [ring(), pick(None, None), pick(Some("12:05 AM"), None), window(0.5), window(1.0)] {
            for s in [1.0, 2.25] {
                let a = card(&mut r, &v, s);
                assert_eq!(a.pixel((108.0 * s) as u32, (4.0 * s) as u32).unwrap().alpha(), 255);
                assert_eq!(a.pixel(0, 0).unwrap().alpha(), 0, "the round corner stays clear");
                assert!(a.data().chunks(4).any(|p| p[0] > 100), "something is written");
                r.clear_cache();
                assert!(a.data() == card(&mut r, &v, s).data(), "kept parts change nothing");
            }
        }
    }

    #[test]
    fn the_card_of_the_settings_and_the_menu_are_drawn_and_nothing_of_them_is_kept() {
        let Some(mut r) = renderer() else { return };
        let rect = Area { x: 0.0, y: 0.0, w: SET_W, h: SET_H };
        for tab in [Tab::Themes, Tab::Group(Group::Arc)] {
            let lines = [Line::Hue, Line::Strength, Line::Glass].map(|line| SetLine { line, at: 0.5, rest: false }).to_vec();
            let v = Settings {
                rect,
                right: true,
                tab,
                name: tab,
                same: Some(true),
                faint: [true; 7],
                ground: Face::Wheel,
                themes: vec![[[0, 0, 0], [255, 0, 0], [255, 255, 255]]; 6],
                ring: 5,
                swatches: vec![(Choice::Windows, Face::Colour([0, 120, 215])), (Choice::Own, Face::Wheel)],
                chosen: Some(Choice::Own),
                lines,
                hue: 0,
                games: true,
                autostart: false,
                shortcut: Shortcut::Is(Some("Ins".into())),
                hover: Some(SetHit::Theme(0)),
                held: None,
            };
            for s in [1.0f32, 2.25] {
                let mut pm = Pixmap::new((SET_W * s).round() as u32, (SET_H * s).round() as u32).unwrap();
                r.draw_settings(&v, s, &mut pm);
                assert_eq!(pm.pixel(0, 0).unwrap().alpha(), 0, "the round corner stays clear");
                assert_eq!(pm.pixel((4.0 * s) as u32, (150.0 * s) as u32).unwrap().alpha(), 255);
                let first = pm.data().to_vec();
                r.clear_cache();
                assert!(r.card.is_none() && r.layers.is_empty() && r.pop_shadow.is_none() && r.round_shadow.is_none());
                r.draw_settings(&v, s, &mut pm);
                assert!(first == pm.data(), "kept parts change nothing");
            }
        }
        let rows = [MenuItem::Show, MenuItem::Pin, MenuItem::Settings, MenuItem::Quit];
        let at = |i: usize| Area { x: 8.0, y: 8.0 + 32.0 * i as f32, w: 132.0, h: 32.0 };
        let v = Menu { rect: Area { x: 0.0, y: 0.0, w: MENU_W, h: 144.0 }, rows: rows.into_iter().enumerate().map(|(i, item)| (item, at(i))).collect(), pinned: true, hover: Some(MenuItem::Quit) };
        let mut pm = Pixmap::new(MENU_W as u32, 144).unwrap();
        r.draw_menu(&v, 1.0, &mut pm);
        assert_eq!((pm.pixel(0, 0).unwrap().alpha(), pm.pixel(74, 2).unwrap().alpha()), (0, 255));
    }

    #[test]
    fn a_dimmed_group_loses_its_light_and_the_drawn_pointer_lies_on_top() {
        let Some(mut r) = renderer() else { return };
        let brightest = |pm: &Pixmap, y: std::ops::Range<u32>| y.flat_map(|y| (0..216).map(move |x| (x, y))).map(|(x, y)| pm.pixel(x, y).unwrap().red()).max().unwrap();
        for plain in [ring(), pick(Some("14:44"), None)] {
            let mut dim = plain.clone();
            dim.shade = [1.0; 7];
            let (a, b) = (card(&mut r, &plain, 1.0), card(&mut r, &dim, 1.0));
            assert!(brightest(&b, 60..200) < brightest(&a, 60..200) / 4);
            let mut pointed = plain.clone();
            pointed.ghost = Some((100.0, 100.0));
            assert_eq!(card(&mut r, &pointed, 1.0).pixel(108, 110).unwrap().red(), 255);
        }
    }

    #[test]
    fn the_window_of_a_preset_comes_over_the_reels() {
        let Some(mut r) = renderer() else { return };
        let v = |shown| pick(None, Some(Pop { preset: 1, is_default: true, shown }));
        let at = |pm: &Pixmap| pm.pixel(20, 100).unwrap().red();
        assert_eq!(at(&card(&mut r, &v(0.0), 1.0)), 0);
        assert_eq!(at(&card(&mut r, &v(1.0), 1.0)), 0x12);
        assert!((1..0x12).contains(&at(&card(&mut r, &v(0.5), 1.0))));
    }

    fn rounds(at: (f32, f32), out: f32, alpha: f32) -> Rounds {
        let arc = Arc::layout(Area { x: at.0, y: at.1, w: EXPANDED_W, h: EXPANDED_H });
        let sound = Sound { percent: 60, muted: false, nonstop: false, testing: false, grown: 1.0, open: true };
        Rounds { arc, sound, alpha: [alpha; 3], out: [out; 3], hover: None }
    }

    #[test]
    fn clicks_go_through_between_the_round_buttons() {
        let Some(mut r) = renderer() else { return };
        // around the corner, a column, a row
        for place in [(400.0, 400.0), (400.0, 8.0), (8.0, 400.0)] {
            for s in [1.0f32, 1.25, 1.5, 2.0, 2.25] {
                let v = rounds(place, 1.0, 1.0);
                let (pm, (x, y)) = r.rounds(&v, s);
                let alpha = |(px, py): (f32, f32)| pm.pixel(((px - x) * s) as u32, ((py - y) * s) as u32).unwrap().alpha();
                for i in 0..2 {
                    let (a, b) = (v.arc.at[i], v.arc.at[i + 1]);
                    assert_eq!(alpha(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)), 0, "{place:?} {s} {i}");
                }
                assert_eq!(alpha((v.arc.at[0].0, v.arc.at[0].1 + ROUND_SIZE / 2.0 + 2.0)), 0, "the shadow is not in this picture");
                for &c in &v.arc.at {
                    assert_eq!(alpha((c.0 + 12.0, c.1)), 255, "inside a button");
                }
            }
        }
    }

    #[test]
    fn the_round_buttons_keep_one_picture_while_they_move() {
        let Some(mut r) = renderer() else { return };
        for place in [(400.0, 400.0), (400.0, 8.0), (8.0, 400.0), (8.0, 8.0)] {
            let (full, at) = r.rounds(&rounds(place, 1.0, 1.0), 2.25);
            let shadow = r.round_shadows(&rounds(place, 1.0, 1.0), 2.25);
            assert_eq!((shadow.width(), shadow.height()), (full.width(), full.height()));
            for (out, alpha) in [(0.0, 1.0), (0.4, 0.5), (1.0, 0.0)] {
                let (pm, there) = r.rounds(&rounds(place, out, alpha), 2.25);
                assert_eq!((pm.width(), pm.height(), there), (full.width(), full.height(), at));
                if alpha == 0.0 {
                    assert!(pm.data().iter().all(|&b| b == 0));
                }
            }
            // nothing is cut off at the sides of the picture
            let w = shadow.width() as usize;
            let edge = |i: usize| i < w || i >= w * (shadow.height() as usize - 1) || i.is_multiple_of(w) || i % w == w - 1;
            assert!(shadow.data().chunks(4).enumerate().all(|(i, p)| !edge(i) || p[3] <= 2));
        }
    }

    #[test]
    fn a_hint_has_one_or_two_lines() {
        let Some(mut r) = renderer() else { return };
        let (w, h) = r.tip_size("Pin", None);
        assert_eq!(h, 22.0);
        assert!((30.0..40.0).contains(&w), "{w}");
        let (w2, h2) = r.tip_size("Set 15 minutes", Some("Right-click to change"));
        assert_eq!(h2, 35.0);
        assert!(w2 > w);
        let pm = r.tip("Pin", None, 2.0);
        assert_eq!(pm.height(), ((h + 2.0 * TIP_MARGIN) * 2.0) as u32);
        assert!(pm.data().chunks(4).any(|p| p[0] > 150), "it has text");
        assert_eq!(pm.pixel(0, 0).unwrap().alpha(), 0);
    }

    #[test]
    fn the_longest_shortcut_label_never_touches_its_row_name() {
        let Some(mut r) = renderer() else { return };
        let rect = Area { x: 0.0, y: 0.0, w: SET_W, h: SET_H };
        let longest = "Ctrl+Alt+Shift+Win+Pause";
        let base = Settings {
            rect,
            right: true,
            tab: Tab::Themes,
            name: Tab::Themes,
            same: None,
            faint: [false; 7],
            ground: Face::Colour([0, 0, 0]),
            themes: vec![[[0, 0, 0], [255, 0, 0], [255, 255, 255]]; 5],
            ring: 0,
            swatches: Vec::new(),
            chosen: None,
            lines: vec![SetLine { line: Line::Glass, at: 0.0, rest: false }],
            hue: 0,
            games: true,
            autostart: false,
            shortcut: Shortcut::Is(Some(longest.into())),
            hover: None,
            held: None,
        };
        let empty = Settings { shortcut: Shortcut::Is(Some(String::new())), ..base.clone() };
        for s in [1.0f32, 2.25] {
            let mut both = Pixmap::new((SET_W * s).round() as u32, (SET_H * s).round() as u32).unwrap();
            let mut only_label = Pixmap::new(both.width(), both.height()).unwrap();
            r.draw_settings(&base, s, &mut both);
            r.draw_settings(&empty, s, &mut only_label);
            let y0 = (243.0 * s).floor() as u32;
            let y1 = (267.0 * s).ceil() as u32;
            let label_right = (0..only_label.width())
                .filter(|&x| (y0..y1).any(|y| only_label.pixel(x, y).unwrap().red() > 0))
                .max()
                .expect("label pixels");
            let value_left = (0..both.width())
                .filter(|&x| (y0..y1).any(|y| both.pixel(x, y).unwrap() != only_label.pixel(x, y).unwrap()))
                .min()
                .expect("value pixels");
            assert!(value_left > label_right + (8.0 * s) as u32, "scale {s}: label ends at {label_right}, value starts at {value_left}");
        }
    }

    #[test]
    fn digits_share_one_width() {
        let Some(mut r) = renderer() else { return };
        let mut w = |t: &str| r.fonts.width(text::Weight::Semibold, t, 40.0);
        assert!((w("1111") - w("0000")).abs() < 0.01);
        assert!((w("1:11") - w("8:80")).abs() < 0.01);
    }
}
