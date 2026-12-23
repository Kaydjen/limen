//! The Expanded card.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

use tiny_skia::{FillRule, FilterQuality, LineCap, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use super::Renderer;
use super::extras::drop_shadow;
use super::icons::{self, Icon};
use super::layout::*;
use super::shapes::{Rect, fill_rrect, mix, paint, rrect};
use super::text::Weight;
use crate::consts::*;
use crate::view::*;

const WHITE: Rgb = [255, 255, 255];

/// The level: its size under the pointer, the share of it at rest, its padding, its speaker and its arrows.
const LEVEL_EM: f32 = 18.0;
const LEVEL_REST: f32 = 0.72;
const LEVEL_PAD: f32 = 14.0;
const SPEAKER: f32 = 25.0;
const LEVEL_ARROW_OUT: f32 = 6.0;
const LINE_HALF: f32 = 12.0;
const ARROW_W: f32 = 10.0;
const ARROW_H: f32 = 5.0;
const ARROW_ALPHA: f32 = 0.3;
const DOT_RING: f32 = 1.5;
const DOT_IDLE: Rgb = [0x52, 0x52, 0x52];
const DOT_BUSY: Rgb = [0x6c, 0x6c, 0x6c];
const ICON: f32 = 18.0;

const RING_R: f32 = 81.0;
const RING_STROKE: f32 = 3.0;
const TRACK_ALPHA: f32 = 0.11;
const SMALL_EM: f32 = 13.0;
/// The digits that the wheel has turned come this far, from this faint.
const TURNED_DY: f32 = 12.0;
const TURNED_ALPHA: f32 = 0.2;
/// The arrows around the part that the wheel turns, and the zero in place of the hours that are not shown.
const TURN_TOP: f32 = RING_BOX.y + 54.0;
const TURN_H: f32 = 60.0;
const ZERO: Rect = Rect::new(RING_BOX.x + 10.0, RING_BOX.y + 70.0, 24.0, 28.0);
const ZERO_EM: f32 = 20.0;

const START_BG: Rgb = [0x1e, 0x1e, 0x1e];
const START_BG_HOVER: Rgb = [0x2b, 0x2b, 0x2b];
const BUTTON_BG: Rgb = [0x14, 0x14, 0x14];
const BUTTON_OPEN: Rgb = [0x24, 0x24, 0x24];
const HOVER_WHITE: f32 = 0.12;
const PRESSED_WHITE: f32 = 0.18;
const BUTTON_EM: f32 = 16.0;
const UNIT_EM: f32 = 11.0;
const UNIT_GAP: f32 = 2.0;
const FULL_EM: f32 = 13.0;
/// The colons of a full preset: room on each side and how much higher than the digits.
const FULL_COLON_PAD: f32 = 1.0;
const FULL_COLON_LIFT: f32 = 1.0;
const NEXT_ICON: f32 = 13.0;
const NEXT_GAP: f32 = 4.0;
/// The arrow of the start button with a time under it, and that line.
const ARROW_SCALE: f32 = 0.95;
const ARROW_UP: f32 = 7.0;
const AT_EM: f32 = 12.0;
const AT_ICON: f32 = 10.0;
const AT_GAP: f32 = 3.0;

const CAP_EM: f32 = 11.0;
const REEL_EM: f32 = 36.0;
/// A row of a reel fades by this share as it gets a row away from the middle.
const ROW_FADE: f32 = 0.7;
const REEL_ROWS: i64 = 5;
/// The share of a reel's height over which it fades at each end.
const REEL_MASK: f32 = 0.3;
const CARET_DIM: f32 = 0.25;
const CARET_MIN_W: f32 = 22.0;
const CARET_Y: f32 = 19.0;
const CARET_H: f32 = 2.0;

const POP_BG: Rgb = [0x12, 0x12, 0x12];
const POP_SHADOW_DY: f32 = 8.0;
const POP_SHADOW_SIGMA: f32 = 11.0;
const POP_SHADOW_ALPHA: f32 = 0.6;
const POP_TAIL_RADIUS: f32 = 2.0;
/// Size from which the window of a preset grows.
const POP_FROM: f32 = 0.97;
const RESET_ICON: f32 = 13.0;
const RESET_ICON_Y: f32 = 12.0;
const RESET_OFF: f32 = 0.3;
/// The buttons that the window of a preset leaves aside lose this share of their light.
const ASIDE: f32 = 0.45;

impl Renderer {
    pub fn draw_expanded(&mut self, v: &Expanded, scale: f32, pm: &mut Pixmap) {
        self.fonts.scale = scale;
        self.card_background(scale, pm);
        match &v.main {
            Main::Pick { reels, edit, rings_at, presets, pop } => {
                if pop.is_none() {
                    self.pick(reels, edit.as_ref(), scale, pm);
                }
                self.start_button(v, rings_at.as_deref(), scale, pm);
                self.presets(v, *presets, pop.as_ref(), scale, pm);
                if let Some(pop) = pop {
                    self.aside(v, pop, scale, pm);
                    self.window(v, pop, reels, edit.as_ref(), scale, pm);
                }
            }
            Main::Ring { kind, digits, part, total, rings_at, turned, .. } => {
                self.ring(*kind, *part, scale, pm);
                self.digits(*kind, digits, *turned, scale, pm);
                self.text(pm, Weight::Regular, total, SMALL_EM, (TOTAL.cx(), TOTAL.cy()), P5, 1.0, scale);
                self.clock(rings_at, scale, pm);
                self.turn_marks(v, digits, scale, pm);
                self.row_buttons(v, *kind, scale, pm);
            }
        }
        // the top is above the window of a preset
        self.level(v, scale, pm);
        dots(v, scale, pm);
        self.pin(v, scale, pm);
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

    /// Text centred on `(cx, cy)`; all in logical px, `s` maps them to the pixmap.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text(&mut self, pm: &mut Pixmap, w: Weight, text: &str, em: f32, (cx, cy): (f32, f32), rgb: Rgb, alpha: f32, s: f32) {
        self.fonts.draw(pm, w, text, em * s, (cx * s, cy * s), rgb, alpha, false);
    }

    /// Width in logical px.
    fn width(&mut self, w: Weight, text: &str, em: f32, s: f32) -> f32 {
        self.fonts.width(w, text, em * s) / s
    }

    /// From the middle of a line to its baseline, logical px.
    fn below(&mut self, w: Weight, em: f32, s: f32) -> f32 {
        self.fonts.below(w, em * s) / s
    }

    /// The volume in its corner: small at rest, large while the round buttons are out; it grows from its outer side.
    fn level(&mut self, v: &Expanded, s: f32, pm: &mut Pixmap) {
        let grown = v.sound.grown.clamp(0.0, 1.0);
        let k = LEVEL_REST + (1.0 - LEVEL_REST) * grown;
        let r = level(v.mirrored);
        let off = v.sound.off();
        let sign = off && !v.sound.open;
        let ink = mix(if off { P3 } else { P5 }, P1, grown);
        let text = format!("{}%", v.sound.percent);
        let w = if sign { SPEAKER } else { self.width(Weight::Regular, &text, LEVEL_EM, s) } * k;
        let left = if v.mirrored { r.x + r.w - LEVEL_PAD - w } else { r.x + LEVEL_PAD };
        let cy = r.cy();
        if sign {
            // the large sign sits on a whole px before it is scaled
            let top = cy + ((r.h - SPEAKER) / 2.0).round() + SPEAKER / 2.0 - r.h / 2.0 - SPEAKER * k / 2.0;
            icons::draw(pm, Icon::SoundOff, (left, top), SPEAKER * k, false, P3, 1.0, s);
        } else {
            // the baseline of the large text, scaled about the middle
            let base = cy + self.below(Weight::Regular, LEVEL_EM, s) * k;
            let at = base - self.below(Weight::Regular, LEVEL_EM * k, s);
            self.text(pm, Weight::Regular, &text, LEVEL_EM * k, (left + w / 2.0, at), ink, 1.0, s);
        }
        if sign || grown <= 0.0 || v.hover != Some(Hit::Level) {
            return;
        }
        let x = left + w / 2.0 - ARROW_W / 2.0 * k;
        let out = (LINE_HALF + LEVEL_ARROW_OUT) * k;
        if v.sound.percent < 100 {
            icons::arrow(pm, true, (x, cy - out), k, ink, ARROW_ALPHA * grown, s);
        }
        if v.sound.percent > 0 {
            icons::arrow(pm, false, (x, cy + out - ARROW_H * k), k, ink, ARROW_ALPHA * grown, s);
        }
    }

    fn pin(&mut self, v: &Expanded, s: f32, pm: &mut Pixmap) {
        let r = pin(v.mirrored);
        let ink = lit(v, Hit::Pin, if v.pinned { P4 } else { P6 });
        icons::draw(pm, Icon::Pin, (r.cx() - ICON / 2.0, r.cy() - ICON / 2.0), ICON, v.pinned, ink, 1.0, s);
    }

    fn ring(&mut self, kind: RingKind, part: f32, s: f32, pm: &mut Pixmap) {
        let (cx, cy) = (RING_BOX.cx(), RING_BOX.cy());
        let stroke = Stroke { width: RING_STROKE, line_cap: LineCap::Round, ..Stroke::default() };
        let tf = Transform::from_scale(s, s);
        let track = match kind {
            RingKind::Finished => paint(ACCENT_LOW, 1.0),
            _ => paint(WHITE, TRACK_ALPHA),
        };
        if let Some(circle) = PathBuilder::from_circle(cx, cy, RING_R) {
            pm.stroke_path(&circle, &track, &stroke, tf, None);
        }
        if part > 0.002 {
            let left = if kind == RingKind::Paused { P5 } else { P2 };
            if let Some(arc) = icons::arc(cx, cy, RING_R, -FRAC_PI_2, part.min(1.0) * TAU) {
                pm.stroke_path(&arc, &paint(left, 1.0), &stroke, tf, None);
            }
        }
    }

    fn digits(&mut self, kind: RingKind, digits: &str, turned: Option<Turned>, s: f32, pm: &mut Pixmap) {
        let em = if digits.len() > 5 { DIGITS_LONG_EM } else { DIGITS_EM };
        let (ink, colon) = match kind {
            RingKind::Running => (P1, P4),
            RingKind::Paused => (P3, P5),
            RingKind::Finished => (ACCENT, ACCENT),
        };
        let parts = digit_parts(digits);
        for (i, (text, &(col, r))) in digits.split(':').zip(&parts).enumerate() {
            let (dy, alpha) = match turned.filter(|t| t.col == col) {
                Some(t) => {
                    let left = 1.0 - t.t.clamp(0.0, 1.0);
                    (TURNED_DY * t.dir as f32 * left, 1.0 - (1.0 - TURNED_ALPHA) * left)
                }
                None => (0.0, 1.0),
            };
            self.text(pm, Weight::Semibold, text, em, (r.cx(), r.cy() + dy), ink, alpha, s);
            if let Some(&(_, next)) = parts.get(i + 1) {
                let cx = (r.x + r.w + next.x) / 2.0;
                self.fonts.draw(pm, Weight::Semibold, ":", em * s, (cx * s, r.cy() * s), colon, 1.0, true);
            }
        }
    }

    /// The time it rings at, with a bell before it.
    fn clock(&mut self, text: &str, s: f32, pm: &mut Pixmap) {
        let w = self.width(Weight::Regular, text, CLOCK_EM, s);
        let left = EXPANDED_W / 2.0 - (CLOCK_ICON + CLOCK_GAP + w) / 2.0;
        icons::draw(pm, Icon::Bell, (left, (CLOCK_Y - CLOCK_ICON / 2.0).round()), CLOCK_ICON, true, P4, 1.0, s);
        self.text(pm, Weight::Regular, text, CLOCK_EM, (left + CLOCK_ICON + CLOCK_GAP + w / 2.0, CLOCK_Y), P4, 1.0, s);
    }

    /// The arrows above and below the part that the wheel would turn now.
    fn turn_marks(&mut self, v: &Expanded, digits: &str, s: f32, pm: &mut Pixmap) {
        let Some(Hit::Ring(Some(col))) = v.hover.filter(|_| !v.pressed) else { return };
        let parts = digit_parts(digits);
        if parts.len() == 2 {
            let ink = if col == Col::Hours { P3 } else { P6 };
            self.text(pm, Weight::Semibold, "0", ZERO_EM, (ZERO.cx(), ZERO.cy()), ink, 1.0, s);
        }
        let cx = parts.iter().find(|p| p.0 == col).map_or(ZERO.cx(), |p| p.1.cx());
        let x = cx - ARROW_W / 2.0;
        icons::arrow(pm, true, (x, TURN_TOP), 1.0, P1, ARROW_ALPHA, s);
        icons::arrow(pm, false, (x, TURN_TOP + TURN_H - ARROW_H), 1.0, P1, ARROW_ALPHA, s);
    }

    fn start_button(&mut self, v: &Expanded, rings_at: Option<&str>, s: f32, pm: &mut Pixmap) {
        let hot = if v.hover == Some(Hit::Start) { v.hover_mix } else { 0.0 };
        let Some(text) = rings_at else {
            fill_rrect(pm, START, START.h / 2.0, BUTTON_BG, 1.0, s);
            icons::draw(pm, Icon::Play, (START.cx() - ICON / 2.0, START.cy() - ICON / 2.0), ICON, true, P6, 1.0, s);
            return;
        };
        fill_rrect(pm, START, START.h / 2.0, mix(START_BG, START_BG_HOVER, hot), 1.0, s);
        let side = ICON * ARROW_SCALE;
        icons::draw(pm, Icon::Play, (START.cx() - side / 2.0, START.cy() - ARROW_UP - side / 2.0), side, true, P1, 1.0, s);
        let ink = mix(P4, P1, hot);
        let w = self.width(Weight::Regular, text, AT_EM, s);
        let left = START.cx() - (AT_ICON + AT_GAP + w) / 2.0;
        let cy = START_TIME.cy();
        icons::draw(pm, Icon::Bell, (left, cy - AT_ICON / 2.0), AT_ICON, true, ink, 1.0, s);
        self.text(pm, Weight::Regular, text, AT_EM, (left + AT_ICON + AT_GAP + w / 2.0, cy), ink, 1.0, s);
    }

    fn presets(&mut self, v: &Expanded, faces: Faces, pop: Option<&Pop>, s: f32, pm: &mut Pixmap) {
        for (hit, r) in row(&v.main) {
            let Hit::Preset(i) = hit else { continue };
            let open = pop.is_some_and(|p| p.preset == i);
            let ink = if open { P1 } else { lit(v, hit, P3) };
            let bg = if open { BUTTON_OPEN } else { button_bg(v, hit) };
            fill_rrect(pm, r, r.h / 2.0, bg, 1.0, s);
            match faces {
                Faces::Unit(unit, n) => self.unit_face(r, unit, n[i], ink, s, pm),
                Faces::Full(secs) => self.full_face(r, secs[i], ink, s, pm),
            }
        }
    }

    /// One number; hours and seconds carry their letter, on the same baseline.
    fn unit_face(&mut self, r: Rect, unit: Col, n: i64, ink: Rgb, s: f32, pm: &mut Pixmap) {
        let number = n.to_string();
        let letter = match unit {
            Col::Hours => "h",
            Col::Minutes => "",
            Col::Seconds => "s",
        };
        let w = self.width(Weight::Semibold, &number, BUTTON_EM, s);
        let lw = if letter.is_empty() { 0.0 } else { UNIT_GAP + self.width(Weight::Regular, letter, UNIT_EM, s) };
        let left = r.cx() - (w + lw) / 2.0;
        self.text(pm, Weight::Semibold, &number, BUTTON_EM, (left + w / 2.0, r.cy()), ink, 1.0, s);
        if !letter.is_empty() {
            let cy = r.cy() + self.below(Weight::Semibold, BUTTON_EM, s) - self.below(Weight::Regular, UNIT_EM, s);
            self.text(pm, Weight::Regular, letter, UNIT_EM, (left + w + (UNIT_GAP + lw) / 2.0, cy), P5, 1.0, s);
        }
    }

    /// Hours, minutes and seconds; the parts that are zero and the colons are dim.
    fn full_face(&mut self, r: Rect, secs: i64, ink: Rgb, s: f32, pm: &mut Pixmap) {
        let parts = [secs / 3600, secs / 60 % 60, secs % 60];
        let pair = self.width(Weight::Semibold, "00", FULL_EM, s);
        let colon = self.width(Weight::Semibold, ":", FULL_EM, s) + 2.0 * FULL_COLON_PAD;
        let mut x = r.cx() - (3.0 * pair + 2.0 * colon) / 2.0;
        for (i, n) in parts.into_iter().enumerate() {
            if i > 0 {
                self.text(pm, Weight::Semibold, ":", FULL_EM, (x + colon / 2.0, r.cy() - FULL_COLON_LIFT), P5, 1.0, s);
                x += colon;
            }
            self.text(pm, Weight::Semibold, &format!("{n:02}"), FULL_EM, (x + pair / 2.0, r.cy()), if n == 0 { P5 } else { ink }, 1.0, s);
            x += pair;
        }
    }

    /// Pause and stop, or what follows the end of a countdown.
    fn row_buttons(&mut self, v: &Expanded, kind: RingKind, s: f32, pm: &mut Pixmap) {
        for (hit, r) in row(&v.main) {
            fill_rrect(pm, r, r.h / 2.0, button_bg(v, hit), 1.0, s);
            let rest = match hit {
                Hit::Toggle if kind == RingKind::Paused => P2,
                Hit::Done => P2,
                Hit::Stop => P5,
                _ => P3,
            };
            let ink = lit(v, hit, rest);
            let at = (r.cx() - ICON / 2.0, r.cy() - ICON / 2.0);
            match hit {
                Hit::Toggle => {
                    let icon = if kind == RingKind::Paused { Icon::Play } else { Icon::Pause };
                    icons::draw(pm, icon, at, ICON, false, ink, 1.0, s);
                }
                Hit::Stop => icons::draw(pm, Icon::Stop, at, ICON, true, ink, 1.0, s),
                Hit::Done => icons::draw(pm, Icon::Done, at, ICON, false, ink, 1.0, s),
                Hit::Next => {
                    let Main::Ring { next: Some(minutes), .. } = &v.main else { continue };
                    let text = minutes.to_string();
                    let w = self.width(Weight::Semibold, &text, BUTTON_EM, s);
                    let left = r.cx() - (NEXT_ICON + NEXT_GAP + w) / 2.0;
                    icons::draw(pm, Icon::Play, (left, r.cy() - NEXT_ICON / 2.0), NEXT_ICON, true, ink, 1.0, s);
                    self.text(pm, Weight::Semibold, &text, BUTTON_EM, (left + NEXT_ICON + NEXT_GAP + w / 2.0, r.cy()), ink, 1.0, s);
                }
                _ => {}
            }
        }
    }

    /// Dims the buttons that the window of a preset leaves aside.
    fn aside(&mut self, v: &Expanded, pop: &Pop, s: f32, pm: &mut Pixmap) {
        let keep = 1.0 - ASIDE * pop.shown.clamp(0.0, 1.0);
        let others = row(&v.main).into_iter().filter(|(hit, _)| *hit != Hit::Preset(pop.preset));
        for (hit, r) in others.chain([(Hit::Start, START)]) {
            if v.hover != Some(hit) {
                dim(pm, r, keep, s);
            }
        }
    }

    fn pick(&mut self, reels: &[f32; 3], edit: Option<&Edit>, s: f32, pm: &mut Pixmap) {
        let typing = edit.is_some();
        for c in Col::ALL {
            let name = match c {
                Col::Hours => "Hours",
                Col::Minutes => "Minutes",
                Col::Seconds => "Seconds",
            };
            let cap = cap(c);
            self.text(pm, Weight::Regular, name, CAP_EM, (cap.cx(), cap.cy()), P5, 1.0, s);
            self.reel(c, reels[c.index()], edit.filter(|e| e.col == c), typing, s, pm);
        }
        let ink = if typing { P5 } else { P4 };
        for c in [Col::Hours, Col::Minutes] {
            let r = col(c);
            self.text(pm, Weight::Semibold, ":", REEL_EM, (r.x + r.w + COLON_W / 2.0, COLON_Y + ROW / 2.0), ink, 1.0, s);
        }
    }

    fn reel(&mut self, c: Col, pos: f32, edit: Option<&Edit>, typing: bool, s: f32, pm: &mut Pixmap) {
        let r = col(c);
        // the layer starts on a whole device px at or before the reel
        let (x, y) = ((r.x * s).floor(), (REEL_TOP * s).floor());
        let size = ((REEL_W * s).ceil() as u32 + 1, (REEL_H * s).ceil() as u32 + 1);
        let mut layer = self.take_layer(size);
        let (cx, top) = (r.cx() - x / s, REEL_TOP - y / s);
        let mid = pos.round() as i64;
        for i in 0..REEL_ROWS {
            if typing && i != REEL_ROWS / 2 {
                continue;
            }
            let k = mid + i - REEL_ROWS / 2;
            let off = k as f32 - pos;
            let d = off.abs().min(1.0);
            let ink = if typing && edit.is_none() { P5 } else { P1 };
            let (em, alpha) = (REEL_EM * (1.0 - REEL_SHRINK * d), 1.0 - ROW_FADE * d);
            let cy = top + REEL_H / 2.0 + off * ROW;
            let number = format!("{:02}", k.rem_euclid(c.size()));
            match edit {
                Some(e) => self.typed(&mut layer, e, &number, (cx, cy), s),
                // a row is scaled about its middle, the baseline with it
                None => {
                    let base = cy + self.below(Weight::Semibold, REEL_EM, s) * (em / REEL_EM);
                    let at = base - self.below(Weight::Semibold, em, s);
                    self.text(&mut layer, Weight::Semibold, &number, em, (cx, at), ink, alpha, s);
                }
            }
        }
        fade_ends(&mut layer, top, s);
        pm.draw_pixmap(x as i32, y as i32, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        self.layer = Some(layer);
    }

    /// The number being typed, with a caret under it that is as wide as the text and at least `CARET_MIN_W`.
    fn typed(&mut self, layer: &mut Pixmap, e: &Edit, number: &str, (cx, cy): (f32, f32), s: f32) {
        let text = e.text.as_deref().unwrap_or(number);
        let width = self.width(Weight::Semibold, text, REEL_EM, s).max(CARET_MIN_W);
        self.text(layer, Weight::Semibold, text, REEL_EM, (cx, cy), P1, 1.0, s);
        let bar = Rect::new(cx - width / 2.0, cy + CARET_Y, width, CARET_H);
        fill_rrect(layer, bar, CARET_H / 2.0, P1, if e.caret { 1.0 } else { CARET_DIM }, s);
    }

    fn take_layer(&mut self, (w, h): (u32, u32)) -> Pixmap {
        match self.layer.take() {
            Some(mut l) if l.width() == w && l.height() == h => {
                l.fill(tiny_skia::Color::TRANSPARENT);
                l
            }
            _ => Pixmap::new(w, h).expect("a reel has a size"),
        }
    }

    /// The window of a preset over the reels, as far as it has come.
    fn window(&mut self, v: &Expanded, pop: &Pop, reels: &[f32; 3], edit: Option<&Edit>, s: f32, pm: &mut Pixmap) {
        let shown = pop.shown.clamp(0.0, 1.0);
        if shown >= 1.0 {
            self.window_content(v, pop, reels, edit, s, pm);
            return;
        }
        if shown <= 0.0 {
            return;
        }
        let mut layer = Pixmap::new(pm.width(), pm.height()).expect("the card has a size");
        self.window_content(v, pop, reels, edit, s, &mut layer);
        // it grows out of its tail
        let k = POP_FROM + (1.0 - POP_FROM) * shown;
        let (ox, oy) = (pop_tail_x(pop.preset) * s, (POP.y + POP.h) * s);
        let grow = Transform::from_translate(ox - ox * k, oy - oy * k).pre_scale(k, k);
        let paint = PixmapPaint { opacity: shown, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        pm.draw_pixmap(0, 0, layer.as_ref(), &paint, grow, None);
    }

    fn window_content(&mut self, v: &Expanded, pop: &Pop, reels: &[f32; 3], edit: Option<&Edit>, s: f32, pm: &mut Pixmap) {
        let key = (pm.width(), pm.height(), s.to_bits());
        if self.pop_shadow.as_ref().map(|p| p.0) != Some(key) {
            let shadow = drop_shadow((key.0, key.1), POP, POP_RADIUS, POP_SHADOW_DY, POP_SHADOW_SIGMA, POP_SHADOW_ALPHA, s);
            self.pop_shadow = Some((key, shadow));
        }
        if let Some((_, shadow)) = &self.pop_shadow {
            // only on the card: its round corners stay clear
            let on_card = PixmapPaint { blend_mode: tiny_skia::BlendMode::SourceAtop, ..PixmapPaint::default() };
            pm.draw_pixmap(0, 0, shadow.as_ref(), &on_card, Transform::identity(), None);
        }
        fill_rrect(pm, POP, POP_RADIUS, POP_BG, 1.0, s);
        // the tail points at the preset
        let (tx, ty) = (pop_tail_x(pop.preset), POP.y + POP.h - POP_TAIL_UP);
        let side = POP_TAIL_SIZE;
        let square = Rect::new(tx - side / 2.0, ty - side / 2.0, side, side);
        let turn = Transform::from_row(FRAC_1_SQRT_2, FRAC_1_SQRT_2, -FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0, 0.0);
        let turn = Transform::from_scale(s, s).pre_translate(tx, ty).pre_concat(turn).pre_translate(-tx, -ty);
        pm.fill_path(&rrect(square, POP_TAIL_RADIUS), &paint(POP_BG, 1.0), FillRule::Winding, turn, None);
        self.pick(reels, edit, s, pm);
        let (ink, alpha) = if pop.is_default { (P4, RESET_OFF) } else { (lit(v, Hit::PopReset, P4), 1.0) };
        let at = (POP_RESET.cx() - RESET_ICON / 2.0, (POP_RESET.y + RESET_ICON_Y - RESET_ICON / 2.0).round());
        icons::draw(pm, Icon::Reset, at, RESET_ICON, false, ink, alpha, s);
    }
}

/// The colour of a sign that rests in `rest`: under the pointer it goes to the brightest.
fn lit(v: &Expanded, hit: Hit, rest: Rgb) -> Rgb {
    if v.hover == Some(hit) { mix(rest, P1, v.hover_mix) } else { rest }
}

/// The ground of a button of the row, as white over the black card under the pointer.
fn button_bg(v: &Expanded, hit: Hit) -> Rgb {
    if v.hover != Some(hit) {
        BUTTON_BG
    } else if v.pressed {
        mix(BLACK, WHITE, PRESSED_WHITE)
    } else {
        mix(BUTTON_BG, mix(BLACK, WHITE, HOVER_WHITE), v.hover_mix)
    }
}

/// The two timers: the shown one is filled, the other a ring in the colour of its state.
fn dots(v: &Expanded, s: f32, pm: &mut Pixmap) {
    for (i, state) in v.dots.iter().enumerate() {
        let r = dot_mark(i);
        if i == v.shown {
            fill_rrect(pm, r, r.w / 2.0, P6, 1.0, s);
            continue;
        }
        let ink = match state {
            Dot::Idle => DOT_IDLE,
            Dot::Busy => DOT_BUSY,
            Dot::Finished => ACCENT,
        };
        if let Some(circle) = PathBuilder::from_circle(r.cx(), r.cy(), (r.w - DOT_RING) / 2.0) {
            let stroke = Stroke { width: DOT_RING, ..Stroke::default() };
            pm.stroke_path(&circle, &paint(ink, 1.0), &stroke, Transform::from_scale(s, s), None);
        }
    }
}

/// Darkens what is drawn on black inside `r`, as if it had been drawn at `keep` of its opacity.
fn dim(pm: &mut Pixmap, r: Rect, keep: f32, s: f32) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let edge = |v: f32, limit: usize| ((v * s).round().max(0.0) as usize).min(limit);
    let (x0, x1) = (edge(r.x, w), edge(r.x + r.w, w));
    let data = pm.data_mut();
    for y in edge(r.y, h)..edge(r.y + r.h, h) {
        for p in data[(y * w + x0) * 4..(y * w + x1) * 4].as_chunks_mut::<4>().0 {
            p[..3].iter_mut().for_each(|c| *c = (*c as f32 * keep).round() as u8);
        }
    }
}

/// The reel fades to nothing at its top and its bottom. `top` is its top in the layer, logical px.
fn fade_ends(layer: &mut Pixmap, top: f32, s: f32) {
    let w = layer.width() as usize;
    for (y, line) in layer.data_mut().chunks_exact_mut(w * 4).enumerate() {
        let t = ((y as f32 + 0.5) / s - top) / REEL_H;
        let f = (t / REEL_MASK).min((1.0 - t) / REEL_MASK).clamp(0.0, 1.0);
        let k = (f * 256.0).round() as u32;
        line.iter_mut().for_each(|px| *px = ((*px as u32 * k) >> 8) as u8);
    }
}
