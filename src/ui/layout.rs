//! Where everything is on the cards (logical px, origin at the card's top left) and what is under a point.

use super::shapes::Rect;
use crate::arc::Arc;
use crate::consts::*;
use crate::look::Group;
use crate::view::{Col, Expanded, Faces, Hit, Main, Preview, Round};

/// The volume in the left corner; the right one when it has changed places with the pin.
const LEVEL: Rect = Rect::new(4.0, 0.0, 64.0, 48.0);
const PIN: Rect = Rect::new(EXPANDED_W - 12.0 - 28.0, 10.0, 28.0, 28.0);
/// Both dots, one half each.
pub const DOTS: Rect = Rect::new((EXPANDED_W - 48.0) / 2.0, 6.0, 48.0, 36.0);
/// The lower part of the dots that gives way to the window of a preset.
const DOTS_CUT: f32 = 9.0;
const DOT_SIZE: f32 = 8.0;
pub const RING_BOX: Rect = Rect::new((EXPANDED_W - RING) / 2.0, 48.0, RING, RING);
/// The height of the ring on which the wheel turns the digits under the pointer.
const TURN_TOP: f32 = 50.0;
const TURN_BOTTOM: f32 = 118.0;
/// Left of the first digits by more than this, the wheel turns the hours that are not shown.
const TURN_HOURS_GAP: f32 = 2.0;
pub const START: Rect = Rect::new((EXPANDED_W - 88.0) / 2.0, EXPANDED_H - 12.0 - 40.0, 88.0, 40.0);
/// The line under the arrow of the start button: the time it would ring at. Its corners reach past
/// the button's round ones and take the pointer too.
pub const START_TIME: Rect = Rect::new(START.x, START.y + START.h - 5.0 - 14.0, START.w, 14.0);

pub const PICK_Y: f32 = 52.0;
pub const CAP_H: f32 = 14.0;
pub const REEL_W: f32 = 60.0;
pub const REEL_TOP: f32 = PICK_Y + CAP_H + 2.0;
pub const REEL_H: f32 = 112.0;
pub const COLON_W: f32 = 10.0;
pub const COLON_Y: f32 = PICK_Y + 50.0;
/// How much smaller the number one row from the middle is.
pub const REEL_SHRINK: f32 = 0.22;

/// The window of a preset.
pub const POP: Rect = Rect::new(8.0, 34.0, 200.0, 146.0);
pub const POP_RADIUS: f32 = 18.0;
pub const POP_RESET: Rect = Rect::new((EXPANDED_W - 56.0) / 2.0, POP.y, 56.0, 20.0);
/// The tail of that window: a square on its corner, its middle above the window's lower side.
pub const POP_TAIL_SIZE: f32 = 10.0;
pub const POP_TAIL_UP: f32 = 2.0;
/// Distance between the tails of two neighbouring presets.
const POP_TAIL_STEP: f32 = 69.0;

pub const ROW_BUTTON_W: f32 = 62.0;
pub const ROW_BUTTON_H: f32 = 40.0;
const PRESET_GAP: f32 = 7.0;
const ROW_GAP: f32 = 8.0;
const PRESET_BOTTOM: f32 = 60.0;
const ROW_BOTTOM: f32 = 14.0;

/// Advances of Segoe UI, em: the `hmtx` table of the font file in units of 2048 per em.
/// Semibold (`seguisb.ttf`): the digit `0`, whose width every digit gets, and the colon.
const DIGIT_EM: f32 = 1137.0 / 2048.0;
const COLON_EM: f32 = 494.0 / 2048.0;
/// Regular (`segoeui.ttf`).
const SMALL_DIGIT_EM: f32 = 1104.0 / 2048.0;
const SMALL_COLON_EM: f32 = 444.0 / 2048.0;
const SMALL_SPACE_EM: f32 = 561.0 / 2048.0;
const SMALL_A_EM: f32 = 1321.0 / 2048.0;
const SMALL_P_EM: f32 = 1147.0 / 2048.0;
const SMALL_M_EM: f32 = 1839.0 / 2048.0;

/// The digits in the ring: their size, the smaller one once hours show, and the line they are in.
pub const DIGITS_EM: f32 = 42.0;
pub const DIGITS_LONG_EM: f32 = 30.0;
const DIGITS_Y: f32 = RING_BOX.y + RING / 2.0 - 28.0;
const DIGITS_H: f32 = 56.0;
/// For how long it was set: a line across the ring, above the digits.
pub const TOTAL: Rect = Rect::new(RING_BOX.x, RING_BOX.y + 31.0, RING, 20.0);
/// The ring time below the digits: the middle of its line, its size, the bell and the gap to it.
pub const CLOCK_Y: f32 = RING_BOX.y + 127.0;
pub const CLOCK_EM: f32 = 13.0;
pub const CLOCK_ICON: f32 = 11.0;
pub const CLOCK_GAP: f32 = 4.0;
const CLOCK_TEXT_H: f32 = 17.55;

pub const PREVIEW_LINE: f32 = 40.0;
pub const PREVIEW_SUB_LINE: f32 = 22.0;
pub const PREVIEW_PAD: f32 = 2.0;

pub fn level(mirrored: bool) -> Rect {
    if mirrored { Rect { x: EXPANDED_W - LEVEL.x - LEVEL.w, ..LEVEL } } else { LEVEL }
}

pub fn pin(mirrored: bool) -> Rect {
    if mirrored { Rect { x: EXPANDED_W - PIN.x - PIN.w, ..PIN } } else { PIN }
}

/// The half of the dots that belongs to the timer `i`.
pub fn dot(i: usize) -> Rect {
    Rect { x: DOTS.x + i as f32 * DOTS.w / 2.0, w: DOTS.w / 2.0, ..DOTS }
}

/// The dot itself, in the middle of its half.
pub fn dot_mark(i: usize) -> Rect {
    let half = dot(i);
    Rect::new(half.cx() - DOT_SIZE / 2.0, half.cy() - DOT_SIZE / 2.0, DOT_SIZE, DOT_SIZE)
}

/// A reel with its caption.
pub fn col(c: Col) -> Rect {
    Rect::new(POP.x + c.index() as f32 * (REEL_W + COLON_W), PICK_Y, REEL_W, REEL_TOP + REEL_H - PICK_Y)
}

pub fn cap(c: Col) -> Rect {
    Rect { h: CAP_H, ..col(c) }
}

/// The box of the number that is nearest to the middle of a reel at `pos` rows.
pub fn reel_number(c: Col, pos: f32) -> Rect {
    let off = (pos + 0.5).floor() - pos;
    let size = 1.0 - REEL_SHRINK * off.abs().min(1.0);
    let (w, h) = (REEL_W * size, ROW * size);
    Rect::new(col(c).cx() - w / 2.0, REEL_TOP + REEL_H / 2.0 + off * ROW - h / 2.0, w, h)
}

pub fn pop_tail_x(preset: usize) -> f32 {
    EXPANDED_W / 2.0 + (preset as f32 - 1.0) * POP_TAIL_STEP
}

/// The buttons under the ring or the reels, centred.
pub fn row(main: &Main) -> Vec<(Hit, Rect)> {
    use crate::view::RingKind;
    let (hits, gap, bottom) = match main {
        Main::Pick { .. } => ((0..PRESETS_DEF.len()).map(Hit::Preset).collect(), PRESET_GAP, PRESET_BOTTOM),
        Main::Ring { kind: RingKind::Finished, next, .. } => (next.map(|_| Hit::Next).into_iter().chain([Hit::Done]).collect(), ROW_GAP, ROW_BOTTOM),
        Main::Ring { .. } => (vec![Hit::Toggle, Hit::Stop], ROW_GAP, ROW_BOTTOM),
    };
    let hits: Vec<Hit> = hits;
    let total = hits.len() as f32 * (ROW_BUTTON_W + gap) - gap;
    let (x, y) = ((EXPANDED_W - total) / 2.0, EXPANDED_H - bottom - ROW_BUTTON_H);
    hits.into_iter()
        .enumerate()
        .map(|(i, hit)| (hit, Rect::new(x + i as f32 * (ROW_BUTTON_W + gap), y, ROW_BUTTON_W, ROW_BUTTON_H)))
        .collect()
}

pub fn round(arc: &Arc, button: Round) -> Rect {
    let (x, y) = arc.at[button.index()];
    Rect::new(x - ROUND_SIZE / 2.0, y - ROUND_SIZE / 2.0, ROUND_SIZE, ROUND_SIZE)
}

/// Hours, minutes and seconds of the digits in the ring, each with its box. The hours are absent
/// while they are not shown.
pub fn digit_parts(digits: &str) -> Vec<(Col, Rect)> {
    let parts: Vec<&str> = digits.split(':').collect();
    let em = if digits.len() > 5 { DIGITS_LONG_EM } else { DIGITS_EM };
    let widths: Vec<f32> = parts.iter().map(|p| p.len() as f32 * DIGIT_EM * em).collect();
    let colon = COLON_EM * em;
    let total = widths.iter().sum::<f32>() + colon * parts.len().saturating_sub(1) as f32;
    let mut x = (EXPANDED_W - total) / 2.0;
    Col::ALL[Col::ALL.len().saturating_sub(parts.len())..]
        .iter()
        .zip(widths)
        .map(|(&c, w)| {
            let r = Rect::new(x, DIGITS_Y, w, DIGITS_H);
            x += w + colon;
            (c, r)
        })
        .collect()
}

/// The part of the digits that the wheel turns at a point of the ring; `None` beside their line.
pub fn turn_at(digits: &str, x: f32, y: f32) -> Option<Col> {
    let beside = x < RING_BOX.x || x >= RING_BOX.x + RING || y < RING_BOX.y + TURN_TOP || y >= RING_BOX.y + TURN_BOTTOM;
    if beside {
        return None;
    }
    let parts = digit_parts(digits);
    let (first, rect) = *parts.first()?;
    if parts.len() == 2 && x < rect.x - TURN_HOURS_GAP {
        return Some(Col::Hours);
    }
    // the border between two parts is half way from one to the other
    let at = parts.windows(2).filter(|w| x >= (w[0].1.x + w[0].1.w + w[1].1.x) / 2.0).map(|w| w[1].0).next_back();
    Some(at.unwrap_or(first))
}

/// The text of the ring time, without the bell before it.
pub fn clock_text(rings_at: &str) -> Rect {
    let advance = |c| match c {
        ':' => SMALL_COLON_EM,
        ' ' => SMALL_SPACE_EM,
        'A' => SMALL_A_EM,
        'P' => SMALL_P_EM,
        'M' => SMALL_M_EM,
        _ => SMALL_DIGIT_EM,
    };
    let w: f32 = rings_at.chars().map(|c| advance(c) * CLOCK_EM).sum();
    let x = (EXPANDED_W - (CLOCK_ICON + CLOCK_GAP + w)) / 2.0 + CLOCK_ICON + CLOCK_GAP;
    Rect::new(x, CLOCK_Y - CLOCK_TEXT_H / 2.0, w, CLOCK_TEXT_H)
}

/// The box of a button, also of one outside the card.
pub fn button(v: &Expanded, arc: &Arc, hit: Hit) -> Option<Rect> {
    buttons(v, arc).into_iter().find(|(h, _)| *h == hit).map(|(_, r)| r)
}

/// Every button that is to be seen.
fn buttons(v: &Expanded, arc: &Arc) -> Vec<(Hit, Rect)> {
    let mut out = vec![(Hit::Level, level(v.mirrored)), (Hit::Pin, pin(v.mirrored))];
    if v.sound.open {
        out.extend(Round::ALL.map(|b| (Hit::Round(b), round(arc, b))));
    }
    out.extend(row(&v.main));
    if let Main::Pick { pop, .. } = &v.main {
        out.push((Hit::Start, START));
        if pop.is_some() {
            out.push((Hit::PopReset, POP_RESET));
        }
    }
    out
}

/// What a hint should not cover: the digits, the buttons and the dots. Each button with its `Hit`.
pub fn heavy_boxes(v: &Expanded, arc: &Arc) -> Vec<(Option<Hit>, Rect)> {
    // the digits fill only the middle of their line
    let ink = |r: Rect| (None, Rect::new(r.x, r.y + 8.0, r.w, r.h - 16.0));
    let mut out: Vec<(Option<Hit>, Rect)> = match &v.main {
        Main::Pick { reels, .. } => Col::ALL.into_iter().map(|c| ink(reel_number(c, reels[c.index()]))).collect(),
        Main::Ring { digits, .. } => digit_parts(digits).into_iter().map(|(_, r)| ink(r)).collect(),
    };
    out.extend(buttons(v, arc).into_iter().map(|(hit, r)| (Some(hit), r)));
    out.extend([0, 1].map(|i| (None, dot_mark(i))));
    out
}

/// The small texts: a hint covers them only when it has to.
pub fn light_boxes(v: &Expanded) -> Vec<Rect> {
    match &v.main {
        Main::Pick { .. } => Col::ALL.map(cap).to_vec(),
        Main::Ring { rings_at, .. } => vec![clock_text(rings_at), TOTAL],
    }
}

pub fn preview_height(p: &Preview) -> f32 {
    if p.sub.is_some() { PREVIEW_H2 } else { PREVIEW_H1 }
}

pub fn preview_card(p: &Preview) -> Rect {
    Rect::new(0.0, 0.0, PREVIEW_W, preview_height(p))
}

/// Middle of the line `i` (0 = big, 1 = small) of Preview.
pub fn preview_line_y(line: usize) -> f32 {
    match line {
        0 => PREVIEW_PAD + PREVIEW_LINE / 2.0,
        _ => PREVIEW_PAD + PREVIEW_LINE + PREVIEW_SUB_LINE / 2.0,
    }
}

pub fn hit_preview(p: &Preview, x: f32, y: f32) -> Option<Hit> {
    if !preview_card(p).hit(x, y, RADIUS) {
        return None;
    }
    let sub_top = PREVIEW_PAD + PREVIEW_LINE;
    Some(if p.sub.is_some() && y >= sub_top { Hit::Sub } else { Hit::Big })
}

/// Inside a box with square corners; the right and bottom sides are outside.
fn within(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

/// The hits of the buttons of the row at the bottom.
pub fn row_hits(main: &Main) -> Vec<Hit> {
    row(main).into_iter().map(|(hit, _)| hit).collect()
}

/// The group of colours that a point of the panel is drawn with. The round buttons are asked too.
pub fn group_at(v: &Expanded, arc: &Arc, x: f32, y: f32) -> Group {
    if v.sound.open && arc.hit(x, y).is_some() {
        return Group::Labels;
    }
    let head = [level(v.mirrored), DOTS];
    if head.into_iter().any(|r| within(r, x, y)) || pin(v.mirrored).hit(x, y, PIN.w / 2.0) {
        return Group::Labels;
    }
    if let Some((hit, _)) = row(&v.main).into_iter().find(|(_, r)| r.hit(x, y, ROW_BUTTON_H / 2.0)) {
        return if matches!(hit, Hit::Preset(_)) { Group::Presets } else { Group::Controls };
    }
    match &v.main {
        Main::Pick { .. } => {
            let colon = |c: Col| Rect::new(col(c).x + REEL_W, COLON_Y, COLON_W, 40.0);
            if Col::ALL.into_iter().any(|c| within(cap(c), x, y)) {
                Group::Labels
            } else if START.hit(x, y, START.h / 2.0) {
                Group::Controls
            } else if Col::ALL.into_iter().any(|c| within(col(c), x, y)) || [Col::Hours, Col::Minutes].into_iter().any(|c| within(colon(c), x, y)) {
                Group::Accent
            } else {
                Group::Ground
            }
        }
        Main::Ring { .. } => {
            let clock = Rect::new(TOTAL.x, CLOCK_Y - TOTAL.h / 2.0, TOTAL.w, TOTAL.h);
            if within(TOTAL, x, y) || within(clock, x, y) {
                Group::Labels
            } else if within(Rect::new(TOTAL.x, DIGITS_Y, TOTAL.w, DIGITS_H), x, y) {
                Group::Accent
            } else if within(RING_BOX, x, y) {
                Group::Arc
            } else {
                Group::Ground
            }
        }
    }
}

/// What is under a point of the card. The round buttons are outside it: see `Arc::hit`.
pub fn hit_expanded(v: &Expanded, x: f32, y: f32) -> Option<Hit> {
    // the corner of the level reaches past the card's round corner
    if within(level(v.mirrored), x, y) {
        return Some(Hit::Level);
    }
    let pop = match &v.main {
        Main::Pick { pop, .. } => *pop,
        Main::Ring { .. } => None,
    };
    let cut = if pop.is_some() { DOTS_CUT } else { 0.0 };
    if within(Rect { h: DOTS.h - cut, ..DOTS }, x, y) {
        return Some(Hit::Dot(usize::from(x >= DOTS.cx())));
    }
    if pin(v.mirrored).hit(x, y, PIN.w / 2.0) {
        return Some(Hit::Pin);
    }
    if let Some(p) = pop {
        if !p.is_default && within(POP_RESET, x, y) {
            return Some(Hit::PopReset);
        }
        if let Some(hit) = hit_reels(x, y) {
            return Some(hit);
        }
        let tail = (x - pop_tail_x(p.preset)).abs() + (y - (POP.y + POP.h - POP_TAIL_UP)).abs();
        if POP.hit(x, y, POP_RADIUS) || tail <= POP_TAIL_SIZE * std::f32::consts::FRAC_1_SQRT_2 {
            return Some(Hit::Pop);
        }
    }
    if let Some((hit, _)) = row(&v.main).into_iter().find(|(_, r)| r.hit(x, y, ROW_BUTTON_H / 2.0)) {
        return Some(hit);
    }
    let main = match &v.main {
        Main::Ring { digits, .. } => {
            // the whole square of the ring, its corners too
            within(RING_BOX, x, y).then(|| Hit::Ring(turn_at(digits, x, y)))
        }
        Main::Pick { rings_at, .. } if START.hit(x, y, START.h / 2.0) || (rings_at.is_some() && within(START_TIME, x, y)) => Some(Hit::Start),
        Main::Pick { pop: None, .. } => hit_reels(x, y),
        Main::Pick { .. } => None,
    };
    main.or_else(|| Rect::new(0.0, 0.0, EXPANDED_W, EXPANDED_H).hit(x, y, RADIUS).then_some(Hit::Body))
}

/// The reel and its row under a point; the caption above a reel counts as the middle row.
fn hit_reels(x: f32, y: f32) -> Option<Hit> {
    let c = Col::ALL.into_iter().find(|&c| within(col(c), x, y))?;
    let row = if y < REEL_TOP { 0 } else { ((y - REEL_TOP - REEL_H / 2.0) / ROW + 0.5).floor() as i32 };
    Some(Hit::Reel(c, row))
}

/// The seconds of a preset.
pub fn preset_secs(faces: Faces, preset: usize) -> Option<i64> {
    match faces {
        Faces::Unit(unit, n) => n.get(preset).map(|n| n * unit.secs()),
        Faces::Full(secs) => secs.get(preset).copied(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect as Area;
    use crate::view::*;

    fn expanded(main: Main) -> Expanded {
        let sound = Sound { percent: 60, muted: false, nonstop: false, testing: false, grown: 0.0, open: false };
        Expanded { main, sound, mirrored: false, dots: [Dot::Busy, Dot::Idle], shown: 0, pinned: false, hover: None, pressed: false, hover_mix: 0.0, hot: None, shade: [0.0; 7], lit: None, lit_mix: 0.0, ghost: None }
    }

    fn ring(kind: RingKind, digits: &str, next: Option<i64>) -> Expanded {
        expanded(Main::Ring { kind, digits: digits.into(), part: 0.5, total: "25 m".into(), rings_at: "14:44".into(), next, turned: None })
    }

    fn running() -> Expanded {
        ring(RingKind::Running, "12:34", None)
    }

    fn pick(pop: Option<Pop>) -> Expanded {
        let presets = Faces::Unit(Col::Minutes, [5, 15, 25]);
        expanded(Main::Pick { reels: [0.0, 25.0, 0.0], edit: None, rings_at: None, presets, pop })
    }

    fn window(preset: usize, is_default: bool) -> Expanded {
        pick(Some(Pop { preset, is_default, shown: 1.0 }))
    }

    #[test]
    fn corners_outside_the_card_hit_nothing() {
        assert_eq!(hit_expanded(&running(), 1.0, 1.0), None);
        assert_eq!(hit_expanded(&running(), 214.0, 282.0), None);
        assert_eq!(hit_expanded(&running(), -3.0, 100.0), None);
        assert_eq!(hit_expanded(&running(), 108.0, 290.0), None);
        let p = Preview { big: "1:00".into(), big_ink: Ink { rgb: [255; 3], halo: false, on_light: false }, sub: None };
        assert_eq!(hit_preview(&p, 0.5, 0.5), None);
        assert_eq!(hit_preview(&p, 70.0, 22.0), Some(Hit::Big));
    }

    #[test]
    fn preview_second_line_is_its_own_target() {
        let ink = Ink { rgb: [255; 3], halo: false, on_light: false };
        let p = Preview { big: "3:07".into(), big_ink: ink, sub: Some(("12:34".into(), ink)) };
        assert_eq!(hit_preview(&p, 70.0, 20.0), Some(Hit::Big));
        assert_eq!(hit_preview(&p, 70.0, 55.0), Some(Hit::Sub));
    }

    #[test]
    fn the_top_of_the_card() {
        let v = running();
        assert_eq!(hit_expanded(&v, 30.0, 24.0), Some(Hit::Level));
        assert_eq!(hit_expanded(&v, 96.0, 24.0), Some(Hit::Dot(0)));
        assert_eq!(hit_expanded(&v, 108.0, 41.0), Some(Hit::Dot(1)));
        assert_eq!(hit_expanded(&v, 190.0, 24.0), Some(Hit::Pin));
        assert_eq!(hit_expanded(&v, 76.0, 24.0), Some(Hit::Body));
        let v = Expanded { mirrored: true, ..v };
        assert_eq!(hit_expanded(&v, 26.0, 24.0), Some(Hit::Pin));
        assert_eq!(hit_expanded(&v, 186.0, 24.0), Some(Hit::Level));
    }

    #[test]
    fn a_started_timer_has_its_ring_and_row() {
        let v = running();
        assert_eq!(hit_expanded(&v, 108.0, 132.0), Some(Hit::Ring(Some(Col::Seconds))));
        assert_eq!(hit_expanded(&v, 80.0, 132.0), Some(Hit::Ring(Some(Col::Minutes))));
        assert_eq!(hit_expanded(&v, 40.0, 132.0), Some(Hit::Ring(Some(Col::Hours))));
        assert_eq!(hit_expanded(&v, 108.0, 60.0), Some(Hit::Ring(None)));
        assert_eq!(hit_expanded(&v, 26.0, 50.0), Some(Hit::Ring(None)), "a corner of its square");
        assert_eq!(hit_expanded(&v, 22.0, 60.0), Some(Hit::Body));
        assert_eq!(hit_expanded(&v, 72.0, 250.0), Some(Hit::Toggle));
        assert_eq!(hit_expanded(&v, 144.0, 250.0), Some(Hit::Stop));
        assert_eq!(hit_expanded(&v, 108.0, 250.0), Some(Hit::Body));
        let done = ring(RingKind::Finished, "0:00", Some(300));
        assert_eq!(hit_expanded(&done, 72.0, 250.0), Some(Hit::Next));
        assert_eq!(hit_expanded(&done, 144.0, 250.0), Some(Hit::Done));
        assert_eq!(hit_expanded(&ring(RingKind::Finished, "0:00", None), 108.0, 250.0), Some(Hit::Done));
    }

    #[test]
    fn hours_shown_take_their_own_place() {
        let v = ring(RingKind::Running, "1:06:40", None);
        let parts = digit_parts("1:06:40");
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), Col::ALL);
        for (c, r) in parts {
            assert_eq!(hit_expanded(&v, r.cx(), 132.0), Some(Hit::Ring(Some(c))));
        }
        assert_eq!(hit_expanded(&v, 30.0, 132.0), Some(Hit::Ring(Some(Col::Hours))));
    }

    #[test]
    fn setting_the_time() {
        let v = pick(None);
        assert_eq!(hit_expanded(&v, 108.0, 124.0), Some(Hit::Reel(Col::Minutes, 0)));
        assert_eq!(hit_expanded(&v, 108.0, 90.0), Some(Hit::Reel(Col::Minutes, -1)));
        assert_eq!(hit_expanded(&v, 20.0, 170.0), Some(Hit::Reel(Col::Hours, 1)));
        assert_eq!(hit_expanded(&v, 108.0, 55.0), Some(Hit::Reel(Col::Minutes, 0)));
        assert_eq!(hit_expanded(&v, 39.0, 204.0), Some(Hit::Preset(0)));
        assert_eq!(hit_expanded(&v, 177.0, 204.0), Some(Hit::Preset(2)));
        assert_eq!(hit_expanded(&v, 73.5, 204.0), Some(Hit::Body));
        assert_eq!(hit_expanded(&v, 108.0, 252.0), Some(Hit::Start));
        assert_eq!(hit_expanded(&v, 65.0, 265.0), Some(Hit::Body), "no time set: the round shape alone");
    }

    #[test]
    fn the_window_of_a_preset() {
        let v = window(0, false);
        assert_eq!(hit_expanded(&v, 108.0, 44.0), Some(Hit::PopReset));
        assert_eq!(hit_expanded(&v, 60.0, 44.0), Some(Hit::Level), "the level stays above it");
        assert_eq!(hit_expanded(&v, 74.0, 44.0), Some(Hit::Pop));
        assert_eq!(hit_expanded(&v, 108.0, 124.0), Some(Hit::Reel(Col::Minutes, 0)));
        assert_eq!(hit_expanded(&v, 73.0, 124.0), Some(Hit::Pop));
        assert_eq!(hit_expanded(&v, 39.0, 183.0), Some(Hit::Pop), "its tail");
        assert_eq!(hit_expanded(&v, 39.0, 204.0), Some(Hit::Preset(0)));
        assert_eq!(hit_expanded(&window(0, true), 108.0, 44.0), Some(Hit::Pop));
    }

    #[test]
    fn the_dots_give_way_to_the_window() {
        assert_eq!(hit_expanded(&pick(None), 96.0, 36.0), Some(Hit::Dot(0)));
        assert_eq!(hit_expanded(&window(1, true), 96.0, 32.0), Some(Hit::Dot(0)));
        assert_eq!(hit_expanded(&window(1, true), 96.0, 36.0), Some(Hit::Pop));
    }

    #[test]
    fn a_turning_reel_shows_a_smaller_number_off_the_middle() {
        let still = reel_number(Col::Minutes, 25.0);
        assert_eq!((still.x, still.y, still.w, still.h), (78.0, 104.0, 60.0, 40.0));
        let half = reel_number(Col::Minutes, 25.5);
        assert!((half.cy() - 144.0).abs() < 1e-3 || (half.cy() - 104.0).abs() < 1e-3);
        assert!(half.w < still.w);
    }

    #[test]
    fn the_round_buttons_are_boxes_only_while_they_are_out() {
        let arc = Arc::layout(Area { x: 700.0, y: 600.0, w: EXPANDED_W, h: EXPANDED_H });
        let v = running();
        assert_eq!(button(&v, &arc, Hit::Round(Round::Mute)), None);
        let v = Expanded { sound: Sound { open: true, ..v.sound }, ..v };
        assert_eq!(button(&v, &arc, Hit::Round(Round::Mute)), Some(Rect::new(-46.0, 8.0, 36.0, 36.0)));
    }
}
