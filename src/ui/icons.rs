//! Icons from path data on a 24 x 24 grid, drawn with one stroke width and round ends.

use std::sync::OnceLock;

use tiny_skia::{FillRule, LineCap, LineJoin, Path, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use super::shapes::paint;
use crate::consts::Rgb;

const GRID: f32 = 24.0;
const STROKE: f32 = 1.7;
const ARROW_STROKE: f32 = 1.4;
const RUNNING_STROKE: f32 = 2.6;
/// Room around a sign for its strokes, logical px.
const APART: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Done,
    Reset,
    Pin,
    Bell,
    /// A filled square: drawn with `filled` it gets no stroke.
    Stop,
    Note,
    Infinity,
    /// The speaker with one wave, two waves, and crossed out.
    SoundLow,
    Sound,
    SoundOff,
    /// The signs of the menu.
    Show,
    Tune,
    Power,
    /// The signs of the groups of colours: a part of a ring, and two that are only filled.
    Running,
    Triangle,
    Cursor,
}

const SPEAKER: &str = "M4 9.5v5h3.5l4.5 4v-13l-4.5 4z";

fn data(icon: Icon) -> &'static [&'static str] {
    match icon {
        Icon::Play => &["M8.5 5.5v13l10-6.5z"],
        Icon::Pause => &["M9 6v12M15 6v12"],
        Icon::Done => &["M5.5 12.5l4.2 4.2 8.8-9.2"],
        Icon::Reset => &["M4.5 12a7.5 7.5 0 1 0 2.3-5.4", "M4.8 4.2v4.4h4.4"],
        Icon::Pin => &["M9 4.5h6l-.8 5 3 3.2v1.3H6.8v-1.3l3-3.2z", "M12 14.5v5"],
        Icon::Bell => &["M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z", "M10 20.5a2 2 0 0 0 4 0"],
        // 8 px square with 1.5 px corners at the 18 px size
        Icon::Stop => &["M8.667 6.667h6.666a2 2 0 0 1 2 2v6.666a2 2 0 0 1-2 2H8.667a2 2 0 0 1-2-2V8.667a2 2 0 0 1 2-2z"],
        Icon::Note => &["M9.5 17.5V6l9-2v11.5", "M4.9 17.5a2.3 2.3 0 1 0 4.6 0a2.3 2.3 0 1 0-4.6 0z", "M13.9 15.5a2.3 2.3 0 1 0 4.6 0a2.3 2.3 0 1 0-4.6 0z"],
        Icon::Infinity => &["M12 12c-2-2.6-3.6-4-5.5-4a4 4 0 0 0 0 8c1.9 0 3.5-1.4 5.5-4 2-2.6 3.6-4 5.5-4a4 4 0 0 1 0 8c-1.9 0-3.5-1.4-5.5-4"],
        Icon::SoundLow => &[SPEAKER, "M15.5 9.2a4 4 0 0 1 0 5.6"],
        Icon::Sound => &[SPEAKER, "M15.5 9.2a4 4 0 0 1 0 5.6M18.2 6.5a7.8 7.8 0 0 1 0 11"],
        Icon::SoundOff => &[SPEAKER, "M16 9.5l5 5M21 9.5l-5 5"],
        Icon::Show => &["M8 6h8a3.5 3.5 0 0 1 3.5 3.5v5a3.5 3.5 0 0 1-3.5 3.5H8a3.5 3.5 0 0 1-3.5-3.5v-5A3.5 3.5 0 0 1 8 6z", "M12 9.5V12l1.8 1.2"],
        Icon::Tune => &["M4.5 8.5h6M15.5 8.5h4M4.5 15.5h4M13.5 15.5h6", "M10.5 8.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0z", "M8.5 15.5a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0z"],
        Icon::Power => &["M12 4.5V12", "M7.6 7.4a6.8 6.8 0 1 0 8.8 0"],
        Icon::Running => &["M12 4a8 8 0 1 1-7.6 10.5"],
        Icon::Triangle => &["M7 4.5v15l12.5-7.5z"],
        Icon::Cursor => &["M6 3.5v16l4.2-3.9 2.7 5.6 2.6-1.2-2.7-5.5 5.7-.5z"],
    }
}

const ALL: [Icon; 18] = [
    Icon::Play, Icon::Pause, Icon::Done, Icon::Reset, Icon::Pin, Icon::Bell, Icon::Stop, Icon::Note, Icon::Infinity, Icon::SoundLow, Icon::Sound, Icon::SoundOff,
    Icon::Show, Icon::Tune, Icon::Power, Icon::Running, Icon::Triangle, Icon::Cursor,
];

fn paths(icon: Icon) -> &'static [Path] {
    static CACHE: OnceLock<Vec<Vec<Path>>> = OnceLock::new();
    let all = CACHE.get_or_init(|| ALL.iter().map(|&i| data(i).iter().filter_map(|d| parse(d)).collect()).collect());
    &all[ALL.iter().position(|&i| i == icon).expect("every icon is listed")]
}

/// Draws `icon` into the square with top left `(x, y)` and side `size`, all in logical px; `s` maps them to the pixmap.
#[allow(clippy::too_many_arguments)]
pub fn draw(pm: &mut Pixmap, icon: Icon, (x, y): (f32, f32), size: f32, filled: bool, rgb: Rgb, alpha: f32, s: f32) {
    // a fill, its outline and several strokes lie on each other: faint ones are drawn apart, whole, and laid down at once
    if alpha < 1.0 && (filled || paths(icon).len() > 1) {
        let (ox, oy) = (((x - APART) * s).floor(), ((y - APART) * s).floor());
        let side = ((size + 2.0 * APART) * s).ceil().max(1.0) as u32 + 1;
        let Some(mut apart) = Pixmap::new(side, side) else { return };
        lay(&mut apart, icon, (x - ox / s, y - oy / s), size, filled, rgb, 1.0, s);
        let paint = PixmapPaint { opacity: alpha.clamp(0.0, 1.0), ..PixmapPaint::default() };
        pm.draw_pixmap(ox as i32, oy as i32, apart.as_ref(), &paint, Transform::identity(), None);
        return;
    }
    lay(pm, icon, (x, y), size, filled, rgb, alpha, s);
}

/// The same with every fill and stroke laid by itself: a sign that is faint of its own is darker where they meet.
#[allow(clippy::too_many_arguments)]
pub fn lay(pm: &mut Pixmap, icon: Icon, (x, y): (f32, f32), size: f32, filled: bool, rgb: Rgb, alpha: f32, s: f32) {
    let k = size / GRID;
    let transform = Transform::from_scale(s, s).pre_translate(x, y).pre_scale(k, k);
    let width = if icon == Icon::Running { RUNNING_STROKE } else { STROKE };
    let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    let ink = paint(rgb, alpha);
    for path in paths(icon) {
        if filled {
            pm.fill_path(path, &ink, FillRule::Winding, transform, None);
        }
        if !(filled && matches!(icon, Icon::Stop | Icon::Triangle | Icon::Cursor)) {
            pm.stroke_path(path, &ink, &stroke, transform, None);
        }
    }
}

/// The small arrow that points where a value can go, in a box of 10 x 5 with its top left at `(x, y)`;
/// `k` scales it, `s` maps logical px to the pixmap.
pub fn arrow(pm: &mut Pixmap, up: bool, (x, y): (f32, f32), k: f32, rgb: Rgb, alpha: f32, s: f32) {
    let (ends, tip) = if up { (4.0, 1.0) } else { (1.0, 4.0) };
    let mut b = PathBuilder::new();
    b.move_to(2.0, ends);
    b.line_to(5.0, tip);
    b.line_to(8.0, ends);
    let Some(path) = b.finish() else { return };
    let transform = Transform::from_scale(s, s).pre_translate(x, y).pre_scale(k, k);
    let stroke = Stroke { width: ARROW_STROKE, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    pm.stroke_path(&path, &paint(rgb, alpha), &stroke, transform, None);
}

/// An arc of a circle as a path: from `start` (radians, 0 = 3 o'clock, clockwise on screen) by `sweep`.
pub fn arc(cx: f32, cy: f32, r: f32, start: f32, sweep: f32) -> Option<Path> {
    let mut b = PathBuilder::new();
    b.move_to(cx + r * start.cos(), cy + r * start.sin());
    let parts = (sweep.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = sweep / parts as f32;
    for i in 0..parts {
        let a0 = start + step * i as f32;
        cubic_arc(&mut b, (cx, cy), (r, r), 0.0, a0, a0 + step);
    }
    b.finish()
}

/// One cubic piece of an ellipse arc between the angles `a0` and `a1` (at most a quarter turn).
fn cubic_arc(b: &mut PathBuilder, (cx, cy): (f32, f32), (rx, ry): (f32, f32), rot: f32, a0: f32, a1: f32) {
    let k = 4.0 / 3.0 * ((a1 - a0) / 4.0).tan();
    let (s0, c0, s1, c1) = (a0.sin(), a0.cos(), a1.sin(), a1.cos());
    let (sr, cr) = rot.sin_cos();
    let at = |x: f32, y: f32| (cx + x * rx * cr - y * ry * sr, cy + x * rx * sr + y * ry * cr);
    let p1 = at(c0 - k * s0, s0 + k * c0);
    let p2 = at(c1 + k * s1, s1 - k * c1);
    let p3 = at(c1, s1);
    b.cubic_to(p1.0, p1.1, p2.0, p2.1, p3.0, p3.1);
}

struct Scan<'a> {
    s: &'a [u8],
    i: usize,
}

impl Scan<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] == b' ' || self.s[self.i] == b',') {
            self.i += 1;
        }
    }

    fn more_numbers(&mut self) -> bool {
        self.skip();
        self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || matches!(self.s[self.i], b'-' | b'.' | b'+'))
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.i;
        if self.i < self.s.len() && matches!(self.s[self.i], b'-' | b'+') {
            self.i += 1;
        }
        let mut dot = false;
        while self.i < self.s.len() {
            match self.s[self.i] {
                b'0'..=b'9' => {}
                b'.' if !dot => dot = true,
                _ => break,
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()
    }

    fn nums<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut out = [0.0; N];
        for v in out.iter_mut() {
            *v = self.number()?;
        }
        Some(out)
    }
}

/// Path data with M, L, H, V, C, A, Z in both cases; a command may be followed by several sets of numbers.
pub(super) fn parse(d: &str) -> Option<Path> {
    let mut sc = Scan { s: d.as_bytes(), i: 0 };
    let mut b = PathBuilder::new();
    let (mut x, mut y, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    loop {
        sc.skip();
        if sc.i >= sc.s.len() {
            break;
        }
        let cmd = sc.s[sc.i];
        sc.i += 1;
        let rel = cmd.is_ascii_lowercase();
        if cmd.eq_ignore_ascii_case(&b'z') {
            b.close();
            (x, y) = (sx, sy);
            continue;
        }
        let mut first = true;
        while first || sc.more_numbers() {
            let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
            match cmd.to_ascii_lowercase() {
                b'm' => {
                    let [nx, ny] = sc.nums()?;
                    (x, y) = (ox + nx, oy + ny);
                    if first {
                        b.move_to(x, y);
                        (sx, sy) = (x, y);
                    } else {
                        b.line_to(x, y);
                    }
                }
                b'l' => {
                    let [nx, ny] = sc.nums()?;
                    (x, y) = (ox + nx, oy + ny);
                    b.line_to(x, y);
                }
                b'h' => {
                    x = ox + sc.number()?;
                    b.line_to(x, y);
                }
                b'v' => {
                    y = oy + sc.number()?;
                    b.line_to(x, y);
                }
                b'c' => {
                    let [x1, y1, x2, y2, nx, ny] = sc.nums()?;
                    b.cubic_to(ox + x1, oy + y1, ox + x2, oy + y2, ox + nx, oy + ny);
                    (x, y) = (ox + nx, oy + ny);
                }
                b'a' => {
                    let [rx, ry, rot, large, sweep, nx, ny] = sc.nums()?;
                    let (ex, ey) = (ox + nx, oy + ny);
                    svg_arc(&mut b, (x, y), (ex, ey), (rx, ry), rot.to_radians(), large != 0.0, sweep != 0.0);
                    (x, y) = (ex, ey);
                }
                _ => return None,
            }
            first = false;
        }
    }
    b.finish()
}

/// SVG endpoint arc, turned into cubic pieces.
fn svg_arc(b: &mut PathBuilder, (x0, y0): (f32, f32), (x1, y1): (f32, f32), (rx, ry): (f32, f32), rot: f32, large: bool, sweep: bool) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if (x0 == x1 && y0 == y1) || rx == 0.0 || ry == 0.0 {
        b.line_to(x1, y1);
        return;
    }
    let (sr, cr) = rot.sin_cos();
    let (dx, dy) = ((x0 - x1) / 2.0, (y0 - y1) / 2.0);
    let (xp, yp) = (cr * dx + sr * dy, -sr * dx + cr * dy);
    let lambda = xp * xp / (rx * rx) + yp * yp / (ry * ry);
    if lambda > 1.0 {
        let l = lambda.sqrt();
        rx *= l;
        ry *= l;
    }
    let num = rx * rx * ry * ry - rx * rx * yp * yp - ry * ry * xp * xp;
    let den = rx * rx * yp * yp + ry * ry * xp * xp;
    let coef = (num / den).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cxp, cyp) = (coef * rx * yp / ry, -coef * ry * xp / rx);
    let (cx, cy) = (cr * cxp - sr * cyp + (x0 + x1) / 2.0, sr * cxp + cr * cyp + (y0 + y1) / 2.0);
    let angle = |ux: f32, uy: f32| uy.atan2(ux);
    let a0 = angle((xp - cxp) / rx, (yp - cyp) / ry);
    let mut delta = angle((-xp - cxp) / rx, (-yp - cyp) / ry) - a0;
    let tau = std::f32::consts::TAU;
    if sweep && delta < 0.0 {
        delta += tau;
    } else if !sweep && delta > 0.0 {
        delta -= tau;
    }
    let parts = (delta.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = delta / parts as f32;
    for i in 0..parts {
        let a = a0 + step * i as f32;
        cubic_arc(b, (cx, cy), (rx, ry), rot, a, a + step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_parses() {
        for icon in ALL {
            assert_eq!(paths(icon).len(), data(icon).len(), "{icon:?}");
        }
    }

    #[test]
    fn arc_ends_where_the_data_says() {
        // the bell's bottom: from (10, 20.5) to (14, 20.5)
        let p = parse("M10 20.5a2 2 0 0 0 4 0").unwrap();
        let b = p.bounds();
        assert!((b.left() - 10.0).abs() < 0.01 && (b.right() - 14.0).abs() < 0.01);
        assert!((b.bottom() - 22.5).abs() < 0.05, "{}", b.bottom());
    }

    #[test]
    fn the_infinity_loops_stay_on_the_grid_and_the_stop_is_centred() {
        let b = paths(Icon::Infinity)[0].bounds();
        assert!((b.left() - 2.5).abs() < 0.2 && (b.right() - 21.5).abs() < 0.2, "{b:?}");
        assert!(b.top() >= 7.9 && b.bottom() <= 16.1, "{b:?}");
        let s = paths(Icon::Stop)[0].bounds();
        assert!((s.left() + s.right() - 24.0).abs() < 0.01 && (s.top() + s.bottom() - 24.0).abs() < 0.01);
        // 8 px at the 18 px size
        assert!((s.width() - 8.0 / 0.75).abs() < 0.05, "{}", s.width());
    }

    #[test]
    fn relative_and_implicit_commands() {
        let p = parse("M5.5 12.5l4.2 4.2 8.8-9.2").unwrap();
        let b = p.bounds();
        assert!((b.right() - 18.5).abs() < 0.01 && (b.top() - 7.5).abs() < 0.01);
    }
}
