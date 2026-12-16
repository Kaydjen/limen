//! The Expanded card.

use std::f32::consts::{FRAC_PI_2, TAU};

use tiny_skia::{LineCap, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use super::icons::{self, Icon};
use super::layout::*;
use super::shapes::{Rect, fill_rrect, mix, paint};
use super::text::Weight;
use super::Renderer;
use crate::consts::*;
use crate::view::*;

const CLOCK_EM: f32 = 13.0;
const CAP_EM: f32 = 11.0;
const REEL_EM: f32 = 36.0;
const OTHER_EM: f32 = 15.0;
const RING_R: f32 = 81.0;
const RING_STROKE: f32 = 3.0;
const TRACK_ALPHA: f32 = 0.11;
const TRACK_ALPHA_HOVER: f32 = 0.2;
const START_BG: Rgb = [0x26, 0x26, 0x26];
const START_BG_HOVER: Rgb = [0x33, 0x33, 0x33];
const BUTTON_BG: Rgb = [0x14, 0x14, 0x14];
const WHITE: Rgb = [255, 255, 255];
/// Rows of a reel shrink and fade by these shares as they get a row away from the middle.
const ROW_SHRINK: f32 = 0.22;
const ROW_FADE: f32 = 0.7;
const REEL_ROWS: i64 = 5;
const CARET_DIM: f32 = 0.25;
const CARET_MIN_W: f32 = 22.0;

impl Renderer {
    pub fn draw_expanded(&mut self, v: &Expanded, scale: f32, pm: &mut Pixmap) {
        self.fonts.scale = scale;
        self.card_background(scale, pm);
        self.top_row(v, scale, pm);
        match &v.main {
            Main::Pick { reels, edit, can_start } => {
                self.pick(reels, edit.as_ref(), scale, pm);
                self.start_button(v, *can_start, scale, pm);
            }
            Main::Ring { kind, digits, part, .. } => self.ring(v, *kind, digits, *part, scale, pm),
        }
        self.other(v, scale, pm);
        self.row_buttons(v, scale, pm);
    }

    fn card_background(&mut self, s: f32, pm: &mut Pixmap) {
        let key = (pm.width(), pm.height(), s.to_bits());
        if self.card.as_ref().map(|c| c.0) != Some(key) {
            let mut bg = Pixmap::new(pm.width(), pm.height()).expect("the card has a size");
            fill_rrect(&mut bg, Rect::new(0.0, 0.0, EXPANDED_W, EXPANDED_H), RADIUS, BLACK, 1.0, s);
            self.card = Some((key, bg));
        }
        if let Some((_, bg)) = &self.card {
            pm.data_mut().copy_from_slice(bg.data());
        }
    }

    fn top_row(&mut self, v: &Expanded, s: f32, pm: &mut Pixmap) {
        self.bell(v, s, pm);
        self.pin(v, s, pm);
        // the ring time and the tools trade places by fading
        let tools = v.tools.map_or(0.0, |t| t.alpha);
        if let Some(t) = v.rings_at.as_deref().filter(|_| tools < 1.0) {
            self.clock(t, 1.0 - tools, s, pm);
        }
        if let Some(t) = &v.tools {
            self.tools(v, t, s, pm);
        }
    }

    fn small_button(&self, v: &Expanded, hit: Hit, r: Rect, alpha: f32, s: f32, pm: &mut Pixmap) -> bool {
        let hover = v.hover == Some(hit);
        if hover {
            fill_rrect(pm, r, r.w / 2.0, WHITE, alpha * if v.pressed { 0.16 } else { 0.09 }, s);
        }
        hover
    }

    fn bell(&mut self, v: &Expanded, s: f32, pm: &mut Pixmap) {
        let hover = self.small_button(v, Hit::Bell, BELL, 1.0, s, pm);
        let ink = if hover { T1 } else { T3 };
        match v.bell {
            Bell::On => icons::draw(pm, Icon::Bell, (BELL.cx() - 9.0, BELL.cy() - 9.0), 18.0, false, ink, 1.0, s),
            Bell::Off => icons::draw(pm, Icon::BellOff, (BELL.cx() - 9.0, BELL.cy() - 9.0), 18.0, false, T4, 1.0, s),
        }
    }

    /// The test and mode buttons and the level, which take the ring time's place.
    fn tools(&mut self, v: &Expanded, t: &Tools, s: f32, pm: &mut Pixmap) {
        let a = t.alpha;
        let hover = self.small_button(v, Hit::Test, TEST, a, s, pm);
        let icon = if t.testing { Icon::Stop } else { Icon::Play };
        icons::draw(pm, icon, (TEST.cx() - 9.0, TEST.cy() - 9.0), 18.0, t.testing, if hover { T1 } else { T3 }, a, s);
        let hover = self.small_button(v, Hit::Mode, MODE, a, s, pm);
        let ink = if hover || t.nonstop { T1 } else { T3 };
        icons::draw(pm, Icon::Infinity, (MODE.cx() - 9.0, MODE.cy() - 9.0), 18.0, false, ink, a, s);
        let ink = if v.bell == Bell::Off { T4 } else { T3 };
        self.fonts.draw(pm, Weight::Regular, &format!("{}%", t.level), CLOCK_EM * s, (LEVEL_X * s, CLOCK_Y * s), ink, a, false);
    }

    fn pin(&mut self, v: &Expanded, s: f32, pm: &mut Pixmap) {
        let hover = self.small_button(v, Hit::Pin, PIN, 1.0, s, pm);
        let ink = if hover || v.pinned { T1 } else { T3 };
        icons::draw(pm, Icon::Pin, (PIN.cx() - 9.0, PIN.cy() - 9.0), 18.0, v.pinned, ink, 1.0, s);
    }

    fn clock(&mut self, text: &str, alpha: f32, s: f32, pm: &mut Pixmap) {
        let em = CLOCK_EM * s;
        let w = self.fonts.width(Weight::Regular, text, em) / s;
        let left = EXPANDED_W / 2.0 - (11.0 + 4.0 + w) / 2.0;
        icons::draw(pm, Icon::Bell, (left, CLOCK_Y - 5.5), 11.0, true, T3, alpha, s);
        self.fonts.draw(pm, Weight::Regular, text, em, ((left + 15.0 + w / 2.0) * s, CLOCK_Y * s), T3, alpha, false);
    }

    fn ring(&mut self, v: &Expanded, kind: RingKind, digits: &str, part: f32, s: f32, pm: &mut Pixmap) {
        let hover = v.hover == Some(Hit::Ring);
        let mix_in = if hover { v.hover_mix } else { 0.0 };
        let (cx, cy) = (RING_BOX.cx(), RING_BOX.cy());
        let stroke = Stroke { width: RING_STROKE, line_cap: LineCap::Round, ..Stroke::default() };
        let tf = Transform::from_scale(s, s);
        let track = match kind {
            RingKind::Finished => paint(ACCENT, 1.0),
            _ => paint(WHITE, TRACK_ALPHA + (TRACK_ALPHA_HOVER - TRACK_ALPHA) * mix_in),
        };
        if let Some(circle) = PathBuilder::from_circle(cx, cy, RING_R) {
            pm.stroke_path(&circle, &track, &stroke, tf, None);
        }
        if part > 0.002 {
            let left = if kind == RingKind::Paused { T3 } else { T1 };
            if let Some(arc) = icons::arc(cx, cy, RING_R, -FRAC_PI_2, part.min(1.0) * TAU) {
                pm.stroke_path(&arc, &paint(left, 1.0), &stroke, tf, None);
            }
        }
        let (ink, icon) = match kind {
            RingKind::Running => (T1, Icon::Pause),
            RingKind::Paused => (T3, Icon::Play),
            RingKind::Finished => (ACCENT, Icon::Done),
        };
        let em = if digits.chars().count() > 5 { 30.0 } else { 42.0 };
        self.fonts.draw(pm, Weight::Semibold, digits, em * s, (cx * s, cy * s), ink, 1.0, true);
        let glyph_ink = if hover { T1 } else { T3 };
        icons::draw(pm, icon, (cx - 10.0, 168.0), 20.0, false, glyph_ink, 1.0, s);
    }

    fn start_button(&mut self, v: &Expanded, can_start: bool, s: f32, pm: &mut Pixmap) {
        let (bg, ink) = if can_start {
            let hot = if v.hover == Some(Hit::Start) { v.hover_mix } else { 0.0 };
            (mix(START_BG, START_BG_HOVER, hot), T1)
        } else {
            (BUTTON_BG, T4)
        };
        fill_rrect(pm, START, START.h / 2.0, bg, 1.0, s);
        icons::draw(pm, Icon::Play, (START.cx() - 9.0, START.cy() - 9.0), 18.0, true, ink, 1.0, s);
    }

    fn other(&mut self, v: &Expanded, s: f32, pm: &mut Pixmap) {
        let r = other_rect(&v.main);
        let hover = v.hover == Some(Hit::Other);
        match &v.other {
            Other::None => {}
            Other::Plus => icons::draw(pm, Icon::Plus, (r.cx() - 8.0, r.cy() - 8.0), 16.0, false, if hover { T1 } else { T3 }, 1.0, s),
            Other::Digits(text, tone) => {
                let ink = match tone {
                    Tone::Red => ACCENT,
                    _ if hover => T1,
                    _ => T3,
                };
                self.fonts.draw(pm, Weight::Regular, text, OTHER_EM * s, (r.cx() * s, r.cy() * s), ink, 1.0, true);
            }
        }
    }

    fn row_buttons(&mut self, v: &Expanded, s: f32, pm: &mut Pixmap) {
        for (item, r) in row(&v.main) {
            let hover = v.hover == Some(item.hit());
            let bg = match (hover, v.pressed) {
                (true, true) => Some(0.18),
                (true, false) => Some(0.12),
                _ => None,
            };
            match bg {
                Some(a) => fill_rrect(pm, r, row_radius(), WHITE, a, s),
                None => fill_rrect(pm, r, row_radius(), BUTTON_BG, 1.0, s),
            }
            let ink = if hover { T1 } else { T2 };
            self.button_content(item, r, ink, s, pm);
        }
    }

    fn button_content(&mut self, item: Item, r: Rect, ink: Rgb, s: f32, pm: &mut Pixmap) {
        let em = BUTTON_EM * s;
        let (cx, cy) = (r.cx() * s, r.cy() * s);
        match item {
            Item::Preset(i) => self.fonts.draw(pm, Weight::Semibold, &PRESETS_MIN[i].to_string(), em, (cx, cy), ink, 1.0, false),
            Item::Plus5 => self.fonts.draw(pm, Weight::Semibold, "+5", em, (cx, cy), ink, 1.0, false),
            Item::Reset => icons::draw(pm, Icon::Reset, (r.cx() - 9.0, r.cy() - 9.0), 18.0, false, ink, 1.0, s),
            Item::Next(m) => {
                let text = m.to_string();
                let w = self.fonts.width(Weight::Semibold, &text, em) / s;
                let left = r.cx() - (NEXT_ICON + NEXT_GAP + w) / 2.0;
                icons::draw(pm, Icon::Play, (left, r.cy() - NEXT_ICON / 2.0), NEXT_ICON, true, ink, 1.0, s);
                let mid = left + NEXT_ICON + NEXT_GAP + w / 2.0;
                self.fonts.draw(pm, Weight::Semibold, &text, em, (mid * s, cy), ink, 1.0, false);
            }
        }
    }

    fn pick(&mut self, reels: &[f32; 3], edit: Option<&Edit>, s: f32, pm: &mut Pixmap) {
        let typing = edit.is_some();
        for col in Col::ALL {
            let name = match col {
                Col::Hours => "Hours",
                Col::Minutes => "Minutes",
                Col::Seconds => "Seconds",
            };
            let cx = col_x(col) + REEL_W / 2.0;
            self.fonts.draw(pm, Weight::Regular, name, CAP_EM * s, (cx * s, (PICK_Y + CAP_H / 2.0) * s), T3, 1.0, false);
            self.reel(col, reels[col.index()], edit.filter(|e| e.col == col), typing, s, pm);
        }
        let ink = if typing { T3 } else { T1 };
        for col in [Col::Hours, Col::Minutes] {
            let cx = colon_x(col) + COLON_W / 2.0;
            self.fonts.draw(pm, Weight::Semibold, ":", REEL_EM * s, (cx * s, (COLON_Y + ROW / 2.0) * s), ink, 1.0, false);
        }
    }

    fn reel(&mut self, col: Col, pos: f32, edit: Option<&Edit>, typing: bool, s: f32, pm: &mut Pixmap) {
        let size = (REEL_W * s).round() as u32;
        let height = (REEL_H * s).round() as u32;
        let mut layer = self.take_layer(size, height);
        let mid = pos.round() as i64;
        for i in 0..REEL_ROWS {
            if typing && i != REEL_ROWS / 2 {
                continue;
            }
            let k = mid + i - REEL_ROWS / 2;
            let off = k as f32 - pos;
            let d = off.abs().min(1.0);
            let ink = if typing && edit.is_none() { T3 } else { T1 };
            let (em, alpha) = (REEL_EM * (1.0 - ROW_SHRINK * d), 1.0 - ROW_FADE * d);
            let cy = REEL_H / 2.0 + off * ROW;
            let number = format!("{:02}", k.rem_euclid(col.size()));
            match edit {
                Some(e) => self.typed(&mut layer, e, &number, (em, cy, alpha), s),
                None => self.fonts.draw(&mut layer, Weight::Semibold, &number, em * s, (REEL_W / 2.0 * s, cy * s), ink, alpha, false),
            }
        }
        fade_edges(&mut layer);
        let at = ((col_x(col) * s).round() as i32, (REEL_TOP * s).round() as i32);
        pm.draw_pixmap(at.0, at.1, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        self.layer = Some(layer);
    }

    /// The number being typed: its text from the left of a box that is at least `CARET_MIN_W` wide, with the caret under it.
    fn typed(&mut self, layer: &mut Pixmap, e: &Edit, number: &str, (em, cy, alpha): (f32, f32, f32), s: f32) {
        let text = match e.text.as_deref() {
            Some("") => " ",
            Some(t) => t,
            None => number,
        };
        let w = self.fonts.width(Weight::Semibold, text, em * s) / s;
        let width = w.max(CARET_MIN_W * em / REEL_EM);
        let left = REEL_W / 2.0 - width / 2.0;
        self.fonts.draw(layer, Weight::Semibold, text, em * s, ((left + w / 2.0) * s, cy * s), T1, alpha, false);
        let bar = Rect::new(left, cy - ROW / 2.0 + 39.0, width, 2.0);
        fill_rrect(layer, bar, 1.0, T1, alpha * if e.caret { 1.0 } else { CARET_DIM }, s);
    }

    fn take_layer(&mut self, w: u32, h: u32) -> Pixmap {
        match self.layer.take() {
            Some(mut l) if l.width() == w && l.height() == h => {
                l.fill(tiny_skia::Color::TRANSPARENT);
                l
            }
            _ => Pixmap::new(w.max(1), h.max(1)).expect("a reel has a size"),
        }
    }
}

/// The reel fades to nothing at its top and its bottom.
fn fade_edges(layer: &mut Pixmap) {
    let (w, h) = (layer.width() as usize, layer.height() as usize);
    for y in 0..h {
        let t = (y as f32 + 0.5) / h as f32;
        let f = (t / 0.3).min((1.0 - t) / 0.3).min(1.0);
        let k = (f * 256.0).round() as u32;
        for px in layer.data_mut()[y * w * 4..(y + 1) * w * 4].iter_mut() {
            *px = ((*px as u32 * k) >> 8) as u8;
        }
    }
}
