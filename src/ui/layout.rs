//! Where everything is on the cards (logical px, origin at the card's top left) and what is under a point.

use super::shapes::Rect;
use crate::consts::*;
use crate::view::{Col, Expanded, Hit, Main, Other, Preview};

pub const BELL: Rect = Rect::new(12.0, 10.0, 28.0, 28.0);
/// The bell's row when it is open.
pub const TEST: Rect = Rect::new(44.0, 10.0, 28.0, 28.0);
pub const MODE: Rect = Rect::new(76.0, 10.0, 28.0, 28.0);
/// Where the level is centred, in place of the ring time.
pub const LEVEL_X: f32 = 140.0;
pub const PIN: Rect = Rect::new(EXPANDED_W - 12.0 - 28.0, 10.0, 28.0, 28.0);
pub const CLOCK_Y: f32 = 24.0;
pub const RING_BOX: Rect = Rect::new((EXPANDED_W - RING) / 2.0, 48.0, RING, RING);
pub const START: Rect = Rect::new((EXPANDED_W - 88.0) / 2.0, EXPANDED_H - 12.0 - 40.0, 88.0, 40.0);
pub const OTHER: Rect = Rect::new((EXPANDED_W - 64.0) / 2.0, 75.0, 64.0, 28.0);
/// Beside the start button.
pub const OTHER_NEAR_START: Rect = Rect::new(156.0, EXPANDED_H - 12.0 - 40.0, 52.0, 40.0);
pub const OTHER_RADIUS: f32 = 14.0;

pub const PICK_Y: f32 = 60.0;
pub const CAP_H: f32 = 14.0;
pub const REEL_W: f32 = 60.0;
pub const REEL_TOP: f32 = PICK_Y + CAP_H + 2.0;
pub const REEL_H: f32 = 112.0;
pub const COLON_W: f32 = 10.0;
pub const COLON_Y: f32 = PICK_Y + 50.0;

const ROW_BUTTON_H: f32 = 40.0;
const ROW_BUTTON_MIN_W: f32 = 40.0;
const ROW_PAD: f32 = 6.0;
const ROW_GAP: f32 = 8.0;
/// Width of one semibold digit at the button text size, em units of the font.
const DIGIT_EM: f32 = 1137.0 / 2048.0;
pub const BUTTON_EM: f32 = 16.0;
pub const NEXT_ICON: f32 = 13.0;
pub const NEXT_GAP: f32 = 4.0;

pub const PREVIEW_LINE: f32 = 40.0;
pub const PREVIEW_SUB_LINE: f32 = 22.0;
pub const PREVIEW_PAD: f32 = 2.0;

/// Left edge of a reel column.
pub fn col_x(col: Col) -> f32 {
    8.0 + col.index() as f32 * (REEL_W + COLON_W)
}

pub fn colon_x(after: Col) -> f32 {
    col_x(after) + REEL_W
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    Preset(usize),
    Reset,
    Plus5,
    Next(i64),
}

impl Item {
    pub fn hit(self) -> Hit {
        match self {
            Item::Preset(i) => Hit::Preset(i),
            Item::Reset => Hit::Reset,
            Item::Plus5 => Hit::Plus5,
            Item::Next(_) => Hit::Next,
        }
    }
}

fn items(main: &Main) -> Vec<Item> {
    use crate::view::RingKind;
    match main {
        Main::Pick { .. } => (0..PRESETS_MIN.len()).map(Item::Preset).collect(),
        Main::Ring { kind: RingKind::Finished, next, .. } => next.map(Item::Next).into_iter().chain([Item::Plus5]).collect(),
        Main::Ring { .. } => vec![Item::Reset, Item::Plus5],
    }
}

fn item_width(item: Item) -> f32 {
    let digits = |n: i64| n.to_string().len() as f32;
    let content = match item {
        Item::Preset(i) => digits(PRESETS_MIN[i]) * DIGIT_EM * BUTTON_EM,
        Item::Reset => 18.0,
        Item::Plus5 => (1422.0 / 2048.0 + DIGIT_EM) * BUTTON_EM,
        Item::Next(m) => NEXT_ICON + NEXT_GAP + digits(m) * DIGIT_EM * BUTTON_EM,
    };
    (content + 2.0 * ROW_PAD).max(ROW_BUTTON_MIN_W)
}

/// The row of buttons under the ring or the reels, centred.
pub fn row(main: &Main) -> Vec<(Item, Rect)> {
    let items = items(main);
    let widths: Vec<f32> = items.iter().map(|&i| item_width(i)).collect();
    let total = widths.iter().sum::<f32>() + ROW_GAP * items.len().saturating_sub(1) as f32;
    let bottom = if matches!(main, Main::Pick { .. }) { 60.0 } else { 20.0 };
    let (mut x, y) = ((EXPANDED_W - total) / 2.0, EXPANDED_H - bottom - ROW_BUTTON_H);
    items
        .into_iter()
        .zip(widths)
        .map(|(item, w)| {
            let r = Rect::new(x, y, w, ROW_BUTTON_H);
            x += w + ROW_GAP;
            (item, r)
        })
        .collect()
}

pub fn row_radius() -> f32 {
    ROW_BUTTON_H / 2.0
}

pub fn other_rect(main: &Main) -> Rect {
    if matches!(main, Main::Pick { .. }) { OTHER_NEAR_START } else { OTHER }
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

pub fn hit_expanded(v: &Expanded, x: f32, y: f32) -> Option<Hit> {
    if !Rect::new(0.0, 0.0, EXPANDED_W, EXPANDED_H).hit(x, y, RADIUS) {
        return None;
    }
    if BELL.hit(x, y, BELL.w / 2.0) {
        return Some(Hit::Bell);
    }
    if v.tools.is_some() {
        for (r, hit) in [(TEST, Hit::Test), (MODE, Hit::Mode)] {
            if r.hit(x, y, r.w / 2.0) {
                return Some(hit);
            }
        }
    }
    if PIN.hit(x, y, PIN.w / 2.0) {
        return Some(Hit::Pin);
    }
    if !matches!(v.other, Other::None) && other_rect(&v.main).hit(x, y, OTHER_RADIUS) {
        return Some(Hit::Other);
    }
    Some(hit_main(&v.main, x, y).unwrap_or(Hit::Body))
}

fn hit_main(main: &Main, x: f32, y: f32) -> Option<Hit> {
    if let Some((item, _)) = row(main).into_iter().find(|(_, r)| r.hit(x, y, row_radius())) {
        return Some(item.hit());
    }
    match main {
        Main::Ring { .. } => {
            let (dx, dy) = (x - RING_BOX.cx(), y - RING_BOX.cy());
            (dx * dx + dy * dy <= (RING / 2.0) * (RING / 2.0)).then_some(Hit::Ring)
        }
        Main::Pick { .. } => {
            if START.hit(x, y, START.h / 2.0) {
                return Some(Hit::Start);
            }
            Col::ALL.into_iter().find(|&c| x >= col_x(c) && x < col_x(c) + REEL_W && (PICK_Y..PICK_Y + 128.0).contains(&y)).map(|c| Hit::Reel(c, reel_row(y)))
        }
    }
}

/// The row of a reel under height `y`; the caption above the reel counts as the middle one.
fn reel_row(y: f32) -> i32 {
    if y < REEL_TOP { 0 } else { ((y - REEL_TOP - REEL_H / 2.0) / ROW).round() as i32 }
}

pub fn tooltip_text(hit: Hit, v: &Expanded) -> Option<&'static str> {
    match hit {
        Hit::Bell => Some("Volume: wheel to change, click to mute"),
        Hit::Test => Some(if v.tools.is_some_and(|t| t.testing) { "Stop" } else { "Test sound" }),
        Hit::Mode => Some(if v.tools.is_some_and(|t| t.nonstop) { "Non-stop sound: on" } else { "Non-stop sound: off" }),
        Hit::Pin => Some(if v.pinned { "Unpin" } else { "Pin" }),
        Hit::Other => match v.other {
            Other::Digits(..) => Some("Switch to this timer"),
            Other::Plus => Some("Second timer"),
            Other::None => None,
        },
        Hit::Reset => Some("Reset"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::*;

    fn ring(next: Option<i64>) -> Expanded {
        Expanded {
            main: Main::Ring { kind: RingKind::Running, digits: "12:34".into(), part: 0.5, next },
            other: Other::Plus,
            bell: Bell::On,
            tools: None,
            pinned: false,
            rings_at: None,
            hover: None,
            pressed: false,
            hover_mix: 0.0,
        }
    }

    fn pick(can_start: bool) -> Expanded {
        Expanded { main: Main::Pick { reels: [0.0; 3], edit: None, can_start }, other: Other::None, ..ring(None) }
    }

    #[test]
    fn corners_outside_the_card_hit_nothing() {
        assert_eq!(hit_expanded(&ring(None), 1.0, 1.0), None);
        assert_eq!(hit_expanded(&ring(None), -3.0, 100.0), None);
        let p = Preview { big: "1:00".into(), big_ink: Ink { rgb: INK_ON_DARK, halo: false }, sub: None };
        assert_eq!(hit_preview(&p, 0.5, 0.5), None);
        assert_eq!(hit_preview(&p, 70.0, 22.0), Some(Hit::Big));
    }

    #[test]
    fn preview_second_line_is_its_own_target() {
        let ink = Ink { rgb: INK_ON_DARK, halo: false };
        let p = Preview { big: "3:07".into(), big_ink: ink, sub: Some(("12:34".into(), ink)) };
        assert_eq!(hit_preview(&p, 70.0, 20.0), Some(Hit::Big));
        assert_eq!(hit_preview(&p, 70.0, 55.0), Some(Hit::Sub));
    }

    #[test]
    fn top_buttons_and_ring() {
        let v = ring(None);
        assert_eq!(hit_expanded(&v, 26.0, 24.0), Some(Hit::Bell));
        assert_eq!(hit_expanded(&v, 190.0, 24.0), Some(Hit::Pin));
        assert_eq!(hit_expanded(&v, 108.0, 132.0), Some(Hit::Ring));
        assert_eq!(hit_expanded(&v, 108.0, 89.0), Some(Hit::Other));
        assert_eq!(hit_expanded(&v, 84.0, 256.0), Some(Hit::Reset));
        assert_eq!(hit_expanded(&v, 132.0, 256.0), Some(Hit::Plus5));
        assert_eq!(hit_expanded(&v, 108.0, 290.0), Some(Hit::Body));
    }

    #[test]
    fn start_button_is_hit_even_when_it_cannot_start() {
        assert_eq!(hit_expanded(&pick(false), 108.0, 264.0), Some(Hit::Start));
        assert_eq!(hit_expanded(&pick(true), 108.0, 216.0), Some(Hit::Preset(1)));
    }

    #[test]
    fn reels_report_the_row() {
        let v = pick(true);
        assert_eq!(hit_expanded(&v, 108.0, 132.0), Some(Hit::Reel(Col::Minutes, 0)));
        assert_eq!(hit_expanded(&v, 108.0, 95.0), Some(Hit::Reel(Col::Minutes, -1)));
        assert_eq!(hit_expanded(&v, 20.0, 170.0), Some(Hit::Reel(Col::Hours, 1)));
    }

    fn open(v: Expanded, nonstop: bool, testing: bool) -> Expanded {
        Expanded { tools: Some(Tools { level: 70, nonstop, testing, alpha: 1.0 }), ..v }
    }

    #[test]
    fn the_row_buttons_exist_only_while_the_row_is_open() {
        let closed = ring(None);
        assert_eq!(hit_expanded(&closed, 58.0, 24.0), Some(Hit::Body));
        assert_eq!(hit_expanded(&closed, 90.0, 24.0), Some(Hit::Body));
        let v = open(ring(None), false, false);
        assert_eq!(hit_expanded(&v, 26.0, 24.0), Some(Hit::Bell));
        assert_eq!(hit_expanded(&v, 58.0, 24.0), Some(Hit::Test));
        assert_eq!(hit_expanded(&v, 90.0, 24.0), Some(Hit::Mode));
        assert_eq!(hit_expanded(&v, 190.0, 24.0), Some(Hit::Pin));
    }

    #[test]
    fn between_the_buttons_is_the_body() {
        let v = open(ring(None), false, false);
        for x in [42.0, 74.0, 106.0] {
            assert_eq!(hit_expanded(&v, x, 24.0), Some(Hit::Body), "x {x}");
        }
        assert_eq!(hit_expanded(&v, 58.0, 44.0), Some(Hit::Body));
        assert_eq!(hit_expanded(&v, 58.0, 5.0), Some(Hit::Body));
        // the buttons are round: the square's corner is not a hit
        assert_eq!(hit_expanded(&v, 45.0, 11.0), Some(Hit::Body));
    }

    #[test]
    fn the_row_hints_follow_the_state() {
        let v = open(ring(None), false, false);
        assert_eq!(tooltip_text(Hit::Test, &v), Some("Test sound"));
        assert_eq!(tooltip_text(Hit::Mode, &v), Some("Non-stop sound: off"));
        let v = open(ring(None), true, true);
        assert_eq!(tooltip_text(Hit::Test, &v), Some("Stop"));
        assert_eq!(tooltip_text(Hit::Mode, &v), Some("Non-stop sound: on"));
        assert_eq!(tooltip_text(Hit::Bell, &v), Some("Volume: wheel to change, click to mute"));
    }

    #[test]
    fn hints() {
        let mut v = ring(None);
        assert_eq!(tooltip_text(Hit::Pin, &v), Some("Pin"));
        v.pinned = true;
        assert_eq!(tooltip_text(Hit::Pin, &v), Some("Unpin"));
        assert_eq!(tooltip_text(Hit::Other, &v), Some("Second timer"));
        v.other = Other::Digits("3:07".into(), Tone::Normal);
        assert_eq!(tooltip_text(Hit::Other, &v), Some("Switch to this timer"));
        assert_eq!(tooltip_text(Hit::Reset, &v), Some("Reset"));
        assert_eq!(tooltip_text(Hit::Ring, &v), None);
    }
}
