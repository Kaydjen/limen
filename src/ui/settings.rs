//! The settings card: where everything stands, what is under a point, and the drawing.

use std::f32::consts::{FRAC_PI_2, TAU};

use tiny_skia::{LineCap, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use super::Renderer;
use super::blur;
use super::icons::{self, Icon};
use super::shapes::{Rect, fill_rrect, mix, paint, rrect};
use super::text::Weight;
use crate::consts::*;
use crate::look::{self, Choice, Group, Line};
use crate::view::{Face, SetHit, SetLine, Settings, Shortcut, Tab};

// ---- places, card-relative logical px ----

const TABS: usize = 1 + Group::ALL.len();
const TAB: Rect = Rect::new(10.0, 16.0, 24.5, 28.0);
const TAB_RADIUS: f32 = 9.0;
/// The left and right edge of the content.
const LEFT: f32 = 20.0;
const RIGHT: f32 = 196.0;
/// The middle of the line with the name.
const NAME_Y: f32 = 63.0;
/// "Same as Time" with its dot; a constant, so that the place of a click needs no font.
const SAME: Rect = Rect::new(RIGHT - 92.67, 54.91, 92.67, 16.19);
const SWATCHES: usize = 7;
const SWATCH_ROW: Rect = Rect::new(14.0, 83.0, 188.0, 28.0);
const THEME_ROW: Rect = Rect::new(14.0, 100.0, 188.0, 40.0);
/// With a mixture there are six, and they take more room.
const THEME_ROW_SIX: Rect = Rect::new(10.0, 100.0, 196.0, 40.0);
const HUE: Rect = Rect::new(LEFT, 121.0, 176.0, 18.0);
const STRENGTH: Rect = Rect::new(LEFT, 142.0, 176.0, 18.0);
const GLASS: Rect = Rect::new(112.0, 172.0, 84.0, 18.0);
/// The middle of the line "See-through".
const GLASS_Y: f32 = 181.0;
const GAMES: Rect = Rect::new(LEFT, 195.0, 176.0, 24.0);
const AUTOSTART: Rect = Rect::new(LEFT, 219.0, 176.0, 24.0);
const HOTKEY: Rect = Rect::new(LEFT, 243.0, 176.0, 24.0);
/// A line: its track and its handle, from the top of the line.
const TRACK_Y: f32 = 7.0;
const TRACK_H: f32 = 4.0;
const HANDLE_Y: f32 = 9.0;
const HANDLE_R: f32 = 6.0;

fn tab_cell(i: usize) -> Rect {
    Rect { x: TAB.x + TAB.w * i as f32, ..TAB }
}

fn tab_at(i: usize) -> Tab {
    if i == 0 { Tab::Themes } else { Tab::Group(Group::ALL[i - 1]) }
}

/// The `i`-th of `n` equal cells of a row.
fn cell(row: Rect, i: usize, n: usize) -> Rect {
    let w = row.w / n as f32;
    Rect { x: row.x + w * i as f32, w, ..row }
}

fn theme_cell(i: usize, n: usize) -> Rect {
    cell(if n > READY_CELLS { THEME_ROW_SIX } else { THEME_ROW }, i, n)
}

const READY_CELLS: usize = 5;

fn line_box(line: Line) -> Rect {
    match line {
        Line::Hue => HUE,
        Line::Strength => STRENGTH,
        Line::Glass => GLASS,
    }
}

/// The middle of the handle of a line.
fn handle(line: &SetLine) -> (f32, f32) {
    let r = line_box(line.line);
    (r.x + line.at.clamp(0.0, 1.0) * r.w, r.y + HANDLE_Y)
}

fn within(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

/// What of the card is at `(x, y)`, card-relative logical px. Whatever does nothing is `Body`; so is a point
/// outside the card, which the caller tells apart by the card's shape.
pub fn hit_settings(v: &Settings, x: f32, y: f32) -> SetHit {
    if let Some(i) = (0..TABS).find(|&i| within(tab_cell(i), x, y) && tab_cell(i).hit(x, y, TAB_RADIUS)) {
        return SetHit::Tab(tab_at(i));
    }
    if v.same.is_some() && within(SAME, x, y) {
        return SetHit::Same;
    }
    let themes = v.themes.len();
    if let Some(i) = (0..themes).find(|&i| within(theme_cell(i, themes), x, y)) {
        return SetHit::Theme(i as u8);
    }
    if let Some((_, &(choice, _))) = v.swatches.iter().enumerate().find(|&(i, _)| within(cell(SWATCH_ROW, i, SWATCHES), x, y)) {
        return SetHit::Swatch(choice);
    }
    // the handle hangs out of its line at both ends
    let on = |l: &&SetLine| {
        let (hx, hy) = handle(l);
        within(line_box(l.line), x, y) || (x - hx).powi(2) + (y - hy).powi(2) <= HANDLE_R * HANDLE_R
    };
    if let Some(l) = v.lines.iter().find(on) {
        return SetHit::Line(l.line);
    }
    if within(GAMES, x, y) {
        SetHit::Games
    } else if within(AUTOSTART, x, y) {
        SetHit::Autostart
    } else if within(HOTKEY, x, y) {
        SetHit::Hotkey
    } else {
        SetHit::Body
    }
}

/// How far along a line a pointer at `x` (card-relative) is, 0..=1.
pub fn along(line: Line, x: f32) -> f32 {
    let r = line_box(line);
    ((x - r.x) / r.w).clamp(0.0, 1.0)
}

// ---- drawing ----

const EM: f32 = 13.0;
const SAME_EM: f32 = 12.0;
const TIME_EM: f32 = 14.0;
const PRESET_EM: f32 = 10.5;
/// Half of what the number of that sign is widened by.
const PRESET_BOLD: f32 = 0.25;
const SIGN_SIZE: f32 = 17.0;
/// Text of "Same as Time", then its dot: the room before it, its size and the room after it.
const SAME_GAP: f32 = 7.0;
const SAME_AFTER: f32 = 5.0;
/// Least space between "Shortcut" and its value when the value shrinks to fit.
const SHORTCUT_GAP: f32 = 12.0;
const DOT: f32 = 8.0;
const DOT_RING: f32 = 1.5;
/// How much of `over` marks the chosen tab, and edges a circle.
const TAB_ON: f32 = 0.15;
const EDGE: f32 = 0.16;
/// The sign of the panel: a small field with a ring around it.
const PANEL_SIGN: f32 = 15.0;
const PANEL_SIGN_RADIUS: f32 = 5.0;
const PANEL_RING: f32 = 1.5;
/// The sign of the presets: a small button with a number.
const PRESET_W: f32 = 22.0;
const PRESET_H: f32 = 15.0;
const PRESET_RADIUS: f32 = 8.0;
const THEME_SIGN: f32 = 16.0;
/// The light edge of a sign whose colour is hardly seen on the card.
const FAINT_SIGMA: f32 = 0.7;
const FAINT_ALPHA: f32 = 0.9;
const SWATCH_R: f32 = 9.0;
/// The ring around a chosen or pointed circle: its width, and how far it stands off the colours and the themes.
const OUTLINE: f32 = 1.0;
const SWATCH_OFF: f32 = 2.0;
const THEME_OFF: f32 = 3.0;
const THEME_OFF_SIX: f32 = 2.0;
/// A circle of a theme, drawn on a 28 px grid: its size, its size among six, the arc and the dot in the middle.
const THEME_D: f32 = 28.0;
const THEME_D_SIX: f32 = 24.0;
const THEME_ARC_R: f32 = 8.5;
const THEME_ARC_W: f32 = 2.4;
const THEME_ARC_SWEEP: f32 = 287.8;
const THEME_DOT_R: f32 = 3.6;
/// The four panes on the colour of the system.
const PANE_AT: f32 = 5.0;
const PANE_STEP: f32 = 4.5;
const PANE: f32 = 3.5;
/// A line at a ready colour: its track and its handle stand back.
const REST_TRACK: f32 = 0.4;
const REST_HANDLE: f32 = 0.35;
const CHECK: f32 = 4.0;

impl Renderer {
    /// `pm` is the card. Its shadow is that of the panel.
    pub fn draw_settings(&mut self, v: &Settings, scale: f32, pm: &mut Pixmap) {
        self.fonts.scale = scale;
        self.card_background(scale, pm);
        let glowing = self.palette.glass > 0;
        self.waiting = glowing.then(Vec::new);
        self.tabs(v, scale, pm);
        self.name(v, scale, pm);
        self.themes(v, scale, pm);
        self.swatches(v, scale, pm);
        for line in &v.lines {
            self.line(v, line, scale, pm);
        }
        let p = self.palette;
        self.left_text(pm, Weight::Regular, "See-through", EM, (LEFT, GLASS_Y), p.steps[2], scale);
        for (hit, r, text, on) in [(SetHit::Games, GAMES, "One beep in games", v.games), (SetHit::Autostart, AUTOSTART, "Start with Windows", v.autostart)] {
            let ink = if v.hover == Some(hit) { p.ui_hover } else { p.steps[2] };
            self.left_text(pm, Weight::Regular, text, EM, (r.x, r.cy()), ink, scale);
            mark(pm, (RIGHT - SAME_AFTER - DOT / 2.0, r.cy()), on, p.ui_hover, p.steps[5], scale);
        }
        self.shortcut_row(v, scale, pm);
        self.flush(scale, pm);
        self.waiting = None;
    }

    fn shortcut_row(&mut self, v: &Settings, s: f32, pm: &mut Pixmap) {
        let p = self.palette;
        let hovered = v.hover == Some(SetHit::Hotkey);
        let label = "Shortcut";
        let label_ink = if hovered { p.ui_hover } else { p.steps[2] };
        self.left_text(pm, Weight::Regular, label, EM, (HOTKEY.x, HOTKEY.cy()), label_ink, s);
        let value = match &v.shortcut {
            Shortcut::Is(Some(text)) => text.as_str(),
            Shortcut::Is(None) => "Off",
            Shortcut::Recording => "Press key",
            Shortcut::Taken => "Taken",
        };
        let value_ink = if hovered || !matches!(v.shortcut, Shortcut::Is(_)) { p.ui_hover } else { p.steps[2] };
        let label_w = self.width(Weight::Regular, label, EM, s);
        let right = RIGHT - SAME_AFTER;
        let room = (right - (HOTKEY.x + label_w + SHORTCUT_GAP)).max(1.0);
        let full_w = self.width(Weight::Regular, value, EM, s);
        let em = if full_w > room { EM * room / full_w } else { EM };
        let draw_w = self.width(Weight::Regular, value, em, s);
        self.text(pm, Weight::Regular, value, em, (right - draw_w / 2.0, HOTKEY.cy()), value_ink, 1.0, s);
    }

    #[allow(clippy::too_many_arguments)]
    fn left_text(&mut self, pm: &mut Pixmap, w: Weight, text: &str, em: f32, (x, cy): (f32, f32), rgb: Rgb, s: f32) {
        let half = self.width(w, text, em, s) / 2.0;
        self.text(pm, w, text, em, (x + half, cy), rgb, 1.0, s);
    }

    fn tabs(&mut self, v: &Settings, s: f32, pm: &mut Pixmap) {
        for i in 0..TABS {
            let tab = tab_at(i);
            let faint = matches!(tab, Tab::Group(g) if v.faint[g as usize]);
            if !faint {
                self.tab(v, tab, tab_cell(i), s, pm);
                continue;
            }
            // drawn apart, so that its own shape can glow under it
            let strip = ((tab_cell(i).y + tab_cell(i).h + 4.0) * s).ceil() as u32;
            let mut layer = Pixmap::new(pm.width(), strip.min(pm.height())).expect("a tab has a size");
            let outer = std::mem::replace(&mut self.waiting, (self.palette.glass > 0).then(Vec::new));
            self.tab(v, tab, tab_cell(i), s, &mut layer);
            self.flush(s, &mut layer);
            self.waiting = outer;
            glow_under(&mut layer, tab_cell(i), self.palette.over, s);
            pm.draw_pixmap(0, 0, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }

    fn tab(&mut self, v: &Settings, tab: Tab, r: Rect, s: f32, pm: &mut Pixmap) {
        let p = self.palette;
        if v.tab == tab {
            fill_rrect(pm, r, TAB_RADIUS, p.over, TAB_ON, s);
        }
        let at = (r.cx(), r.cy());
        // whole units: a drawn sign starts on one, so its thin lines are not split between two pixels
        let icon_at = ((r.cx() - SIGN_SIZE / 2.0).round(), (r.cy() - SIGN_SIZE / 2.0).round());
        match tab {
            Tab::Themes => theme_sign(pm, at, [p.steps[0], p.arc, p.labels.caption], s),
            Tab::Group(Group::Ground) => {
                let field = Rect::new(r.cx() - PANEL_SIGN / 2.0, r.cy() - PANEL_SIGN / 2.0, PANEL_SIGN, PANEL_SIGN);
                match v.ground {
                    Face::Colour(rgb) => fill_rrect(pm, field, PANEL_SIGN_RADIUS, rgb, 1.0, s),
                    Face::Wheel => wheel(pm, field, PANEL_SIGN_RADIUS, s),
                }
                let half = PANEL_RING / 2.0;
                let around = Rect::new(field.x - half, field.y - half, field.w + PANEL_RING, field.h + PANEL_RING);
                let stroke = Stroke { width: PANEL_RING, ..Stroke::default() };
                pm.stroke_path(&rrect(around, PANEL_SIGN_RADIUS + half), &paint(p.steps[4], 1.0), &stroke, Transform::from_scale(s, s), None);
            }
            Tab::Group(Group::Accent) => self.text(pm, Weight::Semibold, "12", TIME_EM, at, p.steps[0], 1.0, s),
            Tab::Group(Group::Arc) => icons::draw(pm, Icon::Running, icon_at, SIGN_SIZE, false, p.arc, 1.0, s),
            Tab::Group(Group::Presets) => {
                let button = Rect::new(r.cx() - PRESET_W / 2.0, r.cy() - PRESET_H / 2.0, PRESET_W, PRESET_H);
                fill_rrect(pm, button, PRESET_RADIUS, p.over, TAB_ON, s);
                // twice, a little apart: there is no heavier font and so small a number needs the weight
                for dx in [-PRESET_BOLD, PRESET_BOLD] {
                    self.text(pm, Weight::Semibold, "5", PRESET_EM, (at.0 + dx, at.1), p.presets.ink, 1.0, s);
                }
            }
            Tab::Group(Group::Controls) => icons::draw(pm, Icon::Triangle, icon_at, SIGN_SIZE, true, p.controls.start, 1.0, s),
            Tab::Group(Group::Labels) => self.text(pm, Weight::Regular, "Aa", EM, at, p.labels.caption, 1.0, s),
            Tab::Group(Group::Hover) => icons::draw(pm, Icon::Cursor, icon_at, SIGN_SIZE, true, p.hover, 1.0, s),
        }
    }

    /// Whose colours these are, and "Same as Time" at the other end.
    fn name(&mut self, v: &Settings, s: f32, pm: &mut Pixmap) {
        let p = self.palette;
        let name = match v.name {
            Tab::Themes => "Themes",
            Tab::Group(Group::Ground) => "Panel",
            Tab::Group(Group::Accent) => "Time",
            Tab::Group(Group::Arc) => "Running",
            Tab::Group(Group::Presets) => "Presets",
            Tab::Group(Group::Controls) => "Controls",
            Tab::Group(Group::Labels) => "Labels",
            Tab::Group(Group::Hover) => "Hover",
        };
        self.left_text(pm, Weight::Semibold, name, EM, (LEFT, NAME_Y), p.ui, s);
        let Some(on) = v.same else { return };
        let ink = if v.hover == Some(SetHit::Same) {
            p.ui_hover
        } else if on {
            p.steps[2]
        } else {
            p.steps[4]
        };
        let text = "Same as Time";
        let w = self.width(Weight::Regular, text, SAME_EM, s);
        let dot = RIGHT - SAME_AFTER - DOT;
        self.text(pm, Weight::Regular, text, SAME_EM, (dot - SAME_GAP - w / 2.0, NAME_Y), ink, 1.0, s);
        mark(pm, (dot + DOT / 2.0, NAME_Y), on, p.ui_hover, p.steps[5], s);
    }

    fn themes(&mut self, v: &Settings, s: f32, pm: &mut Pixmap) {
        let p = self.palette;
        let n = v.themes.len();
        let (d, off) = if n > READY_CELLS { (THEME_D_SIX, THEME_OFF_SIX) } else { (THEME_D, THEME_OFF) };
        for (i, &[ground, arc, time]) in v.themes.iter().enumerate() {
            let r = theme_cell(i, n);
            let (cx, cy, k) = (r.cx(), r.cy(), d / THEME_D);
            circle(pm, (cx, cy), d / 2.0, ground, 1.0, s);
            if let Some(path) = icons::arc(cx, cy, THEME_ARC_R * k, -FRAC_PI_2, THEME_ARC_SWEEP.to_radians()) {
                let stroke = Stroke { width: THEME_ARC_W * k, line_cap: LineCap::Round, ..Stroke::default() };
                pm.stroke_path(&path, &paint(arc, 1.0), &stroke, Transform::from_scale(s, s), None);
            }
            circle(pm, (cx, cy), THEME_DOT_R * k, time, 1.0, s);
            ring(pm, (cx, cy), d / 2.0 + 0.5, 1.0, p.over, EDGE, s);
            let outline = if v.ring as usize == i {
                Some(p.ui_hover)
            } else {
                (v.hover == Some(SetHit::Theme(i as u8))).then_some(p.steps[4])
            };
            if let Some(rgb) = outline {
                ring(pm, (cx, cy), d / 2.0 + off + OUTLINE / 2.0, OUTLINE, rgb, 1.0, s);
            }
        }
    }

    fn swatches(&mut self, v: &Settings, s: f32, pm: &mut Pixmap) {
        let p = self.palette;
        for (i, &(choice, face)) in v.swatches.iter().enumerate() {
            let r = cell(SWATCH_ROW, i, SWATCHES);
            let at = (r.cx(), r.cy());
            match face {
                Face::Colour(rgb) => circle(pm, at, SWATCH_R, rgb, 1.0, s),
                Face::Wheel => wheel(pm, Rect::new(at.0 - SWATCH_R, at.1 - SWATCH_R, 2.0 * SWATCH_R, 2.0 * SWATCH_R), SWATCH_R, s),
            }
            ring(pm, at, SWATCH_R - 0.5, 1.0, p.over, EDGE, s);
            if choice == Choice::Windows {
                let (x, y) = (at.0 - SWATCH_R + PANE_AT, at.1 - SWATCH_R + PANE_AT);
                for (dx, dy) in [(0.0, 0.0), (PANE_STEP, 0.0), (0.0, PANE_STEP), (PANE_STEP, PANE_STEP)] {
                    fill_rrect(pm, Rect::new(x + dx, y + dy, PANE, PANE), 0.0, [255; 3], 1.0, s);
                }
            }
            let outline = if v.chosen == Some(choice) {
                Some(p.ui_hover)
            } else {
                (v.hover == Some(SetHit::Swatch(choice))).then_some(p.steps[4])
            };
            if let Some(rgb) = outline {
                ring(pm, at, SWATCH_R + SWATCH_OFF + OUTLINE / 2.0, OUTLINE, rgb, 1.0, s);
            }
        }
    }

    fn line(&mut self, v: &Settings, line: &SetLine, s: f32, pm: &mut Pixmap) {
        let p = self.palette;
        let r = line_box(line.line);
        let track = Rect::new(r.x, r.y + TRACK_Y, r.w, TRACK_H);
        let resting = line.rest && v.hover != Some(SetHit::Line(line.line));
        let (under, over) = if resting { (REST_TRACK, REST_HANDLE) } else { (1.0, 1.0) };
        let along = |x: f32| ((x - track.x) / track.w).clamp(0.0, 1.0);
        match line.line {
            Line::Hue => {
                let stops = look::hue_track();
                across(pm, track, TRACK_H / 2.0, under, s, |x| solid(through(&stops, along(x))));
            }
            Line::Strength => {
                let group = match v.tab {
                    Tab::Group(g) => g,
                    Tab::Themes => Group::Ground,
                };
                let stops = look::strength_track(group, v.hue);
                across(pm, track, TRACK_H / 2.0, under, s, |x| solid(through(&stops, along(x))));
            }
            Line::Glass => {
                let (from, field) = (p.steps[2], p.steps[5]);
                painted(pm, track, TRACK_H / 2.0, under, s, |x, y| {
                    // a chequered field, and over it the colour that fades away to the right
                    let half = |v: f32| v.rem_euclid(CHECK) < CHECK / 2.0;
                    let square = if half(x - track.x) != half(y - track.y) { 1.0 } else { 0.0 };
                    let full = 1.0 - along(x);
                    let alpha = full + square * (1.0 - full);
                    let [r, g, b] = [0, 1, 2].map(|i| {
                        let premultiplied = f32::from(from[i]) * full + f32::from(field[i]) * square * (1.0 - full);
                        premultiplied / alpha.max(1e-6) / 255.0
                    });
                    [r, g, b, alpha]
                });
            }
        }
        circle(pm, handle(line), HANDLE_R, p.ui_hover, over, s);
    }
}

/// On = filled, off = a ring.
fn mark(pm: &mut Pixmap, at: (f32, f32), on: bool, filled: Rgb, empty: Rgb, s: f32) {
    if on {
        circle(pm, at, DOT / 2.0, filled, 1.0, s);
    } else {
        ring(pm, at, (DOT - DOT_RING) / 2.0, DOT_RING, empty, 1.0, s);
    }
}

fn circle(pm: &mut Pixmap, (cx, cy): (f32, f32), r: f32, rgb: Rgb, alpha: f32, s: f32) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        pm.fill_path(&path, &paint(rgb, alpha), tiny_skia::FillRule::Winding, Transform::from_scale(s, s), None);
    }
}

/// A ring whose stroke of `width` is centred on the radius `r`.
fn ring(pm: &mut Pixmap, (cx, cy): (f32, f32), r: f32, width: f32, rgb: Rgb, alpha: f32, s: f32) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        let stroke = Stroke { width, ..Stroke::default() };
        pm.stroke_path(&path, &paint(rgb, alpha), &stroke, Transform::from_scale(s, s), None);
    }
}

/// The sign of the themes: a circle in three equal parts, clockwise from the top.
fn theme_sign(pm: &mut Pixmap, (cx, cy): (f32, f32), [first, second, third]: [Rgb; 3], s: f32) {
    let r = THEME_SIGN / 2.0;
    circle(pm, (cx, cy), r, third, 1.0, s);
    // each part lies on the one before it, so that no seam shows between them
    for (rgb, parts) in [(second, 2.0), (first, 1.0)] {
        let sweep = TAU / 3.0 * parts;
        let mut b = PathBuilder::new();
        b.move_to(cx, cy);
        b.line_to(cx, cy - r);
        if let Some(edge) = icons::arc(cx, cy, r, -FRAC_PI_2, sweep) {
            for part in edge.segments() {
                if let tiny_skia::PathSegment::CubicTo(a, c, d) = part {
                    b.cubic_to(a.x, a.y, c.x, c.y, d.x, d.y);
                }
            }
        }
        b.close();
        if let Some(path) = b.finish() {
            pm.fill_path(&path, &paint(rgb, 1.0), tiny_skia::FillRule::Winding, Transform::from_scale(s, s), None);
        }
    }
}

fn solid(c: Rgb) -> [f32; 4] {
    let [r, g, b] = c.map(|v| f32::from(v) / 255.0);
    [r, g, b, 1.0]
}

/// The colour at `t` (0..=1) of a row of colours that are evenly apart.
fn through(stops: &[Rgb], t: f32) -> Rgb {
    let at = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let i = (at as usize).min(stops.len() - 2);
    mix(stops[i], stops[i + 1], at - i as f32)
}

/// All hues around the middle of a rounded shape, from the top, clockwise.
fn wheel(pm: &mut Pixmap, shape: Rect, radius: f32, s: f32) {
    let stops = look::hue_track();
    let (cx, cy) = (shape.cx(), shape.cy());
    painted(pm, shape, radius, 1.0, s, |x, y| solid(through(&stops, ((x - cx).atan2(cy - y) / TAU).rem_euclid(1.0))));
}

/// Where in a px its colour is taken, across and down.
const SAMPLES: [f32; 2] = [0.25, 0.75];

/// The mean colour, premultiplied, of the px whose corner is `(x, y)`, device px.
fn mean(x: f32, y: f32, s: f32, colour: impl Fn(f32, f32) -> [f32; 4]) -> [f32; 4] {
    let mut sum = [0.0f32; 4];
    for dy in SAMPLES {
        for dx in SAMPLES {
            let [r, g, b, a] = colour((x + dx) / s, (y + dy) / s);
            for (sum, v) in sum.iter_mut().zip([r * a, g * a, b * a, a]) {
                *sum += v / 4.0;
            }
        }
    }
    sum
}

/// A rounded shape whose every px has its own colour: `colour` gives it, not premultiplied, for a
/// point in logical px. Nothing of it is kept.
fn painted(pm: &mut Pixmap, r: Rect, radius: f32, opacity: f32, s: f32, colour: impl Fn(f32, f32) -> [f32; 4]) {
    shaped(pm, r, radius, opacity, s, |x, y| mean(x, y, s, &colour));
}

/// The same where the colour changes only from left to right: each column is worked out once.
fn across(pm: &mut Pixmap, r: Rect, radius: f32, opacity: f32, s: f32, colour: impl Fn(f32) -> [f32; 4]) {
    let left = (r.x * s).floor();
    let columns: Vec<[f32; 4]> = (0..((r.x + r.w) * s - left).ceil() as usize).map(|i| mean(left + i as f32, 0.0, s, |x, _| colour(x))).collect();
    shaped(pm, r, radius, opacity, s, |x, _| columns[(x - left) as usize]);
}

/// A rounded shape; `px_colour` gives the premultiplied colour of the px whose corner is at a point, device px.
fn shaped(pm: &mut Pixmap, r: Rect, radius: f32, opacity: f32, s: f32, px_colour: impl Fn(f32, f32) -> [f32; 4]) {
    let (ox, oy) = ((r.x * s).floor(), (r.y * s).floor());
    let size = (((r.x + r.w) * s - ox).ceil() as u32, ((r.y + r.h) * s - oy).ceil() as u32);
    let Some(mut layer) = Pixmap::new(size.0.max(1), size.1.max(1)) else { return };
    let at = Transform::from_row(s, 0.0, 0.0, s, -ox, -oy);
    layer.fill_path(&rrect(r, radius), &paint(BLACK, 1.0), tiny_skia::FillRule::Winding, at, None);
    let width = layer.width() as usize;
    for (i, px) in layer.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let cover = f32::from(px[3]);
        if cover == 0.0 {
            continue;
        }
        *px = px_colour(ox + (i % width) as f32, oy + (i / width) as f32).map(|v| (v * cover).round() as u8);
    }
    let paint = PixmapPaint { opacity, ..PixmapPaint::default() };
    pm.draw_pixmap(ox as i32, oy as i32, layer.as_ref(), &paint, Transform::identity(), None);
}

/// Lays a soft light of `rgb` in the shape of what is drawn around `r`, under it.
fn glow_under(pm: &mut Pixmap, r: Rect, rgb: Rgb, s: f32) {
    let (pw, ph) = (pm.width() as usize, pm.height() as usize);
    let span = |from: f32, to: f32, limit: usize| (((from - 3.0) * s).floor().max(0.0) as usize).min(limit)..(((to + 3.0) * s).ceil().max(0.0) as usize).min(limit);
    let (xs, ys) = (span(r.x, r.x + r.w, pw), span(r.y, r.y + r.h, ph));
    let (w, h) = (xs.len(), ys.len());
    let data = pm.data_mut();
    let mut light: Vec<f32> = ys.clone().flat_map(|y| xs.clone().map(move |x| (y * pw + x) * 4 + 3)).map(|i| f32::from(data[i]) / 255.0).collect();
    blur::gaussian(&mut light, w, h, FAINT_SIGMA * s);
    for (i, v) in light.into_iter().enumerate() {
        let at = ((ys.start + i / w) * pw + xs.start + i % w) * 4;
        let px = &mut data[at..at + 4];
        let a = v * FAINT_ALPHA * (1.0 - f32::from(px[3]) / 255.0);
        for (c, ink) in px[..3].iter_mut().zip(rgb) {
            *c = (f32::from(*c) + f32::from(ink) * a).round().min(255.0) as u8;
        }
        px[3] = (f32::from(px[3]) + 255.0 * a).round().min(255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(tab: Tab) -> Settings {
        let rect = crate::geometry::Rect { x: 0.0, y: 0.0, w: SET_W, h: SET_H };
        let ready = (0..READY_CELLS as u8).map(|i| (Choice::Ready(i), Face::Colour([200, 100, 50])));
        let themes = tab == Tab::Themes;
        Settings {
            rect,
            right: true,
            tab,
            name: tab,
            same: (!themes && tab != Tab::Group(Group::Ground)).then_some(false),
            faint: [false; 7],
            ground: Face::Colour([0, 0, 0]),
            themes: if themes { vec![[[0, 0, 0], [255, 0, 0], [255, 255, 255]]; 5] } else { Vec::new() },
            ring: 0,
            swatches: if themes { Vec::new() } else { ready.chain([(Choice::Windows, Face::Colour([0, 120, 215])), (Choice::Own, Face::Wheel)]).collect() },
            chosen: None,
            lines: if themes { vec![SetLine { line: Line::Glass, at: 1.0, rest: false }] } else { [Line::Hue, Line::Strength, Line::Glass].map(|line| SetLine { line, at: 0.0, rest: true }).to_vec() },
            hue: 200,
            games: false,
            autostart: true,
            shortcut: Shortcut::Is(Some("Ins".into())),
            hover: None,
            held: None,
        }
    }

    #[test]
    fn every_thing_of_every_tab_is_found_under_the_pointer() {
        for i in 0..TABS {
            let v = view(tab_at(i));
            let c = tab_cell(i);
            assert_eq!(hit_settings(&v, c.cx(), c.cy()), SetHit::Tab(v.tab));
            assert_eq!(hit_settings(&v, c.x + 0.5, c.y + 0.5), SetHit::Body, "the corner of a sign is round");
            for (i, &(choice, _)) in v.swatches.iter().enumerate() {
                let c = cell(SWATCH_ROW, i, SWATCHES);
                assert_eq!(hit_settings(&v, c.x + 0.1, c.y), SetHit::Swatch(choice), "the whole cell");
            }
            for i in 0..v.themes.len() {
                let c = theme_cell(i, v.themes.len());
                assert_eq!(hit_settings(&v, c.cx(), c.y), SetHit::Theme(i as u8));
            }
            assert_eq!(hit_settings(&v, SAME.cx(), SAME.cy()) == SetHit::Same, v.same.is_some());
            assert_eq!(hit_settings(&v, 150.0, GLASS.y + 1.0), SetHit::Line(Line::Glass));
            let hue = hit_settings(&v, 100.0, HUE.y + 1.0);
            assert_eq!(hue == SetHit::Line(Line::Hue), v.tab != Tab::Themes);
            assert_eq!(hit_settings(&v, 100.0, GAMES.cy()), SetHit::Games);
            assert_eq!(hit_settings(&v, 100.0, AUTOSTART.cy()), SetHit::Autostart);
            assert_eq!(hit_settings(&v, 100.0, HOTKEY.cy()), SetHit::Hotkey);
            assert_eq!(hit_settings(&v, -5.0, 100.0), SetHit::Body);
        }
        let v = view(Tab::Group(Group::Accent));
        assert_eq!(hit_settings(&v, HUE.x - 5.0, HUE.y + HANDLE_Y), SetHit::Line(Line::Hue), "the handle hangs out");
        let mut six = view(Tab::Themes);
        six.themes.push(six.themes[0]);
        assert_eq!(hit_settings(&six, THEME_ROW_SIX.x + 1.0, 101.0), SetHit::Theme(0));
        assert_eq!(hit_settings(&six, THEME_ROW_SIX.x + THEME_ROW_SIX.w - 1.0, 101.0), SetHit::Theme(5));
    }

    #[test]
    fn the_bottom_rows_do_not_overlap_one_another_or_strength() {
        let rows = [STRENGTH, GLASS, GAMES, AUTOSTART, HOTKEY];
        for pair in rows.windows(2) {
            assert!(pair[0].y + pair[0].h <= pair[1].y, "{:?} overlaps {:?}", pair[0], pair[1]);
        }
        const { assert!(HOTKEY.y + HOTKEY.h <= SET_H) };
    }

    #[test]
    fn a_pointer_beyond_a_line_is_at_its_end() {
        for line in [Line::Hue, Line::Strength, Line::Glass] {
            let r = line_box(line);
            assert_eq!((along(line, r.x - 50.0), along(line, r.x + r.w + 50.0), along(line, r.cx())), (0.0, 1.0, 0.5));
        }
    }

    #[test]
    fn a_colour_of_the_row_is_found_between_its_neighbours() {
        let stops = [[0, 0, 0], [100, 0, 0], [100, 200, 0]];
        assert_eq!([0.0, 0.25, 0.75, 1.0, 2.0].map(|t| through(&stops, t)), [[0, 0, 0], [50, 0, 0], [100, 100, 0], [100, 200, 0], [100, 200, 0]]);
    }
}
